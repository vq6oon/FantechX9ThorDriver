# Fantech X9 Thor for Linux

Configure the Fantech X9 Thor RGB mouse (USB `18f8:0fc0`) from a native GTK3 window. The Rust executable includes the USB driver and an optional Fire Key background service. You can edit and save settings with the mouse unplugged.

## Build and run

Use Rust 1.89 or newer with Cargo, a C toolchain, `pkg-config`, GTK 3.24 with Cairo and Pango, and libusb 1.0. On Arch Linux:

```sh
sudo pacman -S --needed base-devel rust pkgconf gtk3 libusb
```

On Debian or Ubuntu, install `build-essential pkg-config libgtk-3-dev libusb-1.0-0-dev` and a recent Rust toolchain. From the root of the Rust checkout, run:

```sh
cargo build --locked --release --target-dir target
./fantech-x9
```

The launcher builds `target/release/fantech-x9` if it is missing. Repeat the build command after updating the source or CSS. For development, use `cargo run --locked` and `cargo test --locked`. The tests use temporary files and an idle daemon; they do not write to a mouse or grab input.

## Configure the mouse

- **DPI & profiles:** Pick the active profile, set each of the six profiles to a supported step from 200 to 4800 DPI, choose its LED color, and include or exclude it from the DPI button's cycle.
- **Button mapping:** Assign the five mouse buttons and choose scrolling or volume control for the wheel.
- **RGB lighting:** Choose Fixed, Cyclic, Static, or Off. Fixed and Cyclic also have speed and color controls.
- **Fire Key:** Choose a trigger and output button for double clicks or repeated clicks. These changes take effect immediately through the background service.

The schematic previews your edits. Opening the window and editing hardware settings never write to the mouse. **Apply to mouse** sends the settings over USB, then saves the file on success. If USB access is unavailable, the button becomes **Save locally**. Reconnecting preserves your edits. If USB succeeds but saving fails, fix the file or directory permissions and press `Ctrl+S` to retry the save.

The launcher and default Cargo builds share `driver.conf` in the checkout root. Existing INI files work without conversion. A standalone copy of the binary looks beside itself. To choose another file, use `./fantech-x9 --config /path/to/driver.conf`. Fire Key always uses its own file.

| Shortcut | Action |
| --- | --- |
| `Ctrl+S` | Save locally, including the theme choice |
| `Ctrl+Enter` | Activate the current footer button |
| `Ctrl+B` | Show or hide the sidebar |
| `Ctrl+Tab` / `Ctrl+Shift+Tab` | Next / previous page |
| `Ctrl+Page Down` / `Ctrl+Page Up` | Next / previous page |

Click, drag, or use the arrow keys on the header selector to switch between Light, System, and Dark. The window follows the end-4 / illogical-impulse palette, fonts, and wallpaper when available. Optional `matugen` can extract colors after wallpaper changes. Built-in palettes work without a desktop integration. The selector, palette transition, and sidebar respect GTK's animation setting.

## Device permissions

Run the application as your normal user. Check the USB ID with `lsusb -d 18f8:0fc0`. Applying settings requires access to the USB device. Fire Key also needs the mouse's `/dev/input/event*` node and `/dev/uinput`.

The bundled udev rules grant access to the `input` group. **Membership can allow reading other input devices, including keyboards, and creating virtual input devices.** Only grant it to trusted accounts. If your existing device permissions already work, skip this setup.

```sh
sudo install -m 644 99-fantech-x9.rules /etc/udev/rules.d/
sudo udevadm control --reload-rules
sudo usermod -aG input "$USER"
```

Log out and back in, then reconnect the mouse. For Fire Key, load `uinput` with `sudo modprobe uinput` if the node is missing. If the module was already loaded, rebooting also applies the new permissions to existing nodes.

## Fire Key

Enabling Fire Key in the window starts a separate process that stays active when the window closes. It grabs the X9 mouse through evdev, replaces the trigger action, and forwards motion, scrolling, and other clicks through a virtual mouse. Choose **Double Click** (5–100 ms delay), **Auto Clicker (Hold)**, or **Auto Clicker (Toggle)** (1–50 clicks per second).

Settings live in `$XDG_CONFIG_HOME/fantech-x9/fire_key.conf` (default `~/.config/fantech-x9/fire_key.conf`). While running, the service writes `fire_key.pid` and `fire_key.status` in that directory. The window redirects service output to `fire_key.log`.

```sh
./fantech-x9 --daemon  # Foreground service, no window; idle when disabled
./fantech-x9 --stop    # Stop the running service without changing the saved settings
```

To start the service at login, build the release binary and check `ExecStart` in `fantech-fire-key.service`. Its default checkout is `~/Repository/FantechX9ThorDriver`. Stop any manually started daemon before enabling the user service:

```sh
./fantech-x9 --stop
install -Dm644 fantech-fire-key.service ~/.config/systemd/user/fantech-fire-key.service
systemctl --user daemon-reload
systemctl --user enable --now fantech-fire-key.service
```

Use `systemctl --user disable --now fantech-fire-key.service` to remove autostart and stop the systemd-managed process.

## Desktop launcher

For Hyprland and other desktop launchers, set `Exec` and `TryExec` in `fantech-x9.desktop` to the absolute path of `fantech-x9` and `Path` to the checkout directory. Then install the entry:

```sh
install -Dm644 fantech-x9.desktop ~/.local/share/applications/fantech-x9.desktop
```

Open **Fantech X9 Thor** from the application menu.

## License

[GNU General Public License v3.0](LICENSE)
