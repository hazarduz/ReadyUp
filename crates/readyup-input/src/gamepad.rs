use std::time::Duration;

use tokio::sync::mpsc::UnboundedReceiver;

use readyup_core::NavigationCommand;

/// Tuning knobs for stick/d-pad "key repeat" behavior: holding a direction
/// fires once immediately, waits `initial_repeat_delay`, then repeats every
/// `repeat_rate` — the same feel as a keyboard's key repeat.
#[derive(Debug, Clone, Copy)]
pub struct GamepadConfig {
    pub deadzone: f32,
    pub poll_interval: Duration,
    pub initial_repeat_delay: Duration,
    pub repeat_rate: Duration,
}

impl Default for GamepadConfig {
    fn default() -> Self {
        Self {
            deadzone: 0.2,
            // ~8ms tick, matched to typical 120Hz+ vsync per the original
            // architecture notes, so the UI never perceives input lag.
            poll_interval: Duration::from_millis(8),
            initial_repeat_delay: Duration::from_millis(350),
            repeat_rate: Duration::from_millis(110),
        }
    }
}

/// Spawns a dedicated OS thread that polls every connected gamepad and
/// emits semantic `NavigationCommand`s on the returned channel. Returns
/// `None` if no gamepad backend is available (always the case on
/// non-Windows targets, since `gilrs`'s Linux backend needs system
/// `libudev` the Windows build doesn't; also returned if initialization
/// fails, e.g. a headless CI runner) — callers should treat that as "no
/// controller support this run", not a hard error.
#[cfg(windows)]
pub fn spawn(config: GamepadConfig) -> Option<UnboundedReceiver<NavigationCommand>> {
    windows_impl::spawn(config)
}

#[cfg(not(windows))]
pub fn spawn(_config: GamepadConfig) -> Option<UnboundedReceiver<NavigationCommand>> {
    tracing::info!("gamepad support is only implemented on Windows");
    None
}

#[cfg(windows)]
mod windows_impl {
    use std::time::Instant;

    use gilrs::{Axis, Button, Gilrs};
    use tokio::sync::mpsc::unbounded_channel;

    use super::*;

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Direction {
        Up,
        Down,
        Left,
        Right,
    }

    impl Direction {
        fn to_command(self) -> NavigationCommand {
            match self {
                Direction::Up => NavigationCommand::Up,
                Direction::Down => NavigationCommand::Down,
                Direction::Left => NavigationCommand::Left,
                Direction::Right => NavigationCommand::Right,
            }
        }
    }

    fn discrete_command_for(button: Button) -> Option<NavigationCommand> {
        match button {
            Button::South => Some(NavigationCommand::Accept),
            Button::East => Some(NavigationCommand::Back),
            Button::North => Some(NavigationCommand::OpenOptions),
            Button::Start => Some(NavigationCommand::Menu),
            _ => None,
        }
    }

    fn active_direction(gamepad: &gilrs::Gamepad, deadzone: f32) -> Option<Direction> {
        if gamepad.is_pressed(Button::DPadUp) {
            return Some(Direction::Up);
        }
        if gamepad.is_pressed(Button::DPadDown) {
            return Some(Direction::Down);
        }
        if gamepad.is_pressed(Button::DPadLeft) {
            return Some(Direction::Left);
        }
        if gamepad.is_pressed(Button::DPadRight) {
            return Some(Direction::Right);
        }

        let x = gamepad.value(Axis::LeftStickX);
        let y = gamepad.value(Axis::LeftStickY);
        if x.abs() < deadzone && y.abs() < deadzone {
            return None;
        }
        if x.abs() > y.abs() {
            Some(if x > 0.0 {
                Direction::Right
            } else {
                Direction::Left
            })
        } else {
            Some(if y > 0.0 {
                Direction::Up
            } else {
                Direction::Down
            })
        }
    }

    pub fn spawn(config: GamepadConfig) -> Option<UnboundedReceiver<NavigationCommand>> {
        let gilrs = match Gilrs::new() {
            Ok(g) => g,
            Err(e) => {
                tracing::warn!(error = %e, "gamepad backend unavailable; controller input disabled");
                return None;
            }
        };

        let (tx, rx) = unbounded_channel();
        std::thread::Builder::new()
            .name("readyup-gamepad".into())
            .spawn(move || run_loop(gilrs, config, tx))
            .expect("failed to spawn gamepad polling thread");
        Some(rx)
    }

    fn run_loop(
        mut gilrs: Gilrs,
        config: GamepadConfig,
        tx: tokio::sync::mpsc::UnboundedSender<NavigationCommand>,
    ) {
        let mut current_direction: Option<Direction> = None;
        let mut direction_since: Option<Instant> = None;
        let mut last_repeat_fire: Option<Instant> = None;

        loop {
            while let Some(event) = gilrs.next_event() {
                if let gilrs::EventType::ButtonPressed(button, _) = event.event {
                    if let Some(command) = discrete_command_for(button) {
                        if tx.send(command).is_err() {
                            return; // receiver dropped; app is shutting down
                        }
                    }
                }
            }

            let direction = gilrs
                .gamepads()
                .next()
                .and_then(|(_, gamepad)| active_direction(&gamepad, config.deadzone));

            match direction {
                Some(d) if current_direction == Some(d) => {
                    let due = match last_repeat_fire {
                        None => direction_since
                            .map(|since| since.elapsed() >= config.initial_repeat_delay)
                            .unwrap_or(false),
                        Some(last) => last.elapsed() >= config.repeat_rate,
                    };
                    if due {
                        if tx.send(d.to_command()).is_err() {
                            return;
                        }
                        last_repeat_fire = Some(Instant::now());
                    }
                }
                Some(d) => {
                    if tx.send(d.to_command()).is_err() {
                        return;
                    }
                    current_direction = Some(d);
                    direction_since = Some(Instant::now());
                    last_repeat_fire = None;
                }
                None => {
                    current_direction = None;
                    direction_since = None;
                    last_repeat_fire = None;
                }
            }

            std::thread::sleep(config.poll_interval);
        }
    }
}
