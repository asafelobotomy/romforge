//! The pads themselves, through gilrs (evdev on Linux, SDL's controller
//! database for the button layout, hotplug).

use std::sync::mpsc;
use std::time::{Duration, Instant};

use gilrs::{Axis, EventType, Gilrs};

use super::{Directions, PadEvent, PadId, STEAM_PAD, Scroll, Twins, action_of, parse_ignore, usable};
use crate::Error;
use crate::hotkeys::PadButton;

/// How often time is passed on while a pad is in use, for repeats and holds.
const IN_USE: Duration = Duration::from_millis(30);
/// The same when no pad is touched: what a pad does still arrives at once.
const AT_REST: Duration = Duration::from_secs(1);
/// How long after a pad's last event it still counts as in use.
const LINGER: Duration = Duration::from_secs(2);

/// How long to wait for the next event before passing time on.
fn wait(held: bool, last: Option<Duration>) -> Duration {
    if held || last.is_some_and(|ago| ago < LINGER) {
        IN_USE
    } else {
        AT_REST
    }
}

/// Listen to the pads on a thread of its own, calling `on` with what they
/// do. An error when they can't be read at all (no udev, no access to
/// `/dev/input`).
pub fn listen(mut on: impl FnMut(PadEvent) + Send + 'static) -> Result<(), Error> {
    let (ready, started) = mpsc::channel();
    std::thread::Builder::new()
        .name("romforge-pads".into())
        .spawn(move || {
            let mut g = match Gilrs::new() {
                Ok(g) => {
                    let _ = ready.send(Ok(()));
                    g
                }
                Err(e) => {
                    let _ = ready.send(Err(e.to_string()));
                    return;
                }
            };
            // Steam sets these for the games it starts; honour them too.
            let ignore: Vec<(u16, u16)> = ["SDL_GAMECONTROLLER_IGNORE_DEVICES", "SDL_GAMEPAD_IGNORE_DEVICES"]
                .iter()
                .filter_map(|v| std::env::var(v).ok())
                .flat_map(|v| parse_ignore(&v))
                .collect();
            let from_steam = crate::host::steam_app_id().is_some();
            let mut twins = Twins::default();
            let mut scroll = Scroll::default();
            let mut dirs = Directions::default();
            // Each pad's right stick (by its id).
            let mut right: std::collections::HashMap<usize, (f32, f32)> = Default::default();
            // The buttons down on each pad, and when a pad last did anything.
            let mut down: std::collections::HashSet<(usize, gilrs::Button)> = Default::default();
            let mut last: Option<Instant> = None;
            loop {
                let held = dirs.held() || !down.is_empty();
                if let Some(ev) = g.next_event_blocking(Some(wait(held, last.map(|t| t.elapsed())))) {
                    let pads: Vec<PadId> = g
                        .gamepads()
                        .map(|(id, p)| PadId {
                            id: id.into(),
                            vendor: p.vendor_id(),
                            product: p.product_id(),
                        })
                        .collect();
                    let id: usize = ev.id.into();
                    let name = g.gamepad(ev.id).name().to_owned();
                    let listened = usable(&pads, &ignore, from_steam).contains(&id);
                    let now = Instant::now();
                    last = Some(now);
                    let steam = pads
                        .iter()
                        .any(|p| p.id == id && p.vendor.zip(p.product) == Some(STEAM_PAD));
                    // A stick near its middle is noise, not the pad in use.
                    let speaks = match ev.event {
                        EventType::ButtonPressed(..) => true,
                        EventType::AxisChanged(_, v, _) => v.abs() > 0.25,
                        _ => false,
                    };
                    let listened = listened && (!speaks || twins.hear(steam, now));
                    match ev.event {
                        EventType::Connected if listened => on(PadEvent::Connected { name }),
                        EventType::Disconnected => {
                            right.remove(&id);
                            down.retain(|(pad, _)| *pad != id);
                            // Pulled out mid-scroll: the page stops.
                            if let Some(e) = scroll.stick(0.0, 0.0) {
                                on(e);
                            }
                            on(PadEvent::Disconnected { name, pad: id })
                        }
                        _ if !listened => {}
                        EventType::ButtonPressed(b, _) => {
                            down.insert((id, b));
                            if let Some(button) = PadButton::from_gilrs(&format!("{b:?}")) {
                                on(PadEvent::Button {
                                    pad: id,
                                    button,
                                    down: true,
                                });
                            }
                            if let Some(a) = action_of(&format!("{b:?}")) {
                                let a = if Directions::is_direction(a) {
                                    dirs.press(a, now)
                                } else {
                                    a
                                };
                                on(PadEvent::Action { action: a });
                            }
                        }
                        EventType::ButtonReleased(b, _) => {
                            down.remove(&(id, b));
                            if let Some(button) = PadButton::from_gilrs(&format!("{b:?}")) {
                                on(PadEvent::Button {
                                    pad: id,
                                    button,
                                    down: false,
                                });
                            }
                            if let Some(a) =
                                action_of(&format!("{b:?}")).filter(|a| Directions::is_direction(*a))
                            {
                                dirs.release(a);
                            }
                        }
                        EventType::AxisChanged(axis @ (Axis::LeftStickX | Axis::LeftStickY), v, _) => {
                            if let Some(a) = dirs.stick(axis == Axis::LeftStickX, v, now) {
                                on(PadEvent::Action { action: a });
                            }
                        }
                        EventType::AxisChanged(axis @ (Axis::RightStickX | Axis::RightStickY), v, _) => {
                            let right = right.entry(id).or_default();
                            if axis == Axis::RightStickX {
                                right.0 = v;
                            } else {
                                right.1 = v;
                            }
                            on(PadEvent::Stick {
                                pad: id,
                                x: right.0,
                                y: right.1,
                            });
                            if let Some(e) = scroll.stick(right.0, right.1) {
                                on(e);
                            }
                        }
                        _ => {}
                    }
                }
                if let Some(a) = dirs.tick(Instant::now()) {
                    on(PadEvent::Action { action: a });
                }
                on(PadEvent::Tick);
            }
        })?;
    match started.recv() {
        Ok(Ok(())) => Ok(()),
        Ok(Err(e)) => Err(Error::Launch(format!("game pads can't be read: {e}"))),
        Err(_) => Err(Error::Launch("game pads: the listener stopped".into())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_passes_quickly_only_while_a_pad_is_in_use() {
        assert_eq!(wait(false, None), AT_REST);
        assert_eq!(wait(false, Some(Duration::from_millis(100))), IN_USE);
        assert_eq!(wait(false, Some(LINGER)), AT_REST);
        assert_eq!(wait(true, Some(LINGER * 10)), IN_USE);
    }
}
