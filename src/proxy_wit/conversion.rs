//! `proxy:conversion`: the functions by which the two generated components exchange resources and
//! the ends of streams and futures (see `codegen::conversion::Conversion`, which names what each
//! does).
use crate::Mode;
use crate::wit_util::*;
use heck::ToKebabCase;
use std::collections::BTreeSet;
use wit_bindgen_core::{Source, name_package_module};
use wit_parser::*;

/// The package, for the main component of the world `main`.
pub fn generate(mode: &Mode, resolve: &Resolve, main: WorldId) -> Source {
    // The types of the functions, which may share them.
    let mut uses = BTreeSet::new();
    let mut funcs = Source::default();
    resource_funcs(mode, resolve, main, &mut uses, &mut funcs);
    end_funcs(mode, resolve, main, &mut uses, &mut funcs);

    let mut out = Source::default();
    out.push_str("package proxy:conversion;\ninterface conversion {");
    for line in &uses {
        out.push_str(&format!("\n{line}"));
    }
    if !uses.is_empty() || !funcs.is_empty() {
        out.push_str("\n");
    }
    out.push_str(&funcs);
    out.push_str("}\n");
    out
}

/// The functions for the resources of the interfaces the main component imports, which the
/// generated components virtualize.
fn resource_funcs(
    mode: &Mode,
    resolve: &Resolve,
    main: WorldId,
    uses: &mut BTreeSet<String>,
    out: &mut Source,
) {
    // By type, for the order.
    let mut resources = std::collections::BTreeMap::new();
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
    for (resource, iface) in resources.into_values() {
        let func = unique_name(resolve, iface, resource);
        let iface = resolve.id_of(iface).unwrap();
        if mode.mocks_host() {
            uses.insert(format!("use {iface}.{{{resource} as {func}}};"));
            // A mock, and its identity.
            out.push_str(&format!(
                "get-mock-{func}: func() -> {func};\n\
                 get-id-{func}: func(x: borrow<{func}>) -> u32;\n"
            ));
        } else {
            let (wrapped_iface, wrapped) = (wrapped_name(&iface), wrapped_name(&func));
            uses.insert(format!("use {iface}.{{{resource} as host-{func}}};"));
            uses.insert(format!("use {wrapped_iface}.{{{resource} as {wrapped}}};"));
            // The identity of a wrapped resource is the host handle it wraps, so that both
            // generated components name each instance alike in Γ.
            out.push_str(&format!(
                "get-{wrapped}: func(x: host-{func}) -> {wrapped};\n\
                 get-host-{func}: func(x: {wrapped}) -> host-{func};\n\
                 get-id-{wrapped}: func(x: borrow<{wrapped}>) -> u32;\n"
            ));
        }
    }
}

/// The functions for the ends in the values of the guest's exports, which the imports component
/// holds the other side of. A record's relays them: the exports component hands the host's end of
/// an argument's stream or future over, and gets the end to give the guest, and the other way for
/// a result's, with the label the stream or future has, if `Relate` gave it one first. A replay's
/// mocks them: the exports component gets the guest's end of an argument's, and sends the one of
/// a result's, under the trace's label.
fn end_funcs(
    mode: &Mode,
    resolve: &Resolve,
    main: WorldId,
    uses: &mut BTreeSet<String>,
    out: &mut Source,
) {
    // The types of an end that each function names: the host's and the guest's, or the one type
    // both have.
    let sides: &[Option<&str>] = match mode {
        Mode::Record => &[Some("host"), Some("wrapped")],
        Mode::Replay => &[None],
        Mode::Fuzz | Mode::Dialog => return,
    };
    let mut streams = BTreeSet::new();
    let mut futures = BTreeSet::new();
    for item in resolve.worlds[main].exports.values() {
        let funcs: Vec<&Function> = match item {
            WorldItem::Interface { id, .. } => resolve.interfaces[*id].functions.values().collect(),
            WorldItem::Function(func) => vec![func],
            WorldItem::Type { .. } => vec![],
        };
        for func in funcs {
            for ty in func.params.iter().map(|p| &p.ty).chain(&func.result) {
                export_ends(resolve, ty, &mut |id| {
                    let tys: Vec<_> = sides
                        .iter()
                        .map(|side| wit_type(resolve, main, &Type::Id(id), *side, uses))
                        .collect();
                    match resolve.types[id].kind {
                        TypeDefKind::Stream(_) => streams.insert(tys),
                        _ => futures.insert(tys),
                    };
                });
            }
        }
    }
    for (kind, ends) in [("future", futures), ("stream", streams)] {
        for (n, tys) in ends.iter().enumerate() {
            match &tys[..] {
                [host, wrapped] => out.push_str(&format!(
                    "relay-{kind}-in-{n}: func(label: option<string>, end: {host}) -> tuple<{wrapped}, string>;\n\
                     relay-{kind}-out-{n}: func(label: option<string>, end: {wrapped}) -> tuple<{host}, string>;\n"
                )),
                [ty] => out.push_str(&format!(
                    "get-mock-{kind}-{n}: func(label: string) -> {ty};\n\
                     send-mock-{kind}-{n}: func(label: string, end: {ty});\n"
                )),
                _ => unreachable!(),
            }
        }
    }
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

/// The streams and futures a value of `ty` has, not counting those in their payloads, which
/// cross the other way.
fn export_ends(resolve: &Resolve, ty: &Type, f: &mut impl FnMut(TypeId)) {
    let Type::Id(id) = ty else { return };
    let mut each = |tys: &mut dyn Iterator<Item = &Type>| {
        for ty in tys {
            export_ends(resolve, ty, f);
        }
    };
    match &resolve.types[*id].kind {
        TypeDefKind::Stream(_) | TypeDefKind::Future(_) => f(*id),
        TypeDefKind::Record(r) => each(&mut r.fields.iter().map(|f| &f.ty)),
        TypeDefKind::Tuple(t) => each(&mut t.types.iter()),
        TypeDefKind::Variant(v) => each(&mut v.cases.iter().filter_map(|c| c.ty.as_ref())),
        TypeDefKind::Result(r) => each(&mut r.ok.iter().chain(&r.err)),
        TypeDefKind::Map(k, v) => each(&mut [k, v].into_iter()),
        TypeDefKind::Option(t)
        | TypeDefKind::List(t)
        | TypeDefKind::FixedLengthList(t, _)
        | TypeDefKind::Type(t) => each(&mut std::iter::once(t)),
        TypeDefKind::Resource
        | TypeDefKind::Handle(_)
        | TypeDefKind::Flags(_)
        | TypeDefKind::Enum(_)
        | TypeDefKind::Unknown => {}
    }
}

/// `ty` in WIT, with a `use` in `uses` of each named type it has, under a name unique across
/// packages, like wit-bindgen's module names. In a record, `side` is `host` or `wrapped`: the
/// type as the host sees it, or the guest.
fn wit_type(
    resolve: &Resolve,
    world: WorldId,
    ty: &Type,
    side: Option<&str>,
    uses: &mut BTreeSet<String>,
) -> String {
    let id = match ty {
        Type::Bool => return "bool".into(),
        Type::U8 => return "u8".into(),
        Type::U16 => return "u16".into(),
        Type::U32 => return "u32".into(),
        Type::U64 => return "u64".into(),
        Type::S8 => return "s8".into(),
        Type::S16 => return "s16".into(),
        Type::S32 => return "s32".into(),
        Type::S64 => return "s64".into(),
        Type::F32 => return "f32".into(),
        Type::F64 => return "f64".into(),
        Type::Char => return "char".into(),
        Type::String => return "string".into(),
        Type::ErrorContext => return "error-context".into(),
        Type::Id(id) => *id,
    };
    let def = &resolve.types[id];
    if let (Some(name), TypeOwner::Interface(iface)) = (&def.name, def.owner) {
        // Only the imports component's interfaces, the host's, have types it can name.
        let key = WorldKey::Interface(iface);
        if resolve.worlds[world].exports.contains_key(&key) {
            panic!(
                "a stream or future of {name}, a type of the guest's exports, is not supported yet"
            );
        }
        let alias = unique_name(resolve, iface, name);
        let iface = resolve.id_of(iface).unwrap();
        let (alias, iface) = match side {
            None => (alias, iface),
            Some("wrapped") => (wrapped_name(&alias), wrapped_name(&iface)),
            Some(side) => (format!("{side}-{alias}"), iface),
        };
        uses.insert(format!("use {iface}.{{{name} as {alias}}};"));
        return alias;
    }
    let mut p = |ty: &Type| wit_type(resolve, world, ty, side, uses);
    match &def.kind {
        TypeDefKind::List(t) => format!("list<{}>", p(t)),
        TypeDefKind::FixedLengthList(t, n) => format!("list<{}, {n}>", p(t)),
        TypeDefKind::Option(t) => format!("option<{}>", p(t)),
        TypeDefKind::Map(k, v) => format!("map<{}, {}>", p(k), p(v)),
        TypeDefKind::Result(r) => match (&r.ok, &r.err) {
            (None, None) => "result".into(),
            (Some(ok), None) => format!("result<{}>", p(ok)),
            (None, Some(err)) => format!("result<_, {}>", p(err)),
            (Some(ok), Some(err)) => format!("result<{}, {}>", p(ok), p(err)),
        },
        TypeDefKind::Tuple(t) => {
            let tys: Vec<_> = t.types.iter().map(p).collect();
            format!("tuple<{}>", tys.join(", "))
        }
        TypeDefKind::Stream(t) | TypeDefKind::Future(t) => {
            let kind = if matches!(def.kind, TypeDefKind::Stream(_)) {
                "stream"
            } else {
                "future"
            };
            match t {
                Some(t) => format!("{kind}<{}>", p(t)),
                None => kind.into(),
            }
        }
        TypeDefKind::Handle(Handle::Own(r)) => p(&Type::Id(*r)),
        TypeDefKind::Handle(Handle::Borrow(r)) => format!("borrow<{}>", p(&Type::Id(*r))),
        TypeDefKind::Type(t) => p(t),
        kind => panic!("a {} of no interface in a stream or future", kind.as_str()),
    }
}
