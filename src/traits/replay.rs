//! `Replay`: Elab of the values the host sends, from their trace form (see
//! `docs/replay-labels.md`), in the modes that play the host: replay takes the values from the
//! trace, fuzz and dialog make them (see `Generate` and `Dialog`). `replay` makes a value from
//! its WAVE value, applying Γ's rules to its resources, and `consume` takes one the guest sends
//! the host, which Check or Synth has related. A local trait, rather than wasm-wave's `ToRust`,
//! so that it can be implemented for wit-bindgen's streams, futures and error-contexts.
//!
//! The values are alike in every mode, but not the jobs of the host's ends of streams and
//! futures: replay's perform the trace's lines about them, in their steps, and check what the
//! guest writes; fuzz's write the chunks `Generate` made, and read at random; dialog's ask the
//! user.
use crate::Mode;
use crate::codegen::State;
use crate::codegen::util::make_path;
use crate::codegen::wit::WitType;
use crate::traits::{Trait, resource};
use quote::quote;
use syn::{Item, ItemEnum, ItemStruct, parse_quote};

pub struct ReplayTrait<'a> {
    pub state: &'a State,
}

impl Trait for ReplayTrait<'_> {
    fn resource_trait(
        &self,
        module_path: &[String],
        resource: &ItemStruct,
        wit: &WitType,
    ) -> Vec<Item> {
        let resource_path = make_path(module_path, &resource.ident.to_string());
        let in_import = module_path[0] != "exports";
        let borrow_path: syn::Type = if in_import {
            parse_quote! { &'a #resource_path }
        } else {
            let path = make_path(module_path, &format!("{}Borrow<'a>", resource.ident));
            parse_quote! { #path }
        };
        // Elab, with the label from the value.
        let own = resource::elab(module_path, &resource.ident, wit, false, quote! { &label });
        let borrow = resource::elab(module_path, &resource.ident, wit, true, quote! { &label });
        // The host keeps a resource of the guest it gets, until it drops it, which the trace
        // has, or fuzz or dialog chooses: Γ names it until then.
        let consume = if !resource::is_host_owned(wit) && in_import {
            quote! {
                fn consume(self) {
                    std::mem::forget(self);
                }
            }
        } else {
            quote! {}
        };
        vec![
            parse_quote! {
                impl Replay for #resource_path {
                    fn replay(value: &Value) -> Self {
                        let label = __label(value, false);
                        #own
                    }
                    #consume
                }
            },
            parse_quote! {
                impl<'a> Replay for #borrow_path {
                    #[allow(unreachable_code, unused_variables)]
                    fn replay(value: &Value) -> Self {
                        let label = __label(value, true);
                        #borrow
                    }
                }
            },
        ]
    }
    fn struct_trait(
        &self,
        module_path: &[String],
        struct_item: &ItemStruct,
        wit: &WitType,
    ) -> Vec<Item> {
        let struct_name = make_path(module_path, &struct_item.ident.to_string());
        let (impl_generics, ty_generics, where_clause) = struct_item.generics.split_for_impl();
        let wit_names = &wit.members;
        let field_names: Vec<_> = match &struct_item.fields {
            syn::Fields::Unit => Vec::new(),
            syn::Fields::Named(fields) => fields
                .named
                .iter()
                .map(|f| f.ident.clone().unwrap())
                .collect(),
            syn::Fields::Unnamed(_) => unreachable!(),
        };
        vec![parse_quote! {
        impl #impl_generics Replay for #struct_name #ty_generics #where_clause {
            #[allow(unused_variables)]
            fn replay(value: &Value) -> Self {
                let fields: std::collections::BTreeMap<_, _> = value.unwrap_record().collect();
                #struct_name {
                    #(#field_names: Replay::replay(&fields[#wit_names])),*
                }
            }
            #[allow(unused_variables)]
            fn consume(self) {
                #(Replay::consume(self.#field_names);)*
            }
        }
        }]
    }
    fn enum_trait(&self, module_path: &[String], enum_item: &ItemEnum, wit: &WitType) -> Vec<Item> {
        let enum_name = make_path(module_path, &enum_item.ident.to_string());
        let (impl_generics, ty_generics, where_clause) = enum_item.generics.split_for_impl();
        let arms = enum_item
            .variants
            .iter()
            .zip(&wit.members)
            .map(|(variant, wit_name)| {
                let tag = &variant.ident;
                match &variant.fields {
                    syn::Fields::Unit => quote! {
                        (ref case, None) if case == #wit_name => #enum_name::#tag
                    },
                    syn::Fields::Unnamed(_) => quote! {
                        (ref case, Some(val)) if case == #wit_name => #enum_name::#tag(Replay::replay(&val))
                    },
                    syn::Fields::Named(_) => unreachable!(),
                }
            });
        let consume_arms = enum_item.variants.iter().map(|variant| {
            let tag = &variant.ident;
            match &variant.fields {
                syn::Fields::Unit => quote! { #enum_name::#tag => {} },
                syn::Fields::Unnamed(_) => quote! { #enum_name::#tag(x) => Replay::consume(x) },
                syn::Fields::Named(_) => unreachable!(),
            }
        });
        vec![parse_quote! {
        impl #impl_generics Replay for #enum_name #ty_generics #where_clause {
            fn replay(value: &Value) -> Self {
                match value.unwrap_variant() {
                    #(#arms),*,
                    _ => unreachable!(),
                }
            }
            fn consume(self) {
                match self {
                    #(#consume_arms),*
                }
            }
        }
        }]
    }
    fn flag_trait(
        &self,
        module_path: &[String],
        item: &crate::codegen::ItemFlag,
        wit: &WitType,
    ) -> Vec<Item> {
        let flag_path = make_path(module_path, &item.name.to_string());
        let set_flags = item.flags.iter().zip(&wit.members).map(|(f, wit_name)| {
            quote! {
                if flags.iter().any(|flag| flag == #wit_name) {
                    res |= #flag_path::#f;
                }
            }
        });
        vec![parse_quote! {
        impl Replay for #flag_path {
            fn replay(value: &Value) -> Self {
                let flags: Vec<_> = value.unwrap_flags().map(|f| f.into_owned()).collect();
                let mut res = #flag_path::empty();
                #(#set_flags)*
                res
            }
        }
        }]
    }
    fn trait_defs(&self) -> Vec<Item> {
        let ast: syn::File = parse_quote! {
            // Unused in a component that gets no value from the host.
            #[allow(dead_code)]
            trait Replay: Sized {
                // Elab of a value the host sends the guest, from its trace form.
                fn replay(value: &Value) -> Self;
                // From the payload of a result's or a variant's case, which `()` has none of.
                fn replay_payload(value: Option<&Value>) -> Self {
                    Self::replay(value.expect("the case has a payload"))
                }
                // What the host does with a value the guest sends it, once it is related: by
                // default, drop it. Streams and futures override it, whose jobs take them, and
                // the guest's resources, which the host keeps; records, variants and the like
                // pass it on to their parts.
                #[allow(dead_code)]
                fn consume(self) {}
            }
            /// The WAVE value of `text`, of type `T`.
            #[allow(dead_code)]
            fn wave_value<T: ValueTyped>(text: &str) -> Value {
                __parse(&T::value_type(), text)
            }
            macro_rules! impl_replay_primitive {
                ($($t:ty),*) => {
                    $(
                        impl Replay for $t {
                            fn replay(value: &Value) -> Self {
                                value.to_rust()
                            }
                        }
                    )*
                };
            }
            impl_replay_primitive!(bool, u8, u16, u32, u64, i8, i16, i32, i64, f32, f64, char, String);
            impl Replay for () {
                fn replay(_value: &Value) -> Self {}
                fn replay_payload(_value: Option<&Value>) -> Self {}
            }
            impl<T: Replay> Replay for Vec<T> {
                fn replay(value: &Value) -> Self {
                    value.unwrap_list().map(|x| T::replay(&x)).collect()
                }
                fn consume(self) {
                    self.into_iter().for_each(Replay::consume);
                }
            }
            impl<T: Replay> Replay for Option<T> {
                fn replay(value: &Value) -> Self {
                    value.unwrap_option().map(|x| T::replay(&x))
                }
                fn consume(self) {
                    self.into_iter().for_each(Replay::consume);
                }
            }
            impl<T: Replay, E: Replay> Replay for core::result::Result<T, E> {
                fn replay(value: &Value) -> Self {
                    match value.unwrap_result() {
                        Ok(x) => Ok(T::replay_payload(x.as_deref())),
                        Err(x) => Err(E::replay_payload(x.as_deref())),
                    }
                }
                fn consume(self) {
                    match self {
                        Ok(x) => x.consume(),
                        Err(x) => x.consume(),
                    }
                }
            }
            macro_rules! impl_replay_tuple {
                ($($T:ident),+) => {
                    impl<$($T: Replay),+> Replay for ($($T,)+) {
                        fn replay(value: &Value) -> Self {
                            let mut items = value.unwrap_tuple();
                            ($($T::replay(&items.next().unwrap()),)+)
                        }
                        #[allow(non_snake_case)]
                        fn consume(self) {
                            let ($($T,)+) = self;
                            $($T.consume();)+
                        }
                    }
                };
            }
            impl_replay_tuple!(T1);
            impl_replay_tuple!(T1, T2);
            impl_replay_tuple!(T1, T2, T3);
            impl_replay_tuple!(T1, T2, T3, T4);
            impl_replay_tuple!(T1, T2, T3, T4, T5);
            impl_replay_tuple!(T1, T2, T3, T4, T5, T6);
            impl_replay_tuple!(T1, T2, T3, T4, T5, T6, T7);
            impl_replay_tuple!(T1, T2, T3, T4, T5, T6, T7, T8);
            impl_replay_tuple!(T1, T2, T3, T4, T5, T6, T7, T8, T9);
            // The trace doesn't have an error-context's message.
            impl Replay for wit_bindgen::rt::async_support::ErrorContext {
                fn replay(_value: &Value) -> Self {
                    Self::new("")
                }
            }
        };
        let mut items = ast.items;
        let (common, streams, futures) = match self.state.mode {
            Mode::Replay => (replay_common(), replay_stream(), replay_future()),
            Mode::Fuzz => (fuzz_common(), fuzz_stream(), fuzz_future()),
            Mode::Dialog => (Vec::new(), dialog_stream(), dialog_future()),
            Mode::Record => unreachable!("record mode forwards the host's values"),
        };
        if self.state.has_streams || self.state.has_futures {
            items.extend(end_defs());
            items.extend(common);
        }
        if self.state.has_streams {
            items.extend(streams);
        }
        if self.state.has_futures {
            items.extend(futures);
        }
        items
    }
}

/// What the jobs of every mode share.
fn end_defs() -> Vec<Item> {
    let file: syn::File = parse_quote! {
        /// Bind of a stream or future `kind` the host makes, as the trace form `value` labels
        /// it, whose writer `writer` it keeps: its label, and τ.
        #[allow(dead_code)]
        fn host_end(kind: &str, value: &Value, writer: u32) -> (String, proxy::util::gamma::ResourceType) {
            let label = __label(value, false);
            let ty = __end_ty(kind, Sender::Host);
            proxy::util::gamma::bind(&label, &ty, writer, false);
            (label, ty)
        }
        /// The label of a stream or future `kind` the guest sends, of `handle`, which `Relate`
        /// bound as the value that has it was related: its label, and τ.
        #[allow(dead_code)]
        fn guest_end(kind: &str, handle: u32) -> (String, proxy::util::gamma::ResourceType) {
            let label = end_label(handle, || __fail(format!("a {kind} the guest sent has no label")));
            (label, __end_ty(kind, Sender::Guest))
        }
    };
    file.items
}

/// The trace's `Label` of a label, in replay and fuzz, which write lines.
fn trace_label() -> Item {
    parse_quote! {
        #[allow(dead_code)]
        fn trace_label(label: &str) -> Label {
            Label { table: TRACE_TABLE, name: format!("#{label}") }
        }
    }
}

/// What replay's jobs share.
fn replay_common() -> Vec<Item> {
    let file: syn::File = parse_quote! {
        #[allow(dead_code)]
        fn guest_line(event: Event) -> Line {
            Line { by: Party::Guest, at: None, event }
        }
        /// The next host line about `label`, which the job performs in its step.
        #[allow(dead_code)]
        async fn next_line(label: &Label) -> Option<Line> {
            let line = proxy::recorder::replay::take_host_line(&LineKey::Handle(label.clone()))?;
            trace_reach(line.at).await;
            Some(line)
        }
        /// The next host line about `label`, which the job performs once the other side is
        /// ready, as the recording's did, then in its step (see `trace_reach`).
        #[allow(dead_code)]
        fn take_line(label: &Label) -> Option<Line> {
            proxy::recorder::replay::take_host_line(&LineKey::Handle(label.clone()))
        }
    };
    let mut items = vec![trace_label()];
    items.extend(file.items);
    items
}

fn replay_stream() -> Vec<Item> {
    let file: syn::File = parse_quote! {
        impl<T> Replay for wit_bindgen::StreamReader<T>
        where
            T: Replay + Relate + ValueTyped + wit_stream::StreamPayload,
        {
            // Writes the trace's chunks, then ends the stream, as the trace has it, each once
            // the guest reads, as the recording waited for with a zero-length write.
            fn replay(value: &Value) -> Self {
                let (mut writer, reader) = wit_stream::new::<T>();
                let (label, ty) = host_end("stream", value, writer.handle());
                let line_label = trace_label(&label);
                spawn(__end_job(label, ty, async move {
                    let label = line_label;
                    loop {
                        let Some(line) = take_line(&label) else {
                            // The guest dropped the stream, which the host saw as it waited to
                            // write; or the trace is cut short, e.g. by a trap.
                            let (ready, _) = writer.write(Vec::new()).await;
                            if let wit_bindgen::StreamResult::Dropped = ready {
                                proxy::recorder::replay::check(&guest_line(Event::Drop(label)));
                            } else {
                                assert!(
                                    proxy::recorder::replay::trace_cut(),
                                    "the guest read {label:?} after the trace's last write",
                                );
                                std::mem::forget(writer);
                            }
                            return;
                        };
                        match line.event {
                            Event::Write(chunk) => {
                                let (ready, _) = writer.write(Vec::new()).await;
                                assert!(
                                    !matches!(ready, wit_bindgen::StreamResult::Dropped),
                                    "the guest dropped {label:?} before it read {}", chunk.items,
                                );
                                trace_reach(line.at).await;
                                let items: Vec<T> = Replay::replay(&wave_value::<Vec<T>>(&chunk.items));
                                let rest = writer.write_all(items).await;
                                assert!(rest.is_empty(), "the guest dropped {label:?} before it read {}", chunk.items);
                            }
                            Event::Drop(_) => {
                                trace_reach(line.at).await;
                                return drop(writer);
                            }
                            event => unreachable!("the host can't do {event:?} with its stream"),
                        }
                    }
                }));
                reader
            }
            // Reads as the trace has it, each once the guest writes, as the recording waited
            // for with a zero-length read, and checks what the guest wrote, which gives its
            // resources the trace's labels.
            fn consume(mut self) {
                let (label, ty) = guest_end("stream", self.handle());
                let line_label = trace_label(&label);
                spawn(__end_job(label, ty, async move {
                    let label = line_label;
                    loop {
                        let Some(line) = take_line(&label) else {
                            // The guest ends the stream, which the host sees as it waits to
                            // read; or the trace is cut short, e.g. by a trap, and the guest's
                            // writes since have no lines: the host takes them.
                            loop {
                                let (result, items) = self.read(Vec::with_capacity(4096)).await;
                                if !items.is_empty() {
                                    assert!(
                                        proxy::recorder::replay::trace_cut(),
                                        "the guest wrote to {label:?} after the trace's last read",
                                    );
                                    // Synth, as the trace has no labels for them.
                                    items.relate(Sender::Guest, None);
                                }
                                if let wit_bindgen::StreamResult::Dropped = result {
                                    proxy::recorder::replay::check(&guest_line(Event::Drop(label)));
                                    return;
                                }
                            }
                        };
                        match line.event {
                            // As many items as the trace has, which the guest's writes split
                            // alike.
                            Event::Read(chunk) => {
                                let (ready, _) = self.read(Vec::new()).await;
                                assert!(
                                    !matches!(ready, wit_bindgen::StreamResult::Dropped),
                                    "the guest dropped {label:?} before it wrote {}", chunk.items,
                                );
                                trace_reach(line.at).await;
                                let expected = wave_value::<Vec<T>>(&chunk.items);
                                let count = expected.unwrap_list().count();
                                let (_, items) = self.read(Vec::with_capacity(count)).await;
                                items.relate(Sender::Guest, Some(&expected));
                            }
                            Event::Drop(_) => {
                                trace_reach(line.at).await;
                                return drop(self);
                            }
                            event => unreachable!("the host can't do {event:?} with the guest's stream"),
                        }
                    }
                }));
            }
        }
    };
    file.items
}

fn replay_future() -> Vec<Item> {
    let file: syn::File = parse_quote! {
        impl<T> Replay for wit_bindgen::FutureReader<T>
        where
            T: Replay + Relate + ValueTyped + wit_future::FuturePayload,
        {
            // Writes the trace's value, which the trace has as the host wrote it, whether the
            // guest took it, or dropped its end instead.
            fn replay(value: &Value) -> Self {
                let (writer, reader) =
                    wit_future::new::<T>(|| unreachable!("the value is always written"));
                let (label, ty) = host_end("future", value, 0);
                let line_label = trace_label(&label);
                spawn(__end_job(label, ty, async move {
                    let label = line_label;
                    let Some(line) = next_line(&label).await else {
                        // The host never wrote it, e.g. the run ended first, so nothing sees the
                        // writer that is kept unwritten.
                        std::mem::forget(writer);
                        return;
                    };
                    let Event::Value(value) = line.event else {
                        unreachable!("the host can't do {:?} with its future", line.event);
                    };
                    let value: T = Replay::replay(&wave_value::<T>(&value.value));
                    // The guest may drop its end instead; the value's resources are then the
                    // host's again, which drops them.
                    drop(writer.write(value).await);
                }));
                reader
            }
            // Reads the guest's value, and checks it, unless the trace drops the future.
            fn consume(self) {
                let (label, ty) = guest_end("future", self.handle());
                let line_label = trace_label(&label);
                spawn(__end_job(label, ty, async move {
                    let label = line_label;
                    match next_line(&label).await {
                        Some(_) => drop(self),
                        None => {
                            let value = self.await;
                            let key = LineKey::Handle(label.clone());
                            let wave = guest_wave(&value, trace_expected_value(&trace_expected(key)));
                            let line = guest_line(Event::Value(FutureValue { future: label, value: wave }));
                            proxy::recorder::replay::check(&line);
                        }
                    }
                }));
            }
        }
    };
    file.items
}

/// What fuzz's jobs share.
fn fuzz_common() -> Vec<Item> {
    let file: syn::File = parse_quote! {
        /// A host line, in step `at`, in which its job made it, e.g. issued the write the guest
        /// read; or, by default, in the current one.
        #[allow(dead_code)]
        fn host_line_at(at: u32, event: Event) -> Line {
            Line { by: Party::Host, at: Some(at), event }
        }
        #[allow(dead_code)]
        fn host_line(event: Event) -> Line {
            host_line_at(trace_at(), event)
        }
        #[allow(dead_code)]
        fn guest_line(event: Event) -> Line {
            Line { by: Party::Guest, at: None, event }
        }
    };
    let mut items = vec![trace_label()];
    items.extend(file.items);
    items
}

fn fuzz_stream() -> Vec<Item> {
    let file: syn::File = parse_quote! {
        impl<T> Replay for wit_bindgen::StreamReader<T>
        where
            T: Replay + Relate + ValueTyped + wit_stream::StreamPayload,
        {
            // Writes the chunks `Generate` made, then ends the stream. Each write waits until
            // the guest reads, with a zero-length write, so that it completes in this run, and
            // its line, the items the guest took, is recorded before the guest goes on, e.g.
            // traps; a chunk the guest takes in parts is a line per part.
            fn replay(value: &Value) -> Self {
                let (mut writer, reader) = wit_stream::new::<T>();
                let (label, ty) = host_end("stream", value, writer.handle());
                let chunks = FUZZ_CHUNKS.with_borrow_mut(|chunks| chunks.remove(&label)).unwrap_or_default();
                let line_label = trace_label(&label);
                spawn(__end_job(label, ty, async move {
                    let label = line_label;
                    let mut chunks = chunks.into_iter().filter(|chunk| !chunk.is_empty());
                    while let Some(chunk) = chunks.next() {
                        let waves: Vec<String> = chunk.iter().map(|item| wasm_wave::to_string(item).unwrap()).collect();
                        let (mut items, mut offset): (Vec<T>, usize) = (chunk.iter().map(Replay::replay).collect(), 0);
                        while !items.is_empty() {
                            let (ready, _) = writer.write(Vec::new()).await;
                            if let wit_bindgen::StreamResult::Dropped = ready {
                                proxy::recorder::record::record(&guest_line(Event::Drop(label)));
                                return;
                            }
                            let (at, count) = (trace_at(), items.len());
                            let (result, rest) = writer.write(items).await;
                            let rest = rest.into_vec();
                            let written = count - rest.len();
                            if written > 0 {
                                let items = format!("[{}]", waves[offset..offset + written].join(", "));
                                let chunk = Chunk { stream: label.clone(), items };
                                proxy::recorder::record::record(&host_line_at(at, Event::Write(chunk)));
                                offset += written;
                            }
                            if let wit_bindgen::StreamResult::Dropped = result {
                                proxy::recorder::record::record(&guest_line(Event::Drop(label)));
                                return;
                            }
                            items = rest;
                        }
                    }
                    drop(writer);
                    proxy::recorder::record::record(&host_line(Event::Drop(label)));
                }));
                reader
            }
            // Mostly reads to the end; otherwise reads a few chunks, or none, and drops the
            // stream. Out of fuzz data, it reads to the end.
            fn consume(mut self) {
                let (label, ty) = guest_end("stream", self.handle());
                let data = fuzz_data(&label);
                let mut u = Unstructured::new(&data);
                let reads: Option<u32> = match u.int_in_range(0..=9u8).unwrap_or(0) {
                    8 => Some(u.int_in_range(1..=4).unwrap_or(1)),
                    9 => Some(0),
                    _ => None,
                };
                let capacity = u.int_in_range(1..=4096usize).unwrap_or(4096);
                let line_label = trace_label(&label);
                spawn(__end_job(label, ty, async move {
                    let label = line_label;
                    let mut count = 0;
                    while reads != Some(count) {
                        // Once the guest writes, with a zero-length read, so that the read
                        // completes in this run, and its line is recorded before the guest
                        // goes on.
                        let (ready, _) = self.read(Vec::new()).await;
                        if let wit_bindgen::StreamResult::Dropped = ready {
                            proxy::recorder::record::record(&guest_line(Event::Drop(label)));
                            return;
                        }
                        let at = trace_at();
                        let (result, items) = self.read(Vec::with_capacity(capacity)).await;
                        // The guest may write its last items as it drops the stream.
                        if !items.is_empty() {
                            let wave = wasm_wave::to_string(&items.relate(Sender::Guest, None)).unwrap();
                            let chunk = Chunk { stream: label.clone(), items: wave };
                            proxy::recorder::record::record(&host_line_at(at, Event::Read(chunk)));
                        }
                        if let wit_bindgen::StreamResult::Dropped = result {
                            proxy::recorder::record::record(&guest_line(Event::Drop(label)));
                            return;
                        }
                        count += 1;
                    }
                    drop(self);
                    proxy::recorder::record::record(&host_line(Event::Drop(label)));
                }));
            }
        }
    };
    file.items
}

fn fuzz_future() -> Vec<Item> {
    let file: syn::File = parse_quote! {
        impl<T> Replay for wit_bindgen::FutureReader<T>
        where
            T: Replay + Relate + ValueTyped + wit_future::FuturePayload,
        {
            // Writes the value `Generate` made, whose line is recorded as it is written, before
            // the guest can take it and go on, e.g. trap. The guest may drop its end instead,
            // which isn't recorded: the line ends the label, and replay writes the value alike.
            fn replay(value: &Value) -> Self {
                let (writer, reader) =
                    wit_future::new::<T>(|| unreachable!("the value is always written"));
                let (label, ty) = host_end("future", value, 0);
                let generated = FUZZ_VALUES
                    .with_borrow_mut(|values| values.remove(&label))
                    .unwrap_or_else(|| __fail(format!("no value for #{label}")));
                let line_label = trace_label(&label);
                spawn(__end_job(label, ty, async move {
                    let label = line_label;
                    let wave = wasm_wave::to_string(&generated).unwrap();
                    let line = FutureValue { future: label.clone(), value: wave };
                    proxy::recorder::record::record(&host_line(Event::Value(line)));
                    drop(writer.write(T::replay(&generated)).await);
                }));
                reader
            }
            // Mostly reads the value, which the guest wrote; otherwise drops the future.
            fn consume(self) {
                let (label, ty) = guest_end("future", self.handle());
                let read = Unstructured::new(&fuzz_data(&label)).int_in_range(0..=9u8).unwrap_or(0) != 9;
                let line_label = trace_label(&label);
                spawn(__end_job(label, ty, async move {
                    let label = line_label;
                    if read {
                        let value = self.await;
                        let wave = wasm_wave::to_string(&value.relate(Sender::Guest, None)).unwrap();
                        let line = guest_line(Event::Value(FutureValue { future: label, value: wave }));
                        proxy::recorder::record::record(&line);
                    } else {
                        drop(self);
                        proxy::recorder::record::record(&host_line(Event::Drop(label)));
                    }
                }));
            }
        }
    };
    file.items
}

fn dialog_stream() -> Vec<Item> {
    let file: syn::File = parse_quote! {
        impl<T> Replay for wit_bindgen::StreamReader<T>
        where
            T: Replay + Relate + ValueTyped + Dialog + wit_stream::StreamPayload + 'static,
        {
            // Asks the user, one chunk at a time, what to write, or whether to end the stream.
            fn replay(value: &Value) -> Self {
                let (mut writer, reader) = wit_stream::new::<T>();
                let (label, ty) = host_end("stream", value, writer.handle());
                let job_label = label.clone();
                spawn(__end_job(label, ty, async move {
                    let label = format!("#{job_label}");
                    let choices = ["write a chunk".to_string(), "end the stream".to_string()];
                    loop {
                        let prompt = format!("The host writes {label}");
                        if proxy::util::dialog::read_select(0, &prompt, &choices) == 1 {
                            proxy::util::dialog::print(0, &format!("{label}.read() = dropped"));
                            return;
                        }
                        let Some(chunk) = <Vec<T> as Dialog>::read_value(1, &mut Vec::new()) else {
                            continue;
                        };
                        let items = wasm_wave::to_string(&chunk).unwrap();
                        let chunk: Vec<T> = Replay::replay(&chunk);
                        if !writer.write_all(chunk).await.is_empty() {
                            proxy::util::dialog::print(0, &format!("{label} dropped by guest"));
                            return;
                        }
                        proxy::util::dialog::print(0, &format!("{label}.read() = {items}"));
                    }
                }));
                reader
            }
            // Asks the user, one chunk at a time, whether to keep reading.
            fn consume(mut self) {
                let (label, ty) = guest_end("stream", self.handle());
                let job_label = label.clone();
                spawn(__end_job(label, ty, async move {
                    let label = format!("#{job_label}");
                    let choices = ["read a chunk".to_string(), "drop the stream".to_string()];
                    loop {
                        let prompt = format!("The host reads {label}");
                        if proxy::util::dialog::read_select(0, &prompt, &choices) == 1 {
                            proxy::util::dialog::print(0, &format!("{label} dropped by host"));
                            return;
                        }
                        let (result, items) = self.read(Vec::with_capacity(4096)).await;
                        if let wit_bindgen::StreamResult::Dropped = result {
                            proxy::util::dialog::print(0, &format!("{label} -> dropped"));
                            return;
                        }
                        let items = wasm_wave::to_string(&items.relate(Sender::Guest, None)).unwrap();
                        proxy::util::dialog::print(0, &format!("{label} -> {items}"));
                    }
                }));
            }
        }
    };
    file.items
}

fn dialog_future() -> Vec<Item> {
    let file: syn::File = parse_quote! {
        impl<T> Replay for wit_bindgen::FutureReader<T>
        where
            T: Replay + Relate + ValueTyped + Dialog + wit_future::FuturePayload,
        {
            // Asks the user for the value.
            fn replay(value: &Value) -> Self {
                let (writer, reader) =
                    wit_future::new::<T>(|| unreachable!("the value is always written"));
                let (label, ty) = host_end("future", value, 0);
                let job_label = label.clone();
                spawn(__end_job(label, ty, async move {
                    let label = format!("#{job_label}");
                    proxy::util::dialog::print(0, &format!("The host writes {label}"));
                    let value = loop {
                        if let Some(value) = <T as Dialog>::read_value(1, &mut Vec::new()) {
                            break value;
                        }
                    };
                    let wave = wasm_wave::to_string(&value).unwrap();
                    if writer.write(T::replay(&value)).await.is_ok() {
                        proxy::util::dialog::print(0, &format!("{label}.read() = {wave}"));
                    } else {
                        proxy::util::dialog::print(0, &format!("{label} dropped by guest"));
                    }
                }));
                reader
            }
            // Asks the user whether to read the value.
            fn consume(self) {
                let (label, ty) = guest_end("future", self.handle());
                let job_label = label.clone();
                spawn(__end_job(label, ty, async move {
                    let label = format!("#{job_label}");
                    let choices = ["read the value".to_string(), "drop the future".to_string()];
                    let prompt = format!("The host reads {label}");
                    if proxy::util::dialog::read_select(0, &prompt, &choices) == 1 {
                        drop(self);
                        proxy::util::dialog::print(0, &format!("{label} dropped by host"));
                        return;
                    }
                    let value = self.await;
                    let value = wasm_wave::to_string(&value.relate(Sender::Guest, None)).unwrap();
                    proxy::util::dialog::print(0, &format!("{label} -> {value}"));
                }));
            }
        }
    };
    file.items
}
