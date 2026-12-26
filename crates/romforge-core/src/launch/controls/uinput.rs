//! romforge's virtual keyboard: a `/dev/uinput` device that presses an
//! emulator's own keyboard hotkeys ([`super::keys`]) when a chord or the
//! radial menu asks for an action the emulator has no command channel for.
//! The kernel's uinput interface (`linux/uinput.h`), no library and no
//! program: the device is made once, the first time a game needs it, and
//! kept while romforge runs (a new device takes the desktop a moment to
//! see, so its first key would be lost).
//!
//! `/dev/uinput` is root's alone unless a udev rule gives it to the user
//! at the seat: Steam's (`60-steam-input.rules`, which SteamOS and the
//! distributions' Steam packages install) does. Without it [`ready`] is
//! false and the hotkeys stay as they were (quit, and DuckStation's and
//! PCSX2's own pad bindings).

use std::time::Duration;

/// Linux input key codes (`linux/input-event-codes.h`), the ones the
/// emulators' hotkeys use.
pub mod key {
    pub const ESC: u16 = 1;
    pub const N1: u16 = 2;
    pub const BACKSPACE: u16 = 14;
    pub const TAB: u16 = 15;
    pub const R: u16 = 19;
    pub const U: u16 = 22;
    pub const P: u16 = 25;
    pub const LEFTCTRL: u16 = 29;
    pub const S: u16 = 31;
    pub const GRAVE: u16 = 41;
    pub const LEFTSHIFT: u16 = 42;
    pub const C: u16 = 46;
    pub const V: u16 = 47;
    pub const M: u16 = 50;
    pub const DOT: u16 = 52;
    pub const LEFTALT: u16 = 56;
    pub const SPACE: u16 = 57;
    pub const F1: u16 = 59;
    pub const F2: u16 = 60;
    pub const F3: u16 = 61;
    pub const F4: u16 = 62;
    pub const F5: u16 = 63;
    pub const F6: u16 = 64;
    pub const F7: u16 = 65;
    pub const F8: u16 = 66;
    pub const F9: u16 = 67;
    pub const F10: u16 = 68;
    pub const F11: u16 = 87;
    pub const F12: u16 = 88;
    pub const HOME: u16 = 102;
    pub const INSERT: u16 = 110;
    pub const DELETE: u16 = 111;
    pub const PAUSE: u16 = 119;

    /// Every key above: the device says it has these.
    pub const ALL: &[u16] = &[
        ESC, N1, BACKSPACE, R, U, P, S, LEFTCTRL, GRAVE, LEFTSHIFT, C, V, M, DOT, LEFTALT, SPACE, TAB, F1,
        F2, F3, F4, F5, F6, F7, F8, F9, F10, F11, F12, HOME, INSERT, DELETE, PAUSE,
    ];
}

const PATH: &str = "/dev/uinput";

/// Whether romforge can make its virtual keyboard here.
/// `ROMFORGE_UINPUT` names another path (empty: none), for tests.
pub fn ready() -> bool {
    #[cfg(target_os = "linux")]
    {
        // The unit tests say what a machine without one does, on any machine.
        let path = std::env::var("ROMFORGE_UINPUT")
            .unwrap_or_else(|_| if cfg!(test) { "" } else { PATH }.to_owned());
        !path.is_empty() && std::fs::OpenOptions::new().write(true).open(path).is_ok()
    }
    #[cfg(not(target_os = "linux"))]
    false
}

/// Make the keyboard now, off this thread, so it is there by the time a
/// hotkey needs it.
pub fn warm() {
    std::thread::spawn(|| {
        let _ = with(|_| Ok(()));
    });
}

/// Hold `keys` down, in order (modifiers first).
pub fn down(keys: &[u16]) -> std::io::Result<()> {
    with(|k| {
        for c in keys {
            k.key(*c, 1)?;
        }
        Ok(())
    })
}

/// Let `keys` go, in the reverse order.
pub fn up(keys: &[u16]) -> std::io::Result<()> {
    with(|k| {
        for c in keys.iter().rev() {
            k.key(*c, 0)?;
        }
        Ok(())
    })
}

/// How long a tapped key stays down: long enough for an emulator that
/// polls its keyboard once a frame (Dolphin, xemu) to see it.
const TAP: Duration = Duration::from_millis(60);

/// Press and let go of `keys`.
pub fn tap(keys: &[u16]) -> std::io::Result<()> {
    down(keys)?;
    std::thread::sleep(TAP);
    up(keys)
}

#[cfg(target_os = "linux")]
#[cfg_attr(test, allow(dead_code))]
mod imp {
    use std::fs::File;
    use std::io::Write;
    use std::os::fd::AsRawFd;

    const EV_SYN: u16 = 0;
    const EV_KEY: u16 = 1;
    const BUS_VIRTUAL: u16 = 0x06;
    // linux/uinput.h: _IO('U', 1), _IOW('U', 3, struct uinput_setup),
    // _IOW('U', 100, int), _IOW('U', 101, int).
    const UI_DEV_CREATE: libc::c_ulong = 0x5501;
    const UI_DEV_SETUP: libc::c_ulong = 0x405c_5503;
    const UI_SET_EVBIT: libc::c_ulong = 0x4004_5564;
    const UI_SET_KEYBIT: libc::c_ulong = 0x4004_5565;

    #[repr(C)]
    struct Setup {
        bustype: u16,
        vendor: u16,
        product: u16,
        version: u16,
        name: [u8; 80],
        ff_effects_max: u32,
    }

    #[repr(C)]
    struct Event {
        sec: libc::time_t,
        usec: libc::suseconds_t,
        kind: u16,
        code: u16,
        value: i32,
    }

    pub struct Keyboard(File);

    fn ioctl(f: &File, req: libc::c_ulong, arg: libc::c_ulong) -> std::io::Result<()> {
        // SAFETY: a uinput request on our own open descriptor; `arg` is an
        // int or a pointer to a live `Setup`, as the request says.
        let r = unsafe { libc::ioctl(f.as_raw_fd(), req as _, arg) };
        if r < 0 {
            return Err(std::io::Error::last_os_error());
        }
        Ok(())
    }

    impl Keyboard {
        pub fn new(path: &str) -> std::io::Result<Keyboard> {
            let f = std::fs::OpenOptions::new().write(true).open(path)?;
            ioctl(&f, UI_SET_EVBIT, EV_KEY as _)?;
            for k in super::key::ALL {
                ioctl(&f, UI_SET_KEYBIT, *k as _)?;
            }
            let mut name = [0u8; 80];
            let n = b"romforge hotkeys";
            name[..n.len()].copy_from_slice(n);
            let setup = Setup {
                bustype: BUS_VIRTUAL,
                vendor: 0,
                product: 0,
                version: 1,
                name,
                ff_effects_max: 0,
            };
            ioctl(&f, UI_DEV_SETUP, &setup as *const Setup as _)?;
            ioctl(&f, UI_DEV_CREATE, 0)?;
            Ok(Keyboard(f))
        }

        fn event(&mut self, kind: u16, code: u16, value: i32) -> std::io::Result<()> {
            let e = Event {
                sec: 0,
                usec: 0,
                kind,
                code,
                value,
            };
            // SAFETY: `Event` is `repr(C)` plain data, read as its bytes.
            let bytes = unsafe {
                std::slice::from_raw_parts(&e as *const Event as *const u8, std::mem::size_of::<Event>())
            };
            self.0.write_all(bytes)
        }

        /// One key down (1) or up (0), then a report.
        pub fn key(&mut self, code: u16, value: i32) -> std::io::Result<()> {
            self.event(EV_KEY, code, value)?;
            self.event(EV_SYN, 0, 0)
        }
    }
}

#[cfg(not(target_os = "linux"))]
#[cfg_attr(test, allow(dead_code))]
mod imp {
    pub struct Keyboard;
    impl Keyboard {
        pub fn new(_: &str) -> std::io::Result<Keyboard> {
            Err(std::io::ErrorKind::Unsupported.into())
        }
        pub fn key(&mut self, _: u16, _: i32) -> std::io::Result<()> {
            Ok(())
        }
    }
}

use std::sync::Mutex;

/// The keyboard, once made (kept while romforge runs).
static KEYBOARD: Mutex<Option<imp::Keyboard>> = Mutex::new(None);

/// How long the desktop takes to see a new device before its keys count.
const SETTLE: Duration = Duration::from_millis(400);

#[cfg(not(test))]
fn with(f: impl FnOnce(&mut imp::Keyboard) -> std::io::Result<()>) -> std::io::Result<()> {
    let mut slot = KEYBOARD.lock().unwrap_or_else(|e| e.into_inner());
    if slot.is_none() {
        let path = std::env::var("ROMFORGE_UINPUT").unwrap_or_else(|_| PATH.to_owned());
        *slot = Some(imp::Keyboard::new(&path)?);
        std::thread::sleep(SETTLE);
    }
    match slot.as_mut() {
        Some(k) => f(k),
        None => Ok(()),
    }
}

/// In tests, the keys go to [`PRESSED`] instead of a device.
#[cfg(test)]
fn with(f: impl FnOnce(&mut Recorder) -> std::io::Result<()>) -> std::io::Result<()> {
    let _ = (&KEYBOARD, SETTLE);
    f(&mut Recorder)
}

/// Every key event in tests: (code, 1 down / 0 up).
#[cfg(test)]
pub static PRESSED: Mutex<Vec<(u16, i32)>> = Mutex::new(Vec::new());

#[cfg(test)]
pub struct Recorder;

#[cfg(test)]
impl Recorder {
    fn key(&mut self, code: u16, value: i32) -> std::io::Result<()> {
        PRESSED
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push((code, value));
        Ok(())
    }
}
