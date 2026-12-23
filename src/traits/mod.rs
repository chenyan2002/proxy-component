use crate::Mode;
use crate::codegen::util::{is_imported, make_path};
use crate::codegen::wit::WitType;
use crate::codegen::{ItemFlag, State, TypeInfo};
use syn::{Fields, Ident, Item, ItemEnum, ItemStruct, Type, Variant, parse_quote};

mod check;
mod dialog;
mod fuzz;
mod proxy;
pub mod resource;
mod wave;

pub struct TraitGenerator<'a> {
    state: &'a State,
    traits: Vec<Box<dyn Trait + 'a>>,
}

pub trait Trait {
    fn trait_defs(&self) -> Vec<Item>;
    // `wit` has the WIT names of the item and of its fields, cases or flags, in order.
    fn resource_trait(&self, module_path: &[String], item: &ItemStruct, wit: &WitType)
    -> Vec<Item>;
    fn struct_trait(&self, module_path: &[String], item: &ItemStruct, wit: &WitType) -> Vec<Item>;
    fn enum_trait(&self, module_path: &[String], item: &ItemEnum, wit: &WitType) -> Vec<Item>;
    fn flag_trait(&self, module_path: &[String], item: &ItemFlag, wit: &WitType) -> Vec<Item>;
}

/// The names and types of a record's fields, in order.
fn fields(item: &ItemStruct) -> (Vec<&Ident>, Vec<&Type>) {
    match &item.fields {
        Fields::Unit => (Vec::new(), Vec::new()),
        Fields::Named(fields) => fields
            .named
            .iter()
            .map(|f| (f.ident.as_ref().unwrap(), &f.ty))
            .unzip(),
        Fields::Unnamed(_) => unreachable!("a record's fields have names"),
    }
}
/// The type of the payload of a case of a variant, if it has one.
fn payload(case: &Variant) -> Option<&Type> {
    match &case.fields {
        Fields::Unit => None,
        Fields::Unnamed(fields) => {
            assert!(fields.unnamed.len() == 1);
            Some(&fields.unnamed[0].ty)
        }
        Fields::Named(_) => unreachable!("a case's payload has no name"),
    }
}
/// The Rust type of a borrow, of lifetime `'a`, of the resource `resource` of `module_path`.
fn borrow_type(module_path: &[String], resource: &Ident) -> Type {
    if is_imported(module_path) {
        let path = make_path(module_path, &resource.to_string());
        parse_quote! { &'a #path }
    } else {
        let path = make_path(module_path, &format!("{resource}Borrow<'a>"));
        parse_quote! { #path }
    }
}

impl<'a> TraitGenerator<'a> {
    pub fn new(state: &'a State) -> TraitGenerator<'a> {
        // WAVE conversions, in every mode.
        let mut traits: Vec<Box<dyn Trait + 'a>> = vec![Box::new(wave::WaveTrait { state })];
        match &state.mode {
            Mode::Record => traits.push(Box::new(proxy::ProxyTrait::new(state))),
            Mode::Replay => (),
            Mode::Fuzz => traits.push(Box::new(fuzz::FuzzTrait {})),
            Mode::Dialog => traits.push(Box::new(dialog::DialogTrait {})),
        }
        // Γ's rules for the values the guest sends, in every mode.
        traits.push(Box::new(check::RelateTrait { state }));
        TraitGenerator { state, traits }
    }

    pub fn generate(&self) -> Vec<Item> {
        let mut items = Vec::new();
        for t in &self.traits {
            for (module_path, info) in &self.state.types {
                for (id, ty) in info {
                    let wit = self.state.wit_type(module_path, *id);
                    match ty {
                        TypeInfo::Resource(item) => {
                            items.extend(t.resource_trait(module_path, item, &wit))
                        }
                        TypeInfo::Struct(item) => {
                            items.extend(t.struct_trait(module_path, item, &wit))
                        }
                        TypeInfo::Enum(item) => items.extend(t.enum_trait(module_path, item, &wit)),
                        TypeInfo::Flag(item) => items.extend(t.flag_trait(module_path, item, &wit)),
                    }
                }
            }
            items.extend(t.trait_defs());
        }
        items
    }
}
