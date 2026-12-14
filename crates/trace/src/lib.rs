pub mod abi;

use std::collections::VecDeque;

use serde::{Deserialize, Serialize};

/// A trace entry. Values are WAVE strings, whose resources are handle values, e.g. `#x-1` or
/// `#borrow-x-1` (see `docs/replay-labels.md`).
#[derive(Serialize, Deserialize, Debug, Clone)]
pub enum FuncCall {
    ExportArgs {
        method: String,
        args: Vec<String>,
    },
    ExportRet {
        method: Option<String>,
        ret: Option<String>,
        /// In record mode, how long the export took, in nanoseconds, with the imports it called.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        time: Option<u64>,
    },
    ImportArgs {
        method: Option<String>,
        args: Vec<String>,
    },
    ImportRet {
        method: Option<String>,
        ret: Option<String>,
        /// In record mode, how long the host took, in nanoseconds.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        time: Option<u64>,
    },
    /// The host drops a guest resource it holds. `handle` is an own handle value, e.g. `#x-1`.
    ExportDrop { handle: String },
    /// The guest drops a host resource it holds.
    ImportDrop { handle: String },
}

/// The next export entry of a trace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExportEvent {
    /// The host calls an export.
    Call { method: String, args: Vec<String> },
    /// The host drops a guest resource: the dropped handle value.
    Drop { handle: String },
}

/// What the host returns from an import.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImportRet {
    Ret(Option<String>),
    /// The guest called `wasi:cli/exit`, which doesn't return: the exit code.
    Exit(i32),
}

pub struct Logger {
    trace: VecDeque<FuncCall>,
    /// The method of the last `import_args`, and the exit code if it was `wasi:cli/exit`.
    last_import: Option<(Option<String>, Option<i32>)>,
}

impl Default for Logger {
    fn default() -> Self {
        Self::new()
    }
}

impl Logger {
    pub fn new() -> Self {
        Self {
            trace: VecDeque::new(),
            last_import: None,
        }
    }
    pub fn load_trace(&mut self, text: &str) {
        self.trace.clear();
        for line in text.lines() {
            match serde_json::from_str::<FuncCall>(line) {
                Ok(item) => self.trace.push_back(item),
                // Ignore non-JSON lines.
                Err(_) => continue,
            }
        }
    }
    pub fn dump_trace(&self) -> String {
        self.trace
            .iter()
            .map(|call| serde_json::to_string(call).unwrap())
            .collect::<Vec<_>>()
            .join("\n")
    }
    pub fn record_args(
        &mut self,
        method: Option<String>,
        args: Vec<String>,
        is_export: bool,
    ) -> FuncCall {
        let call = if is_export {
            FuncCall::ExportArgs {
                method: method.unwrap(),
                args,
            }
        } else {
            FuncCall::ImportArgs { method, args }
        };
        self.trace.push_back(call.clone());
        call
    }
    pub fn record_ret(
        &mut self,
        method: Option<String>,
        ret: Option<String>,
        is_export: bool,
        time: Option<u64>,
    ) -> FuncCall {
        let call = if is_export {
            FuncCall::ExportRet { method, ret, time }
        } else {
            FuncCall::ImportRet { method, ret, time }
        };
        self.trace.push_back(call.clone());
        call
    }
    /// Records a drop by the host (`is_export`) or by the guest.
    pub fn record_drop(&mut self, handle: String, is_export: bool) -> FuncCall {
        let call = if is_export {
            FuncCall::ExportDrop { handle }
        } else {
            FuncCall::ImportDrop { handle }
        };
        self.trace.push_back(call.clone());
        call
    }

    fn next(&mut self, expected: &str) -> FuncCall {
        self.trace
            .pop_front()
            .unwrap_or_else(|| panic!("the trace ended, the guest expected {expected}"))
    }
    /// Takes the next export entry; `None` at the end of the trace.
    pub fn replay_export(&mut self) -> Option<ExportEvent> {
        let call = self.trace.pop_front()?;
        match call {
            FuncCall::ExportArgs { method, args } => {
                println!("export call: {}", display_call(&method, &args));
                Some(ExportEvent::Call { method, args })
            }
            FuncCall::ExportDrop { handle } => {
                println!("export call: drop {handle}");
                Some(ExportEvent::Drop { handle })
            }
            call => panic!("the trace has {call}, which the guest didn't do"),
        }
    }
    /// Takes the `ExportRet` of `method`.
    pub fn export_ret(&mut self, method: &str) -> Option<String> {
        let call = self.next(&format!("{method} to return"));
        let FuncCall::ExportRet { method: m, ret, .. } = &call else {
            panic!("{method} returned, but the trace has {call}")
        };
        if let Some(m) = m {
            assert_eq!(m, method, "{method} returned, but the trace has the return of {m}");
        }
        println!("export ret: {call}");
        ret.clone()
    }
    /// Takes the `ImportArgs` of `method`.
    pub fn import_args(&mut self, method: &str) -> Vec<String> {
        let call = self.next(&format!("a call of {method}"));
        let FuncCall::ImportArgs { method: m, args } = call else {
            panic!("the guest called {method}, but the trace has {call}")
        };
        if let Some(m) = &m {
            assert_eq!(m, method, "the guest called {method}, but the trace has a call of {m}");
        }
        println!("import call: {}", display_call(method, &args));
        let exit = method.starts_with("wasi:cli/exit").then(|| {
            // `exit: func(status: result)`, or `exit-with-code: func(status-code: u8)`.
            match args.first() {
                Some(arg) if arg.starts_with("err") => 1,
                Some(arg) => arg.parse::<i32>().unwrap_or(0),
                None => 0,
            }
        });
        self.last_import = Some((m, exit));
        args
    }
    /// Takes the `ImportRet` of the last `import_args`.
    pub fn import_ret(&mut self) -> ImportRet {
        let (method, exit) = self
            .last_import
            .take()
            .expect("import_ret without import_args");
        if let Some(code) = exit {
            return ImportRet::Exit(code);
        }
        let name = method.as_deref().unwrap_or("an import");
        let call = self.next(&format!("{name} to return"));
        let FuncCall::ImportRet { ret, .. } = &call else {
            panic!("{name} returned, but the trace has {call}")
        };
        println!("import ret: {call}");
        ImportRet::Ret(ret.clone())
    }
    /// Takes the next `ImportDrop`, and returns its handle value.
    pub fn import_drop(&mut self) -> String {
        let call = self.next("a drop by the guest");
        let FuncCall::ImportDrop { handle } = call else {
            panic!("the guest dropped a resource, but the trace has {call}")
        };
        println!("import call: drop {handle}");
        handle
    }
}

fn display_call(method: &str, args: &[String]) -> String {
    format!("{method}({})", args.join(", "))
}

impl std::fmt::Display for FuncCall {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            // As component-ui writes drops, e.g. `drop #x-1`
            FuncCall::ExportDrop { handle } | FuncCall::ImportDrop { handle } => {
                write!(f, "drop {handle}")
            }
            FuncCall::ExportArgs { method, args } => f.write_str(&display_call(method, args)),
            FuncCall::ImportArgs { method, args } => f.write_str(&display_call(
                method.as_deref().unwrap_or("<unknown>"),
                args,
            )),
            FuncCall::ExportRet { ret, time, .. } | FuncCall::ImportRet { ret, time, .. } => {
                f.write_str(ret.as_deref().unwrap_or("()"))?;
                match time {
                    // e.g. `ok (1.459708ms)`
                    Some(ns) => write!(f, " ({:?})", std::time::Duration::from_nanos(*ns)),
                    None => Ok(()),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn logger(entries: &[FuncCall]) -> Logger {
        let mut logger = Logger::new();
        let text: Vec<_> = entries
            .iter()
            .map(|e| serde_json::to_string(e).unwrap())
            .collect();
        logger.load_trace(&text.join("\n"));
        logger
    }

    #[test]
    fn drop_nodes_round_trip() {
        let mut l = Logger::new();
        l.record_drop("#session-2".into(), true);
        l.record_drop("#counter-1".into(), false);
        let text = l.dump_trace();
        assert_eq!(
            text,
            "{\"ExportDrop\":{\"handle\":\"#session-2\"}}\n{\"ImportDrop\":{\"handle\":\"#counter-1\"}}"
        );
        let mut l = Logger::new();
        l.load_trace(&text);
        assert_eq!(
            l.replay_export(),
            Some(ExportEvent::Drop {
                handle: "#session-2".into()
            })
        );
        assert_eq!(l.import_drop(), "#counter-1");
        assert_eq!(l.replay_export(), None);
    }

    #[test]
    fn import_call() {
        let mut l = logger(&[
            FuncCall::ImportArgs {
                method: Some("m".into()),
                args: vec!["1".into()],
            },
            FuncCall::ImportRet {
                method: Some("m".into()),
                ret: Some("2".into()),
                time: None,
            },
        ]);
        assert_eq!(l.import_args("m"), vec!["1".to_string()]);
        assert_eq!(l.import_ret(), ImportRet::Ret(Some("2".into())));
    }

    #[test]
    fn exit_does_not_return() {
        let mut l = logger(&[FuncCall::ImportArgs {
            method: Some("wasi:cli/exit@0.2.6.exit".into()),
            args: vec!["err".into()],
        }]);
        l.import_args("wasi:cli/exit@0.2.6.exit");
        assert_eq!(l.import_ret(), ImportRet::Exit(1));
    }

    #[test]
    #[should_panic(expected = "the guest called b, but the trace has a call of a")]
    fn wrong_import() {
        let mut l = logger(&[FuncCall::ImportArgs {
            method: Some("a".into()),
            args: vec![],
        }]);
        l.import_args("b");
    }

    #[test]
    #[should_panic(expected = "f returned, but the trace has")]
    fn missing_export_ret() {
        let mut l = logger(&[FuncCall::ImportArgs {
            method: Some("a".into()),
            args: vec![],
        }]);
        l.export_ret("f");
    }
}
