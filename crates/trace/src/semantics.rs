//! Facts available from a single observation, without a live Γ or a replay cursor.
use crate::*;

/// The end of a stream or future, relative to the party acting on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum End {
    Readable,
    Writable,
}

impl Effect {
    /// Handoffs and unresolved guest operations both name the host's end.
    pub fn host_end(label: &str, guest_writes: bool) -> Self {
        let label = format!("#{label}");
        if guest_writes {
            Self::Readable(label)
        } else {
            Self::Writable(label)
        }
    }
}

impl Event {
    /// The guest receives a subtask result here. A void result is still a
    /// delivery. A blocked or successful cancellation delivers no result.
    pub fn subtask_result(&self) -> Option<(&str, Option<&str>)> {
        let (task, ret) = match self {
            Self::Ret(Ret { subtask, ret })
            | Self::SubtaskCancel(SubtaskCancel {
                subtask,
                result: CancelReturn::Returned(Returned { ret }),
            }) => (subtask, ret),
            event => {
                let Ready {
                    source,
                    event: WaitableEvent::Subtask(Returned { ret }),
                } = event.ready()?
                else {
                    return None;
                };
                (source, ret)
            }
        };
        Some((task, ret.as_deref()))
    }

    /// Which end the host acts on. Even an empty read carries an item list.
    pub fn host_end(&self) -> Option<End> {
        match self {
            Self::HostRead(_)
            | Self::HostReadableDrop
            | Self::HostDone(HostDone { items: Some(_), .. }) => Some(End::Readable),
            Self::HostWrite(_)
            | Self::HostWritableDrop
            | Self::HostDone(HostDone { items: None, .. }) => Some(End::Writable),
            _ => None,
        }
    }

    /// The end on a guest operation, possibly still a raw handle.
    pub(crate) fn guest_end(&self) -> Option<(&str, End)> {
        use End::*;
        Some(match self {
            Event::ReadStart(GuestCopyStart { end, .. })
            | Event::Read(GuestCopy { end, .. })
            | Event::CancelRead(GuestCancel { end, .. })
            | Event::GuestReadableDrop(end) => (end, Readable),
            Event::WriteStart(GuestCopyStart { end, .. })
            | Event::Write(GuestCopy { end, .. })
            | Event::CancelWrite(GuestCancel { end, .. })
            | Event::GuestWritableDrop(end) => (end, Writable),
            event => {
                let ready = event.ready()?;
                let end = match ready.event {
                    WaitableEvent::StreamRead(_) | WaitableEvent::FutureRead(_) => Readable,
                    WaitableEvent::StreamWrite(_) | WaitableEvent::FutureWrite(_) => Writable,
                    WaitableEvent::Subtask(_) | WaitableEvent::SubtaskCancelled => return None,
                };
                (&ready.source, end)
            }
        })
    }
}

impl Line {
    /// Additional pairs for replay ordering. An exact guest name supersedes
    /// candidates. A nested relay or import result can already be active
    /// before delivery, so its writable end adds no creation edge here.
    pub fn pairs(&self) -> impl Iterator<Item = &str> {
        let guest = self.event.guest_end();
        let exact = guest
            .map(|(name, _)| name)
            .filter(|name| name.starts_with('#'));
        exact
            .into_iter()
            .chain(self.effects.iter().filter_map(move |effect| {
                let label = match (guest, effect) {
                    (Some((name, End::Readable)), Effect::Writable(label))
                    | (Some((name, End::Writable)), Effect::Readable(label))
                        if name.starts_with('@') =>
                    {
                        label
                    }
                    (None, Effect::Readable(label)) => label,
                    (None, Effect::Writable(label)) if matches!(self.event, Event::Export(_)) => {
                        label
                    }
                    _ => return None,
                };
                label.starts_with('#').then_some(label.as_str())
            }))
    }

    /// Transferred pairs, with the end held by the host. Pair effects on
    /// guest end operations are candidates for that operation, not transfers.
    pub fn handoffs(&self) -> impl Iterator<Item = (&str, End)> {
        let transfer = self.event.guest_end().is_none();
        self.effects.iter().filter_map(move |effect| {
            let (name, end) = match effect {
                Effect::Readable(name) => (name, End::Readable),
                Effect::Writable(name) => (name, End::Writable),
                _ => return None,
            };
            (transfer && name.starts_with('#')).then_some((name.as_str(), end))
        })
    }

    /// The exact pair and end used by a copy, cancellation, delivery or
    /// drop. A join gives no direction. A raw handle can denote a private
    /// pair even if `effects` lists just one candidate.
    pub fn pair_end(&self) -> Option<(&str, End)> {
        let (name, end) = match &self.side {
            Side::Host(name) => (name.as_str(), self.event.host_end()?),
            Side::Guest(_) => self.event.guest_end()?,
        };
        name.starts_with('#').then_some((name, end))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_return_delivers_a_subtask_result() {
        let ready = Ready {
            source: "#s".into(),
            event: WaitableEvent::Subtask(Returned {
                ret: Some("7".into()),
            }),
        };
        for event in [
            Event::Ret(Ret {
                subtask: "#s".into(),
                ret: Some("7".into()),
            }),
            Event::WaitableSetWaitRet(ready.clone()),
            Event::WaitableSetPoll(Some(ready.clone())),
            Event::Callback(Some(ready)),
            Event::SubtaskCancel(SubtaskCancel {
                subtask: "#s".into(),
                result: CancelReturn::Returned(Returned {
                    ret: Some("7".into()),
                }),
            }),
        ] {
            assert_eq!(event.subtask_result(), Some(("#s", Some("7"))));
            assert_eq!(Line::guest("#t", event).pair_end(), None);
        }
        let void = Event::Ret(Ret {
            subtask: "#s".into(),
            ret: None,
        });
        assert_eq!(void.subtask_result(), Some(("#s", None)));
        for result in [
            CancelReturn::Blocked,
            CancelReturn::CancelledBeforeStarted,
            CancelReturn::CancelledBeforeReturned,
        ] {
            let cancel = Event::SubtaskCancel(SubtaskCancel {
                subtask: "#s".into(),
                result,
            });
            assert_eq!(cancel.subtask_result(), None);
        }
        let cancelled = Event::Callback(Some(Ready {
            source: "#s".into(),
            event: WaitableEvent::SubtaskCancelled,
        }));
        assert_eq!(cancelled.subtask_result(), None);
    }

    #[test]
    fn only_a_named_pair_identifies_the_guest_end() {
        let mut raw = Line::guest("#t", Event::GuestReadableDrop("@0:4".into()));
        assert_eq!(raw.pairs().next(), None);
        raw.effects.push(Effect::Writable("#p".into()));
        assert_eq!(raw.pairs().collect::<Vec<_>>(), ["#p"]);
        assert_eq!(raw.pair_end(), None);
        assert_eq!(raw.handoffs().next(), None);
        raw.effects.push(Effect::Writable("#q".into()));
        raw.effects
            .push(Effect::Readable("#other-direction".into()));
        raw.effects.push(Effect::Writable("@0:4".into()));
        assert_eq!(raw.pairs().collect::<Vec<_>>(), ["#p", "#q"]);
        raw.event = Event::GuestReadableDrop("#exact".into());
        assert_eq!(raw.pairs().collect::<Vec<_>>(), ["#exact"]);
        assert_eq!(raw.pair_end(), Some(("#exact", End::Readable)));
        assert_eq!(raw.handoffs().next(), None);
        raw.event = Event::Ret(Ret {
            subtask: "#s".into(),
            ret: Some("(#p, #q)".into()),
        });
        raw.effects.truncate(2);
        assert_eq!(
            raw.handoffs().collect::<Vec<_>>(),
            [("#p", End::Writable), ("#q", End::Writable)]
        );
        assert_eq!(raw.pairs().next(), None);
        assert_eq!(
            Line::guest("#t", Event::WaitableJoin("#p".into())).pair_end(),
            None
        );
        let delivery = Event::WaitableSetPoll(Some(Ready {
            source: "#p".into(),
            event: WaitableEvent::FutureWrite(CopyResult::Dropped),
        }));
        assert_eq!(
            Line::guest("#t", delivery).pair_end(),
            Some(("#p", End::Writable))
        );
        let cancel = Event::CancelRead(GuestCancel {
            end: "#p".into(),
            result: CopyReturn::Blocked,
        });
        assert_eq!(
            Line::guest("#t", cancel).pair_end(),
            Some(("#p", End::Readable))
        );
    }

    #[test]
    fn empty_reads_and_zero_progress_writes_have_opposite_ends() {
        for (items, end) in [(Some("[]".into()), End::Readable), (None, End::Writable)] {
            let done = Event::HostDone(HostDone {
                count: 0,
                items,
                result: CopyResult::Dropped,
            });
            assert_eq!(Line::host("#p", done).pair_end(), Some(("#p", end)));
        }
    }
}
