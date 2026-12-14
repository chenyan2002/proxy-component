//! P3 observations. JSON Lines is the external format. The driver and
//! core shim exchange fixed-width rows in little-endian Wasm memory.
use serde::{Deserialize, Serialize};
use std::mem::offset_of;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Event {
    pub kind: u32,
    pub source: u32,
    pub status: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Observation {
    Entry {
        function: u32,
    },
    Poll {
        set: u32,
        // An empty poll must contain an explicit null.
        #[serde(deserialize_with = "Deserialize::deserialize")]
        event: Option<Event>,
    },
    Wait {
        set: u32,
        id: u32,
    },
    Deliver {
        request: u32,
        event: Event,
    },
    Callback {
        function: u32,
        event: Event,
    },
    EntryReturn {
        function: u32,
        instruction: u32,
    },
    CallbackReturn {
        function: u32,
        instruction: u32,
    },
    SetNew {
        set: u32,
    },
    FutureRead {
        id: u32,
        status: u32,
    },
    SetDrop {
        set: u32,
    },
    Join {
        source: u32,
        set: u32,
    },
}

pub type Row = [u32; 5];
pub const CAPACITY: usize = 3276;
pub const MISMATCH: u32 = 1;
pub const INVALID_SELECTION: u32 = 2;

/// The host accesses this buffer only while the guest is stopped.
/// A zero limit records. A nonzero limit verifies `limit - 1` observations.
#[repr(C)]
pub struct Buffer {
    pub cursor: u32,
    pub limit: u32,
    pub error: u32,
    pub select: u32,
    pub rows: [Row; CAPACITY],
}

impl Buffer {
    pub const EMPTY: Self = Self {
        cursor: 0,
        limit: 0,
        error: 0,
        select: 0,
        rows: [[0; 5]; CAPACITY],
    };
    /// Load a fresh shim's memory before entry. Keep the original rows for
    /// diagnostics since the shim writes the actual row on divergence.
    pub fn preload(
        bytes: &mut [u8],
        trace: &str,
        select: bool,
    ) -> Result<Vec<Observation>, String> {
        if bytes.len() < size_of::<Self>() {
            return Err("short ABI buffer".into());
        }
        let mut rows = Vec::new();
        for (i, line) in trace.lines().enumerate() {
            if i >= CAPACITY {
                return Err(format!("ABI trace exceeds {CAPACITY} rows"));
            }
            let op: Observation = serde_json::from_str(line)
                .map_err(|e| format!("invalid ABI trace on line {}. {e}", i + 1))?;
            if Observation::from_row(op.row()) != Some(op)
                || matches!(op, Observation::Wait { id, .. } if id as usize != i)
            {
                return Err(format!("invalid ABI trace on line {}", i + 1));
            }
            rows.push(op);
        }
        let mut write = |i: usize, word: u32| bytes[i..i + 4].copy_from_slice(&word.to_le_bytes());
        for (i, op) in rows.iter().enumerate() {
            let base = offset_of!(Self, rows) + i * size_of::<Row>();
            for (j, value) in op.row().into_iter().enumerate() {
                write(base + 4 * j, value);
            }
        }
        write(offset_of!(Self, limit), rows.len() as u32 + 1);
        write(offset_of!(Self, select), select.into());
        Ok(rows)
    }

    /// Return recorded JSON Lines or check a preloaded trace. Report shim
    /// mismatches even on traps, but only require exhaustion on normal exit.
    pub fn finish(
        bytes: &[u8],
        expected: Option<&[Observation]>,
        completed: bool,
    ) -> Result<String, String> {
        if bytes.len() < size_of::<Self>() {
            return Err("short ABI buffer".into());
        }
        let word = |i: usize| u32::from_le_bytes(bytes[i..i + 4].try_into().unwrap());
        let row = |i: usize| {
            if i >= CAPACITY {
                return Err("invalid ABI trace index");
            }
            let base = offset_of!(Self, rows) + i * size_of::<Row>();
            let raw = std::array::from_fn(|j| word(base + 4 * j));
            let op = Observation::from_row(raw).ok_or("invalid shim observation")?;
            if op.row() != raw {
                return Err("invalid shim payload");
            }
            Ok(serde_json::json!(op).to_string())
        };
        let count = word(offset_of!(Self, cursor)) as usize;
        if count > CAPACITY {
            return Err("invalid ABI trace length".into());
        }
        let line = count + 1;
        match word(offset_of!(Self, error)) {
            INVALID_SELECTION => return Err(format!("invalid event selection on line {line}")),
            MISMATCH => {
                let wanted = expected
                    .and_then(|rows| rows.get(count))
                    .map(|op| serde_json::json!(op).to_string())
                    .unwrap_or_else(|| "end of trace".into());
                return Err(format!(
                    "ABI mismatch on line {line}. Expected {wanted}, observed {}",
                    row(count)?
                ));
            }
            0 => {}
            _ => return Err("unknown ABI shim error".into()),
        }
        let mut output = String::new();
        if let Some(rows) = expected {
            if count > rows.len() {
                return Err("ABI trace cursor past end".into());
            }
            if completed && count < rows.len() {
                return Err(format!(
                    "guest exited with {} unconsumed observations",
                    rows.len() - count
                ));
            }
        } else {
            for i in 0..count {
                output.push_str(&row(i)?);
                output.push('\n');
            }
        }
        Ok(output)
    }
}

impl Observation {
    pub fn row(self) -> Row {
        use Observation::*;
        let payload = |tag, a, e: Event| [tag, a, e.kind, e.source, e.status];
        match self {
            Entry { function } => [0, function, 0, 0, 0],
            Poll { set, event: None } => [1, set, 0, 0, 0],
            Poll {
                set,
                event: Some(e),
            } => payload(1, set, e),
            Wait { set, id } => [2, set, id, 0, 0],
            Deliver { request, event } => payload(3, request, event),
            Callback { function, event } => payload(4, function, event),
            EntryReturn {
                function,
                instruction,
            } => [5, function, instruction, 0, 0],
            CallbackReturn {
                function,
                instruction,
            } => [6, function, instruction, 0, 0],
            SetNew { set } => [7, set, 0, 0, 0],
            FutureRead { id, status } => [8, id, status, 0, 0],
            SetDrop { set } => [9, set, 0, 0, 0],
            Join { source, set } => [10, source, set, 0, 0],
        }
    }

    pub fn from_row([tag, a, b, c, d]: Row) -> Option<Self> {
        use Observation::*;
        let event = Event {
            kind: b,
            source: c,
            status: d,
        };
        Some(match tag {
            0 => Entry { function: a },
            1 => Poll {
                set: a,
                event: (b != 0).then_some(event),
            },
            2 => Wait { set: a, id: b },
            3 => Deliver { request: a, event },
            4 => Callback { function: a, event },
            5 => EntryReturn {
                function: a,
                instruction: b,
            },
            6 => CallbackReturn {
                function: a,
                instruction: b,
            },
            7 => SetNew { set: a },
            8 => FutureRead { id: a, status: b },
            9 => SetDrop { set: a },
            10 => Join { source: a, set: b },
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn null_poll_is_explicit() {
        let empty = Observation::Poll {
            set: 4,
            event: None,
        };
        assert_eq!(Observation::from_row(empty.row()), Some(empty));
        assert!(serde_json::from_str::<Observation>(r#"{"op":"poll","set":4}"#).is_err());
        assert!(
            serde_json::from_str::<Observation>(r#"{"op":"poll","set":4,"event":null,"extra":1}"#)
                .is_err()
        );
        assert_eq!(size_of::<Buffer>(), 65536);
    }

    #[test]
    fn malformed_input_cannot_partially_preload_a_buffer() {
        let mut bytes = vec![0; size_of::<Buffer>()];
        let invalid = "{\"op\":\"entry\",\"function\":2}\n{\"op\":\"wait\",\"set\":1,\"id\":99}";
        assert!(Buffer::preload(&mut bytes, invalid, true).is_err());
        assert!(bytes.iter().all(|&b| b == 0));
        assert!(Buffer::preload(&mut bytes[..8], "", false).is_err());
    }

    #[test]
    fn an_empty_preloaded_trace_still_verifies() {
        let mut bytes = vec![0; size_of::<Buffer>()];
        let rows = Buffer::preload(&mut bytes, "", true).unwrap();
        assert_eq!(bytes[offset_of!(Buffer, limit)], 1);
        assert_eq!(bytes[offset_of!(Buffer, select)], 1);
        assert!(
            Buffer::finish(&bytes, Some(&rows), true)
                .unwrap()
                .is_empty()
        );
        bytes[offset_of!(Buffer, error)] = MISMATCH as u8;
        let error = Buffer::finish(&bytes, Some(&rows), false).unwrap_err();
        assert!(error.contains("Expected end of trace"));
    }
}
