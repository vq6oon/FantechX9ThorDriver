//! Fire Key runs in a separate process. Only an enabled configuration grabs input.
mod engine;

use crate::config::{Button, Mode, atomic_write, config_home, read_ini};
use nix::{
    sys::signal::{Signal, kill},
    unistd::Pid,
};
use std::{
    env,
    fs::{self, File, OpenOptions},
    io,
    os::unix::process::CommandExt,
    path::{Path, PathBuf},
    process::{self, Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    pub enabled: bool,
    pub mode: Mode,
    pub trigger: Button,
    pub target: Button,
    pub cps: u8,
    pub delay: u8,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: false,
            mode: Mode::Double,
            trigger: Button::Forward,
            target: Button::Left,
            cps: 10,
            delay: 20,
        }
    }
}

fn dir() -> PathBuf {
    config_home().join("fantech-x9")
}

impl Settings {
    fn load_at(path: &Path) -> Self {
        let Ok(ini) = read_ini(path) else {
            return Self::default();
        };
        let get = |key| ini.get("Fire_Key", key);
        let number = |key, default, min, max| {
            ini.getint("Fire_Key", key)
                .ok()
                .flatten()
                .unwrap_or(default)
                .clamp(min, max) as u8
        };
        let defaults = Self::default();
        Self {
            enabled: ini
                .getboolcoerce("Fire_Key", "enabled")
                .ok()
                .flatten()
                .unwrap_or(false),
            mode: get("mode")
                .as_deref()
                .and_then(Mode::parse)
                .unwrap_or(defaults.mode),
            trigger: get("trigger")
                .as_deref()
                .and_then(Button::parse)
                .unwrap_or(defaults.trigger),
            target: get("target")
                .as_deref()
                .and_then(Button::parse)
                .unwrap_or(defaults.target),
            cps: number("cps", 10, 1, 50),
            delay: number("double_delay_ms", 20, 5, 100),
        }
    }

    pub fn current() -> Self {
        let mut cfg = Self::load_at(&dir().join("fire_key.conf"));
        cfg.enabled &= daemon_pid().is_some();
        cfg
    }

    fn save_at(&self, path: &Path) -> io::Result<()> {
        atomic_write(
            path,
            &format!(
                "[Fire_Key]\nenabled = {}\nmode = {}\ntrigger = {}\ntarget = {}\ncps = {}\ndouble_delay_ms = {}\n\n",
                self.enabled as u8, self.mode, self.trigger, self.target, self.cps, self.delay
            ),
        )
    }

    pub fn apply(&self) -> io::Result<()> {
        let root = dir();
        fs::create_dir_all(&root)?;
        let saved = self.save_at(&root.join("fire_key.conf"));
        if !self.enabled {
            // Always try to release the device, even if the disk is full.
            return saved.and(stop());
        }
        saved?;
        if daemon_pid().is_some() {
            return Ok(());
        }
        let _ = fs::remove_file(root.join("fire_key.status"));
        let log = OpenOptions::new()
            .create(true)
            .append(true)
            .open(root.join("fire_key.log"))?;
        let mut child = Command::new(env::current_exe()?)
            .arg("--daemon")
            .process_group(0)
            .stdin(Stdio::null())
            .stdout(log.try_clone()?)
            .stderr(log)
            .spawn()?;
        thread::spawn(move || {
            let _ = child.wait();
        });
        Ok(())
    }
}

fn daemon_pid() -> Option<Pid> {
    let pid: i32 = fs::read_to_string(dir().join("fire_key.pid"))
        .ok()?
        .trim()
        .parse()
        .ok()?;
    if pid <= 1 {
        return None;
    }
    // Do not signal a process that inherited the PID of an old daemon.
    let data = fs::read(format!("/proc/{pid}/cmdline")).ok()?;
    let args: Vec<_> = data.strip_suffix(&[0])?.split(|b| *b == 0).collect();
    let matches = match args.as_slice() {
        [exe, b"--daemon"] => exe.rsplit(|&c| c == b'/').next() == Some(b"fantech-x9".as_slice()),
        [_, script, b"--daemon"] => script.ends_with(b"/fire_key.py") || *script == b"fire_key.py",
        _ => false,
    };
    matches.then(|| Pid::from_raw(pid))
}

pub fn error() -> Option<String> {
    if daemon_pid().is_none() {
        return Some(format!(
            "Service stopped. Check {}",
            dir().join("fire_key.log").display()
        ));
    }
    let status = fs::read_to_string(dir().join("fire_key.status")).ok()?;
    status.strip_prefix("error:").map(|s| s.trim().to_string())
}

pub fn stop() -> io::Result<()> {
    let Some(pid) = daemon_pid() else {
        return Ok(());
    };
    kill(pid, Signal::SIGTERM)?;
    let deadline = Instant::now() + Duration::from_secs(3);
    while daemon_pid() == Some(pid) {
        if Instant::now() > deadline {
            return Err(io::Error::other("Fire Key did not stop in time"));
        }
        thread::sleep(Duration::from_millis(25));
    }
    Ok(())
}

pub fn run() -> io::Result<()> {
    use signal_hook::{
        consts::{SIGHUP, SIGINT, SIGTERM},
        flag,
    };
    let root = dir();
    fs::create_dir_all(&root)?;
    let lock = File::create(root.join("fire_key.lock"))?;
    if lock.try_lock().is_err() || daemon_pid().is_some() {
        return Err(io::Error::other("Fire Key is already running"));
    }
    let quit = Arc::new(AtomicBool::new(false));
    for sig in [SIGTERM, SIGINT] {
        flag::register(sig, quit.clone())?;
    }
    flag::register(SIGHUP, Arc::new(AtomicBool::new(false)))?;
    let pid = root.join("fire_key.pid");
    let status = root.join("fire_key.status");
    atomic_write(&pid, &process::id().to_string())?;
    let result = serve(&root.join("fire_key.conf"), &status, &quit);
    let _ = fs::remove_file(status);
    let _ = fs::remove_file(pid);
    result
}

fn serve(path: &Path, status: &Path, quit: &AtomicBool) -> io::Result<()> {
    let mut last = String::new();
    let mut report = |s: &str| -> io::Result<()> {
        if last != s {
            atomic_write(status, s)?;
            last = s.to_owned();
        }
        Ok(())
    };
    let mut engine = None;
    let mut retry = Instant::now();
    while !quit.load(Ordering::Relaxed) {
        let settings = Settings::load_at(path);
        let next = Instant::now() + Duration::from_millis(500);
        if !settings.enabled {
            engine = None;
            retry = Instant::now();
            report("idle")?;
        } else if engine.is_none() && Instant::now() >= retry {
            retry = Instant::now() + Duration::from_secs(3);
            match engine::Engine::open(settings) {
                Ok(e) => {
                    engine = Some(e);
                    report("ok")?;
                }
                Err(e) => report(&format!("error: {e}"))?,
            }
        }
        if let Some(active) = &mut engine {
            if let Err(e) = active.process(settings, next, quit) {
                engine = None;
                report(&format!("error: {e}"))?;
            }
        } else {
            thread::sleep(next.saturating_duration_since(Instant::now()));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fire_key_file_compatibility() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("fire_key.conf");
        fs::write(&path,"[Fire_Key]\nenabled=1\nmode=Auto Clicker (Hold)\ntrigger=backward\ntarget=right\ncps=90\ndouble_delay_ms=3").unwrap();
        let cfg = Settings::load_at(&path);
        assert_eq!(
            cfg,
            Settings {
                enabled: true,
                mode: Mode::Hold,
                trigger: Button::Backward,
                target: Button::Right,
                cps: 50,
                delay: 5
            }
        );
        cfg.save_at(&path).unwrap();
        assert_eq!(cfg, Settings::load_at(&path));
    }
}
