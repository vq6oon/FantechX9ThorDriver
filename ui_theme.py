"""Material colors shared with the end-4 shell, with display-free helpers."""

import json
import os
import re
import subprocess
import threading
from pathlib import Path
from string import Template

try:
    import gi
    gi.require_version("Gtk", "3.0")
    gi.require_version("Gdk", "3.0")
    from gi.repository import Gdk, Gtk
except (ImportError, ValueError):
    Gdk = Gtk = None


DEFAULT_PALETTE = {
    "bg": "#131318", "bg_alt": "#1c1b20", "surface": "#201f25",
    "surface_high": "#2a292f", "subtle": "#35343a", "border": "#47464f",
    "border_strong": "#928f99", "text": "#e5e1e9", "text_sub": "#c8c5d0",
    "hover": "#35343a", "active": "#47464f", "sel": "#474459",
    "sel_text": "#e4dff9", "accent": "#c6c0ff", "accent_hover": "#e4dfff",
    "on_accent": "#2e295f", "secondary": "#c8c3dc", "tertiary": "#ebb8cf",
    "error": "#ffb4ab", "error_container": "#93000a", "on_error": "#ffdad6",
}

LIGHT_PALETTE = {
    "bg": "#fcf8ff", "bg_alt": "#f6f2fa", "surface": "#f0ecf4",
    "surface_high": "#eae7ef", "subtle": "#e5e1e9", "border": "#c8c5d0",
    "border_strong": "#797680", "text": "#1c1b20", "text_sub": "#47464f",
    "hover": "#e5e1e9", "active": "#d8d5df", "sel": "#e4dff9",
    "sel_text": "#474459", "accent": "#5c5891", "accent_hover": "#454078",
    "on_accent": "#ffffff", "secondary": "#5f5b71", "tertiary": "#7b5266",
    "error": "#ba1a1a", "error_container": "#ffdad6", "on_error": "#410002",
}

PALETTE_KEYS = {
    "bg": ("background", "surface"),
    "bg_alt": ("surface_container_low", "surface"),
    "surface": ("surface_container", "surface_container_low"),
    "surface_high": ("surface_container_high", "surface_container"),
    "subtle": ("surface_container_highest", "surface_container_high"),
    "border": ("outline_variant", "outline"),
    "border_strong": ("outline", "outline_variant"),
    "text": ("on_surface", "on_background"),
    "text_sub": ("on_surface_variant", "on_surface"),
    "hover": ("surface_container_highest", "surface_container_high"),
    "active": ("surface_variant", "surface_container_highest"),
    "sel": ("secondary_container", "primary_container"),
    "sel_text": ("on_secondary_container", "on_primary_container"),
    "accent": ("primary", "secondary"),
    "accent_hover": ("primary_fixed", "secondary_fixed"),
    "on_accent": ("on_primary", "on_secondary"),
    "secondary": ("secondary", "primary"),
    "tertiary": ("tertiary", "secondary"),
    "error": ("error", "primary"),
    "error_container": ("error_container", "primary_container"),
    "on_error": ("on_error_container", "on_primary_container"),
}

DESKTOP_FONTS = {
    "main": "Google Sans Flex", "title": "Google Sans Flex",
    "numbers": "Google Sans Flex", "monospace": "JetBrains Mono NF",
}

CSS_DIR = Path(__file__).with_name("ui_theme") / "css"
CSS_FILES = ("controls.css", "layout.css")
_HEX = re.compile(r"#[0-9a-fA-F]{6}\Z")


def _read_json(path):
    try:
        data = json.loads(Path(path).read_text())
        return data if isinstance(data, dict) else {}
    except (OSError, ValueError, TypeError):
        return {}


def file_signature(path):
    try:
        stat = Path(path).stat()
        return stat.st_size, stat.st_mtime_ns
    except (OSError, TypeError):
        return None


def shell_fonts(config_dir=None):
    config_dir = Path(config_dir or os.environ.get("XDG_CONFIG_HOME", Path.home() / ".config"))
    data = _read_json(config_dir / "illogical-impulse/config.json")
    appearance = data.get("appearance")
    fonts = appearance.get("fonts") if isinstance(appearance, dict) else None
    fonts = fonts or data.get("fonts") or {}
    fonts = fonts if isinstance(fonts, dict) else {}
    resolved = dict(DESKTOP_FONTS)
    for key in resolved:
        value = fonts.get(key)
        if isinstance(value, str) and value.strip():
            resolved[key] = value.strip()
    return resolved


def _variant_color(colors, key, variant, fallback):
    color = colors.get(key)
    if color is None and isinstance(colors.get(variant), dict):
        color = colors[variant].get(key)
    if isinstance(color, dict):
        color = color.get(variant) or color.get("default") or color.get("color")
        if isinstance(color, dict):
            color = color.get("color")
    return color if isinstance(color, str) and _HEX.fullmatch(color) else fallback


def _colors(data):
    colors = data.get("colors", data)
    return colors if isinstance(colors, dict) else {}


def _luminance(color):
    channels = [int(color[index:index + 2], 16) / 255 for index in (1, 3, 5)]
    linear = [value / 12.92 if value <= 0.04045 else ((value + 0.055) / 1.055) ** 2.4
              for value in channels]
    return sum(a * b for a, b in zip(linear, (0.2126, 0.7152, 0.0722)))


def contrast(first, second):
    bright, dark = sorted((_luminance(first), _luminance(second)), reverse=True)
    return (bright + 0.05) / (dark + 0.05)


def _outline(color, surface, text):
    """Keep control boundaries visible even with a low-contrast shell palette."""
    start = [int(color[i:i + 2], 16) for i in (1, 3, 5)]
    target = [int(text[i:i + 2], 16) for i in (1, 3, 5)]
    for step in range(21):
        ratio = step / 20
        mixed = "#" + "".join(f"{round(a + (b - a) * ratio):02x}"
                                for a, b in zip(start, target))
        if contrast(mixed, surface) >= 3:
            return mixed
    return text


def active_wallpaper(config_path=None):
    path = config_path or Path(os.environ.get("XDG_CONFIG_HOME", Path.home() / ".config")) / "illogical-impulse/config.json"
    background = _read_json(path).get("background", {})
    wallpaper = background.get("wallpaperPath") if isinstance(background, dict) else None
    if isinstance(wallpaper, str) and Path(wallpaper).is_file():
        return wallpaper
    try:
        for key in ("picture-uri-dark", "picture-uri"):
            result = subprocess.run(
                ["gsettings", "get", "org.gnome.desktop.background", key],
                capture_output=True, text=True, timeout=2, check=False,
            )
            uri = result.stdout.strip().strip("'")
            if uri.startswith("file://") and Path(uri[7:]).is_file():
                return uri[7:]
    except (OSError, subprocess.SubprocessError):
        pass
    return None


def _system_variant(data):
    if data.get("mode") in ("dark", "light"):
        return data["mode"]
    if isinstance(data.get("is_dark_mode"), bool):
        return "dark" if data["is_dark_mode"] else "light"
    background = _colors(data).get("background")
    if isinstance(background, str) and _HEX.fullmatch(background):
        return "dark" if _luminance(background) < 0.18 else "light"
    try:
        scheme = subprocess.run(
            ["gsettings", "get", "org.gnome.desktop.interface", "color-scheme"],
            capture_output=True, text=True, timeout=2, check=False,
        ).stdout
        if "prefer-light" in scheme:
            return "light"
        if "prefer-dark" in scheme:
            return "dark"
    except (OSError, subprocess.SubprocessError):
        pass
    return "dark"


def _extract_wallpaper_palette(wallpaper, variant):
    if not wallpaper:
        return {}
    try:
        result = subprocess.run(
            ["matugen", "--mode", variant, "--json", "hex", "--dry-run",
             "--prefer", "saturation", "--source-color-index", "0", "image", wallpaper],
            capture_output=True, text=True, timeout=12, check=False,
        )
        if result.returncode == 0:
            return _colors(json.loads(result.stdout))
    except (OSError, subprocess.SubprocessError, ValueError, AttributeError):
        pass
    return {}


class ThemeController:
    def __init__(self, palette_path=None, config_path=None, extractor=None):
        state = Path(os.environ.get("XDG_STATE_HOME", Path.home() / ".local/state"))
        config = Path(os.environ.get("XDG_CONFIG_HOME", Path.home() / ".config"))
        self.palette_path = Path(palette_path or state / "quickshell/user/generated/colors.json")
        self.config_path = Path(config_path or config / "illogical-impulse/config.json")
        self.extractor = extractor or _extract_wallpaper_palette
        self._cache = {}
        self._lock = threading.RLock()
        self._shell_state = None

    def resolve(self, mode="System", wallpaper=None):
        data = _read_json(self.palette_path)
        variant = _system_variant(data) if mode == "System" else (
            "light" if mode == "Light" else "dark")
        current_wallpaper = active_wallpaper(self.config_path)
        wallpaper = current_wallpaper if wallpaper is None else wallpaper
        cache_key = (mode, variant, wallpaper, file_signature(wallpaper),
                     file_signature(self.palette_path))
        with self._lock:
            if cache_key in self._cache:
                return dict(self._cache[cache_key])

        colors = _colors(data)
        background = colors.get("background")
        flat = isinstance(background, str)
        flat_matches = flat and variant == _system_variant(data)
        # Prefer the palette the shell actually paints. Extract only for another
        # variant or a newly selected wallpaper whose shell file is still stale.
        palette_stat = file_signature(self.palette_path)
        wallpaper_stat = file_signature(wallpaper)
        with self._lock:
            if self._shell_state is None or self._shell_state[0] != palette_stat:
                self._shell_state = (palette_stat, (current_wallpaper, file_signature(current_wallpaper)))
            stale = (wallpaper, wallpaper_stat) != self._shell_state[1]
        if not colors or (flat and not flat_matches) or stale:
            extracted = self.extractor(wallpaper, variant)
            colors = extracted or ({} if flat and not flat_matches else colors)

        fallback = LIGHT_PALETTE if variant == "light" else DEFAULT_PALETTE
        palette = {
            name: _variant_color(colors, primary, variant,
                                 _variant_color(colors, alternate, variant, fallback[name]))
            for name, (primary, alternate) in PALETTE_KEYS.items()
        }
        palette["border_strong"] = _outline(palette["border_strong"], palette["surface_high"], palette["text"])
        if variant == "light":
            palette["accent_hover"] = palette["accent"]
        palette["on_surface"] = palette["text"]
        palette["variant"] = variant
        palette["profile_colors"] = [palette[key] for key in (
            "accent", "secondary", "tertiary", "secondary", "accent", "tertiary")]
        with self._lock:
            if len(self._cache) >= 12:
                self._cache.clear()
            self._cache[cache_key] = dict(palette)
        return palette


def load_palette(mode="System", path=None, wallpaper=None):
    return ThemeController(path).resolve(mode, wallpaper=wallpaper)


class WallpaperConfigWatcher:
    """Watch paths *and* content signatures, including atomic config replacement."""

    debounce_ms = 300
    retry_ms = 1000
    poll_ms = 2000

    def __init__(self, path, callback, schedule, cancel, initial_wallpaper=None,
                 palette_path=None):
        self.path = Path(path)
        self.callback = callback
        self.schedule = schedule
        self.cancel = cancel
        self.wallpaper = initial_wallpaper
        self.signature = file_signature(initial_wallpaper)
        self.config_signature = file_signature(self.path)
        self.palette_path = palette_path
        self.palette_signature = file_signature(palette_path)
        self.pending = None

    def notify(self):
        if self.pending is not None:
            self.cancel(self.pending)
        self.pending = self.schedule(self.debounce_ms, self._reload)

    def poll(self):
        if file_signature(self.path) != self.config_signature:
            self.notify()
        signature = file_signature(self.wallpaper)
        palette_signature = file_signature(self.palette_path)
        if signature != self.signature or palette_signature != self.palette_signature:
            self.signature = signature
            self.palette_signature = palette_signature
            self.callback(self.wallpaper)
        return True

    def _reload(self):
        self.pending = None
        config = _read_json(self.path)
        background = config.get("background", {})
        wallpaper = background.get("wallpaperPath") if isinstance(background, dict) else None
        if not isinstance(wallpaper, str):
            return False
        signature = file_signature(wallpaper)
        if signature is None:
            self.pending = self.schedule(self.retry_ms, self._reload)
            return False
        config_signature = file_signature(self.path)
        changed = (wallpaper != self.wallpaper or signature != self.signature
                   or config_signature != self.config_signature)
        self.wallpaper, self.signature = wallpaper, signature
        self.config_signature = config_signature
        self.palette_signature = file_signature(self.palette_path)
        if changed:
            self.callback(wallpaper)
        return False

    def close(self):
        if self.pending is not None:
            self.cancel(self.pending)
            self.pending = None


def build_css(palette):
    values = dict(palette)
    for role, family in shell_fonts().items():
        values[f"font_{role}"] = family.replace("\\", "\\\\").replace('"', '\\"').replace("\n", " ")
    return "\n".join(Template((CSS_DIR / name).read_text()).substitute(values)
                     for name in CSS_FILES)


_theme_provider = None
_theme_css = None


def apply_theme(mode="System", gtk_module=None, gdk_module=None, palette_path=None,
                wallpaper=None, force_dark=None, controller=None, palette=None):
    global _theme_provider, _theme_css
    if gtk_module is None:
        from gi.repository import Gtk as gtk_module, Gdk as gdk_module
    controller = controller or ThemeController(palette_path)
    palette = palette or controller.resolve(mode, wallpaper=wallpaper)
    settings = gtk_module.Settings.get_default()
    if settings:
        dark = palette["variant"] == "dark" if force_dark is None else force_dark
        # GTK reloads its theme even when the assigned preference is unchanged.
        if settings.get_property("gtk-application-prefer-dark-theme") != dark:
            settings.set_property("gtk-application-prefer-dark-theme", dark)
    screen = gdk_module.Screen.get_default()
    if not screen:
        return palette
    # System and an explicit mode can share colors. Compare the full sheet so
    # a change to the desktop fonts still takes effect with the same palette.
    css = build_css(palette).encode()
    if _theme_provider is not None and _theme_css == (screen, css):
        return palette
    provider = gtk_module.CssProvider()
    provider.load_from_data(css)
    if _theme_provider:
        gtk_module.StyleContext.remove_provider_for_screen(_theme_css[0], _theme_provider)
    gtk_module.StyleContext.add_provider_for_screen(
        screen, provider, gtk_module.STYLE_PROVIDER_PRIORITY_APPLICATION)
    _theme_provider = provider
    _theme_css = (screen, css)
    return palette
