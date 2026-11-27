use std::collections::HashMap;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{SystemTime, UNIX_EPOCH};

pub const FRAME_CHANNEL: &str = "timeline.frame";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameChanged {
    pub frame: i32,
    pub revision: u64,
    pub timestamp_unix_ns: u128,
}

pub struct FrameSubscription {
    pub id: u64,
    pub receiver: Receiver<FrameChanged>,
}

pub struct TimelineChannel {
    current: FrameChanged,
    next_id: u64,
    listeners: HashMap<u64, Sender<FrameChanged>>,
}

impl TimelineChannel {
    pub fn new(frame: i32) -> Self {
        Self { current: FrameChanged { frame, revision: 0, timestamp_unix_ns: timestamp() }, next_id: 1, listeners: HashMap::new() }
    }

    pub fn frame(&self) -> i32 {
        self.current.frame
    }

    pub fn current(&self) -> FrameChanged {
        self.current
    }

    pub fn set_frame(&mut self, frame: i32) -> bool {
        if frame == self.current.frame { return false; }
        self.current = FrameChanged { frame, revision: self.current.revision.saturating_add(1), timestamp_unix_ns: timestamp() };
        self.listeners.retain(|_, listener| listener.send(self.current).is_ok());
        true
    }

    pub fn subscribe(&mut self) -> FrameSubscription {
        let (sender, receiver) = mpsc::channel();
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        let _ = sender.send(self.current);
        self.listeners.insert(id, sender);
        FrameSubscription { id, receiver }
    }

    pub fn unsubscribe(&mut self, id: u64) {
        self.listeners.remove(&id);
    }
}

fn timestamp() -> u128 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subscribers_receive_initial_frame_and_only_real_changes() {
        let mut channel = TimelineChannel::new(1);
        let first = channel.subscribe();
        let second = channel.subscribe();
        assert_eq!(first.receiver.try_recv().unwrap().frame, 1);
        assert_eq!(second.receiver.try_recv().unwrap().frame, 1);
        assert!(!channel.set_frame(1));
        assert!(first.receiver.try_recv().is_err());
        assert!(channel.set_frame(7));
        let change = first.receiver.try_recv().unwrap();
        assert_eq!(change.frame, 7);
        assert_eq!(change.revision, 1);
        assert!(change.timestamp_unix_ns > 0);
        assert_eq!(second.receiver.try_recv().unwrap(), change);
        channel.unsubscribe(first.id);
        assert!(channel.set_frame(8));
        assert!(first.receiver.try_recv().is_err());
        assert_eq!(second.receiver.try_recv().unwrap().frame, 8);
    }

    #[test]
    fn late_subscriber_immediately_receives_current_frame() {
        let mut channel = TimelineChannel::new(1);
        channel.set_frame(12);
        let subscriber = channel.subscribe();
        assert_eq!(subscriber.receiver.try_recv().unwrap(), channel.current());
    }
}
