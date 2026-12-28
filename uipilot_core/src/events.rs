//! The domain-event ring buffer behind each toolkit's `events::emit`.
//!
//! Events appear in snapshots as `role: "event"` nodes (newest last), each carrying
//! `{seq, name, data}`. Agents observe them with `Query { role: "event" }` or
//! `WaitFor { predicate: { exists: { label: "<name>" } } }`, and can use `seq` to ignore
//! events they have already seen.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use serde_json::Value;

use crate::snapshot::{roles, Node};

const CAPACITY: usize = 256;

#[derive(Default)]
struct Inner {
    next_seq: u64,
    events: VecDeque<(u64, String, Value)>,
}

/// A bounded, shareable buffer of recent events. Clones share one buffer.
#[derive(Clone, Default)]
pub struct EventBuffer(Arc<Mutex<Inner>>);

impl EventBuffer {
    /// Appends an event, dropping the oldest one when the buffer is full.
    pub fn push(&self, name: impl Into<String>, data: impl Into<Value>) {
        let mut buf = self.0.lock().unwrap();
        let seq = buf.next_seq;
        buf.next_seq += 1;
        buf.events.push_back((seq, name.into(), data.into()));
        while buf.events.len() > CAPACITY {
            buf.events.pop_front();
        }
    }

    /// Recent events as snapshot nodes.
    pub fn nodes(&self) -> Vec<Node> {
        let buf = self.0.lock().unwrap();
        buf.events
            .iter()
            .map(|(seq, name, data)| {
                Node::new(roles::EVENT)
                    .with_id(format!("event:{seq}"))
                    .with_label(name.clone())
                    .with_value(serde_json::json!({ "seq": seq, "name": name, "data": data }))
            })
            .collect()
    }
}
