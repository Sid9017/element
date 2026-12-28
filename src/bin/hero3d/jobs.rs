//! Work for the other cores, so that the picture need not wait for it. The web build has only one thread and
//! does everything on the spot.
#[cfg(target_os = "emscripten")]
use super::page;
use std::{
    sync::{
        atomic::{AtomicUsize, Ordering::Relaxed},
        mpsc::{channel, Receiver, Sender},
        Mutex,
    },
    thread::{available_parallelism, scope, spawn, JoinHandle},
};

pub const THREADS: bool = !cfg!(target_os = "emscripten");

/// Something being made on another core.
pub enum Job<T> {
    Running(JoinHandle<T>),
    Done(T),
}

impl<T: Send + 'static> Job<T> {
    pub fn start(work: impl FnOnce() -> T + Send + 'static) -> Self {
        if THREADS {
            Self::Running(spawn(work))
        } else {
            Self::Done(work())
        }
    }

    pub fn is_done(&self) -> bool {
        match self {
            Self::Running(thread) => thread.is_finished(),
            Self::Done(_) => true,
        }
    }

    /// Waits for the result if it is not there yet.
    pub fn take(self) -> T {
        match self {
            Self::Running(thread) => thread.join().expect("a job failed"),
            Self::Done(result) => result,
        }
    }
}

/// A thread that stays at hand for small work in every picture, one piece after the other. To start a new thread
/// for each would take about as long as the work itself.
pub struct Helper(Option<Sender<Box<dyn FnOnce() + Send>>>);

impl Helper {
    pub fn new() -> Self {
        Self(THREADS.then(|| {
            let (ask, asked) = channel::<Box<dyn FnOnce() + Send>>();
            spawn(move || asked.into_iter().for_each(|work| work()));
            ask
        }))
    }

    /// The result comes as soon as it is there.
    pub fn ask<T: Send + 'static>(&self, work: impl FnOnce() -> T + Send + 'static) -> Receiver<T> {
        let (hand_over, result) = channel();
        // Perhaps nobody waits for it any more.
        let work = move || drop(hand_over.send(work()));
        match &self.0 {
            Some(ask) => ask.send(Box::new(work)).expect("the helper is still there"),
            None => work(),
        }
        result
    }
}

/// `make(0)`, `make(1)` … up to `count`, shared among background cores while keeping CPU headroom
/// for the main render thread on low-core handhelds so loading & streaming animations never stutter.
pub fn all<T: Send>(count: usize, make: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let avail = available_parallelism().map_or(1, |n| n.get());
    let cap = if crate::quality::lite() || avail <= 4 {
        (avail / 2).max(1)
    } else {
        avail.saturating_sub(1).max(1)
    };
    let threads = cap.min(count);
    if !THREADS || threads < 2 {
        let one = |k| {
            let made = make(k);
            #[cfg(target_os = "emscripten")]
            page::breathe();
            made
        };
        return (0..count).map(one).collect();
    }
    let next = AtomicUsize::new(0);
    let made = Mutex::new((0..count).map(|_| None).collect::<Vec<Option<T>>>());
    scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| loop {
                let k = next.fetch_add(1, Relaxed);
                if k >= count {
                    break;
                }
                let result = make(k);
                made.lock().unwrap()[k] = Some(result);
            });
        }
    });
    made.into_inner().unwrap().into_iter().map(|result| result.expect("every piece was made")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_work_comes_back_in_order() {
        assert_eq!(all(100, |k| k * k), (0..100).map(|k| k * k).collect::<Vec<_>>());
        assert_eq!(all(0, |k| k), Vec::<usize>::new());
        // One piece needs no other core. The web build does all of them this way.
        assert_eq!(all(1, |k| k + 5), [5]);
        let job = Job::start(|| 7);
        assert_eq!(job.take(), 7);
    }

    #[test]
    fn a_helper_answers_every_question_and_forgets_what_nobody_waits_for() {
        let helper = Helper::new();
        let answers: Vec<_> = (0..20).map(|k| helper.ask(move || k * k)).collect();
        drop(helper.ask(|| "never mind"));
        let last = helper.ask(|| 7);
        assert_eq!(last.recv(), Ok(7));
        assert_eq!(answers.iter().map(|a| a.recv().unwrap()).collect::<Vec<_>>(), (0..20).map(|k| k * k).collect::<Vec<_>>());
    }
}
