use super::Settings;
use crate::{
    config::{Button, Mode},
    usb,
};
use evdev::{AttributeSet, Device, EventType, InputEvent, KeyCode, uinput::VirtualDevice};
use nix::poll::{PollFd, PollFlags, poll};
use std::{
    fs, io,
    os::fd::AsFd,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

fn key(button: Button) -> KeyCode {
    match button {
        Button::Left => KeyCode::BTN_LEFT,
        Button::Middle => KeyCode::BTN_MIDDLE,
        Button::Right => KeyCode::BTN_RIGHT,
        Button::Forward => KeyCode::BTN_EXTRA,
        Button::Backward => KeyCode::BTN_SIDE,
    }
}

// One event loop handles forwarding and timed clicks. No sleep between a press
// and its release: pointer movement and the stop trigger must stay responsive.
#[derive(Default)]
struct Clicks {
    repeat: bool,
    queued: usize,
    down: bool,
    next: Option<Instant>,
}

impl Clicks {
    fn trigger(&mut self, mode: Mode, value: i32, now: Instant) {
        match (mode, value) {
            (Mode::Double, 1) => self.queued += 2,
            (Mode::Hold, 1) => self.repeat = true,
            (Mode::Hold, 0) => self.repeat = false,
            (Mode::Toggle, 1) => self.repeat = !self.repeat,
            _ => return,
        }
        if self.next.is_none() && (self.repeat || self.queued > 0) {
            self.next = Some(now);
        }
    }

    fn tick(&mut self, cfg: Settings, now: Instant) -> Option<InputEvent> {
        if self.next? > now {
            return None;
        }
        if !self.down && !self.repeat && self.queued == 0 {
            self.next = None;
            return None;
        }
        self.down = !self.down;
        let delay = if cfg.mode == Mode::Double {
            if self.down {
                self.queued -= 1;
            }
            Duration::from_micros(cfg.delay as u64 * 500)
        } else {
            let hold = Duration::from_millis(10);
            if self.down {
                hold
            } else {
                Duration::from_secs_f64(1.0 / cfg.cps as f64) - hold
            }
        };
        self.next = (self.down || self.repeat || self.queued != 0).then_some(now + delay);
        Some(click(cfg.target, self.down))
    }
}

fn click(button: Button, down: bool) -> InputEvent {
    InputEvent::new(EventType::KEY.0, key(button).0, i32::from(down))
}

// Keep physical presses separate from generated clicks. Rebinding a held button
// must still forward its release, and generated clicks must not end a drag.
#[derive(Default)]
struct Buttons {
    cfg: Settings,
    held: AttributeSet<KeyCode>,
    clicks: Clicks,
}

impl Buttons {
    fn configure(&mut self, cfg: Settings) -> Option<InputEvent> {
        let old = std::mem::replace(&mut self.cfg, cfg);
        if (old.mode, old.trigger, old.target) == (cfg.mode, cfg.trigger, cfg.target) {
            return None;
        }
        let release = self.clicks.down && !self.held.contains(key(old.target));
        self.clicks = Clicks::default();
        release.then(|| click(old.target, false))
    }

    fn forward(&mut self, ev: InputEvent) -> bool {
        let code = KeyCode(ev.code());
        if ev.value() == 1 && code != key(self.cfg.trigger) {
            self.held.insert(code);
        } else if !self.held.contains(code) {
            if code == key(self.cfg.trigger) {
                self.clicks
                    .trigger(self.cfg.mode, ev.value(), Instant::now());
            }
            return false;
        } else if ev.value() == 0 {
            self.held.remove(code);
        }
        !(self.clicks.down && code == key(self.cfg.target))
    }

    fn tick(&mut self, now: Instant) -> Option<InputEvent> {
        self.clicks
            .tick(self.cfg, now)
            .filter(|_| !self.held.contains(key(self.cfg.target)))
    }
}

fn find_mouse() -> io::Result<Device> {
    let mut denied = false;
    for entry in fs::read_dir("/dev/input")?.flatten() {
        if !entry.file_name().as_encoded_bytes().starts_with(b"event") {
            continue;
        }
        let dev = match Device::open(entry.path()) {
            Ok(dev) => dev,
            Err(e) => {
                denied |= e.kind() == io::ErrorKind::PermissionDenied;
                continue;
            }
        };
        let id = dev.input_id();
        if (id.vendor(), id.product()) == (usb::VENDOR, usb::PRODUCT)
            && dev
                .supported_keys()
                .is_some_and(|keys| keys.contains(KeyCode::BTN_LEFT))
        {
            return Ok(dev);
        }
    }
    Err(io::Error::other(if denied {
        "Check permissions for /dev/input/event* and 99-fantech-x9.rules"
    } else {
        "Fantech X9 mouse not found"
    }))
}

pub(super) struct Engine {
    input: Device,
    output: VirtualDevice,
    buttons: Buttons,
}

impl Engine {
    pub(super) fn open(cfg: Settings) -> io::Result<Self> {
        let mut input = find_mouse()?;
        input.set_nonblocking(true)?;
        let mut builder = VirtualDevice::builder()
            .map_err(|e| io::Error::other(format!("/dev/uinput: {e}")))?
            .name("Fantech X9 Thor (Fire Key)")
            .with_keys(input.supported_keys().unwrap())?
            .with_relative_axes(
                input
                    .supported_relative_axes()
                    .ok_or_else(|| io::Error::other("Mouse has no relative axes"))?,
            )?;
        if let Some(msc) = input.misc_properties() {
            builder = builder.with_msc(msc)?;
        }
        let output = builder.build()?;
        input.grab()?;
        Ok(Self {
            input,
            output,
            buttons: Buttons {
                cfg,
                ..Buttons::default()
            },
        })
    }

    pub(super) fn process(
        &mut self,
        cfg: Settings,
        until: Instant,
        quit: &AtomicBool,
    ) -> io::Result<()> {
        if let Some(release) = self.buttons.configure(cfg) {
            self.output.emit(&[release])?;
        }
        let mut frame = Vec::new();
        while !quit.load(Ordering::Relaxed) && Instant::now() < until {
            let now = Instant::now();
            if let Some(event) = self.buttons.tick(now) {
                self.output.emit(&[event])?;
            }
            let wake = self.buttons.clicks.next.unwrap_or(until).min(until);
            let timeout = wake
                .saturating_duration_since(now)
                .as_micros()
                .div_ceil(1000)
                .min(100) as u16;
            let mut fds = [PollFd::new(self.input.as_fd(), PollFlags::POLLIN)];
            match poll(&mut fds, timeout) {
                Ok(0) | Err(nix::errno::Errno::EINTR) => continue,
                Err(err) => return Err(err.into()),
                Ok(_) => (),
            }
            let events = match self.input.fetch_events() {
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => continue,
                other => other?,
            };
            for ev in events {
                if ev.event_type() == EventType::SYNCHRONIZATION {
                    // VirtualDevice::emit supplies the SYN_REPORT itself.
                    if !frame.is_empty() {
                        self.output.emit(&frame)?;
                        frame.clear();
                    }
                } else if ev.event_type() != EventType::KEY || self.buttons.forward(ev) {
                    frame.push(ev);
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rebinding_does_not_leave_buttons_down() {
        let mut buttons = Buttons::default();
        assert!(buttons.forward(click(Button::Right, true)));
        assert!(!buttons.forward(click(Button::Forward, true)));
        let now = Instant::now();
        assert_eq!(buttons.tick(now).unwrap().value(), 1);
        let release = buttons
            .configure(Settings {
                trigger: Button::Right,
                target: Button::Middle,
                ..Settings::default()
            })
            .unwrap();
        assert_eq!((release.code(), release.value()), (KeyCode::BTN_LEFT.0, 0));
        assert!(buttons.forward(click(Button::Right, false)));
        assert!(!buttons.forward(click(Button::Forward, false)));
        assert!(buttons.tick(now + Duration::from_secs(1)).is_none());
    }

    #[test]
    fn generated_clicks_preserve_a_physical_drag() {
        let mut buttons = Buttons::default();
        assert!(buttons.forward(click(Button::Left, true)));
        assert!(!buttons.forward(click(Button::Forward, true)));
        let now = Instant::now();
        for ms in [0, 10, 20, 30] {
            assert!(buttons.tick(now + Duration::from_millis(ms)).is_none());
        }
        assert!(buttons.forward(click(Button::Left, false)));
    }

    #[test]
    fn double_click_sequence() {
        let mut clicks = Clicks::default();
        let now = Instant::now();
        clicks.trigger(Mode::Double, 1, now);
        clicks.trigger(Mode::Double, 0, now);
        let events: Vec<_> = (0..=50)
            .filter_map(|ms| {
                clicks
                    .tick(Settings::default(), now + Duration::from_millis(ms))
                    .map(|e| (ms, e.value()))
            })
            .collect();
        assert_eq!(events, [(0, 1), (10, 0), (20, 1), (30, 0)]);
    }

    #[test]
    fn auto_releases_and_stops() {
        for mode in [Mode::Hold, Mode::Toggle] {
            let cfg = Settings {
                mode,
                ..Settings::default()
            };
            let mut clicks = Clicks::default();
            let now = Instant::now();
            clicks.trigger(mode, 1, now);
            assert_eq!(clicks.tick(cfg, now).unwrap().value(), 1);
            assert_eq!(
                clicks
                    .tick(cfg, now + Duration::from_millis(10))
                    .unwrap()
                    .value(),
                0
            );
            let again = now + Duration::from_millis(100);
            assert_eq!(clicks.tick(cfg, again).unwrap().value(), 1);
            clicks.trigger(mode, 0, again);
            if mode == Mode::Toggle {
                assert!(clicks.repeat);
                clicks.trigger(mode, 1, again);
            }
            assert_eq!(
                clicks
                    .tick(cfg, again + Duration::from_millis(10))
                    .unwrap()
                    .value(),
                0
            );
            assert!(clicks.next.is_none());
        }
    }
}
