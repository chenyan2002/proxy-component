//! A record: the forwarding code calls the host and the guest, and reports what they do.
use crate::label::{self, Label as _, Subtask, Task};
use crate::{Context, Error, Mode, Op, Runtime, State, Times, fail};
use gamma::{EndKind, Kind};
use std::collections::{HashMap, HashSet, VecDeque};
use trace::{Effect, Event, Line, Side};

/// The trace a record writes.
pub trait Writer {
    fn write(&mut self, line: Line);
}

/// The state of a record.
pub struct Record<W: Writer> {
    trace: W,
    /// The tasks the exports proxy has opened, until it calls their exports.
    opened: HashSet<Task>,
    /// Effects per offered item, until the guest accepts it or drops the reader.
    offers: HashMap<String, VecDeque<Vec<Effect>>>,
}

impl<W: Writer> Record<W> {
    pub fn new(trace: W) -> Self {
        Record {
            trace,
            opened: HashSet::new(),
            offers: HashMap::new(),
        }
    }

    pub fn trace_mut(&mut self) -> &mut W {
        &mut self.trace
    }
}

impl<C: Context, W: Writer> Mode<C> for Record<W> {
    fn init(ctx: &mut C) {
        ctx.take_effects();
    }

    fn push(&mut self, ctx: &mut C, mut line: Line) -> Result<(), Error> {
        match &line.event {
            Event::Export(_)
            | Event::ExportRet(_)
            | Event::Call(trace::Call {
                method: Some(_), ..
            }) => {
                line.effects = ctx.take_effects();
            }
            // The drop itself already names the consumed binding.
            Event::GuestDrop(_) | Event::HostDrop(_) => {
                ctx.take_effects();
            }
            _ => {}
        }
        self.trace.write(line);
        Ok(())
    }
    fn candidates(&self, ctx: &C, stream: bool, write: bool) -> Vec<Effect> {
        let kind = if stream { Kind::Stream } else { Kind::Future };
        let guest = if write {
            EndKind::Writable
        } else {
            EndKind::Readable
        };
        ctx.ends_in_guest(kind, guest)
            .into_iter()
            .map(|label| Effect::host_end(&label, write))
            .collect()
    }
    fn next_subtask(&self) -> Option<String> {
        None
    }
    fn expect(&self, _side: &Side, _op: &Op) -> Result<(), Error> {
        Ok(())
    }
    /// The exports proxy calls each export as it reports it: the one it reported last.
    fn running(entering: &VecDeque<(Task, String)>) -> Option<&Task> {
        entering.back().map(|(task, _)| task)
    }
    fn cancelled(&mut self, _subtask: &Subtask) {}
}

impl<C: Context, W: Writer> Runtime<C, Record<W>> {
    /// Check the end of a recording. A lift can exit before its caller
    /// reports the export result, or return a result while still running.
    pub fn finish(&self) -> Result<(), Error> {
        if !self.exported.is_empty() || self.ctx.has_task() {
            fail!("unfinished export task");
        }
        if !self.calls.is_empty() {
            fail!("unfinished call");
        }
        Ok(())
    }

    // The imports proxy, which forwards the guest's calls to the host.

    /// The imports proxy gets a call of `method`, to forward to the host. Returns the subtask's
    /// label, for [`Runtime::ret`].
    pub fn call(&mut self, method: String, args: Vec<String>) -> Result<String, Error> {
        let subtask = self.open_call(Some(method), args, true)?;
        Ok(subtask.as_str().to_string())
    }

    /// The host returned `ret` for `subtask`, which took the `times`. If the guest is still in the
    /// call, it gets the result at its call site; otherwise when it observes the subtask, or its
    /// synchronous lowering returns.
    pub fn ret(
        &mut self,
        subtask: &str,
        ret: Option<String>,
        times: Option<Times>,
    ) -> Result<(), Error> {
        let Some((subtask, call)) = self.calls.iter_mut().find(|(s, _)| s.as_str() == subtask)
        else {
            fail!("#{subtask} returned, but it is not an open call");
        };
        call.result = Some(ret);
        call.delivery.effects = self.ctx.take_effects();
        if call.state == State::InCall {
            let subtask = subtask.clone();
            self.returned(&subtask)?;
        } else {
            call.delivery.times = times;
        }
        Ok(())
    }

    /// The guest drops a host resource it holds: the own handle value.
    pub fn guest_drop(&mut self, handle: String) -> Result<(), Error> {
        self.guest_dropped(handle)
    }

    /// Collect the effects of one offered item. A partial write can
    /// offer the remaining items again without converting them again.
    pub fn offer_item(&mut self, end: &str) {
        self.mode
            .offers
            .entry(end.to_owned())
            .or_default()
            .push_back(self.ctx.take_effects());
    }

    /// Report an operation of the host's relay. Only completed copies
    /// deliver values. The count includes a final prefix on a peer drop.
    pub fn host_copy(&mut self, end: String, event: Event) {
        let mut line = Line::host(end, event);
        if let Event::HostDone(done) = &line.event {
            let end = line.host_object().unwrap();
            if done.items.is_none()
                && let Some(items) = self.mode.offers.get_mut(end)
            {
                let effects = items.drain(..done.count as usize).flatten().collect();
                if items.is_empty() || done.result == trace::CopyResult::Dropped {
                    self.mode.offers.remove(end);
                }
                line.effects = effects;
            } else {
                // Reads and in-process writes convert only the accepted prefix.
                line.effects = self.ctx.take_effects();
            }
        }
        self.mode.trace.write(line)
    }

    // The exports proxy, which forwards the host's calls to the guest.

    /// Opens the task of the export call the exports proxy is about to make, before it
    /// relates the call's arguments, so that the host's lends in them are to the task. Returns
    /// its label, for [`Runtime::export`] and [`Runtime::export_ret`].
    pub fn open_export(&mut self) -> Result<String, Error> {
        let task: Task = label::open(&mut self.ctx, None, None)?;
        let label = task.as_str().to_string();
        self.mode.opened.insert(task);
        Ok(label)
    }

    /// The exports proxy calls `method` with `args` in `task`, which
    /// [`Runtime::open_export`] opened.
    pub fn export(&mut self, task: &str, method: String, args: Vec<String>) -> Result<(), Error> {
        let Some(task) = self.mode.opened.take(task) else {
            fail!("the proxy called {method} in #{task}, which it did not open");
        };
        self.enter(task, method, args)
    }

    /// The export of `task` returned `ret` to the exports proxy.
    pub fn export_ret(&mut self, task: &str, ret: Option<String>) -> Result<(), Error> {
        self.exported(task, ret)
    }

    /// The host drops a guest resource it holds: the own handle value. Its destructor runs until
    /// [`Runtime::host_dropped`].
    pub fn host_drop(&mut self, handle: String) -> Result<(), Error> {
        self.drop_in(None, handle)
    }
}
