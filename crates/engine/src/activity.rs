//! The idle decision and the activity it observes share a short, I/O-free lock.
use std::{
    sync::Mutex,
    time::{Duration, Instant},
};
use tokio::sync::watch;

pub(crate) struct Activity {
    state: Mutex<State>,
}

struct State {
    holds: usize,
    jobs: usize,
    last_release: Instant,
}

impl Default for Activity {
    fn default() -> Self {
        Self {
            state: Mutex::new(State {
                holds: 0,
                jobs: 0,
                last_release: Instant::now(),
            }),
        }
    }
}

pub(crate) struct Hold<'a>(&'a Activity);

impl Drop for Hold<'_> {
    fn drop(&mut self) {
        let mut state = self.0.state.lock().unwrap();
        state.holds -= 1;
        state.last_release = Instant::now();
    }
}

impl Activity {
    pub fn hold(&self) -> Hold<'_> {
        self.state.lock().unwrap().holds += 1;
        Hold(self)
    }

    pub fn has_jobs(&self) -> bool {
        self.state.lock().unwrap().jobs != 0
    }

    pub fn accept_job(&self) {
        self.state.lock().unwrap().jobs += 1;
    }

    pub fn finish_job(&self) {
        let mut state = self.state.lock().unwrap();
        state.jobs -= 1;
        state.last_release = Instant::now();
    }

    pub fn stop_if_idle(&self, grace: Duration, stopped: &watch::Sender<bool>) {
        let state = self.state.lock().unwrap();
        if state.holds == 0 && state.jobs == 0 && state.last_release.elapsed() >= grace {
            stopped.send_replace(true);
        }
    }
}
