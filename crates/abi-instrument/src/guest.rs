//! One validating pass over the guest. For every component definition it collects the
//! canonical sites, with the core indices the rewriter needs, and the definition's wiring:
//! what it does to its function and instance index spaces. Definitions are numbered 0 for
//! the root, then nested components in binary order.
use crate::Kind;
use anyhow::{Context, Result, ensure};
use wasmparser::{
    CanonicalFunction, CanonicalOption, ComponentAlias, ComponentExternalKind as External,
    ComponentInstance, ComponentOuterAliasKind, FuncType, Parser, Payload, Validator, WasmFeatures,
};

pub(crate) struct Guest {
    pub defs: Vec<Def>,
}

#[derive(Default)]
pub(crate) struct Def {
    /// In binary order. A lift contributes its entry, then its function options.
    pub sites: Vec<Site>,
    pub ops: Vec<Op>,
}

/// One interceptable core function of a canonical declaration. Indices are the input's,
/// in the definition that declares it.
pub(crate) struct Site {
    /// Byte offset of the canonical declaration in the input.
    pub offset: u64,
    pub kind: Kind,
    pub op: CanonicalFunction,
    pub core_func: u32,
    pub signature: FuncType,
    /// For a lift or a lowering, whether its WIT function type is `async`.
    pub async_type: bool,
    /// The core function index the declaration's own function takes, or would take for a
    /// lift, and the core instance count before it.
    pub next_func: u32,
    pub next_instance: u32,
}

impl Site {
    /// The memory selected by the canonical declaration, if any.
    pub fn memory(&self) -> Option<u32> {
        use CanonicalFunction::*;
        let options = match &self.op {
            WaitableSetWait { memory } | WaitableSetPoll { memory } => return Some(*memory),
            Lift { options, .. }
            | Lower { options, .. }
            | TaskReturn { options, .. }
            | StreamRead { options, .. }
            | StreamWrite { options, .. }
            | FutureRead { options, .. }
            | FutureWrite { options, .. }
            | ErrorContextNew { options }
            | ErrorContextDebugMessage { options } => options,
            _ => return None,
        };
        options.iter().find_map(|opt| match opt {
            CanonicalOption::Memory(i) => Some(*i),
            _ => None,
        })
    }
}

/// An entry of a component index space. Definitions are known when the guest is parsed,
/// since outer aliases resolve then. Imported components, and components aliased from an
/// instance, are opaque.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Component {
    Def(usize),
    Opaque,
}

#[derive(Clone, Debug)]
pub(crate) struct Arg {
    pub name: String,
    pub kind: External,
    pub index: u32,
    /// The component passed, for a component argument.
    pub component: Option<Component>,
}

/// One step of a definition's wiring, in binary order. Component imports, aliases and
/// exports add to the index spaces just like definitions do.
#[derive(Clone, Debug)]
pub(crate) enum Op {
    /// A function or instance import.
    Import {
        name: String,
        kind: External,
    },
    /// A function or instance export of an instance.
    Alias {
        instance: u32,
        name: String,
        kind: External,
    },
    Lift {
        offset: u64,
    },
    Lower {
        offset: u64,
        func: u32,
    },
    Instantiate {
        offset: u64,
        /// The new instance's index in the definition.
        index: u32,
        component: Component,
        args: Vec<Arg>,
    },
    FromExports(Vec<Arg>),
    Export(Arg),
}

pub(crate) fn parse(bytes: &[u8]) -> Result<Guest> {
    ensure!(
        Parser::is_component(bytes),
        "expected a compiled Wasm component"
    );
    struct Scope {
        def: Option<usize>,
        components: Vec<Component>,
    }
    let mut defs = vec![Def::default()];
    let mut scopes = vec![Scope {
        def: Some(0),
        components: Vec::new(),
    }];
    let mut validator = Validator::new_with_features(WasmFeatures::all());
    let mut parser = Parser::new(0);
    parser.set_features(WasmFeatures::all());
    for payload in parser.parse_all(bytes) {
        let payload = payload?;
        let depth = scopes.len() - 1;
        let Some(def) = scopes[depth].def else {
            // Inside a core module, whose code is validated and kept as it is.
            if let Payload::End(_) = payload {
                scopes.pop();
            }
            validator.payload(&payload)?;
            continue;
        };
        // The component being parsed, and its counts before this payload.
        // Its version payload comes before its types.
        let (next_func, instances) = validator
            .types(0)
            .map(|t| (t.function_count(), t.component_instance_count()))
            .unwrap_or_default();
        let scope = &mut scopes[depth];
        let ops = &mut defs[def].ops;
        match &payload {
            Payload::ModuleSection { .. } => scopes.push(Scope {
                def: None,
                components: Vec::new(),
            }),
            Payload::ComponentSection { .. } => {
                let id = defs.len();
                defs.push(Def::default());
                scope.components.push(Component::Def(id));
                scopes.push(Scope {
                    def: Some(id),
                    components: Vec::new(),
                });
            }
            Payload::End(_) => {
                scopes.pop();
            }
            Payload::ComponentImportSection(imports) => {
                for import in imports.clone() {
                    let import = import?;
                    match import.ty.kind() {
                        kind @ (External::Func | External::Instance) => ops.push(Op::Import {
                            name: import.name.name.to_string(),
                            kind,
                        }),
                        External::Component => scope.components.push(Component::Opaque),
                        _ => {}
                    }
                }
            }
            Payload::ComponentAliasSection(aliases) => {
                for alias in aliases.clone() {
                    let entry = match alias? {
                        ComponentAlias::InstanceExport {
                            kind: kind @ (External::Func | External::Instance),
                            instance_index,
                            name,
                        } => {
                            ops.push(Op::Alias {
                                instance: instance_index,
                                name: name.to_string(),
                                kind,
                            });
                            continue;
                        }
                        ComponentAlias::InstanceExport {
                            kind: External::Component,
                            ..
                        } => Component::Opaque,
                        ComponentAlias::Outer {
                            kind: ComponentOuterAliasKind::Component,
                            count,
                            index,
                        } => {
                            let outer = depth
                                .checked_sub(count as usize)
                                .context("outer alias out of range")?;
                            *scopes[outer]
                                .components
                                .get(index as usize)
                                .context("outer component alias out of range")?
                        }
                        _ => continue,
                    };
                    scopes[depth].components.push(entry);
                }
            }
            Payload::ComponentCanonicalSection(canonicals) => {
                validator.payload(&payload)?;
                let types = validator.types(0).unwrap();
                let mut next = next_func;
                for item in canonicals.clone().into_iter_with_offsets() {
                    let (offset, op) = item?;
                    let async_type = match &op {
                        CanonicalFunction::Lift { type_index, .. } => {
                            types[types.component_any_type_at(*type_index).unwrap_func()].async_
                        }
                        CanonicalFunction::Lower { func_index, .. } => {
                            types[types.component_function_at(*func_index)].async_
                        }
                        _ => false,
                    };
                    let site = |kind, core_func| Site {
                        offset,
                        kind,
                        op: op.clone(),
                        core_func,
                        signature: types[types.core_function_at(core_func)]
                            .unwrap_func()
                            .clone(),
                        async_type,
                        next_func: next,
                        next_instance: types.core_instance_count(),
                    };
                    let sites = &mut defs[def].sites;
                    match &op {
                        CanonicalFunction::Lift {
                            core_func_index,
                            options,
                            ..
                        } => {
                            // A lift makes a component function, not a core one.
                            sites.push(site(Kind::Entry, *core_func_index));
                            for option in options.iter() {
                                match option {
                                    CanonicalOption::Callback(i) => {
                                        sites.push(site(Kind::Callback, *i))
                                    }
                                    CanonicalOption::PostReturn(i) => {
                                        sites.push(site(Kind::PostReturn, *i))
                                    }
                                    _ => {}
                                }
                            }
                            defs[def].ops.push(Op::Lift { offset });
                        }
                        _ => {
                            sites.push(site(Kind::Canonical, next));
                            if let CanonicalFunction::Lower { func_index, .. } = &op {
                                defs[def].ops.push(Op::Lower {
                                    offset,
                                    func: *func_index,
                                });
                            }
                            next += 1;
                        }
                    }
                }
                continue;
            }
            Payload::ComponentInstanceSection(section) => {
                for (i, item) in section.clone().into_iter_with_offsets().enumerate() {
                    let (offset, instance) = item?;
                    let components = &scope.components;
                    let arg = |name: &str, kind, index| Arg {
                        name: name.to_string(),
                        kind,
                        index,
                        component: (kind == External::Component)
                            .then(|| components[index as usize]),
                    };
                    ops.push(match instance {
                        ComponentInstance::Instantiate {
                            component_index,
                            args,
                        } => Op::Instantiate {
                            offset,
                            index: instances + i as u32,
                            component: components[component_index as usize],
                            args: args.iter().map(|a| arg(a.name, a.kind, a.index)).collect(),
                        },
                        ComponentInstance::FromExports(exports) => Op::FromExports(
                            exports
                                .iter()
                                .map(|e| arg(e.name.name, e.kind, e.index))
                                .collect(),
                        ),
                    });
                }
            }
            Payload::ComponentExportSection(exports) => {
                for export in exports.clone() {
                    let export = export?;
                    let component = (export.kind == External::Component)
                        .then(|| scope.components[export.index as usize]);
                    if let Some(component) = component {
                        scope.components.push(component);
                    }
                    ops.push(Op::Export(Arg {
                        name: export.name.name.to_string(),
                        kind: export.kind,
                        index: export.index,
                        component,
                    }));
                }
            }
            _ => {}
        }
        validator.payload(&payload)?;
    }
    Ok(Guest { defs })
}
