//! How the guest's definitions are wired together. Which definitions take the hooks and
//! where they are instantiated, and which canonical sites cross the guest's boundary.
//!
//! A lowering is external if the function it calls reaches a root import. A lift is
//! external if a root export reaches it. Every other call stays inside the guest, between
//! two of its own instances. That depends on the arguments of each instantiation, so it is
//! a property of a component instance, not of a definition.
use crate::guest::{Arg, Component, Guest, Op};
use crate::rewrite::Child;
use anyhow::{Result, bail, ensure};
use std::collections::{BTreeMap, HashMap, HashSet};
use wasmparser::ComponentExternalKind as External;

/// What one definition needs from the rewriter.
#[derive(Clone, Default)]
pub(crate) struct Structure {
    /// Has hooked sites of its own or instantiates a definition that does.
    pub needs: bool,
    /// The instantiations of definitions that need hooks, in binary order, with the
    /// definition each instantiates.
    pub children: Vec<(Child, usize)>,
}

/// Decide which definitions take hooks, and find the instantiations that pass them on. A
/// definition that takes hooks must only be instantiated: its imports changed, so exporting
/// it or passing it on would hand out a component that needs them.
pub(crate) fn structure(guest: &Guest, sites: &[usize]) -> Result<Vec<Structure>> {
    fn needs(d: usize, guest: &Guest, sites: &[usize], memo: &mut [Option<bool>]) -> bool {
        if let Some(n) = memo[d] {
            return n;
        }
        let n = sites[d] > 0
            || guest.defs[d].ops.iter().any(|op| match op {
                Op::Instantiate {
                    component: Component::Def(c),
                    ..
                } => needs(*c, guest, sites, memo),
                _ => false,
            });
        memo[d] = Some(n);
        n
    }
    let n = guest.defs.len();
    let mut memo = vec![None; n];
    let mut out: Vec<Structure> = (0..n)
        .map(|d| Structure {
            needs: needs(d, guest, sites, &mut memo),
            children: Vec::new(),
        })
        .collect();
    let needs = |c: Component| matches!(c, Component::Def(d) if memo[d] == Some(true));
    let passed = |arg: &Arg| arg.component.is_some_and(needs);
    for (d, def) in guest.defs.iter().enumerate() {
        for op in &def.ops {
            match op {
                Op::Export(export) => ensure!(
                    !passed(export),
                    "cannot export instrumented component `{}`",
                    export.name
                ),
                Op::FromExports(args) | Op::Instantiate { args, .. } => {
                    if let Some(arg) = args.iter().find(|a| passed(a)) {
                        bail!("cannot pass instrumented component as `{}`", arg.name);
                    }
                }
                _ => {}
            }
            let Op::Instantiate {
                offset,
                index,
                component,
                ..
            } = op
            else {
                continue;
            };
            match *component {
                Component::Def(c) if needs(*component) => {
                    let child = Child {
                        offset: *offset,
                        index: *index,
                        wrapper: 0,
                    };
                    out[d].children.push((child, c));
                }
                Component::Def(_) => {}
                Component::Opaque => bail!(
                    "cannot instrument the component instantiated at {offset:#x}: it is \
                     imported or aliased from an instance"
                ),
            }
        }
    }
    Ok(out)
}

/// A component function: a root import, a lift in a numbered instance (or in one that has
/// no number), or something this analysis does not follow.
#[derive(Clone, Debug)]
enum Func {
    Import(String),
    Lift(Option<u32>, u64),
    Opaque,
}

#[derive(Clone, Debug)]
enum Instance {
    Import(String),
    Local(BTreeMap<String, Item>),
    Opaque,
}

#[derive(Clone, Debug)]
enum Item {
    Func(Func),
    Instance(Instance),
    Other,
}

/// The WIT functions of each lift and lowering, by instance number and byte offset. The
/// root is instance 0. Every instantiation of a definition for which `numbered` holds gets
/// the next number, depth first in binary order.
pub(crate) fn resolve(guest: &Guest, numbered: &dyn Fn(usize) -> bool) -> Wiring {
    let mut eval = Eval {
        guest,
        numbered,
        next: 1,
        wiring: Wiring::default(),
    };
    let exports = eval.run(0, Some(0), &HashMap::new());
    for (name, item) in exports {
        match item {
            Item::Func(Func::Lift(Some(n), offset)) => eval.export(n, offset, name),
            Item::Instance(Instance::Local(fields)) => {
                for (member, item) in fields {
                    if let Item::Func(Func::Lift(Some(n), offset)) = item {
                        eval.export(n, offset, format!("{name}.{member}"));
                    }
                }
            }
            _ => {}
        }
    }
    eval.wiring
}

/// Lifts and lowerings by instance number and byte offset.
#[derive(Default)]
pub(crate) struct Wiring {
    /// The WIT functions of each external lift and lowering.
    pub names: HashMap<(u32, u64), Vec<String>>,
    /// The lifts that a lowering in the guest calls.
    pub called: HashSet<(u32, u64)>,
}

struct Eval<'a> {
    guest: &'a Guest,
    numbered: &'a dyn Fn(usize) -> bool,
    next: u32,
    wiring: Wiring,
}

impl Eval<'_> {
    fn export(&mut self, instance: u32, offset: u64, name: String) {
        let names = self.wiring.names.entry((instance, offset)).or_default();
        if !names.contains(&name) {
            names.push(name);
        }
    }

    /// Run one instantiation of `def` with `args` and return its exports.
    fn run(
        &mut self,
        def: usize,
        number: Option<u32>,
        args: &HashMap<String, Item>,
    ) -> Vec<(String, Item)> {
        let mut funcs = Vec::new();
        let mut instances = Vec::new();
        let mut exports = Vec::new();
        // The guest is valid, but an index this analysis miscounts must not panic.
        let func = |funcs: &[Func], i: u32| funcs.get(i as usize).cloned().unwrap_or(Func::Opaque);
        let instance = |instances: &[Instance], i: u32| {
            instances
                .get(i as usize)
                .cloned()
                .unwrap_or(Instance::Opaque)
        };
        let item = |funcs: &[Func], instances: &[Instance], arg: &Arg| match arg.kind {
            External::Func => Item::Func(func(funcs, arg.index)),
            External::Instance => Item::Instance(instance(instances, arg.index)),
            _ => Item::Other,
        };
        for op in &self.guest.defs[def].ops {
            match op {
                Op::Import { name, kind } => {
                    // The root's imports are the host's. A nested one is what its parent passed.
                    let passed = match def {
                        0 => match kind {
                            External::Func => Item::Func(Func::Import(name.clone())),
                            _ => Item::Instance(Instance::Import(name.clone())),
                        },
                        _ => args.get(name).cloned().unwrap_or(Item::Other),
                    };
                    match (kind, passed) {
                        (External::Func, Item::Func(f)) => funcs.push(f),
                        (External::Func, _) => funcs.push(Func::Opaque),
                        (_, Item::Instance(i)) => instances.push(i),
                        _ => instances.push(Instance::Opaque),
                    }
                }
                Op::Alias {
                    instance: from,
                    name,
                    kind,
                } => {
                    let from = instance(&instances, *from);
                    let member = match &from {
                        Instance::Local(fields) => fields.get(name).cloned(),
                        _ => None,
                    };
                    let path = match &from {
                        Instance::Import(path) => Some(format!("{path}.{name}")),
                        _ => None,
                    };
                    match kind {
                        External::Func => funcs.push(match (member, path) {
                            (Some(Item::Func(f)), _) => f,
                            (_, Some(path)) => Func::Import(path),
                            _ => Func::Opaque,
                        }),
                        _ => instances.push(match (member, path) {
                            (Some(Item::Instance(i)), _) => i,
                            (_, Some(path)) => Instance::Import(path),
                            _ => Instance::Opaque,
                        }),
                    }
                }
                Op::Lift { offset } => funcs.push(Func::Lift(number, *offset)),
                Op::Lower {
                    offset,
                    func: func_index,
                } => match (number, func(&funcs, *func_index)) {
                    (Some(n), Func::Import(name)) => {
                        self.wiring.names.insert((n, *offset), vec![name]);
                    }
                    (_, Func::Lift(Some(n), lift)) => {
                        self.wiring.called.insert((n, lift));
                    }
                    _ => {}
                },
                Op::Instantiate {
                    component, args, ..
                } => {
                    let passed: HashMap<_, _> = args
                        .iter()
                        .map(|a| (a.name.clone(), item(&funcs, &instances, a)))
                        .collect();
                    instances.push(match component {
                        Component::Def(child) => {
                            let number = (self.numbered)(*child).then(|| {
                                self.next += 1;
                                self.next - 1
                            });
                            Instance::Local(self.run(*child, number, &passed).into_iter().collect())
                        }
                        Component::Opaque => Instance::Opaque,
                    });
                }
                Op::FromExports(fields) => instances.push(Instance::Local(
                    fields
                        .iter()
                        .map(|a| (a.name.clone(), item(&funcs, &instances, a)))
                        .collect(),
                )),
                Op::Export(arg) => {
                    let exported = item(&funcs, &instances, arg);
                    match &exported {
                        Item::Func(f) => funcs.push(f.clone()),
                        Item::Instance(i) => instances.push(i.clone()),
                        Item::Other => {}
                    }
                    exports.push((arg.name.clone(), exported));
                }
            }
        }
        exports
    }
}
