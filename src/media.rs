use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

#[derive(Debug, Clone, Default)]
pub struct MediaSnapshot {
    pub active: bool,
    pub title: String,
    pub artist: String,
    pub app_id: String,
    pub playing: bool,
    pub pos_secs: f32,
    pub dur_secs: f32,
}

#[derive(Debug, Clone, Copy)]
pub enum MediaCmd {
    PlayPause,
    Next,
    Prev,
}

/// Persistent lazy background SMTC worker thread (zero per-poll thread spawning!).
pub struct MediaService {
    state: Arc<Mutex<MediaSnapshot>>,
    active_flag: Arc<AtomicBool>,
    tx: Option<mpsc::Sender<MediaCmd>>,
}

impl MediaService {
    pub fn new() -> Self {
        Self {
            state: Arc::new(Mutex::new(MediaSnapshot::default())),
            active_flag: Arc::new(AtomicBool::new(false)),
            tx: None,
        }
    }

    fn ensure_worker(&mut self) {
        if self.tx.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel::<MediaCmd>();
        let state = Arc::clone(&self.state);
        let active_flag = Arc::clone(&self.active_flag);
        self.tx = Some(tx);

        std::thread::spawn(move || {
            #[cfg(windows)]
            unsafe {
                // Initialize WinRT multithreaded apartment cleanly once for this worker thread
                #[link(name = "runtimeobject")]
                unsafe extern "system" {
                    fn RoInitialize(init_type: i32) -> i32;
                }
                let _ = RoInitialize(1); // RO_INIT_MULTITHREADED
            }

            loop {
                // Drain pending user commands immediately (snappy Play/Pause/Skip!)
                while let Ok(cmd) = rx.try_recv() {
                    dispatch_smtc_cmd(cmd);
                    let snap = query_smtc();
                    if let Ok(mut g) = state.lock() {
                        *g = snap;
                    }
                }

                if active_flag.load(Ordering::Relaxed) {
                    let snap = query_smtc();
                    if let Ok(mut g) = state.lock() {
                        *g = snap;
                    }
                    // Wait up to 1s, waking instantly if a MediaCmd arrives
                    match rx.recv_timeout(Duration::from_millis(1000)) {
                        Ok(cmd) => {
                            dispatch_smtc_cmd(cmd);
                            let snap = query_smtc();
                            if let Ok(mut g) = state.lock() {
                                *g = snap;
                            }
                        }
                        Err(mpsc::RecvTimeoutError::Timeout) => {}
                        Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    }
                } else {
                    // Sleep gently when no Media widget is enabled (0% idle CPU)
                    match rx.recv_timeout(Duration::from_secs(2)) {
                        Ok(cmd) => dispatch_smtc_cmd(cmd),
                        Err(mpsc::RecvTimeoutError::Timeout) => {}
                        Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    }
                }
            }
        });
    }

    pub fn snapshot(&mut self, enabled: bool) -> MediaSnapshot {
        self.active_flag.store(enabled, Ordering::Relaxed);
        if enabled {
            self.ensure_worker();
        }
        self.state.lock().unwrap().clone()
    }

    pub fn send_command(&mut self, cmd: MediaCmd) {
        self.ensure_worker();
        if let Some(tx) = &self.tx {
            let _ = tx.send(cmd);
        }
    }
}

#[cfg(windows)]
fn query_smtc() -> MediaSnapshot {
    use windows::Media::Control::{
        GlobalSystemMediaTransportControlsSessionManager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus,
    };
    let Ok(mgr_op) = GlobalSystemMediaTransportControlsSessionManager::RequestAsync() else {
        return MediaSnapshot::default();
    };
    let Ok(mgr) = mgr_op.join() else {
        return MediaSnapshot::default();
    };
    let Ok(session) = mgr.GetCurrentSession() else {
        return MediaSnapshot::default();
    };
    let app_id = session
        .SourceAppUserModelId()
        .map(|s| s.to_string_lossy())
        .unwrap_or_default();
    let playing = session
        .GetPlaybackInfo()
        .and_then(|p| p.PlaybackStatus())
        .map(|s| s == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing)
        .unwrap_or(false);

    let (pos_secs, dur_secs) = session
        .GetTimelineProperties()
        .map(|tp| {
            let pos = tp.Position().map(|d| d.duration as f32 / 10_000_000.0).unwrap_or(0.0);
            let end = tp.EndTime().map(|d| d.duration as f32 / 10_000_000.0).unwrap_or(0.0);
            (pos.max(0.0), end.max(0.0))
        })
        .unwrap_or((0.0, 0.0));

    let (title, artist) = session
        .TryGetMediaPropertiesAsync()
        .and_then(|op| op.join())
        .map(|props| {
            let t = props.Title().map(|s| s.to_string_lossy()).unwrap_or_default();
            let a = props.Artist().map(|s| s.to_string_lossy()).unwrap_or_default();
            (t, a)
        })
        .unwrap_or_default();

    MediaSnapshot {
        active: !title.is_empty() || playing,
        title,
        artist,
        app_id,
        playing,
        pos_secs,
        dur_secs,
    }
}

#[cfg(not(windows))]
fn query_smtc() -> MediaSnapshot {
    MediaSnapshot::default()
}

#[cfg(windows)]
fn dispatch_smtc_cmd(cmd: MediaCmd) {
    use windows::Media::Control::GlobalSystemMediaTransportControlsSessionManager;
    let Ok(mgr_op) = GlobalSystemMediaTransportControlsSessionManager::RequestAsync() else {
        return;
    };
    let Ok(mgr) = mgr_op.join() else {
        return;
    };
    let Ok(session) = mgr.GetCurrentSession() else {
        return;
    };
    match cmd {
        MediaCmd::PlayPause => {
            if let Ok(op) = session.TryTogglePlayPauseAsync() {
                let _ = op.join();
            }
        }
        MediaCmd::Next => {
            if let Ok(op) = session.TrySkipNextAsync() {
                let _ = op.join();
            }
        }
        MediaCmd::Prev => {
            if let Ok(op) = session.TrySkipPreviousAsync() {
                let _ = op.join();
            }
        }
    }
}

#[cfg(not(windows))]
fn dispatch_smtc_cmd(_cmd: MediaCmd) {}
