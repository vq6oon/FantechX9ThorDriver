# Fantech X9 Thor for Linux

Configure the Fantech X9 Thor RGB mouse (USB `18f8:0fc0`) in a native GTK3 window. Adjust six DPI profiles, remap buttons, and preview lighting changes with the mouse unplugged. One Rust executable runs both the settings window and the optional Fire Key service.

[Build and run](#build-and-run) · [USB access](#usb-access) · [Upgrading from Python](#upgrading-from-python) · [Fire Key](#fire-key) · [Desktop launcher](#desktop-launcher)

![DPI profiles and mouse preview in offline mode, with profile 3 selected at 1000 DPI](docs/dpi-profiles.png)

## Build and run

You need **Rust 1.89 or newer** with Cargo, a C toolchain, `pkg-config`, GTK 3.24 with Cairo and Pango, and libusb 1.0. The commands below also install Git and `lsusb`.

**Arch Linux**

```sh
sudo pacman -S --needed git base-devel rust pkgconf gtk3 libusb usbutils
```

**Debian / Ubuntu** — install a recent Rust toolchain with [rustup](https://rustup.rs/) if needed, then install the system dependencies:

```sh
sudo apt install git build-essential pkg-config libgtk-3-dev libusb-1.0-0-dev usbutils
```

**Get the source:**

```sh
git clone https://github.com/vq6oon/FantechX9ThorDriver.git
cd FantechX9ThorDriver
```

If you see the Python driver (`driver_frontend.py`), run `git switch rust` first. Start the app as your regular user:

```sh
./fantech-x9
```

The launcher builds `target/release/fantech-x9` on first use and reuses it on later runs. **After updating the source or CSS**, rebuild explicitly:

```sh
cargo build --locked --release --target-dir target
```

## Upgrading from Python

The Rust version reads the existing `driver.conf` and `fire_key.conf` INI files without conversion. The [end4dots branch](https://github.com/vq6oon/FantechX9ThorDriver/tree/end4dots) still contains the Python version.

- Replace `python3 driver_frontend.py` in your shortcuts with the absolute path to `fantech-x9`. You can also [install the desktop launcher](#desktop-launcher).
- Keep `driver.conf` in the repository root. If you started the Python app from another directory, point the new launcher at your existing file with `./fantech-x9 --config /path/to/driver.conf`.
- If you installed the old Fire Key user service, stop it with `systemctl --user stop fantech-fire-key.service` and [install the updated unit](#start-fire-key-at-login). A manually started Python daemon can be stopped with `./fantech-x9 --stop`.

## Configure the mouse

| Page | Controls |
| --- | --- |
| **DPI & profiles** | Select the active profile. Each of the six profiles has 12 DPI steps from 200 to 4800, an LED color, and a switch to include it in the DPI button cycle. |
| **Button mapping** | Remap the five buttons and use the wheel for scrolling or system volume. |
| **RGB lighting** | Choose Fixed, Cyclic, Static, or Off. Fixed and Cyclic offer six speeds and seven selectable colors. |
| **Fire Key** | Pick a trigger and an output button for double clicks or repeated clicks. Changes take effect immediately through the service. |

The preview shows your local edits. The app loads settings from `driver.conf` and cannot read them back from the mouse. Review all three hardware pages before applying.

- **Apply to mouse** writes all profiles, button assignments, wheel mode, and lighting over USB. Once the transfer succeeds, the app saves `driver.conf`.
- **Save locally** appears when the mouse is disconnected or USB access is denied. **Reconnect mouse** checks the connection and keeps your edits.
- **`Ctrl+S`** saves the file without sending anything over USB. If the mouse was updated but saving failed, fix the file or directory permissions and use this shortcut to retry.

The launcher and default Cargo builds share `driver.conf` in the repository root. A standalone binary looks beside itself. Use `--config PATH` to select another file. This leaves the [Fire Key](#fire-key) settings path unchanged.

### Appearance and shortcuts

Click, drag, or use the arrow keys on the header selector to switch between **Light**, **System**, and **Dark**. The app uses the end-4 / illogical-impulse palette and fonts when available. Optional `matugen` support lets it extract colors from your wallpaper. Built-in palettes work on other desktops. The theme selector, palette transition, and sidebar respect GTK's animation setting.

| Shortcut | Action |
| --- | --- |
| `Ctrl+S` | Save locally, including the theme choice |
| `Ctrl+Enter` | Apply to mouse when connected, or save locally when offline |
| `Ctrl+B` | Show or hide the sidebar |
| `Ctrl+Tab` / `Ctrl+Shift+Tab` | Next / previous page |
| `Ctrl+Page Down` / `Ctrl+Page Up` | Next / previous page |

## USB access

Run `lsusb -d 18f8:0fc0` to check that Linux sees the mouse. Applying settings requires USB access. Fire Key also needs the mouse's `/dev/input/event*` node and `/dev/uinput`. Skip this setup if you already have access.

Install the [bundled udev rules](99-fantech-x9.rules), then reconnect the mouse:

```sh
sudo install -m 644 99-fantech-x9.rules /etc/udev/rules.d/
sudo udevadm control --reload-rules
```

If access is still denied, the rules also grant access to members of the `input` group. **This group can read other devices, including keyboards, and create virtual input devices.** Only add trusted accounts:

```sh
sudo usermod -aG input "$USER"
```

Log out and back in after changing group membership. If `/dev/uinput` is missing, run `sudo modprobe uinput`. If the module was already loaded, rebooting applies the new permissions to existing nodes.

## Fire Key

**Enable Fire Key** starts a background process that stays active after you close the window. It grabs the X9 through evdev, replaces the trigger action, and forwards motion, scrolling, and other clicks through a virtual mouse. Choose **Double Click** (5–100 ms delay), **Auto Clicker (Hold)**, or **Auto Clicker (Toggle)** (1–50 clicks per second).

Settings live in `$XDG_CONFIG_HOME/fantech-x9/fire_key.conf` (default `~/.config/fantech-x9/fire_key.conf`). While running, the service writes `fire_key.pid` and `fire_key.status` in that directory. The window redirects service output to `fire_key.log`.

To run the service in the foreground without opening the window, use `./fantech-x9 --daemon`. It stays idle while Fire Key is disabled. From another terminal, run `./fantech-x9 --stop` to stop it without changing the saved settings.

### Start Fire Key at login

Build the release binary first. The [user service](fantech-fire-key.service) expects `~/Repository/FantechX9ThorDriver/fantech-x9`. If you cloned elsewhere, change `ExecStart` to the absolute launcher path followed by `--daemon` before installing the unit.

```sh
./fantech-x9 --stop
install -Dm644 fantech-fire-key.service ~/.config/systemd/user/fantech-fire-key.service
systemctl --user daemon-reload
systemctl --user enable --now fantech-fire-key.service
```

Use `systemctl --user disable --now fantech-fire-key.service` to remove autostart and stop the systemd-managed process.

## Desktop launcher

For Hyprland and other application menus, run this from the repository root with `desktop-file-utils` installed. It sets the paths in your installed copy of the [desktop entry](fantech-x9.desktop):

```sh
desktop-file-install --dir="${XDG_DATA_HOME:-$HOME/.local/share}/applications" \
  --set-key=Exec --set-value="\"$PWD/fantech-x9\"" \
  --set-key=TryExec --set-value="$PWD/fantech-x9" \
  --set-key=Path --set-value="$PWD" fantech-x9.desktop
```

Open **Fantech X9 Thor** from the application menu. Repeat the command if you move the repository.

## Development

Run `cargo run --locked` for a debug build or `cargo test --locked` for the test suite. The tests cover configuration compatibility, USB report encoding, themes, Fire Key timing, and the CLI. They use temporary files and an idle daemon, so they can run without a display or a mouse.

## License

[GNU General Public License v3.0](LICENSE)
