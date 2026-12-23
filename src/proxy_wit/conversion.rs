//! `proxy:conversion`: the functions by which the two generated components exchange the resources
//! of the interfaces the main component imports, which they virtualize.
use crate::Mode;
use crate::wit_util::*;
use heck::ToKebabCase;
use std::collections::BTreeMap;
use wit_bindgen_core::{Source, name_package_module};
use wit_parser::*;

/// The package, for the main component of the world `main`.
pub fn generate(mode: &Mode, resolve: &Resolve, main: WorldId) -> Source {
    // By type, for the order.
    let mut resources = BTreeMap::new();
    for (key, item) in &resolve.worlds[main].imports {
        let WorldItem::Interface { id, .. } = item else {
            continue;
        };
        if is_tool_interface(&resolve.name_world_key(key)) || resolve.interfaces[*id].name.is_none()
        {
            continue;
        }
        for (name, ty) in &resolve.interfaces[*id].types {
            if matches!(resolve.types[*ty].kind, TypeDefKind::Resource) {
                resources.insert(*ty, (name, *id));
            }
        }
    }
    let mut out = Source::default();
    out.push_str("package proxy:conversion;\ninterface conversion {");
    for (resource, iface) in resources.into_values() {
        let func = unique_name(resolve, iface, resource);
        let iface = resolve.id_of(iface).unwrap();
        if mode.mocks_host() {
            out.push_str(&format!("\nuse {iface}.{{{resource} as {func}}};\n"));
            // A mock, and its identity.
            out.push_str(&format!(
                "get-mock-{func}: func() -> {func};\n\
                 get-id-{func}: func(x: borrow<{func}>) -> u32;\n"
            ));
        } else {
            let (wrapped_iface, wrapped) = (wrapped_name(&iface), wrapped_name(&func));
            out.push_str(&format!(
                "\nuse {iface}.{{{resource} as host-{func}}};\n\
                 use {wrapped_iface}.{{{resource} as {wrapped}}};\n"
            ));
            // The identity of a wrapped resource is the host handle it wraps, so that both
            // generated components name each instance alike in Γ.
            out.push_str(&format!(
                "get-{wrapped}: func(x: host-{func}) -> {wrapped};\n\
                 get-host-{func}: func(x: {wrapped}) -> host-{func};\n\
                 get-id-{wrapped}: func(x: borrow<{wrapped}>) -> u32;\n"
            ));
        }
    }
    out.push_str("}\n");
    out
}

/// A name for the type `ty` of `iface`, unique across packages and their versions, like
/// wit-bindgen's module names.
fn unique_name(resolve: &Resolve, iface: InterfaceId, ty: &str) -> String {
    let iface = &resolve.interfaces[iface];
    let pkg = iface.package.unwrap();
    format!(
        "{}:{}/{}-{ty}",
        resolve.packages[pkg].name.namespace,
        name_package_module(resolve, pkg),
        iface.name.as_ref().unwrap(),
    )
    .to_kebab_case()
}
