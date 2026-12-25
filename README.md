# Fantech X9 Thor RGB Gaming Mouse Driver

This open-source driver, designed for Linux systems (also compatible with environments supporting GTK), enables enhanced control of the Fantech X9 Thor RGB gaming mouse.

### Requirements

Ensure you have the following prerequisites:

- Python 3
- `Gtk3` and `gobject-introspection` (check your distro's documentation)
- PyGObject with Cairo integration for the mouse schematic and theme animations (`python-cairo` on Arch; `python3-gi-cairo` on Debian/Ubuntu)
- Python module: `pyusb` (install with `pip install pyusb`)
- Optional: `evdev` for Fire Key; `matugen` for extracting wallpaper colors when a suitable generated shell palette is unavailable

### Usage

Clone the repository:

```bash
git clone https://github.com/muharamdani/FantechX9ThorDriver.git
```

Run the driver frontend:

```bash
python3 driver_frontend.py
```

### Configuration

Check your mouse's product ID and vendor ID using `lsusb`. Modify `driver_backend.py` if different from defaults. Example:

```bash
Bus 001 Device 007: ID 18f8:0fc0 [Maxxter] USB GAMING MOUSE
```

Vendor ID: `18f8`, Product ID: `0fc0`

### USB Device Access

For proper USB device access:

1. Set UDEV rules (recommended method):

```bash
echo "SUBSYSTEMS==\"usb\", ATTRS{idVendor}==\"18f8\", ATTRS{idProduct}==\"0fc0\", GROUP=\"users\", MODE=\"0660\"" | sudo tee /etc/udev/rules.d/50-fantechdriver.rules
```

Ensure your system has a group named `users`, and your user is part of this group.

2. Alternative method (not recommended):

Run as root (not recommended for security reasons):

```bash
sudo python driver_frontend.py
```

### Desktop App

The GTK settings window is the main application. Launch it from your app menu ("Fantech X9 Thor") or directly:

```bash
./fantech-x9
```

The GTK3 window uses an end-4 / illogical-impulse-inspired layout: pill navigation, rounded tonal panels, horizontal DPI sliders, and a live schematic of your local settings. On smaller windows, the schematic becomes a compact summary and navigation becomes an icon rail.

The four pages cover DPI profiles and LED colors, button mapping and wheel mode, RGB effects, and Fire Key. **Apply to mouse** writes the hardware settings and automatically saves the config after a successful write. When the mouse is unavailable, the same button becomes **Save locally**. Fire Key changes take effect immediately through the background daemon.

Click or drag the title bar selector to the sun (**Light**), monitor (**System**), or moon (**Dark**). You can also use the arrow keys when the selector has focus. New colors spread out from the selector over 360 ms. If GTK animations are off, the colors switch immediately. Press `Ctrl+S` to save the choice locally.

Appearance follows the desktop's generated Material palette and configured fonts when available. The window watches both wallpaper-path changes and rewrites to the same wallpaper file. It can extract a fresh palette using `matugen`, with built-in colors as a fallback. Google Sans Flex is preferred when no shell font is configured.

Use the top-left button or `Ctrl+B` to hide or show the sidebar. `Ctrl+S` always saves locally, `Ctrl+Enter` activates the current footer action, and `Ctrl+Tab` / `Ctrl+Shift+Tab` switch pages even with the sidebar hidden.

The desktop entry in this checkout points to its local absolute launcher path. If you move the repository, update `Exec` in `fantech-x9.desktop` before copying it to `~/.local/share/applications/`.

### Configuration Persistence

The default file is **driver.conf** beside the application. Use `--config /path/to/driver.conf` to choose another file. If Apply succeeds but saving fails, fix the file permissions or path and retry with `Ctrl+S`. Fire Key keeps its settings in `~/.config/fantech-x9/fire_key.conf`.

#### Original upstream interface:

![example](https://i.imgur.com/nSshQe8.png)

### License
This project is licensed under the GNU General Public License v3.0 - see the [LICENSE](LICENSE) file for details.
