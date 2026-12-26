//! Something that will be there: awaited, or waited for with the thread.

use std::future::Future;
use std::pin::{pin, Pin};
use std::sync::{Arc, Condvar, Mutex};
use std::task::{Context, Poll, Wake, Waker};
use std::thread::{self, Thread};
use std::time::Duration;

use super::locked;

struct Place<T> {
    /// What it gives; until it is over, what it gives when nobody keeps the promise.
    value: Option<T>,
    is_over: bool,
    waker: Option<Waker>,
}

struct Shared<T>(Mutex<Place<T>>, Condvar);

/// What a future gives when it is awaited. Without a runtime, `wait` blocks the thread.
pub struct Later<T>(Arc<Shared<T>>);

pub(super) struct Promise<T>(Arc<Shared<T>>);

pub(super) fn promise<T>(otherwise: T) -> (Promise<T>, Later<T>) {
    let place = Place { value: Some(otherwise), is_over: false, waker: None };
    let shared = Arc::new(Shared(Mutex::new(place), Condvar::new()));
    (Promise(shared.clone()), Later(shared))
}

impl<T> Promise<T> {
    pub fn keep(self, value: T) {
        locked(&self.0 .0).value = Some(value);
    }
}

impl<T> Drop for Promise<T> {
    fn drop(&mut self) {
        let mut place = locked(&self.0 .0);
        place.is_over = true;
        let waker = place.waker.take();
        drop(place);
        self.0 .1.notify_all();
        waker.into_iter().for_each(Waker::wake);
    }
}

impl<T> Later<T> {
    /// Block this thread until it is there.
    pub fn wait(self) -> T {
        let mut place = locked(&self.0 .0);
        while !place.is_over {
            place = self
                .0
                 .1
                .wait(place)
                .unwrap_or_else(|broken| broken.into_inner());
        }
        place.value.take().expect("it is given once")
    }

    pub(super) fn wait_for(self, patience: Duration) {
        let place = locked(&self.0 .0);
        let _ = self
            .0
             .1
            .wait_timeout_while(place, patience, |place| !place.is_over);
    }
}

impl<T> Future for Later<T> {
    type Output = T;

    fn poll(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<T> {
        let mut place = locked(&self.0 .0);
        if place.is_over {
            return Poll::Ready(place.value.take().expect("it is given once"));
        }
        place.waker = Some(context.waker().clone());
        Poll::Pending
    }
}

struct Sleeper(Thread);

impl Wake for Sleeper {
    fn wake(self: Arc<Self>) {
        self.0.unpark();
    }
}

/// Run a future on this thread, without a runtime.
pub fn block_on<F: Future>(work: F) -> F::Output {
    let mut work = pin!(work);
    let waker = Arc::new(Sleeper(thread::current())).into();
    let mut context = Context::from_waker(&waker);
    loop {
        match work.as_mut().poll(&mut context) {
            Poll::Ready(value) => return value,
            Poll::Pending => thread::park(),
        }
    }
}
