use super::util::get_return_type;
use super::{ExportFunc, State};
use quote::quote;
use syn::{Signature, parse_quote};

impl State {
    pub fn generate_dialog_import_func(
        &self,
        module_path: &[String],
        sig: &Signature,
        resource: Option<&str>,
    ) -> syn::ImplItemFn {
        let func_name = &sig.ident;
        let wit_func = self.expect_wit_func(module_path, resource, func_name);
        let display_name = &wit_func.display_name;
        let synth_args = self.synth_import_args(module_path, sig, resource);
        let ret = if get_return_type(&sig.output).is_some() {
            let ret_name = wit_func.result.as_ref().unwrap();
            let read_ret = match wit_func.constructor_resource() {
                Some(_) => self.elab_fresh_constructor(module_path, resource.unwrap()),
                None => quote! { Dialog::read_value(0) },
            };
            let show = self.show_import_ret(module_path, resource, &wit_func);
            quote! {
                proxy::util::dialog::print(0, &format!("return type: {}", #ret_name));
                let res = #read_ret;
                proxy::util::dialog::print(0, &format!("ret: {}", wasm_wave::to_string(&#show).unwrap()));
                res
            }
        } else {
            quote! {}
        };
        parse_quote! {
            #sig {
                #synth_args
                proxy::util::dialog::print(0, &format!("import: {}({})", #display_name, __params.join(", ")));
                #ret
            }
        }
    }
    pub fn generate_dialog_start_func(&self, sig: &Signature) -> syn::ImplItemFn {
        let funcs = self.export_funcs();
        let mut display_names: Vec<String> = funcs.iter().map(|f| f.display_name.clone()).collect();
        let mut arms: Vec<_> = funcs
            .iter()
            .map(|func| {
                let ExportFunc {
                    display_name,
                    arg_names,
                    arg_wit_tys,
                    arg_tys,
                    ..
                } = func;
                let read_args = quote! {
                    proxy::util::dialog::print(0, &format!("call export func {}", #display_name));
                    #(
                        proxy::util::dialog::print(0, &format!("provide argument for {}: {}", stringify!(#arg_names), #arg_wit_tys));
                        let #arg_names: #arg_tys = Dialog::read_value(0);
                    )*
                };
                self.call_export(func, read_args)
            })
            .collect();
        if !self.guest_resources().is_empty() {
            display_names.push("Drop a resource".to_string());
            let live = self.live_guest_resources();
            let drop = self.drop_guest_resource(quote! { &__label });
            arms.push(quote! {
                #live
                if __live.is_empty() {
                    proxy::util::dialog::print(0, "No resource of the guest is live");
                    break 'call;
                }
                let i = proxy::util::dialog::read_select(0, "Select a resource to drop", &__live) as usize;
                let __label = __live[i].clone();
                proxy::util::dialog::print(0, &format!("drop #{__label}"));
                #drop
            });
        }
        let idxs = 1..=arms.len();
        parse_quote! {
          #sig {
            let display_names = ["All done".to_string(), #(#display_names.to_string()),*];
            loop {
              let idx = proxy::util::dialog::read_select(0, "Select an export function to call", &display_names) as usize;
              'call: {
                match idx {
                  0 => return,
                  #(#idxs => { #arms })*
                  _ => unreachable!(),
                }
              }
              // The resources the host lent for the call
              proxy::util::gamma::end_scope();
              SCOPED_ALLOC.with(|alloc| alloc.borrow_mut().clear());
            }
          }
        }
    }
}
