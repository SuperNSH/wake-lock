use std::{
    future::{Future, poll_fn},
    pin::pin,
    sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError},
    task::{Context, Poll, Waker},
    thread,
    time::{Duration, Instant},
};

use crate::error::{ErrorKind, WakeLockError};

pub(super) async fn within<F: Future>(
    bound: Duration,
    work: F,
) -> Result<F::Output, WakeLockError> {
    let deadline = Deadline::start(bound);
    let mut work = pin!(work);
    poll_fn(|cx| match work.as_mut().poll(cx) {
        Poll::Ready(answer) => {
            deadline.finish();
            Poll::Ready(Ok(answer))
        }
        Poll::Pending if deadline.expired(cx) => {
            Poll::Ready(Err(WakeLockError::new(ErrorKind::Timeout)))
        }
        Poll::Pending => Poll::Pending,
    })
    .await
}

struct Deadline {
    shared: Arc<(Mutex<State>, Condvar)>,
}

struct State {
    finished: bool,
    expired: bool,
    waker: Option<Waker>,
}

impl Deadline {
    fn start(bound: Duration) -> Self {
        let shared = Arc::new((
            Mutex::new(State {
                finished: false,
                expired: false,
                waker: None,
            }),
            Condvar::new(),
        ));
        let deadline = Self {
            shared: Arc::clone(&shared),
        };
        if thread::Builder::new()
            .name("nsh-wake-lock-deadline".to_owned())
            .spawn(move || expire_after(shared, bound))
            .is_err()
        {
            deadline.state().expired = true;
        }
        deadline
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.shared.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn expired(&self, cx: &mut Context<'_>) -> bool {
        let mut state = self.state();
        if state.expired {
            return true;
        }
        state.waker = Some(cx.waker().clone());
        false
    }

    fn finish(&self) {
        let mut state = self.state();
        state.finished = true;
        state.waker = None;
        drop(state);
        self.shared.1.notify_all();
    }
}

impl Drop for Deadline {
    fn drop(&mut self) {
        self.finish();
    }
}

fn expire_after(shared: Arc<(Mutex<State>, Condvar)>, bound: Duration) {
    let (mutex, condvar) = &*shared;
    let deadline = Instant::now() + bound;
    let mut state = mutex.lock().unwrap_or_else(PoisonError::into_inner);
    while !state.finished && Instant::now() < deadline {
        let (guard, _) = condvar
            .wait_timeout(state, deadline.saturating_duration_since(Instant::now()))
            .unwrap_or_else(PoisonError::into_inner);
        state = guard;
    }
    if !state.finished {
        state.expired = true;
        if let Some(waker) = state.waker.take() {
            waker.wake();
        }
    }
}
