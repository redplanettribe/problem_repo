use std::sync::Arc;

use domain::images::application::CleaningRefusal;
use tokio::sync::Semaphore;

/// How many files may wait while one is decoded (spec #281). Each holds its body in memory
/// while it waits, so without a bound the memory waiting files hold would have no ceiling.
const WAITING_MAX: usize = 8;

/// The line files wait in to be decoded, one at a time: a decoded picture of 50 megapixels
/// takes about 150 MB, on an instance of 1 GB that Node shares.
///
/// Clones share the line, so every upload of the process waits in the same one.
#[derive(Clone)]
pub(super) struct DecodeQueue {
    /// A place for the decode in progress and one for each file waiting for it; a file that
    /// finds none is answered busy at once.
    admitted: Arc<Semaphore>,
    /// The one permit to decode, which the admitted wait for in turn.
    decoding: Arc<Semaphore>,
}

impl Default for DecodeQueue {
    fn default() -> Self {
        Self {
            admitted: Arc::new(Semaphore::new(1 + WAITING_MAX)),
            decoding: Arc::new(Semaphore::new(1)),
        }
    }
}

impl DecodeQueue {
    /// Runs `work` on a blocking thread once no other work of this line runs, or answers
    /// [`CleaningRefusal::Busy`] at once when `WAITING_MAX` already wait.
    ///
    /// Both places in the line are moved into the blocking task, so a request that is dropped
    /// while its work runs keeps the next one waiting until that work ends.
    pub(super) async fn run<T: Send + 'static>(
        &self,
        work: impl FnOnce() -> Result<T, CleaningRefusal> + Send + 'static,
    ) -> Result<T, CleaningRefusal> {
        let admitted = Arc::clone(&self.admitted)
            .try_acquire_owned()
            .map_err(|_| CleaningRefusal::Busy)?;
        let decoding = Arc::clone(&self.decoding)
            .acquire_owned()
            .await
            .map_err(|_| CleaningRefusal::Busy)?;
        tokio::task::spawn_blocking(move || {
            let _places = (admitted, decoding);
            work()
        })
        .await
        .unwrap_or_else(|error| {
            tracing::error!(%error, "decoding a file failed in its task");
            Err(CleaningRefusal::Unreadable)
        })
    }
}

#[cfg(test)]
mod tests {
    // A test's own setup failing is the test's failure.
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use std::pin::pin;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::mpsc;
    use std::task::{Context, Poll, Waker};
    use std::time::Duration;

    use super::*;

    /// Work that counts how many such run at once and keeps the most it saw.
    #[derive(Clone, Default)]
    struct Overlap {
        running: Arc<AtomicUsize>,
        most: Arc<AtomicUsize>,
    }

    impl Overlap {
        fn work(&self) -> impl FnOnce() -> Result<(), CleaningRefusal> + Send + 'static {
            let overlap = self.clone();
            move || {
                let running = overlap.running.fetch_add(1, Ordering::SeqCst) + 1;
                overlap.most.fetch_max(running, Ordering::SeqCst);
                std::thread::sleep(Duration::from_millis(5));
                overlap.running.fetch_sub(1, Ordering::SeqCst);
                Ok(())
            }
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn with_one_decode_running_and_8_waiting_the_next_is_busy_at_once_and_none_overlap() {
        let queue = DecodeQueue::default();
        let overlap = Overlap::default();
        let (started, has_started) = mpsc::channel();
        let (release, released) = mpsc::channel::<()>();
        let first = tokio::spawn({
            let queue = queue.clone();
            let work = overlap.work();
            async move {
                queue
                    .run(move || {
                        started.send(()).unwrap();
                        released.recv().unwrap();
                        work()
                    })
                    .await
            }
        });
        tokio::task::spawn_blocking(move || has_started.recv())
            .await
            .unwrap()
            .unwrap();
        let waiting: Vec<_> = (0..WAITING_MAX)
            .map(|_| {
                let queue = queue.clone();
                let work = overlap.work();
                tokio::spawn(async move { queue.run(work).await })
            })
            .collect();
        tokio::time::timeout(Duration::from_secs(5), async {
            while queue.admitted.available_permits() > 0 {
                tokio::task::yield_now().await;
            }
        })
        .await
        .expect("the 8 wait in the line, which then has no room left");

        let mut next = pin!(queue.run(overlap.work()));
        let answered = next.as_mut().poll(&mut Context::from_waker(Waker::noop()));

        assert!(matches!(answered, Poll::Ready(Err(CleaningRefusal::Busy))));
        release.send(()).unwrap();
        assert_eq!(first.await.unwrap(), Ok(()));
        for waiting in waiting {
            assert_eq!(waiting.await.unwrap(), Ok(()));
        }
        assert_eq!(overlap.most.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn the_places_in_the_line_are_given_back_when_each_decode_ends() {
        let queue = DecodeQueue::default();
        let overlap = Overlap::default();

        for _ in 0..2 * (1 + WAITING_MAX) {
            assert_eq!(queue.run(overlap.work()).await, Ok(()));
        }

        assert_eq!(queue.admitted.available_permits(), 1 + WAITING_MAX);
        assert_eq!(queue.decoding.available_permits(), 1);
    }
}
