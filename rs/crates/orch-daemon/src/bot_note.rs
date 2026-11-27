#![forbid(unsafe_code)]
//! Bot note sink (errors lot 3): a brain incident also reaches the
//! account's own log (`run/logs/<account>.log`, the dashboard's Log panel)
//! as one `brain` line, so the reason the brain gave up is read where the
//! bot's story is. The note travels as a `WorkerCommand::Note` on the
//! worker's durable channel, only when a worker is connected, and NEVER on
//! the brain's thread: `offer` pushes into a bounded queue (a full queue
//! drops the note and counts it) and one `bot-note` thread does the
//! writes. The note is a courtesy, never a dependency of the brain.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender, TrySendError};
use std::sync::OnceLock;
use std::time::Duration;

use lifescape_json::Value;
use lifescape_orch_core::incident::BrainIncident;

use crate::worker_command::WorkerCommand;

/// Notes waiting for the writer thread.
const QUEUE_CAP: usize = 512;
/// Longest wait for the worker's reply to one note.
const NOTE_TIMEOUT: Duration = Duration::from_secs(2);

/// Bounded, non-blocking hand-over of notes to a writer.
pub(crate) struct NoteQueue {
    sender: SyncSender<(String, Value)>,
    dropped: AtomicU64,
}

impl NoteQueue {
    pub(crate) fn new(cap: usize) -> (NoteQueue, Receiver<(String, Value)>) {
        let (sender, receiver) = sync_channel(cap);
        (NoteQueue { sender, dropped: AtomicU64::new(0) }, receiver)
    }

    /// Queue one incident's note; false (and counted) when the queue is
    /// full or its writer is gone. Never blocks.
    pub(crate) fn offer(&self, incident: &BrainIncident) -> bool {
        let command = WorkerCommand::Note { level: incident.kind.note_level().to_string(), text: incident.text.clone() };
        match self.sender.try_send((incident.account.clone(), command.encode())) {
            Ok(()) => true,
            Err(TrySendError::Full(_)) | Err(TrySendError::Disconnected(_)) => {
                self.dropped.fetch_add(1, Ordering::Relaxed);
                false
            }
        }
    }

    pub(crate) fn dropped(&self) -> u64 {
        self.dropped.load(Ordering::Relaxed)
    }
}

static QUEUE: OnceLock<NoteQueue> = OnceLock::new();

/// The registered note sink (`incident::register_note_sink`): starts the
/// writer thread on first use.
pub fn offer(incident: &BrainIncident) {
    let queue = QUEUE.get_or_init(|| {
        let (queue, receiver) = NoteQueue::new(QUEUE_CAP);
        let spawned = std::thread::Builder::new().name("bot-note".to_string()).spawn(move || {
            for (account, request) in receiver {
                // No durable worker: nothing is sent (`Unavailable`), the
                // note is dropped, the daemon line already holds the story.
                let _ = crate::push_hub::durable_call(&account, &request, NOTE_TIMEOUT);
            }
        });
        if spawned.is_err() {
            queue.dropped.fetch_add(1, Ordering::Relaxed);
        }
        queue
    });
    queue.offer(incident);
}

/// Notes dropped so far (full queue or no writer).
pub fn dropped() -> u64 {
    QUEUE.get().map(NoteQueue::dropped).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A queue nobody drains fills up, then drops and counts: the caller
    /// (the brain thread) is never held.
    #[test]
    fn a_full_queue_drops_and_counts_without_blocking() {
        let (queue, _receiver) = NoteQueue::new(2);
        let incident = BrainIncident::revive_cap("t01", 3);
        assert!(queue.offer(&incident));
        assert!(queue.offer(&incident));
        let started = std::time::Instant::now();
        for _ in 0..50 {
            assert!(!queue.offer(&incident));
        }
        assert!(started.elapsed() < Duration::from_secs(1), "offers never wait");
        assert_eq!(queue.dropped(), 50);
    }

    #[test]
    fn a_note_carries_the_level_and_the_sentence() {
        let (queue, receiver) = NoteQueue::new(4);
        assert!(queue.offer(&BrainIncident::graph_stuck("t01", "n1=x")));
        let (account, request) = receiver.try_recv().expect("queued");
        assert_eq!(account, "t01");
        assert_eq!(WorkerCommand::decode(&request), Some(WorkerCommand::Note { level: "ERR".to_string(), text: "graph stuck, nothing left to run; abandoned: n1=x".to_string() }));
    }
}
