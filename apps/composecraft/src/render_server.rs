//! Local render coordinator. CPU ROI work stays in craft-compositor's shared pool.
use eframe::egui;
use std::sync::{Arc, Condvar, Mutex};
use std::sync::atomic::{AtomicBool, Ordering};

struct Job<T> {
    id: u64,
    cancel: Arc<AtomicBool>,
    ctx: egui::Context,
    compute: Box<dyn FnOnce(&AtomicBool) -> Result<T, String> + Send>,
}

struct State<T> {
    next: u64,
    current: Option<(u64, Arc<AtomicBool>)>,
    pending: Option<Job<T>>,
    completed: Option<Result<T, String>>,
    closed: bool,
}

/// At most one executing request, one replaceable pending request and one result.
/// Dropping a server never waits for a renderer or a native plugin.
pub(super) struct RenderServer<T> {
    shared: Arc<(Mutex<State<T>>, Condvar)>,
}

impl<T: Send + 'static> RenderServer<T> {
    pub(super) fn new(name: &str) -> Self {
        let shared = Arc::new((Mutex::new(State::<T> { next: 0, current: None, pending: None, completed: None, closed: false }), Condvar::new()));
        let worker = Arc::clone(&shared);
        // No JoinHandle is retained: shutdown is cooperative and non-blocking.
        std::thread::Builder::new().name(name.to_owned()).spawn(move || {
            let (lock, wake) = &*worker;
            loop {
                let job = {
                    let mut state = lock.lock().unwrap_or_else(|e| e.into_inner());
                    while state.pending.is_none() && !state.closed { state = wake.wait(state).unwrap_or_else(|e| e.into_inner()); }
                    if state.closed { return; }
                    state.pending.take().expect("pending render request")
                };
                let Job { id, cancel, ctx, compute } = job;
                let result = if cancel.load(Ordering::Acquire) { Err("render cancelled".into()) } else {
                    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| compute(cancel.as_ref()))).unwrap_or_else(|_| Err("render coordinator caught a panic".into()))
                };
                let mut state = lock.lock().unwrap_or_else(|e| e.into_inner());
                if state.closed { return; }
                if state.current.as_ref().is_some_and(|(latest, _)| *latest == id) && !cancel.load(Ordering::Acquire) {
                    state.completed = Some(result);
                    drop(state);
                    ctx.request_repaint();
                }
            }
        }).expect("unable to start ComposeCraft render coordinator");
        Self { shared }
    }

    pub(super) fn submit(&self, ctx: &egui::Context, compute: impl FnOnce(&AtomicBool) -> Result<T, String> + Send + 'static) {
        let (lock, wake) = &*self.shared;
        let mut state = lock.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, cancel)) = state.current.take() { cancel.store(true, Ordering::Release); }
        state.next = state.next.wrapping_add(1);
        let id = state.next;
        let cancel = Arc::new(AtomicBool::new(false));
        state.current = Some((id, Arc::clone(&cancel)));
        state.completed = None;
        state.pending = Some(Job { id, cancel, ctx: ctx.clone(), compute: Box::new(compute) });
        wake.notify_one();
    }

    pub(super) fn take(&self) -> Option<Result<T, String>> {
        let mut state = self.shared.0.lock().unwrap_or_else(|e| e.into_inner());
        let result = state.completed.take()?;
        state.current = None;
        Some(result)
    }

    pub(super) fn has_work(&self) -> bool {
        self.shared.0.lock().unwrap_or_else(|e| e.into_inner()).current.is_some()
    }

    pub(super) fn cancel(&self) {
        let mut state = self.shared.0.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, cancel)) = state.current.take() { cancel.store(true, Ordering::Release); }
        state.pending = None;
        state.completed = None;
    }
}

impl<T> Drop for RenderServer<T> {
    fn drop(&mut self) {
        let (lock, wake) = &*self.shared;
        let mut state = lock.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, cancel)) = state.current.take() { cancel.store(true, Ordering::Release); }
        state.pending = None;
        state.completed = None;
        state.closed = true;
        wake.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use std::time::{Duration, Instant};

    #[test]
    fn replaces_pending_and_discards_running_result() {
        let server = RenderServer::new("cc-test-render");
        let ctx = egui::Context::default();
        let (started_tx, started_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel();
        server.submit(&ctx, move |cancel| {
            started_tx.send(()).unwrap();
            release_rx.recv_timeout(Duration::from_secs(3)).unwrap();
            assert!(cancel.load(Ordering::Acquire));
            Ok(1)
        });
        started_rx.recv_timeout(Duration::from_secs(3)).unwrap();
        server.submit(&ctx, |_| panic!("superseded pending job must not execute"));
        server.submit(&ctx, |_| Ok(3));
        release_tx.send(()).unwrap();
        let deadline = Instant::now() + Duration::from_secs(3);
        loop {
            if let Some(result) = server.take() { assert_eq!(result.unwrap(), 3); break; }
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(2));
        }
        assert!(!server.has_work());
    }

    #[test]
    fn drop_does_not_wait_for_running_job() {
        let server = RenderServer::<()>::new("cc-test-drop");
        let (started_tx, started_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel();
        let (done_tx, done_rx) = mpsc::channel();
        server.submit(&egui::Context::default(), move |cancel| {
            started_tx.send(()).unwrap();
            release_rx.recv_timeout(Duration::from_secs(3)).unwrap();
            done_tx.send(cancel.load(Ordering::Acquire)).unwrap();
            Ok(())
        });
        started_rx.recv_timeout(Duration::from_secs(3)).unwrap();
        drop(server);
        release_tx.send(()).unwrap();
        assert!(done_rx.recv_timeout(Duration::from_secs(3)).unwrap());
    }
}
