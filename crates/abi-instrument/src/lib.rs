//! The thin P3 ABI layer. [`instrument`] wires every observed Canonical ABI site of a
//! compiled component, in every nested definition, to an imported [`proxy:abi/hooks`](WIT)
//! instance. Each site gets the same stateless adapter, which calls the hooks around the
//! original operation. Adapters read no memory, hold no state and know no WIT types. Only
//! `thread.new-indirect` needs its own module, a trampoline that runs inside the new thread.
//!
//! The rewritten guest imports [`INTERFACE`] first. Its core modules are kept byte for byte.
//! A guest with nothing to observe is returned unchanged.

mod adapter;
mod guest;
mod prefix;
mod rewrite;
mod table;
mod wiring;

use anyhow::{Result, bail, ensure};
use guest::Site;
use rewrite::{Adapter, Child, Level};
use table::Hook;
use wasmparser::{CanonicalFunction, ValType};

/// The WIT of the hook interface: the one definition of the hooks. The rewriter encodes the
/// type of the instance it imports from it, and the generated imports proxy implements it.
pub const WIT: &str = include_str!("../wit/hooks.wit");
/// The import name of the hook interface in a rewritten guest.
pub const INTERFACE: &str = "proxy:abi/hooks";
/// The import name, in a nested component, of the instance that tells it its site base.
pub const INSTANCE: &str = "proxy:abi/instance";

/// Which core function of a canonical declaration a site intercepts.
#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum Kind {
    /// A core function defined by a canonical built-in or `canon lower`.
    Canonical,
    /// The core function entered by this `canon lift`.
    Entry,
    /// An async lift's callback.
    Callback,
    /// A lift's post-return cleanup.
    PostReturn,
}

/// A site whose hooks the rewritten guest calls, by its index in [`Instrumented::sites`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HookSite {
    /// Byte offset of the canonical declaration in the input.
    pub offset: u64,
    pub kind: Kind,
    /// The built-in, e.g. `waitable-set.wait`. `lift` and `callback` for a lift's entry and
    /// callback. `lower` for an async lowering, `lower-sync` for a synchronous one of an async
    /// function. Synchronous stream and future copies also use the `-sync` suffix.
    /// `thread-start` for the body of a thread made by the preceding
    /// `thread.new-indirect` site: `before` at its start, `after` at its exit.
    pub op: &'static str,
    /// For a lowering, the root import it calls. For a lift and its callback, the root
    /// exports that reach it. Resolved for this instance, through every instantiation
    /// argument. Empty if the call stays inside the guest, between two of its instances:
    /// no WIT proxy sees it, so the trace holds no entry for it. A hooked lift is never
    /// reached both ways: [`instrument`] rejects a guest that calls its own async export.
    pub functions: Vec<String>,
    /// The component instance whose code calls this site: 0 for the root, then each
    /// instantiation of a nested definition, depth first in binary order.
    pub instance: u32,
    /// The component definition that declares it: 0 for the root, then nested components in
    /// binary order.
    pub definition: u32,
}

pub struct Instrumented {
    pub component: Vec<u8>,
    pub sites: Vec<HookSite>,
}

/// The hooks of one definition. Site ids are local: an instance adds its base.
#[derive(Default)]
struct Hooks {
    sites: Vec<HookSite>,
    /// By index into the definition's [`guest::Def::sites`].
    hooks: Vec<(usize, Hook)>,
    slots: u32,
}

impl Hooks {
    fn new(definition: usize, sites: &[Site]) -> Result<Self> {
        let mut out = Hooks::default();
        for (i, site) in sites.iter().enumerate() {
            let mut add = |op| {
                out.sites.push(HookSite {
                    offset: site.offset,
                    kind: site.kind,
                    op,
                    functions: Vec::new(),
                    instance: 0,
                    definition: definition as u32,
                });
                out.sites.len() as u32 - 1
            };
            let hook = if let CanonicalFunction::ThreadNewIndirect { .. } = site.op {
                ensure!(
                    site.signature.params() == [ValType::I32; 2],
                    "expected a 32-bit table and context for thread.new-indirect"
                );
                let id = add(table::name(site));
                add("thread-start");
                out.slots += 1;
                Hook::Spawn {
                    site: id,
                    slot: out.slots - 1,
                }
            } else if let Some(row) = table::row(site)? {
                ensure!(
                    !row.params || site.signature.params().iter().all(|t| *t == ValType::I32),
                    "expected 32-bit operands for {} at {:#x}",
                    table::name(site),
                    site.offset
                );
                Hook::Plain {
                    site: add(table::name(site)),
                    row,
                }
            } else {
                continue;
            };
            out.hooks.push((i, hook));
        }
        Ok(out)
    }

    fn adapter(&self, site: &Site, hook: Hook, nested: bool) -> Result<Adapter> {
        let (module, event, table) = match hook {
            Hook::Plain { site: id, row } => {
                let memory = site.memory();
                ensure!(
                    !row.event || memory.is_some(),
                    "no memory to lower the event hook with at {:#x}",
                    site.offset
                );
                let module = adapter::adapter(site, id, row, nested);
                (module, memory.filter(|_| row.event), None)
            }
            Hook::Spawn { site: id, slot } => {
                let CanonicalFunction::ThreadNewIndirect { table_index, .. } = site.op else {
                    unreachable!("a spawn hook is only made for thread.new-indirect")
                };
                (adapter::spawn(id, slot, nested), None, Some(table_index))
            }
        };
        Ok(Adapter {
            offset: site.offset,
            kind: site.kind,
            module,
            original: site.core_func,
            next_func: site.next_func,
            next_instance: site.next_instance,
            event,
            table,
        })
    }
}

/// Wire every observed site of a compiled component to `proxy:abi/hooks`. Nested component
/// definitions get the hooks too, and every instantiation of one passes them on with its
/// own site base, so each component instance reports distinct site ids.
pub fn instrument(bytes: &[u8]) -> Result<Instrumented> {
    let guest = guest::parse(bytes)?;
    let defs = guest
        .defs
        .iter()
        .enumerate()
        .map(|(d, def)| Hooks::new(d, &def.sites))
        .collect::<Result<Vec<_>>>()?;
    let counts: Vec<_> = defs.iter().map(|d| d.sites.len()).collect();
    let structure = wiring::structure(&guest, &counts)?;
    if !structure[0].needs {
        return Ok(Instrumented {
            component: bytes.to_vec(),
            sites: Vec::new(),
        });
    }

    // One instance of a definition takes its own ids, then those of each child it makes.
    fn total(d: usize, ids: &[usize], structure: &[wiring::Structure]) -> u32 {
        let children = structure[d].children.iter();
        ids[d] as u32
            + children
                .map(|(_, c)| total(*c, ids, structure))
                .sum::<u32>()
    }
    let mut levels = Vec::new();
    for (d, hooks) in defs.iter().enumerate() {
        if !structure[d].needs {
            levels.push(Level::default());
            continue;
        }
        let mut next = hooks.sites.len() as u32;
        let mut bases = Vec::new();
        let mut children = Vec::new();
        for (wrapper, (child, c)) in structure[d].children.iter().enumerate() {
            bases.push(next);
            next += total(*c, &counts, &structure);
            children.push(Child {
                wrapper: wrapper as u32,
                ..*child
            });
        }
        let own = (!hooks.sites.is_empty()).then_some(hooks.slots);
        let adapters = hooks
            .hooks
            .iter()
            .map(|(i, hook)| hooks.adapter(&guest.defs[d].sites[*i], *hook, d != 0))
            .collect::<Result<_>>()?;
        levels.push(Level {
            prefix: Some(prefix::prefix(d != 0, own, &bases)),
            children,
            adapters,
        });
    }
    // List every instance's sites in id order, depth first, named for that instance.
    let wiring = wiring::resolve(&guest, &|d| structure[d].needs);
    let mut sites = Vec::new();
    let mut stack = vec![0];
    let mut instance = 0;
    while let Some(d) = stack.pop() {
        sites.extend(defs[d].sites.iter().map(|s| {
            HookSite {
                instance,
                functions: wiring
                    .names
                    .get(&(instance, s.offset))
                    .cloned()
                    .unwrap_or_default(),
                ..s.clone()
            }
        }));
        stack.extend(structure[d].children.iter().rev().map(|(_, c)| *c));
        instance += 1;
    }
    // A hooked lift that both the host and the guest call: its entry hook could not tell
    // the proxy which one it is, and the trace would bind the wrong task.
    if let Some(site) = sites.iter().find(|s| {
        s.kind == Kind::Entry
            && !s.functions.is_empty()
            && wiring.called.contains(&(s.instance, s.offset))
    }) {
        bail!(
            "the guest calls its own export `{}` (instance {}, lift at {:#x}): unsupported",
            site.functions.join("`, `"),
            site.instance,
            site.offset
        );
    }
    let component = rewrite::rewrite(bytes, levels)?;
    Ok(Instrumented { component, sites })
}
