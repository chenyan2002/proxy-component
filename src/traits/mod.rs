use crate::Mode;
use crate::codegen::wit::WitType;
use crate::codegen::{ItemFlag, State, TypeInfo};
use syn::{Item, ItemEnum, ItemStruct};

mod check;
mod dialog;
mod fuzz;
mod proxy;
mod replay;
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

impl<'a> TraitGenerator<'a> {
    pub fn new(state: &'a State) -> TraitGenerator<'a> {
        // WAVE conversions, in every mode.
        let mut traits: Vec<Box<dyn Trait + 'a>> = vec![Box::new(wave::WaveTrait { state })];
        // What plays the host: record forwards to the real one; the other modes make the
        // values it sends in trace form, from the trace, at random or from the user, and
        // elaborate them with `Replay` (see `docs/replay-labels.md`).
        match &state.mode {
            Mode::Record => traits.push(Box::new(proxy::ProxyTrait::new(state))),
            Mode::Replay => (),
            Mode::Fuzz => traits.push(Box::new(fuzz::FuzzTrait { state })),
            Mode::Dialog => traits.push(Box::new(dialog::DialogTrait { state })),
        }
        match &state.mode {
            Mode::Record => (),
            Mode::Replay | Mode::Fuzz | Mode::Dialog => {
                traits.push(Box::new(replay::ReplayTrait { state }))
            }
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
