//! A running emulator romforge sends commands to: RetroArch's command
//! port, or the virtual keyboard pressing the emulator's own keys.

use std::net::UdpSocket;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::keys::{self, Press};
use super::{Channel, uinput};
use crate::hotkeys::{Action, HOTKEYS, PadButton};

/// How long MAME takes to ask for a state's slot.
const THEN: Duration = Duration::from_millis(150);

/// A running emulator romforge sends commands to. Dropping it (the game
/// ended) stops any held command still being sent.
#[derive(Debug)]
pub struct Remote {
    channel: Channel,
    held: Arc<Held>,
    /// The emulator's family, for its keys ([`Channel::Keys`]).
    family: String,
    /// Keys held down or toggled on, by action, for [`Remote::stop`].
    pressed: Mutex<Vec<(Action, Press)>>,
    /// The action waiting for a menu to close ([`Remote::back_pressed`]).
    waiting: Mutex<Option<Action>>,
}

/// Fast forward and rewind while held: set while their chord is down.
#[derive(Debug, Default)]
struct Held {
    fast: AtomicBool,
    rewind: AtomicBool,
}

/// How long Flycast takes to be back in the game once its menu is closed.
const MENU_CLOSED: Duration = Duration::from_millis(250);

/// How often a held command is sent again (more than once a frame).
const REPEAT: Duration = Duration::from_millis(10);

impl Remote {
    /// `emulator`: its settings name (or `retroarch:<core>`).
    pub fn new(channel: Channel, emulator: &str) -> Self {
        Remote {
            channel,
            held: Arc::default(),
            family: super::family(emulator).to_owned(),
            pressed: Mutex::default(),
            waiting: Mutex::default(),
        }
    }

    /// `a`'s chord was pressed: where its Back button opened the
    /// emulator's menu ([`Channel::Keys`]), close that menu, or `a`'s key
    /// would go to it. Whether to go on: not when the chord was let go
    /// meanwhile, or fast forward would be left on.
    pub fn back_pressed(&self, a: Action) -> bool {
        let waiting = || self.waiting.lock().unwrap_or_else(|e| e.into_inner());
        let back = HOTKEYS
            .iter()
            .any(|h| h.action == a && h.chord.contains(&PadButton::Back));
        if self.channel == (Channel::Keys { back_menu: true })
            && back
            && let Some(Press::Tap(menu)) = keys::press(&self.family, Action::Menu)
        {
            *waiting() = Some(a);
            let _ = uinput::tap(menu);
            std::thread::sleep(MENU_CLOSED);
            return waiting().take() == Some(a);
        }
        true
    }

    /// Start `a` (a held one until [`Remote::stop`]).
    pub fn start(&self, a: Action) -> std::io::Result<()> {
        let port = match self.channel {
            Channel::RetroArch { port } => port,
            Channel::Keys { .. } => return self.press(a),
        };
        let (pick, command): (fn(&Held) -> &AtomicBool, _) = match a {
            Action::Quit => {
                // Twice, a moment apart: RetroArch asks to confirm a quit
                // and counts one command per frame.
                send(port, "QUIT")?;
                std::thread::sleep(Duration::from_millis(100));
                return send(port, "QUIT");
            }
            Action::SaveState => return send(port, "SAVE_STATE"),
            Action::LoadState => return send(port, "LOAD_STATE"),
            Action::Menu => return send(port, "MENU_TOGGLE"),
            Action::Pause => return send(port, "PAUSE_TOGGLE"),
            Action::Reset => return send(port, "RESET"),
            Action::Screenshot => return send(port, "SCREENSHOT"),
            Action::Mute => return send(port, "MUTE"),
            Action::FastForward => (|h| &h.fast, "FAST_FORWARD_HOLD"),
            Action::Rewind => (|h| &h.rewind, "REWIND"),
        };
        if pick(&self.held).swap(true, Ordering::SeqCst) {
            return Ok(());
        }
        let held = Arc::downgrade(&self.held);
        std::thread::spawn(move || {
            while let Some(h) = held.upgrade() {
                if !pick(&h).load(Ordering::SeqCst) || send(port, command).is_err() {
                    pick(&h).store(false, Ordering::SeqCst);
                    break;
                }
                drop(h);
                std::thread::sleep(REPEAT);
            }
        });
        Ok(())
    }

    /// `a`'s keys pressed on the virtual keyboard.
    fn press(&self, a: Action) -> std::io::Result<()> {
        let Some(p) = keys::press(&self.family, a) else {
            return Ok(());
        };
        let mut pressed = self.pressed.lock().unwrap_or_else(|e| e.into_inner());
        if pressed.iter().any(|(x, _)| *x == a) {
            return Ok(());
        }
        match p {
            Press::Tap(k) => uinput::tap(k),
            Press::Then(first, then) => {
                uinput::tap(first)?;
                std::thread::sleep(THEN);
                uinput::tap(then)
            }
            Press::Hold(k) => {
                pressed.push((a, p));
                uinput::down(k)
            }
            Press::Toggle(k) => {
                pressed.push((a, p));
                uinput::tap(k)
            }
        }
    }

    /// A held action's chord was let go.
    pub fn stop(&self, a: Action) {
        if matches!(self.channel, Channel::Keys { .. }) {
            let mut waiting = self.waiting.lock().unwrap_or_else(|e| e.into_inner());
            if *waiting == Some(a) {
                *waiting = None;
            }
            drop(waiting);
            let mut pressed = self.pressed.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(i) = pressed.iter().position(|(x, _)| *x == a) {
                let _ = match pressed.remove(i).1 {
                    Press::Hold(k) => uinput::up(k),
                    Press::Toggle(k) => uinput::tap(k),
                    _ => Ok(()),
                };
            }
            return;
        }
        match a {
            Action::FastForward => self.held.fast.store(false, Ordering::SeqCst),
            Action::Rewind => self.held.rewind.store(false, Ordering::SeqCst),
            _ => {}
        }
    }
}

fn send(port: u16, command: &str) -> std::io::Result<()> {
    let s = UdpSocket::bind(("127.0.0.1", 0))?;
    s.send_to(command.as_bytes(), ("127.0.0.1", port))?;
    Ok(())
}

impl Drop for Remote {
    /// The game ended: no key is left down.
    fn drop(&mut self) {
        let pressed = std::mem::take(self.pressed.get_mut().unwrap_or_else(|e| e.into_inner()));
        for (_, p) in pressed {
            if let Press::Hold(k) = p {
                let _ = uinput::up(k);
            }
        }
    }
}
