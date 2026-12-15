//! Root canonical sites and the component functions they implement.
//! Multiple lowerings of an import and multiple public names for a lift
//! are both legal. Binary indices are never trace identities.
use super::{CanonicalFunction, FuncType, Kind, visit_sites};
use anyhow::{Result, ensure};
use std::collections::BTreeMap;
use wasmparser::{
    ComponentAlias, ComponentExternalKind as External, ComponentInstance, Parser, Payload,
};

#[derive(Debug)]
pub struct Declaration {
    pub offset: u64,
    pub kind: Kind,
    pub op: CanonicalFunction,
    pub signature: FuncType,
    pub functions: Vec<String>,
}

#[derive(Clone)]
enum Function {
    Import(String),
    Lift(u64),
    Internal,
}

#[derive(Clone)]
enum Instance {
    Import(String),
    Local(BTreeMap<String, Function>),
    Internal,
}

impl Instance {
    fn member(&self, name: &str) -> Function {
        match self {
            Self::Import(path) => Function::Import(format!("{path}.{name}")),
            Self::Local(fields) => fields.get(name).cloned().unwrap_or(Function::Internal),
            Self::Internal => Function::Internal,
        }
    }
}

/// Inspect without rebuilding the guest. Component exports add definitions
/// to their respective index spaces, just like imports and aliases.
pub fn declarations(bytes: &[u8]) -> Result<Vec<Declaration>> {
    ensure!(
        Parser::is_component(bytes),
        "expected a compiled Wasm component"
    );
    let mut sites = Vec::new();
    visit_sites(bytes, |site, _, _| {
        sites.push(Declaration {
            offset: site.offset,
            kind: site.kind,
            op: site.op.clone(),
            signature: site.signature.clone(),
            functions: Vec::new(),
        });
        Ok(())
    })?;
    let mut funcs = Vec::new();
    let mut instances = Vec::new();
    let mut exports = BTreeMap::<u64, Vec<String>>::new();
    let mut depth = 0;
    for payload in Parser::new(0).parse_all(bytes) {
        match payload? {
            Payload::ModuleSection { .. } | Payload::ComponentSection { .. } => depth += 1,
            Payload::End(_) if depth > 0 => depth -= 1,
            _ if depth != 0 => continue,
            Payload::ComponentImportSection(items) => {
                for item in items {
                    let item = item?;
                    match item.ty.kind() {
                        External::Func => funcs.push(Function::Import(item.name.name.into())),
                        External::Instance => {
                            instances.push(Instance::Import(item.name.name.into()))
                        }
                        _ => {}
                    }
                }
            }
            Payload::ComponentAliasSection(items) => {
                for item in items {
                    if let ComponentAlias::InstanceExport {
                        instance_index,
                        kind,
                        name,
                    } = item?
                    {
                        match kind {
                            External::Func => {
                                funcs.push(instances[instance_index as usize].member(name))
                            }
                            External::Instance => instances.push(Instance::Internal),
                            _ => {}
                        }
                    }
                }
            }
            Payload::ComponentCanonicalSection(items) => {
                for item in items.into_iter_with_offsets() {
                    let (offset, op) = item?;
                    if matches!(op, CanonicalFunction::Lift { .. }) {
                        funcs.push(Function::Lift(offset));
                    }
                }
            }
            Payload::ComponentInstanceSection(items) => {
                for item in items {
                    instances.push(match item? {
                        ComponentInstance::Instantiate { .. } => Instance::Internal,
                        ComponentInstance::FromExports(fields) => Instance::Local(
                            fields
                                .iter()
                                .filter(|f| f.kind == External::Func)
                                .map(|f| (f.name.name.to_string(), funcs[f.index as usize].clone()))
                                .collect(),
                        ),
                    });
                }
            }
            Payload::ComponentExportSection(items) => {
                for item in items {
                    let item = item?;
                    let name = item.name.name;
                    match item.kind {
                        External::Func => {
                            let func = funcs[item.index as usize].clone();
                            if let Function::Lift(offset) = func {
                                exports.entry(offset).or_default().push(name.to_string());
                            }
                            funcs.push(func);
                        }
                        External::Instance => {
                            let instance = instances[item.index as usize].clone();
                            if let Instance::Local(fields) = &instance {
                                for (member, func) in fields {
                                    if let Function::Lift(offset) = func {
                                        exports
                                            .entry(*offset)
                                            .or_default()
                                            .push(format!("{name}.{member}"));
                                    }
                                }
                            }
                            instances.push(instance);
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    for site in &mut sites {
        match site.op {
            CanonicalFunction::Lower { func_index, .. } => {
                if let Function::Import(name) = &funcs[func_index as usize] {
                    site.functions.push(name.clone());
                }
            }
            CanonicalFunction::Lift { .. } => {
                site.functions = exports.get(&site.offset).cloned().unwrap_or_default();
            }
            _ => {}
        }
    }
    Ok(sites)
}
