use std::{
    fs,
    path::Path,
    process::{Child, Command},
    thread,
    time::{Duration, Instant},
};

fn cli(home: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_fantech-x9"));
    command
        .env("XDG_CONFIG_HOME", home)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY");
    command
}

#[test]
fn headless_help_and_argument_validation() {
    let home = tempfile::tempdir().unwrap();
    let output = cli(home.path()).arg("--help").output().unwrap();
    assert!(output.status.success());
    let help = String::from_utf8(output.stdout).unwrap();
    for flag in ["--config", "--daemon", "--stop"] {
        assert!(help.contains(flag));
    }
    for args in [
        &["--unknown"][..],
        &["--config"],
        &["--config="],
        &["--config", "--stop"],
        &["--daemon", "--stop"],
    ] {
        let output = cli(home.path()).args(args).output().unwrap();
        assert_eq!(output.status.code(), Some(2), "{args:?}");
    }
}

// Reap the test daemon even if an assertion fails.
struct Daemon(Child);

impl Drop for Daemon {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn idle_daemon_is_exclusive_and_cleans_up() {
    // A fresh config directory keeps Fire Key disabled, with no access to input devices.
    let home = tempfile::tempdir().unwrap();
    let root = home.path().join("fantech-x9");
    let pid = root.join("fire_key.pid");
    let status = root.join("fire_key.status");
    let mut daemon = Daemon(cli(home.path()).arg("--daemon").spawn().unwrap());
    let deadline = Instant::now() + Duration::from_secs(3);
    while !status.exists() {
        assert!(daemon.0.try_wait().unwrap().is_none());
        assert!(
            Instant::now() < deadline,
            "daemon did not publish its status"
        );
        thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(fs::read_to_string(&pid).unwrap(), daemon.0.id().to_string());
    assert_eq!(fs::read_to_string(&status).unwrap(), "idle");
    let other = cli(home.path()).arg("--daemon").output().unwrap();
    assert!(!other.status.success());
    assert!(cli(home.path()).arg("--stop").status().unwrap().success());
    assert!(daemon.0.wait().unwrap().success());
    assert!(!pid.exists() && !status.exists());
    assert!(cli(home.path()).arg("--stop").status().unwrap().success());
}
