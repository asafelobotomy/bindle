//! The Update page's state, shared between the run and a small ticker so
//! that a command printing thousands of lines a second (a paru build
//! copying a source tree, `make` with `-v`) can't flood the window.
//!
//! Every output line used to publish the whole state (400 log lines as
//! JSON) to the Qt thread, which parsed it and rebuilt the log view each
//! time. Faster than the window could keep up, the queue grew and the
//! window stopped answering ("Application Not Responding"). Now a line
//! publishes at most once per [`PERIOD`]; lines that arrive in between are
//! kept and the ticker publishes them, so the page still ends on the
//! newest line when a burst stops. Stage changes publish at once.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use super::run::RunState;

/// The most often the page is told about new output.
pub const PERIOD: Duration = Duration::from_millis(150);

pub struct Live<F: FnMut(&RunState) + Send> {
    state: Mutex<RunState>,
    publish: Mutex<(F, Option<Instant>)>,
    /// Changed since the last publish.
    dirty: AtomicBool,
    done: AtomicBool,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl<F: FnMut(&RunState) + Send> Live<F> {
    pub fn new(state: RunState, publish: F) -> Self {
        Live {
            state: Mutex::new(state),
            publish: Mutex::new((publish, None)),
            dirty: AtomicBool::new(false),
            done: AtomicBool::new(false),
        }
    }

    /// Change the state; published now if `now` or a period has passed, else by the ticker.
    pub fn change<R>(&self, now: bool, f: impl FnOnce(&mut RunState) -> R) -> R {
        let mut state = lock(&self.state);
        let out = f(&mut state);
        let mut p = lock(&self.publish);
        if now || p.1.is_none_or(|t| t.elapsed() >= PERIOD) {
            self.dirty.store(false, Ordering::Relaxed);
            p.1 = Some(Instant::now());
            (p.0)(&state);
        } else {
            self.dirty.store(true, Ordering::Relaxed);
        }
        out
    }

    /// Publishes what the run changed since the last publish, until [`Live::stop`].
    pub fn tick(&self) {
        while !self.done.load(Ordering::Relaxed) {
            std::thread::park_timeout(PERIOD);
            if self.dirty.swap(false, Ordering::Relaxed) {
                let state = lock(&self.state);
                let mut p = lock(&self.publish);
                p.1 = Some(Instant::now());
                (p.0)(&state);
            }
        }
    }

    /// Stops the ticker: unpark its thread after this.
    pub fn stop(&self) {
        self.done.store(true, Ordering::Relaxed);
    }

    /// The state, for the run's last word.
    pub fn finish(self) -> RunState {
        self.state.into_inner().unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_flood_of_lines_publishes_a_few_times_and_ends_on_the_newest() {
        let seen = Mutex::new(vec![]);
        let live = Live::new(RunState::default(), |s: &RunState| lock(&seen).push(s.log.last().cloned()));
        std::thread::scope(|scope| {
            let ticker = scope.spawn(|| live.tick());
            for i in 0..20_000 {
                live.change(false, |s| s.log = vec![format!("line {i}")]);
            }
            // The ticker catches up with the lines published in between.
            std::thread::sleep(PERIOD * 3);
            live.stop();
            ticker.thread().unpark();
        });
        let seen = seen.into_inner().unwrap();
        assert!(seen.len() < 50, "published {} times for 20 000 lines", seen.len());
        assert_eq!(seen.last().unwrap().as_deref(), Some("line 19999"));
    }

    #[test]
    fn a_change_marked_now_publishes_at_once() {
        let mut n = 0;
        let live = Live::new(RunState::default(), |_: &RunState| n += 1);
        live.change(false, |_| ());
        live.change(true, |_| ());
        live.change(true, |_| ());
        drop(live);
        assert_eq!(n, 3);
    }
}
