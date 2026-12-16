//! `readyup-input` — gamepad polling and translation into semantic
//! `NavigationCommand`s. Cross-platform via `gilrs` (which covers XInput,
//! DirectInput, and Bluetooth/DS4-style pads uniformly, unlike a
//! hand-rolled XInput-only wrapper).

pub mod gamepad;

pub use gamepad::{spawn, GamepadConfig};
