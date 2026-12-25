mod config;
mod fire;
mod theme;
mod ui;
mod usb;

use std::{env, ffi::OsStr, path::PathBuf, process::ExitCode};

const HELP: &str = "Fantech X9 Thor mouse settings

Usage: fantech-x9 [--config PATH | --daemon | --stop]
  --config PATH   Use a different driver.conf
  --daemon        Run the Fire Key service without opening the window
  --stop          Stop the Fire Key service
  -h, --help      Show this help";

fn default_config() -> PathBuf {
    // Cargo builds share the checkout's configuration with the desktop launcher.
    let exe = env::current_exe().unwrap_or_else(|_| PathBuf::from("fantech-x9"));
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    if exe.starts_with(root.join("target")) {
        root.join("driver.conf")
    } else {
        exe.with_file_name("driver.conf")
    }
}

fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let result = match args.as_slice() {
        [] => ui::run(default_config()),
        [flag] if flag == "-h" || flag == "--help" => {
            println!("{HELP}");
            return ExitCode::SUCCESS;
        }
        [flag] if flag == "--daemon" => fire::run(),
        [flag] if flag == "--stop" => fire::stop(),
        [flag, path]
            if flag == "--config"
                && !path.is_empty()
                && !path.as_encoded_bytes().starts_with(b"-") =>
        {
            ui::run(PathBuf::from(path))
        }
        [arg] if arg.as_encoded_bytes().starts_with(b"--config=") && arg.len() > 9 => {
            use std::os::unix::ffi::OsStrExt;
            ui::run(PathBuf::from(OsStr::from_bytes(&arg.as_bytes()[9..])))
        }
        _ => {
            eprintln!("{HELP}");
            return ExitCode::from(2);
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("fantech-x9: {err}");
            ExitCode::FAILURE
        }
    }
}
