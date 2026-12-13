//! Heavy work at background priority: library scans (hashing), DAT imports
//! and cleanup's compression run on worker threads that lower themselves to
//! nice 10 and best-effort IO priority 7, so the desktop and a running game
//! stay smooth while a big library is read. The threads end with the job, so
//! the window's own threads are never touched (an unprivileged thread can
//! lower its priority but not raise it again).
//!
//! scdr, uQ's priority daemon, keeps a priority a process lowered on purpose,
//! so this holds on uQ too. `ROMFORGE_LOW_PRIORITY=0` turns it off.

/// The nice value worker threads take (scdr's transfer and thumbnailer level).
pub const NICE: i32 = 10;
/// Best-effort IO class, lowest level (only bfq and iocost honour it).
pub const IO_LEVEL: i32 = 7;

fn wanted() -> bool {
    std::env::var_os("ROMFORGE_LOW_PRIORITY").is_none_or(|v| v != "0")
}

/// Lower the calling thread, never raising it: a thread already below
/// [`NICE`] stays there. Best effort; failures are ignored.
pub fn lower_this_thread() {
    if wanted() {
        imp::lower();
    }
}

#[cfg(target_os = "linux")]
mod imp {
    pub fn lower() {
        // SAFETY: plain syscalls on this thread's own id; no memory is passed.
        unsafe {
            let tid = libc::gettid() as libc::id_t;
            *libc::__errno_location() = 0;
            let now = libc::getpriority(libc::PRIO_PROCESS, tid);
            let ok = *libc::__errno_location() == 0;
            if ok && now < super::NICE {
                libc::setpriority(libc::PRIO_PROCESS, tid, super::NICE);
            }
            // ioprio_set(IOPRIO_WHO_PROCESS, tid, IOPRIO_PRIO_VALUE(BE, 7)),
            // only when the thread has no class of its own (0 = follows nice).
            const WHO_PROCESS: libc::c_int = 1;
            const CLASS_BE: libc::c_int = 2;
            const CLASS_SHIFT: libc::c_int = 13;
            let io = libc::syscall(libc::SYS_ioprio_get, WHO_PROCESS, tid as libc::c_int);
            if io == 0 {
                libc::syscall(
                    libc::SYS_ioprio_set,
                    WHO_PROCESS,
                    tid as libc::c_int,
                    (CLASS_BE << CLASS_SHIFT) | super::IO_LEVEL,
                );
            }
        }
    }
}

#[cfg(not(target_os = "linux"))]
mod imp {
    pub fn lower() {}
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    fn nice_and_io() -> (i32, i64) {
        // SAFETY: as above.
        unsafe {
            let tid = libc::gettid() as libc::id_t;
            (
                libc::getpriority(libc::PRIO_PROCESS, tid),
                libc::syscall(libc::SYS_ioprio_get, 1, tid as libc::c_int),
            )
        }
    }

    #[test]
    fn a_worker_thread_is_lowered_and_the_caller_is_not() {
        let before = nice_and_io();
        let (nice, io) = std::thread::spawn(|| {
            super::imp::lower();
            nice_and_io()
        })
        .join()
        .unwrap();
        assert!(nice >= super::NICE, "nice {nice}");
        if before.1 == 0 {
            assert_eq!(io, i64::from((2 << 13) | super::IO_LEVEL));
        }
        assert_eq!(nice_and_io(), before, "the calling thread changed");
    }

    #[test]
    fn a_thread_already_lower_stays_lower() {
        let nice = std::thread::spawn(|| {
            // SAFETY: as above.
            unsafe { libc::setpriority(libc::PRIO_PROCESS, libc::gettid() as libc::id_t, 15) };
            super::imp::lower();
            nice_and_io().0
        })
        .join()
        .unwrap();
        assert_eq!(nice, 15);
    }
}
