//! Milestone 18, 1.6: a game while it runs. romforge keeps the emulator's
//! process and polls it, never reaping it before it has exited, so a stop
//! can't reach another process that took its id.
//!
//! Stopping asks first, never kills first, or the save is lost: SIGTERM,
//! which RetroArch (1.22.2: its first SIGTERM sets its quit flag), DuckStation,
//! PCSX2, Dolphin and Mednafen handle as a clean quit (read in their
//! source), then a kill only if it is still running after `grace`.

use std::process::Child;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use super::{LaunchSpec, prepare, sandbox};
use crate::Error;

/// What is running.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Playing {
    pub pid: u32,
    pub game: String,
    pub system: String,
    pub emulator: String,
    /// Seconds since 1970 when it started.
    pub started: u64,
    /// What was passed over first ([`LaunchSpec::skipped`]).
    pub skipped: Vec<String>,
    /// Frame generation for it ([`LaunchSpec::framegen`]).
    pub framegen: crate::framegen::Use,
    /// The filter over its picture ([`LaunchSpec::filter`]).
    pub filter: crate::filters::Use,
}

/// How it ended.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Ended {
    pub playing: Playing,
    pub seconds: u64,
    /// Its exit code, when it exited on its own.
    pub code: Option<i32>,
    /// It ended within seconds, not asked to, and not with a clean exit
    /// (a code other than 0, or killed by a signal: a crash): its setup
    /// is to be checked, not its play time said.
    pub failed: bool,
}

/// How soon an ending counts as the emulator not starting the game.
const FAILED_WITHIN: u64 = 10;

/// A game being played.
pub struct Session {
    pub playing: Playing,
    /// How romforge reaches it for the hotkeys (`launch::controls`).
    pub control: Option<super::controls::Channel>,
    child: Arc<Mutex<Option<Child>>>,
    began: Instant,
    /// Stop was asked for (an ending then is no failure).
    stopping: std::sync::atomic::AtomicBool,
    /// Registered with GameMode (unregistered when it ends).
    gamemode: bool,
    /// A Flatpak's emulator, as seen below its wrapper while that ran: the
    /// wrapper can end first (a signal it doesn't pass on), and the game
    /// has ended only once these have too.
    app: Mutex<Vec<sandbox::Seen>>,
}

impl Session {
    /// Write romforge's config for it, then start it.
    pub fn start(spec: &LaunchSpec) -> Result<Session, Error> {
        super::running::not_twice(spec)?;
        prepare(&spec.prepare)?;
        crate::filters::begin(&spec.filter);
        let mut cmd = std::process::Command::new(&spec.program);
        cmd.args(&spec.args).envs(spec.env.iter().map(|(k, v)| (k, v)));
        let mut cmd = crate::host::wrap_game(cmd);
        cmd.stdin(std::process::Stdio::null());
        // Again a few times while it is "text file busy": a program only
        // just written (an emulator being installed or updated, a test's
        // stand-in) can be held open for writing by another thread's fork
        // until that child execs, which is over in moments.
        let mut tries = 0;
        let child = loop {
            match cmd.spawn() {
                Err(e) if e.kind() == std::io::ErrorKind::ExecutableFileBusy && tries < 50 => {
                    tries += 1;
                    std::thread::sleep(Duration::from_millis(20));
                }
                other => break other,
            }
        }
        .map_err(|e| {
            crate::filters::end();
            Error::Launch(format!("{}: {e}", spec.program.display()))
        })?;
        let started = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let gamemode = super::gamemode::register(child.id());
        Ok(Session {
            playing: Playing {
                pid: child.id(),
                game: spec.game.clone(),
                system: spec.system.clone(),
                emulator: spec.emulator.clone(),
                started,
                skipped: spec.skipped.clone(),
                framegen: spec.framegen.clone(),
                filter: spec.filter.clone(),
            },
            control: spec.prepare.control,
            child: Arc::new(Mutex::new(Some(child))),
            began: Instant::now(),
            stopping: std::sync::atomic::AtomicBool::new(false),
            app: Mutex::new(Vec::new()),
            gamemode,
        })
    }

    /// Whether it exited, without reaping it while it hasn't: the process
    /// romforge started and, for a Flatpak, the emulator inside, so saves
    /// are flushed before a backup or the next start's config runs.
    fn exited(&self) -> Option<Option<i32>> {
        let mut guard = self.child.lock().unwrap_or_else(|e| e.into_inner());
        let child = guard.as_mut()?;
        let mut app = self.app.lock().unwrap_or_else(|e| e.into_inner());
        match child.try_wait() {
            Ok(None) => {
                // Read while the wrapper runs (its pid still its own).
                for p in sandbox::app_procs(child.id()) {
                    if !app.contains(&p) {
                        app.push(p);
                    }
                }
                None
            }
            Ok(Some(_)) | Err(_) if app.iter().any(sandbox::alive) => None,
            Ok(Some(status)) => Some(status.code()),
            Err(_) => Some(None),
        }
    }

    pub fn is_running(&self) -> bool {
        self.exited().is_none()
    }

    /// Wait for it to end (polling), and say how long it ran.
    pub fn wait(&self) -> Ended {
        let code = loop {
            if let Some(code) = self.exited() {
                break code;
            }
            std::thread::sleep(Duration::from_millis(250));
        };
        if self.gamemode {
            super::gamemode::unregister(self.playing.pid);
        }
        crate::filters::end();
        let seconds = self.began.elapsed().as_secs();
        let asked = self.stopping.load(std::sync::atomic::Ordering::SeqCst);
        Ended {
            playing: self.playing.clone(),
            seconds,
            code,
            failed: !asked && seconds < FAILED_WITHIN && code != Some(0),
        }
    }

    /// Ask it to quit (SIGTERM), and kill it only if it hasn't after
    /// `grace`. Returns whether it had to be killed.
    pub fn stop(&self, grace: Duration) -> Result<bool, Error> {
        self.stopping.store(true, std::sync::atomic::Ordering::SeqCst);
        // A Flatpak's emulator, seen once with its start time: the wrapper
        // may end at the SIGTERM and leave it running, its pid then out of
        // the wrapper's reach.
        #[cfg(unix)]
        let app;
        {
            // The child's lock is held from the check to the signal, so the
            // thread in `wait` can't reap it (and its pid be given to
            // another process) in between.
            let mut guard = self.child.lock().unwrap_or_else(|e| e.into_inner());
            let Some(child) = guard.as_mut() else {
                return Ok(false);
            };
            if !matches!(child.try_wait(), Ok(None)) {
                return Ok(false);
            }
            #[cfg(unix)]
            {
                app = sandbox::app_procs(child.id());
                // SAFETY: `kill` takes a pid and a signal and touches no
                // memory; the process is ours and not reaped (checked just
                // above, with the lock that reaping needs held until after
                // the signal), so the pid is still its own. The app's pids
                // were read just now, below that unreaped wrapper.
                unsafe {
                    libc::kill(child.id() as libc::pid_t, libc::SIGTERM);
                    // A Flatpak's wrapper doesn't pass the signal on.
                    for p in &app {
                        libc::kill(p.pid as libc::pid_t, libc::SIGTERM);
                    }
                }
            }
        }
        #[cfg(unix)]
        let app_running = || app.iter().any(sandbox::alive);
        #[cfg(not(unix))]
        let app_running = || false;
        let until = Instant::now() + grace;
        while Instant::now() < until {
            if !self.is_running() && !app_running() {
                return Ok(false);
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        let mut killed = false;
        #[cfg(unix)]
        for p in app.iter().filter(|p| sandbox::alive(p)) {
            // SAFETY: as above; `alive` checked its start time just now,
            // so the pid is still the emulator's.
            unsafe {
                libc::kill(p.pid as libc::pid_t, libc::SIGKILL);
            }
            killed = true;
        }
        let mut guard = self.child.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(child) = guard.as_mut()
            && child.try_wait().ok().flatten().is_none()
        {
            child.kill()?;
            // Reaped here (a killed process goes at once); its status stays
            // for `wait`.
            let _ = child.wait();
            killed = true;
        }
        Ok(killed)
    }
}

impl Drop for Session {
    /// A session let go of without `wait` or `stop`: its process is reaped
    /// on a thread when it ends, never left a zombie.
    fn drop(&mut self) {
        let child = self.child.lock().unwrap_or_else(|e| e.into_inner()).take();
        if let Some(mut child) = child
            && matches!(child.try_wait(), Ok(None))
        {
            std::thread::spawn(move || {
                let _ = child.wait();
                crate::filters::end();
            });
        }
    }
}
