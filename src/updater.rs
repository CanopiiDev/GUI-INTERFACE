//! Runs update checks and downloads on a background thread, so the window
//! never waits for the network.
//!
//! The app starts a job, keeps drawing, and calls [`Updater::poll`] each
//! frame. When a job finishes, the worker wakes the UI once (`wake`), so an
//! idle window still uses no CPU while it waits.

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, TryRecvError};

use crate::update::Release;

/// What the update toast should show.
#[derive(Clone, Debug, PartialEq)]
pub enum UpdateState {
    /// Nothing to show: no check, no update, or the check failed.
    Idle,
    /// Asking GitHub.
    Checking,
    /// A newer version can be installed.
    Available(Release),
    /// Downloading and installing it.
    Downloading(Release),
}

/// Something the app must act on.
#[derive(Debug, PartialEq)]
pub enum UpdateEvent {
    /// The new program is in place at this path: save, restart, close.
    Installed(PathBuf),
    /// The download or install failed; the old version keeps running.
    Failed(String),
}

/// A finished job, sent back from the worker thread.
enum Done {
    Checked(Result<Option<Release>, String>),
    Installed(Result<PathBuf, String>),
}

/// The update check and download, and what they found.
pub struct Updater {
    state: UpdateState,
    /// The user closed the toast (until the next start).
    dismissed: bool,
    /// The running job's answer, if a job is running.
    pending: Option<Receiver<Done>>,
}

impl Default for Updater {
    fn default() -> Self {
        Self {
            state: UpdateState::Idle,
            dismissed: false,
            pending: None,
        }
    }
}

/// Calls its function when dropped: the worker wakes the UI exactly once,
/// whether the job finished or panicked.
struct WakeOnDrop<F: Fn()>(F);

impl<F: Fn()> Drop for WakeOnDrop<F> {
    fn drop(&mut self) {
        (self.0)();
    }
}

/// Runs `job` on its own thread and returns where its answer arrives.
fn spawn(
    job: impl FnOnce() -> Done + Send + 'static,
    wake: impl Fn() + Send + 'static,
) -> Receiver<Done> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _wake = WakeOnDrop(wake);
        let _ = tx.send(job());
    });
    rx
}

impl Updater {
    /// Runs `check` on a background thread, then calls `wake`.
    pub fn start_check(
        &mut self,
        check: impl FnOnce() -> Result<Option<Release>, String> + Send + 'static,
        wake: impl Fn() + Send + 'static,
    ) {
        self.state = UpdateState::Checking;
        self.pending = Some(spawn(move || Done::Checked(check()), wake));
    }

    /// Runs `install` for the offered release on a background thread, then
    /// calls `wake`. Does nothing unless an update is offered.
    pub fn start_download(
        &mut self,
        install: impl FnOnce(Release) -> Result<PathBuf, String> + Send + 'static,
        wake: impl Fn() + Send + 'static,
    ) {
        let UpdateState::Available(release) = &self.state else {
            return;
        };
        let release = release.clone();
        self.state = UpdateState::Downloading(release.clone());
        self.pending = Some(spawn(move || Done::Installed(install(release)), wake));
    }

    /// Picks up a finished job. Call once per frame.
    pub fn poll(&mut self) -> Option<UpdateEvent> {
        let done = match self.pending.as_ref()?.try_recv() {
            Ok(done) => Some(done),
            Err(TryRecvError::Empty) => return None,
            // The worker panicked before answering.
            Err(TryRecvError::Disconnected) => None,
        };
        self.pending = None;
        let state = std::mem::replace(&mut self.state, UpdateState::Idle);
        match (done, state) {
            (Some(Done::Checked(Ok(Some(release)))), _) => {
                self.state = UpdateState::Available(release);
                None
            }
            // No update, or the check failed: stay quiet.
            (Some(Done::Checked(_)), _) => None,
            (Some(Done::Installed(Ok(exe))), _) => Some(UpdateEvent::Installed(exe)),
            (Some(Done::Installed(Err(e))), UpdateState::Downloading(release)) => {
                self.state = UpdateState::Available(release);
                Some(UpdateEvent::Failed(e))
            }
            (None, UpdateState::Downloading(release)) => {
                self.state = UpdateState::Available(release);
                Some(UpdateEvent::Failed(
                    "the update stopped unexpectedly".into(),
                ))
            }
            (Some(Done::Installed(Err(e))), _) => Some(UpdateEvent::Failed(e)),
            (None, _) => None,
        }
    }

    /// What the toast shows, or `None` when it is hidden.
    pub fn visible(&self) -> Option<&UpdateState> {
        match &self.state {
            UpdateState::Available(_) if !self.dismissed => Some(&self.state),
            UpdateState::Downloading(_) => Some(&self.state),
            _ => None,
        }
    }

    /// `true` while an update is being downloaded and installed: closing
    /// Pecchi then could leave it half-replaced.
    pub fn is_busy(&self) -> bool {
        matches!(self.state, UpdateState::Downloading(_))
    }

    /// Hides the offer until the next start (the × button).
    pub fn dismiss(&mut self) {
        self.dismissed = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::{Duration, Instant};

    fn release(version: &str) -> Release {
        Release {
            version: version.into(),
            exe_url: "https://example.com/exe".into(),
            exe_size: 5,
            sha_url: "https://example.com/sha".into(),
        }
    }

    /// Polls until the running job is done (or 2 s pass).
    fn finish(updater: &mut Updater) -> Option<UpdateEvent> {
        let start = Instant::now();
        loop {
            let event = updater.poll();
            if updater.pending.is_none() || start.elapsed() > Duration::from_secs(2) {
                return event;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// An updater that has found `version`.
    fn offering(version: &str) -> Updater {
        let mut updater = Updater::default();
        let found = release(version);
        updater.start_check(move || Ok(Some(found)), || {});
        assert_eq!(finish(&mut updater), None);
        updater
    }

    #[test]
    fn check_result_becomes_available() {
        let mut updater = Updater::default();
        updater.start_check(|| Ok(Some(release("0.2.0"))), || {});
        assert_eq!(updater.visible(), None, "checking shows nothing");
        assert_eq!(finish(&mut updater), None);
        assert_eq!(
            updater.visible(),
            Some(&UpdateState::Available(release("0.2.0")))
        );
    }

    #[test]
    fn failed_check_stays_silent() {
        let mut updater = Updater::default();
        updater.start_check(|| Err("offline".into()), || {});
        assert_eq!(finish(&mut updater), None);
        assert_eq!(updater.visible(), None);
        assert_eq!(updater.state, UpdateState::Idle);
    }

    #[test]
    fn no_update_stays_idle() {
        let mut updater = Updater::default();
        updater.start_check(|| Ok(None), || {});
        assert_eq!(finish(&mut updater), None);
        assert_eq!(updater.state, UpdateState::Idle);
    }

    #[test]
    fn download_success_reports_installed() {
        let mut updater = offering("0.2.0");
        updater.start_download(|r| Ok(PathBuf::from(format!("/apps/{}", r.version))), || {});
        assert_eq!(
            updater.visible(),
            Some(&UpdateState::Downloading(release("0.2.0")))
        );
        assert_eq!(
            finish(&mut updater),
            Some(UpdateEvent::Installed(PathBuf::from("/apps/0.2.0")))
        );
    }

    #[test]
    fn download_failure_reports_error_and_offers_again() {
        let mut updater = offering("0.2.0");
        updater.start_download(|_| Err("disk full".into()), || {});
        assert_eq!(
            finish(&mut updater),
            Some(UpdateEvent::Failed("disk full".into()))
        );
        assert_eq!(
            updater.visible(),
            Some(&UpdateState::Available(release("0.2.0")))
        );
    }

    #[test]
    fn crashed_download_reports_error() {
        let mut updater = offering("0.2.0");
        updater.start_download(|_| panic!("worker died"), || {});
        assert!(matches!(finish(&mut updater), Some(UpdateEvent::Failed(_))));
        assert_eq!(
            updater.visible(),
            Some(&UpdateState::Available(release("0.2.0")))
        );
    }

    #[test]
    fn busy_only_while_downloading() {
        let mut updater = offering("0.2.0");
        assert!(!updater.is_busy());
        let (tx, rx) = mpsc::channel::<()>();
        updater.start_download(
            move |_| {
                let _ = rx.recv();
                Err("stopped".into())
            },
            || {},
        );
        assert!(updater.is_busy());
        tx.send(()).unwrap();
        finish(&mut updater);
        assert!(!updater.is_busy());
    }

    #[test]
    fn dismiss_hides_offer() {
        let mut updater = offering("0.2.0");
        updater.dismiss();
        assert_eq!(updater.visible(), None);
    }

    #[test]
    fn download_needs_an_offer() {
        let mut updater = Updater::default();
        updater.start_download(|_| Ok(PathBuf::new()), || {});
        assert!(updater.pending.is_none());
        assert_eq!(updater.state, UpdateState::Idle);
    }

    #[test]
    fn worker_wakes_ui_once() {
        let wakes = Arc::new(AtomicUsize::new(0));
        let counter = wakes.clone();
        let mut updater = Updater::default();
        updater.start_check(
            || Ok(None),
            move || {
                counter.fetch_add(1, Ordering::SeqCst);
            },
        );
        finish(&mut updater);
        assert_eq!(wakes.load(Ordering::SeqCst), 1);
    }
}
