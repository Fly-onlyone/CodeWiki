//! How much work for note writers runs at once.
//!
//! A flood of agents that explain notes must slow down, not take the backend
//! from every other client (issue 36). A call that lists, reads or writes a
//! waiting note takes a place here first, and waits for it without a thread.
//! One that gets none within [`NoteGate::patience`] is answered as busy: it
//! did nothing, so its client can make it again. Without that limit a call
//! waited until its client gave up, and its work was still done afterwards,
//! for nobody, while the agent already sent it a second time.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use cl_core::{Error, Result};
use serde_json::{Value, json};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

/// Lists and briefs read at once. Each holds the whole manifest of its vault
/// in memory.
const READERS: usize = 4;

/// How long a call waits for its place. Well below the ten minutes a client
/// waits for an answer (`cl_client`).
const PATIENCE: Duration = Duration::from_secs(60);

/// How long to sleep between two looks at a lock another writer holds.
const LOOK_AGAIN: Duration = Duration::from_millis(20);

pub(crate) struct NoteGate {
    readers: Arc<Semaphore>,
    /// One: writers follow each other anyway (`write_lock`), and one that
    /// waits here holds no thread.
    writer: Arc<Semaphore>,
    waiting: AtomicUsize,
    patience: Duration,
}

impl Default for NoteGate {
    fn default() -> Self {
        Self::with_patience(PATIENCE)
    }
}

/// A place in the gate, held until the work is done: move it into the work,
/// which goes on when its client hangs up.
pub(crate) struct Place {
    _permit: OwnedSemaphorePermit,
    until: Instant,
}

/// Counts a call as waiting until it is dropped, also when its client went.
struct Waits<'a>(&'a AtomicUsize);

impl Drop for Waits<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
}

fn busy() -> Error {
    Error::Busy(
        "CodeLore is busy with other work and did not run this call; nothing was changed. Make the same call again in a moment."
            .into(),
    )
}

impl NoteGate {
    pub fn with_patience(patience: Duration) -> Self {
        Self {
            readers: Arc::new(Semaphore::new(READERS)),
            writer: Arc::new(Semaphore::new(1)),
            waiting: AtomicUsize::new(0),
            patience,
        }
    }

    /// A place for a call that lists or reads waiting notes.
    pub async fn read(&self) -> Result<Place> {
        self.enter(&self.readers).await
    }

    /// A place for a call that writes one; then [`Place::lock`].
    pub async fn write(&self) -> Result<Place> {
        self.enter(&self.writer).await
    }

    async fn enter(&self, places: &Arc<Semaphore>) -> Result<Place> {
        let until = Instant::now() + self.patience;
        self.waiting.fetch_add(1, Ordering::Relaxed);
        let _waits = Waits(&self.waiting);
        match tokio::time::timeout(self.patience, places.clone().acquire_owned()).await {
            Ok(Ok(permit)) => Ok(Place {
                _permit: permit,
                until,
            }),
            // Out of patience; the semaphores are never closed.
            Ok(Err(_)) | Err(_) => Err(busy()),
        }
    }

    /// The calls that wait for a place, for `GET /v1/status`.
    pub fn report(&self) -> Value {
        json!({ "waiting": self.waiting.load(Ordering::Relaxed) })
    }
}

impl Place {
    /// Take `lock` within what is left of the patience this place was given
    /// with. A sync holds the write lock for minutes. Blocks: call it off
    /// the async runtime.
    pub fn lock<'a>(&self, lock: &'a Mutex<()>) -> Result<MutexGuard<'a, ()>> {
        loop {
            match lock.try_lock() {
                Ok(guard) => return Ok(guard),
                Err(std::sync::TryLockError::Poisoned(poisoned)) => {
                    return Ok(poisoned.into_inner());
                }
                Err(std::sync::TryLockError::WouldBlock) if Instant::now() >= self.until => {
                    return Err(busy());
                }
                Err(std::sync::TryLockError::WouldBlock) => std::thread::sleep(LOOK_AGAIN),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_call_beyond_the_places_waits_and_is_then_told_the_backend_is_busy() {
        let gate = NoteGate::with_patience(Duration::from_millis(50));
        let mut places = Vec::new();
        for _ in 0..READERS {
            places.push(gate.read().await.unwrap());
        }
        assert!(matches!(gate.read().await, Err(Error::Busy(_))));
        // A writer has a place of its own.
        let writer = gate.write().await.unwrap();
        assert!(matches!(gate.write().await, Err(Error::Busy(_))));
        assert_eq!(gate.report()["waiting"], 0);

        // A place that is given back is taken.
        places.pop();
        gate.read().await.unwrap();
        drop(writer);
        gate.write().await.unwrap();
    }

    #[tokio::test]
    async fn a_call_whose_client_went_no_longer_waits() {
        let gate = NoteGate::with_patience(Duration::from_secs(60));
        let _held = gate.write().await.unwrap();
        {
            let waits = gate.write();
            tokio::pin!(waits);
            let polled = tokio::time::timeout(Duration::from_millis(20), &mut waits).await;
            assert!(polled.is_err());
            assert_eq!(gate.report()["waiting"], 1);
        }
        assert_eq!(gate.report()["waiting"], 0);
    }

    #[tokio::test]
    #[expect(
        clippy::await_holding_lock,
        reason = "another writer that holds the lock is what the test is about"
    )]
    async fn a_writer_waits_for_the_lock_only_as_long_as_its_patience() {
        let gate = NoteGate::with_patience(Duration::from_millis(50));
        let lock = Mutex::new(());
        let held = lock.lock().unwrap();
        let place = gate.write().await.unwrap();
        assert!(matches!(place.lock(&lock), Err(Error::Busy(_))));
        drop(held);
        // Free: taken, although the patience is over.
        assert!(place.lock(&lock).is_ok());
    }
}
