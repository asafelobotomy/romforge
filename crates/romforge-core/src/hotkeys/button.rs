//! A pad's buttons, as the hotkeys name them.

/// A pad button, by SDL GameController's names (South is A on an Xbox pad,
/// Cross on a PlayStation one; Back is Select).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PadButton {
    South,
    East,
    North,
    West,
    Back,
    Start,
    LeftShoulder,
    RightShoulder,
    LeftTrigger,
    RightTrigger,
    LeftStick,
    RightStick,
    DPadUp,
    DPadDown,
    DPadLeft,
    DPadRight,
}

impl PadButton {
    /// A gilrs button (by its `Debug` name) as SDL names it: gilrs calls
    /// the shoulders `LeftTrigger`/`RightTrigger` and the triggers
    /// `LeftTrigger2`/`RightTrigger2`. The guide button (`Mode`) is left
    /// to Steam and the system.
    pub fn from_gilrs(name: &str) -> Option<PadButton> {
        use PadButton::*;
        Some(match name {
            "South" => South,
            "East" => East,
            "North" => North,
            "West" => West,
            "Select" => Back,
            "Start" => Start,
            "LeftTrigger" => LeftShoulder,
            "RightTrigger" => RightShoulder,
            "LeftTrigger2" => LeftTrigger,
            "RightTrigger2" => RightTrigger,
            "LeftThumb" => LeftStick,
            "RightThumb" => RightStick,
            "DPadUp" => DPadUp,
            "DPadDown" => DPadDown,
            "DPadLeft" => DPadLeft,
            "DPadRight" => DPadRight,
            _ => return None,
        })
    }

    /// How the Hotkeys tab shows it.
    pub fn label(self) -> &'static str {
        use PadButton::*;
        match self {
            South => "A",
            East => "B",
            North => "Y",
            West => "X",
            Back => "Select",
            Start => "Start",
            LeftShoulder => "L1",
            RightShoulder => "R1",
            LeftTrigger => "L2",
            RightTrigger => "R2",
            LeftStick => "L3",
            RightStick => "R3",
            DPadUp => "Up",
            DPadDown => "Down",
            DPadLeft => "Left",
            DPadRight => "Right",
        }
    }
}
