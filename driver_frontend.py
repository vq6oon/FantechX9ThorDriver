import argparse
import configparser
import math
import os
import signal
import threading
from pathlib import Path

import cairo
import gi

gi.require_version("Gtk", "3.0")
gi.require_version("Gdk", "3.0")
from gi.repository import Gdk, Gio, GLib, Gtk, Pango

import driver_backend
import fire_key
import ui_theme
from mouse_preview import MousePreview


driver_api = driver_backend.DriverApi
_THEME_CONTROLLER = ui_theme.ThemeController()
_CONFIG_JSON = _THEME_CONTROLLER.config_path

PAGES = (
    ("dpi", "DPI & profiles", "input-mouse-symbolic",
     "Fine-tune sensitivity and the profiles your mouse cycles through."),
    ("buttons", "Button mapping", "input-keyboard-symbolic",
     "Give each button a job. Keep the controls that feel right to you."),
    ("lighting", "RGB lighting", "preferences-color-symbolic",
     "Choose an effect, set its pace and make it your own."),
    ("firekey", "Fire Key", "media-playlist-repeat-symbolic",
     "Double clicks or repeated clicks, handled by the background service."),
)


def styled(widget, *classes):
    for name in classes:
        widget.get_style_context().add_class(name)
    return widget


def text_label(text, css_class=None, wrap=False):
    label = Gtk.Label(label=text, xalign=0)
    if css_class:
        styled(label, css_class)
    if wrap:
        label.set_line_wrap(True)
        label.set_line_wrap_mode(Pango.WrapMode.WORD_CHAR)
        label.set_width_chars(1)
        label.set_max_width_chars(72)
    return label


def icon(name, size=20):
    image = Gtk.Image.new_from_icon_name(name, Gtk.IconSize.BUTTON)
    image.set_pixel_size(size)
    return image


def theme_reveal_mask():
    # Scale a small alpha mask instead of rasterizing a window-sized gradient every frame.
    surface = cairo.ImageSurface(cairo.FORMAT_A8, 256, 256)
    gradient = cairo.RadialGradient(128, 128, 100, 128, 128, 127)
    gradient.add_color_stop_rgba(0, 0, 0, 0, 0)
    gradient.add_color_stop_rgba(1, 0, 0, 0, 1)
    cr = cairo.Context(surface)
    cr.set_source(gradient)
    cr.paint()
    mask = cairo.SurfacePattern(surface)
    mask.set_extend(cairo.EXTEND_PAD)
    return mask


def apply_custom_theme(mode="System", wallpaper=None, palette=None):
    return ui_theme.apply_theme(mode, Gtk, Gdk, controller=_THEME_CONTROLLER,
                                wallpaper=wallpaper, palette=palette)


def read_wallpaper_path():
    return ui_theme.active_wallpaper(_CONFIG_JSON)


def watch_wallpaper_config(path, callback):
    watcher = ui_theme.WallpaperConfigWatcher(
        path, callback, GLib.timeout_add, GLib.source_remove,
        initial_wallpaper=read_wallpaper_path(),
        palette_path=_THEME_CONTROLLER.palette_path,
    )
    try:
        monitor = Gio.File.new_for_path(str(path)).monitor_file(Gio.FileMonitorFlags.NONE, None)
        monitor.connect("changed", lambda *_args: watcher.notify())
    except GLib.Error:
        monitor = None
    watcher.poll_source = GLib.timeout_add(watcher.poll_ms, watcher.poll)
    return monitor, watcher


class driver_frontend(Gtk.Window, driver_api):
    def __init__(self, config_path=None):
        Gtk.Window.__init__(self, title="Fantech X9 Thor")
        driver_api.__init__(self)
        self.set_wmclass("fantech-x9", "fantech-x9")
        self.set_default_size(1280, 820)
        self.set_size_request(820, 620)
        self._loading = True
        self._destroyed = False
        self._unsaved = False
        self._pending = False
        self._theme_request = 0
        self._theme_reveal = None
        self._device_state = -2
        self._startup_error = None
        self._sources = []
        self._page_layouts = []
        self._details = {}
        self._control_rows = {}
        self._rail = None
        self._layout_width = 1280
        self._responsive_source = None
        self.preview_button = "left"

        self.profile_dpi_configs = [200, 600, 1000, 1600, 2400, 4000]
        self.profile_states = [1] * 6
        self.profile_color_configs = [
            "rgb(255,255,0)", "rgb(0,0,255)", "rgb(255,0,255)",
            "rgb(0,255,0)", "rgb(255,0,0)", "rgb(0,255,255)",
        ]
        self.current_active_profile = 3
        self.rgb_color_change_scheme = "Cyclic"
        self.current_scheme_timer = 1
        self.current_scrollwheel_state = "Scroll"
        self.current_buttons_state = {name: name for name in fire_key.BUTTONS}
        self.cyclic_colors = dict.fromkeys(("Yellow", "Blue", "Violet", "Green", "Red", "Cyan", "White"), 1)
        settings = fire_key.load_settings()
        self.fire_key_enabled = fire_key.daemon_pid() is not None
        self.fire_key_mode = settings["mode"]
        self.fire_key_trigger = settings["trigger"]
        self.fire_key_target = settings["target"]
        self.fire_key_cps = settings["cps"]
        self.fire_key_delay = settings["double_delay_ms"]
        self.config_location = str(config_path or Path(__file__).with_name("driver.conf"))
        self.theme_mode = "System"
        self.startup()
        self.palette = apply_custom_theme(self.theme_mode)
        self.build_window()
        self._loading = False
        self.update_profile_preview()
        self.set_active_navigation("dpi")
        self.set_device_status(self._device_state)
        if self._startup_error:
            self.show_feedback(self._startup_error, error=True)

        self._wallpaper_monitor, self._wallpaper_watcher = watch_wallpaper_config(
            _CONFIG_JSON, self.request_theme)
        self._sources.append(self._wallpaper_watcher.poll_source)
        self._sources.append(GLib.timeout_add_seconds(2, self.poll_device_status))
        self._sources.append(GLib.unix_signal_add(
            GLib.PRIORITY_DEFAULT, signal.SIGINT, self.on_quit_signal))
        self.workspace.connect("size-allocate", self.on_window_size_allocate)
        self.connect("key-press-event", self.on_key_pressed)
        self.connect("unmap", self.stop_theme_reveal)
        self.connect("destroy", self.on_destroy)

    # ------------------------------------------------------------------ Shell
    def build_window(self):
        header = Gtk.HeaderBar(title="Fantech X9 Thor", subtitle="Mouse settings")
        header.set_show_close_button(True)
        self.set_titlebar(header)

        appearance = styled(Gtk.Overlay(), "theme-picker")
        appearance.set_valign(Gtk.Align.CENTER)
        self.theme_modes = ("Light", "System", "Dark")
        self.theme_scale = Gtk.Scale.new_with_range(Gtk.Orientation.HORIZONTAL, 0, 2, 1)
        self.theme_scale.set_size_request(108, 36)
        self.theme_scale.set_draw_value(False)
        self.theme_scale.set_round_digits(0)
        self.theme_scale.set_has_origin(False)
        self.theme_scale.set_tooltip_text("Light · System · Dark")
        self.theme_scale.set_value(self.theme_modes.index(self.theme_mode))
        self._theme_position = self.theme_scale.get_value()
        self._theme_tick = None
        self.theme_scale.connect_after("draw", self.draw_theme_indicator)
        self.theme_scale.get_accessible().set_name(f"Color scheme: {self.theme_mode}")
        self.theme_scale.connect("value-changed", self.on_theme_changed)
        # Give each icon a full third of the control, regardless of GTK's slider settings.
        self.theme_drag = Gtk.GestureDrag.new(self.theme_scale)
        self.theme_drag.set_propagation_phase(Gtk.PropagationPhase.CAPTURE)
        self.theme_drag.connect("begin", self.on_theme_press)
        self.theme_drag.connect("update", self.on_theme_drag)
        self.theme_drag.connect("end", self.on_theme_drag)
        appearance.add(self.theme_scale)
        symbols = Gtk.Box(homogeneous=True)
        for name in ("weather-clear-symbolic", "video-display-symbolic", "weather-clear-night-symbolic"):
            symbols.pack_start(icon(name, 16), True, True, 0)
        appearance.add_overlay(symbols)
        appearance.set_overlay_pass_through(symbols, True)
        header.pack_end(appearance)

        self.main_box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
        self.add(self.main_box)
        self.workspace = styled(Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL), "app-workspace")
        self.main_box.pack_start(self.workspace, True, True, 0)

        self.sidebar = styled(Gtk.Box(orientation=Gtk.Orientation.VERTICAL), "navigation-drawer")
        self.sidebar.set_size_request(248, -1)
        self.connect("notify::focus-visible", self.sync_sidebar_focus)
        self.sync_sidebar_focus()
        # Animate the gap with the drawer so the content reaches the left edge smoothly.
        self.sidebar.set_margin_end(12)
        self.sidebar_revealer = Gtk.Revealer()
        self.sidebar_revealer.set_transition_type(Gtk.RevealerTransitionType.SLIDE_RIGHT)
        self.sidebar_revealer.set_transition_duration(360)
        self.sidebar_revealer.add(self.sidebar)
        self.workspace.pack_start(self.sidebar_revealer, False, False, 0)
        self.sidebar_toggle = styled(Gtk.ToggleButton(), "icon-button")
        self.sidebar_toggle.add(icon("sidebar-show-symbolic"))
        self.sidebar_toggle.get_accessible().set_name("Sidebar")
        self.sidebar_toggle.connect("toggled", self.on_sidebar_toggled)
        self.sidebar_toggle.set_active(True)
        header.pack_start(self.sidebar_toggle)
        brand = styled(Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=12), "drawer-brand")
        self.brand_icon = styled(icon("input-mouse-symbolic", 30), "brand-icon")
        brand.pack_start(self.brand_icon, False, False, 0)
        self.brand_text = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=2)
        self.brand_text.pack_start(text_label("X9 Thor", "brand-title"), False, False, 0)
        self.brand_text.pack_start(text_label("Make it feel like you.", "brand-subtitle"), False, False, 0)
        brand.pack_start(self.brand_text, True, True, 0)
        self.sidebar.pack_start(brand, False, False, 0)

        self.navigation_items, self.navigation_labels = [], []
        for name, title, image, _description in PAGES:
            button = styled(Gtk.Button(), "navigation-item")
            button.set_tooltip_text(title)
            button.get_accessible().set_name(title)
            content = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=14)
            content.pack_start(icon(image, 22), False, False, 0)
            label = text_label(title)
            content.pack_start(label, True, True, 0)
            button.add(content)
            button.connect("clicked", self.on_navigation_item_clicked, name)
            self.navigation_items.append(button)
            self.navigation_labels.append(label)
            self.sidebar.pack_start(button, False, False, 0)

        self.sidebar.pack_start(Gtk.Box(), True, True, 0)
        self.sidebar_summary = styled(Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=10), "drawer-summary")
        self.profile_preview_value = text_label("", "summary-title", wrap=True)
        self.sidebar_summary.pack_start(self.profile_preview_value, False, False, 0)
        status_box = styled(Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=7), "device-status")
        self.device_status_icon = icon("network-wired-symbolic", 14)
        self.device_status = text_label("Checking mouse…")
        status_box.pack_start(self.device_status_icon, False, False, 0)
        status_box.pack_start(self.device_status, True, True, 0)
        self.status_box = status_box
        self.sidebar_summary.pack_start(status_box, False, False, 0)
        self.sidebar_summary.pack_start(text_label("USB · 18F8:0FC0", "device-id"), False, False, 0)
        self.sidebar.pack_start(self.sidebar_summary, False, False, 0)
        self.rail_status = styled(icon("network-wired-symbolic", 20), "rail-status")
        self.sidebar.pack_start(self.rail_status, False, False, 0)
        self.reconfigure_button = styled(Gtk.Button(), "navigation-item")
        reconnect_box = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=14)
        reconnect_box.pack_start(icon("view-refresh-symbolic", 20), False, False, 0)
        self.reconnect_label = text_label("Reconnect mouse")
        reconnect_box.pack_start(self.reconnect_label, True, True, 0)
        self.reconfigure_button.add(reconnect_box)
        self.reconfigure_button.set_tooltip_text("Reconnect mouse without discarding your edits")
        self.reconfigure_button.get_accessible().set_name("Reconnect mouse")
        self.reconfigure_button.connect("clicked", self.reconfigure_button_clicked)
        self.sidebar.pack_start(self.reconfigure_button, False, False, 8)

        self.content_box = styled(Gtk.Box(orientation=Gtk.Orientation.VERTICAL), "content-panel")
        self.content_box.set_hexpand(True)
        self.workspace.pack_start(self.content_box, True, True, 0)
        self.page_header = styled(Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=5), "page-header")
        self.page_heading = text_label("DPI & profiles", "page-heading", wrap=True)
        self.page_description = text_label(PAGES[0][3], "page-description", wrap=True)
        self.page_header.pack_start(self.page_heading, False, False, 0)
        self.page_header.pack_start(self.page_description, False, False, 0)
        self.content_box.pack_start(self.page_header, False, False, 0)

        self.feedback = Gtk.Revealer()
        self.feedback.set_transition_type(Gtk.RevealerTransitionType.SLIDE_DOWN)
        self.feedback.set_transition_duration(150)
        self.feedback_box = styled(Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=10), "feedback-banner")
        self.feedback_icon = icon("dialog-information-symbolic", 18)
        self.feedback_label = text_label("", wrap=True)
        self.feedback_label.set_hexpand(True)
        dismiss = styled(Gtk.Button(), "icon-button")
        dismiss.add(icon("window-close-symbolic", 16))
        dismiss.set_tooltip_text("Dismiss message")
        dismiss.connect("clicked", lambda _button: self.feedback.set_reveal_child(False))
        self.feedback_box.pack_start(self.feedback_icon, False, False, 0)
        self.feedback_box.pack_start(self.feedback_label, True, True, 0)
        self.feedback_box.pack_end(dismiss, False, False, 0)
        self.feedback.add(self.feedback_box)
        self.content_box.pack_start(self.feedback, False, False, 0)

        self.stack = Gtk.Stack()
        self.stack.set_transition_type(Gtk.StackTransitionType.CROSSFADE)
        self.stack.set_transition_duration(150)
        self.stack.set_hhomogeneous(True)
        self.stack.set_vhomogeneous(True)
        self.page_dpi = self.build_dpi_page()
        self.page_buttons = self.build_buttons_page()
        self.page_lighting = self.build_lighting_page()
        self.page_firekey = self.build_firekey_page()
        for page, (name, title, _icon, _description) in zip(
                (self.page_dpi, self.page_buttons, self.page_lighting, self.page_firekey), PAGES):
            self.stack.add_titled(page, name, title)
        self.stack.connect("notify::visible-child-name", self.on_page_changed)
        self.content_box.pack_start(self.stack, True, True, 0)

        self.action_bar = styled(Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=10), "action-footer")
        self.footer_status = text_label("Settings loaded", "footer-status", wrap=True)
        self.footer_status.set_hexpand(True)
        self.action_bar.pack_start(self.footer_status, True, True, 0)
        self.apply_button = styled(Gtk.Button(label="Apply to mouse"), "primary-btn")
        self.apply_button.connect("clicked", self.on_apply_button_clicked)
        self.action_bar.pack_start(self.apply_button, False, False, 0)
        self.content_box.pack_end(self.action_bar, False, False, 0)
        self.apply_responsive_layout(1280)

    def sync_sidebar_focus(self, *_args):
        style = self.sidebar.get_style_context()
        if self.get_focus_visible():
            style.add_class("keyboard-focus")
        else:
            style.remove_class("keyboard-focus")

    def on_sidebar_toggled(self, button):
        self.stop_theme_reveal()
        visible = button.get_active()
        self.sidebar_revealer.set_reveal_child(visible)
        button.set_tooltip_text(("Hide" if visible else "Show") + " sidebar · Ctrl+B")

    def set_active_navigation(self, name):
        if name not in [page[0] for page in PAGES]:
            return
        if self.stack.get_visible_child_name() != name:
            self.stack.set_visible_child_name(name)
        for button, (page, title, _image, description) in zip(self.navigation_items, PAGES):
            button.get_style_context().remove_class("selected")
            button.get_accessible().set_description("Current page" if page == name else "")
            if page == name:
                styled(button, "selected")
                self.page_heading.set_text(title)
                self.page_description.set_text(description)

    def on_navigation_item_clicked(self, _button, name):
        self.set_active_navigation(name)

    def on_page_changed(self, *_args):
        self.stop_theme_reveal()
        self.set_active_navigation(self.stack.get_visible_child_name())

    def on_window_size_allocate(self, _window, allocation):
        if allocation.width == self._layout_width:
            return
        self._layout_width = allocation.width
        # Reparenting inside size-allocate loses GTK's queued allocation. Wait
        # until this allocation has finished before changing either topology.
        if self._responsive_source is None:
            self._responsive_source = GLib.idle_add(self.finish_responsive_layout)

    def finish_responsive_layout(self):
        self._responsive_source = None
        if not self._destroyed:
            self.apply_responsive_layout(self._layout_width)
        return False

    def apply_responsive_layout(self, width):
        rail, compact = width < 900, width < 1200
        if rail != self._rail:
            self._rail = rail
            self.sidebar.set_size_request(64 if rail else 248, -1)
            style = self.sidebar.get_style_context()
            (style.add_class if rail else style.remove_class)("icon-rail")
            for widget in [self.brand_text, self.sidebar_summary, self.reconnect_label] + self.navigation_labels:
                widget.set_no_show_all(False)
                widget.show_all()
                widget.set_no_show_all(True)
                widget.set_visible(not rail)
            self.rail_status.set_no_show_all(True)
            self.rail_status.set_visible(rail)

        for layout in self._page_layouts:
            paned, primary, detail = layout["paned"], layout["primary"], layout["detail"]
            if layout["compact"] != compact:
                layout["compact"] = compact
                paned.remove(primary)
                paned.remove(detail)
                paned.set_orientation(Gtk.Orientation.VERTICAL if compact else Gtk.Orientation.HORIZONTAL)
                paned.pack1(detail if compact else primary, resize=not compact, shrink=True)
                paned.pack2(primary if compact else detail, resize=compact, shrink=True)
                layout["panel"].get_style_context().remove_class("compact-detail")
                if compact:
                    styled(layout["panel"], "compact-detail")
                for widget in layout["large_parts"]:
                    widget.set_no_show_all(False)
                    widget.show_all()
                    widget.set_no_show_all(True)
                    widget.set_visible(not compact)
                layout["summary"].set_no_show_all(True)
                layout["summary"].set_visible(compact)
                layout["size"] = None

    def on_page_layout_allocate(self, paned, allocation, layout):
        size = (allocation.width, allocation.height, layout["compact"])
        if layout["size"] == size:
            return
        layout["size"] = size
        if layout["source"] is None:
            layout["source"] = GLib.idle_add(self.finish_page_layout, layout)

    def finish_page_layout(self, layout):
        layout["source"] = None
        if self._destroyed:
            return False
        paned = layout["paned"]
        if layout["compact"]:
            paned.set_position(94)
        else:
            margins = paned.get_style_context().get_margin(Gtk.StateFlags.NORMAL)
            available = paned.get_allocated_width() - margins.left - margins.right
            handle = paned.get_handle_window()
            gap = handle.get_width() if handle else 16
            detail_width = min(420, max(330, int(available * 0.34)))
            paned.set_position(max(0, available - detail_width - gap))
        return False

    # ---------------------------------------------------------- Page building
    def make_section(self, title, description=None):
        section = styled(Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=4), "section-block")
        section.pack_start(text_label(title, "section-title"), False, False, 0)
        if description:
            section.pack_start(text_label(description, "section-hint", wrap=True), False, False, 0)
        body = styled(Gtk.Box(orientation=Gtk.Orientation.VERTICAL), "row-list")
        section.pack_start(body, False, False, 0)
        return section, body

    def make_row(self, title, widget, description=None):
        row = styled(Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=16), "setting-row")
        labels = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=4)
        labels.set_hexpand(True)
        label = text_label(title, "setting-label", wrap=True)
        labels.pack_start(label, False, False, 0)
        if description:
            labels.pack_start(text_label(description, "setting-description", wrap=True), False, False, 0)
        row.pack_start(labels, True, True, 0)
        widget.set_valign(Gtk.Align.CENTER)
        widget.get_accessible().set_name(title)
        if isinstance(widget, (Gtk.ComboBox, Gtk.SpinButton)):
            widget.set_size_request(160, -1)
        row.pack_end(widget, False, False, 0)
        self._control_rows[widget] = row
        return row

    def make_combo(self, items, active, callback, labels=None):
        combo = Gtk.ComboBoxText()
        for item in items:
            combo.append(str(item), (labels or {}).get(item, str(item)))
        combo.set_active_id(str(active))
        combo.connect("changed", callback)
        return combo

    def make_fire_combo(self, items, active, callback):
        return self.make_combo(items, active, callback,
                               {name: name.capitalize() + " button" for name in fire_key.BUTTONS})

    def wrap_page(self, content, name):
        content.set_margin_bottom(4)
        primary = Gtk.ScrolledWindow()
        primary.set_policy(Gtk.PolicyType.NEVER, Gtk.PolicyType.AUTOMATIC)
        primary.set_overlay_scrolling(True)
        primary.add(content)
        panel, parts, summary = self.build_detail_pane(name)
        detail = Gtk.ScrolledWindow()
        detail.set_policy(Gtk.PolicyType.NEVER, Gtk.PolicyType.AUTOMATIC)
        detail.set_overlay_scrolling(True)
        detail.add(panel)
        paned = styled(Gtk.Paned(orientation=Gtk.Orientation.HORIZONTAL), "page-layout")
        paned.set_wide_handle(True)
        paned.pack1(primary, resize=True, shrink=True)
        paned.pack2(detail, resize=False, shrink=True)
        layout = dict(paned=paned, primary=primary, detail=detail, panel=panel, large_parts=parts,
                      summary=summary, compact=None, size=None, source=None)
        self._page_layouts.append(layout)
        paned.connect("size-allocate", self.on_page_layout_allocate, layout)
        return paned

    def build_dpi_page(self):
        content = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=20)
        section, body = self.make_section(
            "Sensitivity", "Select a profile. Its switch includes it in the DPI button's cycle.")
        content.pack_start(section, False, False, 0)
        self.dpi_scroll_acc = [0.0] * 6
        self.dpis, self.profile_state, self.active_profiles = [], [], []
        self.profile_cards, self.dpi_badges, self.colors = [], [], []
        self.profile_color_container = [Gdk.RGBA() for _ in range(6)]
        self.set_default_colors()
        for index in range(6):
            row = styled(Gtk.Box(orientation=Gtk.Orientation.VERTICAL), "setting-row", "profile-row", f"profile-{index + 1}")
            self.profile_cards.append(row)
            top = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=10)
            radio = Gtk.RadioButton.new_with_label_from_widget(
                self.active_profiles[0] if self.active_profiles else None, f"Profile {index + 1}")
            radio.set_tooltip_text(f"Select profile {index + 1} as the active profile")
            radio.set_hexpand(True)
            self.active_profiles.append(radio)
            top.pack_start(radio, True, True, 0)
            badge = styled(Gtk.Label(label=f"{self.profile_dpi_configs[index]} DPI"), "dpi-badge")
            badge.set_width_chars(8)
            self.dpi_badges.append(badge)
            top.pack_start(badge, False, False, 0)
            color = styled(Gtk.ColorButton(), "profile-color")
            color.set_title(f"Profile {index + 1} LED color")
            color.set_tooltip_text(f"Profile {index + 1} LED color")
            color.get_accessible().set_name(f"Profile {index + 1} LED color")
            color.set_rgba(self.profile_color_container[index])
            color.connect("color-set", self.on_color_changed, index)
            self.colors.append(color)
            top.pack_start(color, False, False, 0)
            enabled = Gtk.Switch()
            enabled.set_valign(Gtk.Align.CENTER)
            enabled.set_active(bool(self.profile_states[index]))
            enabled.set_tooltip_text(f"Include profile {index + 1} in the DPI cycle")
            enabled.get_accessible().set_name(f"Include profile {index + 1} in cycle")
            enabled.connect("notify::active", self.on_state_switched, index)
            self.profile_state.append(enabled)
            top.pack_start(enabled, False, False, 0)
            row.pack_start(top, False, False, 0)
            scale = Gtk.Scale.new_with_range(Gtk.Orientation.HORIZONTAL, 0, len(self.supported_dpis) - 1, 1)
            scale.set_draw_value(False)
            scale.set_round_digits(0)
            scale.set_value(self.dpi_to_index(self.profile_dpi_configs[index]))
            scale.get_accessible().set_name(f"Profile {index + 1} DPI")
            scale.set_tooltip_text(f"{self.profile_dpi_configs[index]} DPI · drag, scroll or use arrow keys")
            scale.connect("value-changed", self.on_dpi_changed, index)
            scale.connect("scroll-event", self.on_dpi_scrolled, index)
            self.dpis.append(scale)
            row.pack_start(scale, False, False, 0)
            body.pack_start(row, False, False, 1)
            self.profile_dpi_configs[index] = self.supported_dpis[int(scale.get_value())]
            self.dpi_badges[index].set_text(f"{self.profile_dpi_configs[index]} DPI")
        self.active_profiles[self.current_active_profile - 1].set_active(True)
        for index, radio in enumerate(self.active_profiles):
            radio.connect("toggled", self.on_active_profile_toggled, index)
        hint = text_label("200–4800 DPI · supported hardware steps only. Profile colors are independent of the app theme.",
                          "section-hint", wrap=True)
        content.pack_start(hint, False, False, 0)
        return self.wrap_page(content, "dpi")

    def build_buttons_page(self):
        content = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=24)
        section, body = self.make_section("Button assignments", "Physical button on the left, reported action on the right.")
        content.pack_start(section, False, False, 0)
        self.button_states = list(fire_key.BUTTONS)
        for key in ("left", "right", "middle", "forward", "backward"):
            combo = self.make_combo(self.button_states, self.current_buttons_state[key],
                                    lambda widget, name=key: self.on_button_state_changed(widget, name),
                                    {name: name.capitalize() + " click" for name in self.button_states})
            setattr(self, key + "_button", combo)
            body.pack_start(self.make_row(key.capitalize() + " button", combo), False, False, 0)
        section, body = self.make_section("Scroll wheel", "Use the wheel for scrolling or system volume.")
        content.pack_start(section, False, False, 0)
        self.scrollwheel_states = ["Scroll", "Volume"]
        self.scrollwheel = self.make_combo(self.scrollwheel_states, self.current_scrollwheel_state,
                                           self.on_scrollwheel_state_changed)
        body.pack_start(self.make_row("Wheel mode", self.scrollwheel), False, False, 0)
        return self.wrap_page(content, "buttons")

    def build_lighting_page(self):
        content = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=24)
        section, body = self.make_section("Lighting effect", "These settings change the mouse LEDs, not the desktop colors.")
        content.pack_start(section, False, False, 0)
        self.schemes = ["Fixed", "Cyclic", "Static", "Off"]
        self.scheme_combo = self.make_combo(self.schemes, self.rgb_color_change_scheme, self.on_scheme_changed)
        body.pack_start(self.make_row("Effect", self.scheme_combo), False, False, 0)
        self.scheme_timers = [1, 2, 3, 4, 5, 6]
        self.scheme_timer_combo = self.make_combo(self.scheme_timers, self.current_scheme_timer,
                                                 self.on_current_scheme_timer_changed,
                                                 {1: "1 · Slowest", 6: "6 · Fastest"})
        body.pack_start(self.make_row("Effect speed", self.scheme_timer_combo, "Applies to fixed and cyclic effects."), False, False, 0)
        self.cyclic_section, body = self.make_section("Effect colors", "Choose the colors available to the animated effects.")
        content.pack_start(self.cyclic_section, False, False, 0)
        flow = styled(Gtk.FlowBox(), "color-options")
        flow.set_selection_mode(Gtk.SelectionMode.NONE)
        flow.set_min_children_per_line(2)
        flow.set_max_children_per_line(4)
        flow.set_homogeneous(True)
        self.cyclic_colors_state = []
        for name, enabled in self.cyclic_colors.items():
            check = Gtk.CheckButton(label=name)
            check.set_active(bool(enabled))
            check.connect("toggled", self.on_cyclic_color_changed)
            self.cyclic_colors_state.append(check)
            flow.add(check)
        body.pack_start(flow, False, False, 0)
        self._refresh_lighting_sensitivity()
        return self.wrap_page(content, "lighting")

    def build_firekey_page(self):
        content = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=24)
        section, body = self.make_section("Background service", "Fire Key changes take effect immediately, without Apply.")
        content.pack_start(section, False, False, 0)
        self.fire_key_switch = Gtk.Switch()
        self.fire_key_switch.set_active(self.fire_key_enabled)
        self.fire_key_switch.connect("notify::active", self.on_fire_key_switch_toggled)
        body.pack_start(self.make_row("Enable Fire Key", self.fire_key_switch,
                                      "Keeps running after this window is closed."), False, False, 0)
        section, body = self.make_section("Click behavior")
        content.pack_start(section, False, False, 0)
        self.fire_mode_combo = self.make_fire_combo(fire_key.MODES, self.fire_key_mode, self.on_fire_mode_changed)
        self.fire_trigger_combo = self.make_fire_combo(fire_key.BUTTONS, self.fire_key_trigger, self.on_fire_trigger_changed)
        self.fire_target_combo = self.make_fire_combo(fire_key.BUTTONS, self.fire_key_target, self.on_fire_target_changed)
        self.fire_cps_spin = Gtk.SpinButton.new_with_range(1, 50, 1)
        self.fire_cps_spin.set_value(self.fire_key_cps)
        self.fire_cps_spin.connect("value-changed", self.on_fire_cps_changed)
        self.fire_delay_spin = Gtk.SpinButton.new_with_range(5, 100, 5)
        self.fire_delay_spin.set_value(self.fire_key_delay)
        self.fire_delay_spin.connect("value-changed", self.on_fire_delay_changed)
        for title, widget, description in (
            ("Mode", self.fire_mode_combo, None),
            ("Trigger button", self.fire_trigger_combo, "The physical button that activates Fire Key."),
            ("Output click", self.fire_target_combo, None),
            ("Clicks per second", self.fire_cps_spin, "1–50 CPS · auto-clicker modes only."),
            ("Double-click delay", self.fire_delay_spin, "5–100 ms · double-click mode only."),
        ):
            body.pack_start(self.make_row(title, widget, description), False, False, 0)
        content.pack_start(text_label("Requires evdev and permission to access the mouse and /dev/uinput.",
                                      "section-hint", wrap=True), False, False, 0)
        self._refresh_firekey_sensitivity()
        return self.wrap_page(content, "firekey")

    # ------------------------------------------------------------- Live detail
    def build_detail_pane(self, name):
        box = styled(Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=12), "detail-pane")
        box.set_valign(Gtk.Align.START)
        titles = {"dpi": "Profile preview", "buttons": "Your controls", "lighting": "Lighting preview", "firekey": "Fire Key setup"}
        box.pack_start(text_label(titles[name], "detail-title"), False, False, 0)
        summary = text_label("", "setting-description", wrap=True)
        box.pack_start(summary, False, False, 0)
        drawing = MousePreview(self, name)
        box.pack_start(drawing, False, False, 0)
        caption = text_label("Schematic · local settings preview", "detail-caption", wrap=True)
        caption.set_xalign(0.5)
        box.pack_start(caption, False, False, 0)
        values = styled(Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=12), "detail-values")
        box.pack_start(values, False, False, 0)
        keys = {
            "dpi": ("Active profile", "Resolution", "Profiles in cycle"),
            "buttons": ("Physical button", "Reports as", "Wheel mode"),
            "lighting": ("Effect", "Speed", "Effect colors"),
            "firekey": ("Service", "Trigger", "Output", "Mode"),
        }
        labels = []
        for key in keys[name]:
            row = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=8)
            row.pack_start(text_label(key, "detail-key"), True, True, 0)
            value = text_label("", "detail-value", wrap=True)
            value.set_xalign(1)
            value.set_max_width_chars(24)
            row.pack_end(value, True, True, 0)
            labels.append(value)
            values.pack_start(row, False, False, 0)
        extras = []
        if name == "dpi":
            shortcuts = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=8)
            self.profile_shortcuts = []
            for index in range(6):
                button = styled(Gtk.Button(label=str(index + 1)), "profile-shortcut")
                button.set_tooltip_text(f"Select profile {index + 1}")
                button.get_accessible().set_name(f"Select profile {index + 1}")
                button.connect("clicked", lambda _button, i=index: self.active_profiles[i].set_active(True))
                self.profile_shortcuts.append(button)
                shortcuts.pack_start(button, True, True, 0)
            box.pack_start(shortcuts, False, False, 4)
            extras.append(shortcuts)
        notes = {
            "dpi": "Preview updates as you edit. Apply writes the selected profile and all six DPI settings to the mouse.",
            "buttons": "The highlighted button is the last assignment you edited. Apply writes your mappings to the mouse.",
            "lighting": "A still preview of the selected effect. Apply writes the lighting settings to the mouse.",
            "firekey": "The trigger is highlighted while enabled. This software feature runs independently of the mouse's saved settings.",
        }
        note = text_label(notes[name], "detail-caption", wrap=True)
        box.pack_start(note, False, False, 4)
        self._details[name] = dict(drawing=drawing, values=labels, summary=summary)
        return box, [drawing, caption, values, note] + extras, summary

    def update_profile_preview(self, profile=None):
        if not hasattr(self, "profile_preview_value"):
            return
        index = self.current_active_profile - 1
        dpi = self.profile_dpi_configs[index]
        self.profile_preview_value.set_text(f"Profile {index + 1} · {dpi} DPI")
        for number, row in enumerate(getattr(self, "profile_cards", [])):
            style = row.get_style_context()
            (style.add_class if number == index else style.remove_class)("active-profile")
        for number, button in enumerate(getattr(self, "profile_shortcuts", [])):
            style = button.get_style_context()
            (style.add_class if number == index else style.remove_class)("selected")
        cycle = sum(self.profile_states)
        values = {
            "dpi": [f"Profile {index + 1}", f"{dpi} DPI", f"{cycle} of 6"],
            "buttons": [self.preview_button.capitalize(), self.current_buttons_state[self.preview_button].capitalize(), self.current_scrollwheel_state],
            "lighting": [self.rgb_color_change_scheme,
                         str(self.current_scheme_timer) if self.rgb_color_change_scheme in ("Fixed", "Cyclic") else "Not used",
                         f"{sum(self.cyclic_colors.values())} selected"],
            "firekey": ["Enabled" if self.fire_key_enabled else "Disabled", self.fire_key_trigger.capitalize(),
                        self.fire_key_target.capitalize(), self.fire_key_mode],
        }
        summaries = {
            "dpi": f"Profile {index + 1} · {dpi} DPI · {cycle} profiles in cycle",
            "buttons": f"{self.preview_button.capitalize()} → {self.current_buttons_state[self.preview_button].capitalize()} · {self.current_scrollwheel_state} wheel",
            "lighting": f"{self.rgb_color_change_scheme} effect · {sum(self.cyclic_colors.values())} colors selected",
            "firekey": f"{'Enabled' if self.fire_key_enabled else 'Disabled'} · {self.fire_key_mode} · {self.fire_key_trigger.capitalize()} → {self.fire_key_target.capitalize()}",
        }
        for name, detail in self._details.items():
            for label, value in zip(detail["values"], values[name]):
                label.set_text(value)
            detail["summary"].set_text(summaries[name])
            detail["drawing"].queue_draw()

    # --------------------------------------------------------- UI state / USB
    def changed(self):
        if self._loading:
            return
        self._unsaved = self._pending = True
        self.footer_status.set_text("Unsaved changes")
        self.update_profile_preview()

    def show_feedback(self, message, error=False):
        self.feedback_label.set_text(message)
        style = self.feedback_box.get_style_context()
        (style.add_class if error else style.remove_class)("error")
        self.feedback_icon.set_from_icon_name(
            "dialog-warning-symbolic" if error else "dialog-information-symbolic", Gtk.IconSize.BUTTON)
        self.feedback.set_reveal_child(True)

    def set_device_status(self, state):
        self._device_state = state
        connected = state == 1 and self.mouse is not None
        label = "Mouse connected" if connected else (
            "USB access needed" if state == -1 else "Mouse disconnected")
        self.device_status.set_text(label)
        style = self.status_box.get_style_context()
        (style.add_class if connected else style.remove_class)("online")
        image = "network-wired-symbolic" if connected else "network-wired-disconnected-symbolic"
        self.device_status_icon.set_from_icon_name(image, Gtk.IconSize.MENU)
        self.rail_status.set_from_icon_name(image, Gtk.IconSize.BUTTON)
        self.rail_status.set_tooltip_text(label)
        self.apply_button.set_label("Apply to mouse" if connected else "Save locally")
        reason = ("Apply to mouse and save config · Ctrl+Enter" if connected else
                  "USB permission is required. Install the included udev rule, then reconnect." if state == -1 else
                  "Connect your Fantech X9 Thor to apply. You can still edit and save locally.")
        self.apply_button.set_tooltip_text(reason if connected else "Save on this computer only · Ctrl+Enter")
        self.status_box.set_tooltip_text(reason)

    def probe_device(self):
        try:
            self.find_device()
            return self.device_state()
        except (OSError, driver_backend.usb.core.USBError):
            self.mouse = None
            return -2

    def poll_device_status(self):
        if self._destroyed:
            return False
        self.set_device_status(self.probe_device())
        return True

    def reconfigure_button_clicked(self, _button):
        state = self.probe_device()
        self.set_device_status(state)
        if state == 1:
            self.show_feedback("Mouse reconnected. Your edits are unchanged.")
        elif state == -1:
            self.show_feedback("USB access denied. Install 99-fantech-x9.rules, reload udev and reconnect the mouse.", error=True)
        else:
            self.show_feedback("Mouse not found. Reconnect the USB cable; you can still edit and save your config.")

    def on_apply_button_clicked(self, _button):
        # A reconnect must never turn a click on Save locally into a USB write.
        if self._device_state != 1 or self.mouse is None:
            self.save_local_config()
            return
        state = self.probe_device()
        self.set_device_status(state)
        if state != 1 or self.mouse is None:
            self.show_feedback("Cannot apply. Check the USB connection and permissions, then reconnect the mouse.", error=True)
            return
        self.apply_button.set_sensitive(False)
        try:
            self.conquer()
            for index, dpi in enumerate(self.profile_dpi_configs, start=1):
                self.send_payload(self.create_dpi_profile_config(dpi, index))
            for index, color in enumerate(self.profile_color_container, start=1):
                self.send_payload(self.create_color_profile_config(
                    index, int(color.red * 255), int(color.green * 255), int(color.blue * 255)))
            self.send_payload(self.create_rgb_lights_config(self.rgb_color_change_scheme, self.current_scheme_timer))
            self.send_payload(self.create_scrollwheel_config(self.current_scrollwheel_state))
            for source, target in self.current_buttons_state.items():
                self.send_payload(self.create_button_config(source, target))
        except (OSError, driver_backend.usb.core.USBError, ValueError, AttributeError) as exception:
            self.show_feedback(f"Could not apply all settings: {exception}. Reconnect and try again.", error=True)
            return
        finally:
            self.liberate()
            self.apply_button.set_sensitive(True)
            self.set_device_status(self.probe_device())
        self._pending = False
        self.save_local_config(applied=True)

    # ------------------------------------------------------- Settings storage
    def startup(self):
        self._device_state = self.probe_device()
        if Path(self.config_location).is_file():
            try:
                self.retrieve_configs()
            except (OSError, configparser.Error) as exception:
                self._startup_error = f"Could not read config: {exception}. Defaults are available; saving will replace the file."

    def save_configs(self):
        config = configparser.ConfigParser()
        profiles = [f"profile_{i}" for i in range(1, 7)]
        config["Active_Profile"] = {"Profile": str(self.current_active_profile)}
        config["Profile_DPIs"] = dict(zip(profiles, map(str, self.profile_dpi_configs)))
        config["Profile_States"] = dict(zip(profiles, map(str, self.profile_states)))
        config["Profile_Colors"] = dict(zip(profiles, self.profile_color_configs))
        config["Color_Scheme"] = {"type": self.rgb_color_change_scheme, "duration": str(self.current_scheme_timer)}
        config["Cyclic_Colors"] = {key: str(value) for key, value in self.cyclic_colors.items()}
        config["Scroll_Wheel"] = {"type": self.current_scrollwheel_state}
        config["Button_Config"] = self.current_buttons_state
        config["Appearance"] = {"theme": self.theme_mode}
        with open(self.config_location, "w") as handle:
            config.write(handle)

    def retrieve_configs(self):
        config = configparser.ConfigParser()
        with open(self.config_location) as handle:
            config.read_file(handle)

        def integer(section, key, default, low, high):
            try:
                return max(low, min(high, config.getint(section, key, fallback=default)))
            except ValueError:
                return default

        def choice(section, key, default, choices):
            value = config.get(section, key, fallback=default)
            return value if value in choices else default

        self.current_active_profile = integer("Active_Profile", "profile", self.current_active_profile, 1, 6)
        for index in range(6):
            key = f"profile_{index + 1}"
            self.profile_dpi_configs[index] = self.find_closest_dpi(integer(
                "Profile_DPIs", key, self.profile_dpi_configs[index], 200, 4800))
            self.profile_states[index] = integer("Profile_States", key, self.profile_states[index], 0, 1)
            value = config.get("Profile_Colors", key, fallback=self.profile_color_configs[index])
            parsed = Gdk.RGBA()
            if parsed.parse(value):
                self.profile_color_configs[index] = value
        self.rgb_color_change_scheme = choice("Color_Scheme", "type", self.rgb_color_change_scheme, ("Fixed", "Cyclic", "Static", "Off"))
        self.current_scheme_timer = integer("Color_Scheme", "duration", self.current_scheme_timer, 1, 6)
        for name in self.cyclic_colors:
            self.cyclic_colors[name] = integer("Cyclic_Colors", name.lower(), self.cyclic_colors[name], 0, 1)
        self.current_scrollwheel_state = choice("Scroll_Wheel", "type", self.current_scrollwheel_state, ("Scroll", "Volume"))
        for name, default in self.current_buttons_state.items():
            self.current_buttons_state[name] = choice("Button_Config", name, default, fire_key.BUTTONS)
        self.theme_mode = choice("Appearance", "theme", self.theme_mode, ("System", "Light", "Dark"))

    def save_local_config(self, *, applied=False):
        try:
            self.save_configs()
        except (OSError, configparser.Error) as exception:
            message = f"Could not save config: {exception}"
            if isinstance(exception, PermissionError):
                message = (f"Could not save config to {self.config_location}. "
                           "Check write permissions for the file and folder, then retry with Ctrl+S. Your edits are unchanged.")
            if applied:
                self._unsaved = True
                self.footer_status.set_text("Applied · config not saved")
                message = "Applied to mouse. " + message
            self.show_feedback(message, error=True)
            return
        self._unsaved = False
        if applied:
            self.footer_status.set_text("Applied and saved")
            self.show_feedback(f"Applied to mouse and saved to {self.config_location}.")
            return
        self.footer_status.set_text("Saved locally" + (" · not applied" if self._pending else ""))
        self.show_feedback(f"Config saved to {self.config_location}. Saving does not write to the mouse.")

    # ---------------------------------------------------------- Hardware draft
    def on_active_profile_toggled(self, button, profile):
        if button.get_active():
            self.current_active_profile = profile + 1
            self.changed()

    def on_state_switched(self, switch, _param, profile):
        self.profile_states[profile] = int(switch.get_active())
        self.changed()

    def on_state_toggled(self, button, profile):
        self.profile_states[profile] = int(button.get_active())
        self.changed()

    def dpi_to_index(self, dpi):
        return self.supported_dpis.index(self.find_closest_dpi(dpi))

    def on_dpi_format(self, _scale, value):
        return str(self.supported_dpis[max(0, min(len(self.supported_dpis) - 1, int(round(value))))])

    def on_dpi_changed(self, scale, profile):
        index = max(0, min(len(self.supported_dpis) - 1, int(round(scale.get_value()))))
        self.profile_dpi_configs[profile] = self.supported_dpis[index]
        self.dpi_badges[profile].set_text(f"{self.supported_dpis[index]} DPI")
        scale.set_tooltip_text(f"{self.supported_dpis[index]} DPI · drag, scroll or use arrow keys")
        self.changed()

    def on_dpi_scrolled(self, scale, event, profile):
        step = 0
        if event.direction == Gdk.ScrollDirection.UP:
            step = 1
        elif event.direction == Gdk.ScrollDirection.DOWN:
            step = -1
        elif event.direction == Gdk.ScrollDirection.SMOOTH:
            ok, _dx, dy = event.get_scroll_deltas()
            if ok:
                self.dpi_scroll_acc[profile] -= dy
                if abs(self.dpi_scroll_acc[profile]) >= 1:
                    step = 1 if self.dpi_scroll_acc[profile] > 0 else -1
                    self.dpi_scroll_acc[profile] = 0
        if step:
            value = max(0, min(len(self.supported_dpis) - 1, round(scale.get_value()) + step))
            scale.set_value(value)
        return True

    def on_color_changed(self, color, profile):
        self.profile_color_container[profile] = color.get_rgba()
        self.profile_color_configs[profile] = color.get_rgba().to_string()
        self.changed()

    def set_default_colors(self):
        for index, color in enumerate(self.profile_color_configs):
            self.profile_color_container[index].parse(color)

    def on_button_state_changed(self, combo, button_name):
        value = combo.get_active_id()
        if value in fire_key.BUTTONS:
            self.current_buttons_state[button_name] = value
            self.preview_button = button_name
            self.changed()

    def on_scrollwheel_state_changed(self, combo):
        value = combo.get_active_id()
        if value in self.scrollwheel_states:
            self.current_scrollwheel_state = value
            self.changed()

    def _refresh_lighting_sensitivity(self):
        animated = self.rgb_color_change_scheme in ("Fixed", "Cyclic")
        self._control_rows[self.scheme_timer_combo].set_sensitive(animated)
        self.cyclic_section.set_sensitive(animated)

    def on_scheme_changed(self, combo):
        value = combo.get_active_id()
        if value in self.schemes:
            self.rgb_color_change_scheme = value
            self._refresh_lighting_sensitivity()
            self.changed()

    def on_current_scheme_timer_changed(self, combo):
        value = combo.get_active_id()
        if value:
            self.current_scheme_timer = int(value)
            self.changed()

    def on_cyclic_color_changed(self, button):
        self.cyclic_colors[button.get_label()] = int(button.get_active())
        self.changed()

    # ------------------------------------------------------------- Appearance
    def on_theme_press(self, gesture, sequence):
        gesture.set_state(Gtk.EventSequenceState.CLAIMED)
        self.set_focus_visible(False)
        self.theme_scale.grab_focus()
        self.on_theme_drag(gesture, sequence)

    def on_theme_drag(self, gesture, sequence):
        valid, x, _ = gesture.get_point(sequence)
        if not valid:
            return
        count = len(self.theme_modes)
        slot_width = self.theme_scale.get_allocated_width() / count
        index = max(0, min(int(x / slot_width), count - 1))
        self.theme_scale.set_value(self.theme_slot(index))

    def theme_slot(self, position):
        if self.theme_scale.get_direction() == Gtk.TextDirection.RTL:
            return len(self.theme_modes) - 1 - position
        return position

    def draw_theme_indicator(self, scale, cr):
        slot = scale.get_allocated_width() / len(self.theme_modes)
        height = scale.get_allocated_height()
        position = self.theme_slot(self._theme_position)
        color = Gdk.RGBA()
        color.parse(self.palette["accent"])
        cr.set_source_rgba(color.red, color.green, color.blue, 0.28)
        cr.arc((position + 0.5) * slot, height / 2, min(slot, height) / 2 - 2, 0, math.tau)
        cr.fill()
        return False

    def slide_theme_indicator(self, scale, target):
        if self._theme_tick is not None:
            scale.remove_tick_callback(self._theme_tick)
            self._theme_tick = None
        if not scale.get_mapped() or not scale.get_settings().get_property("gtk-enable-animations"):
            self._theme_position = target
            scale.queue_draw()
            return

        origin = self._theme_position
        last_frame = scale.get_frame_clock().get_frame_time()
        elapsed = 0

        def advance(widget, clock):
            nonlocal last_frame, elapsed
            # A slow GTK restyle must not consume the entire slide in one frame.
            now = clock.get_frame_time()
            elapsed += min(now - last_frame, 40_000)
            last_frame = now
            t = min(1.0, elapsed / 220_000)
            if not widget.get_settings().get_property("gtk-enable-animations"):
                t = 1.0
            self._theme_position = origin + (target - origin) * t * t * (3 - 2 * t)
            widget.queue_draw()
            if t >= 1:
                self._theme_tick = None
                return False
            return True

        self._theme_tick = scale.add_tick_callback(advance)

    def on_theme_changed(self, scale):
        mode = self.theme_modes[round(scale.get_value())]
        if mode == self.theme_mode:
            return
        self.theme_mode = mode
        self.slide_theme_indicator(scale, round(scale.get_value()))
        scale.get_accessible().set_name(f"Color scheme: {mode}")
        self._unsaved = True
        self.footer_status.set_text("Unsaved changes")
        self.request_theme()

    def request_theme(self, wallpaper=None):
        self._theme_request += 1
        generation, mode = self._theme_request, self.theme_mode

        def resolve():
            palette = _THEME_CONTROLLER.resolve(mode, wallpaper=wallpaper)
            GLib.idle_add(self.finish_theme, generation, mode, palette)

        threading.Thread(target=resolve, daemon=True, name="wallpaper-theme").start()

    def finish_theme(self, generation, mode, palette):
        if self._destroyed or generation != self._theme_request:
            return False
        if palette != self.palette:
            self.start_theme_reveal()
            self.queue_draw()
        self.palette = apply_custom_theme(mode, palette=palette)
        return False

    def start_theme_reveal(self):
        scale = self.theme_scale
        if not scale.get_mapped() or not self.get_settings().get_property("gtk-enable-animations"):
            self.stop_theme_reveal()
            return

        # Capture the current composite before retiring an interrupted transition.
        self.check_resize()
        width, height = self.get_allocated_width(), self.get_allocated_height()
        factor = self.get_scale_factor()
        snapshot = self.get_window().create_similar_surface(cairo.CONTENT_COLOR_ALPHA, width, height)
        self.draw(cairo.Context(snapshot))
        self.stop_theme_reveal()

        # Leave the whole picker live so the indicator can keep sliding under its icons.
        inner = scale.get_allocated_width() / 2
        x, y = scale.translate_coordinates(self, int(inner), scale.get_allocated_height() // 2)
        outer = math.hypot(max(x, width - x), max(y, height - y))
        mask = theme_reveal_mask()
        radius = inner
        start = None

        def paint(window, cr):
            nonlocal start
            if (window.get_allocated_width(), window.get_allocated_height(),
                    window.get_scale_factor()) != (width, height, factor):
                self.stop_theme_reveal()
                return False
            # Start after GTK has laid out and painted the new styles.
            if start is None:
                start = GLib.get_monotonic_time()
            zoom = 100 / radius
            mask.set_matrix(cairo.Matrix(zoom, 0, 0, zoom, 128 - x * zoom, 128 - y * zoom))
            cr.set_operator(cairo.OPERATOR_ATOP)
            cr.set_source_surface(snapshot)
            cr.mask(mask)
            return False

        def advance(window, clock):
            nonlocal radius
            if start is None:
                return True
            t = max(0, (clock.get_frame_time() - start) / 360_000)
            if t >= 1 or not window.get_settings().get_property("gtk-enable-animations"):
                self.stop_theme_reveal()
                return False
            # Skip the square already inside the old clear circle and everything
            # beyond the new mask's feathered edge (128 units per 100 of radius).
            inside = int(radius * 0.70)
            radius = outer - (outer - inner) * (1 - t) ** 1.4
            edge = math.ceil(radius * 1.28)
            damage = cairo.Region(cairo.RectangleInt(x - edge, y - edge, 2 * edge, 2 * edge))
            damage.subtract(cairo.RectangleInt(x - inside, y - inside, 2 * inside, 2 * inside))
            window.queue_draw_region(damage)
            return True

        self.get_style_context().add_class("theme-transition")
        self._theme_reveal = self.connect_after("draw", paint), self.add_tick_callback(advance)

    def stop_theme_reveal(self, *_args):
        if self._theme_reveal is None:
            return
        draw, tick = self._theme_reveal
        self._theme_reveal = None
        self.disconnect(draw)
        self.remove_tick_callback(tick)
        self.get_style_context().remove_class("theme-transition")
        self.queue_draw()

    # --------------------------------------------------------------- Fire Key
    def _refresh_firekey_sensitivity(self):
        double = self.fire_key_mode == "Double Click"
        for widget in (self.fire_mode_combo, self.fire_trigger_combo, self.fire_target_combo):
            self._control_rows[widget].set_sensitive(self.fire_key_enabled)
        self._control_rows[self.fire_cps_spin].set_sensitive(self.fire_key_enabled and not double)
        self._control_rows[self.fire_delay_spin].set_sensitive(self.fire_key_enabled and double)

    def on_fire_key_switch_toggled(self, switch, _param):
        self.fire_key_enabled = switch.get_active()
        self._refresh_firekey_sensitivity()
        self.apply_fire_key()

    def on_fire_mode_changed(self, combo):
        self.fire_key_mode = combo.get_active_id()
        self._refresh_firekey_sensitivity()
        self.apply_fire_key()

    def on_fire_trigger_changed(self, combo):
        self.fire_key_trigger = combo.get_active_id()
        self.apply_fire_key()

    def on_fire_target_changed(self, combo):
        self.fire_key_target = combo.get_active_id()
        self.apply_fire_key()

    def on_fire_cps_changed(self, spin):
        self.fire_key_cps = spin.get_value_as_int()
        self.apply_fire_key()

    def on_fire_delay_changed(self, spin):
        self.fire_key_delay = spin.get_value_as_int()
        self.apply_fire_key()

    def apply_fire_key(self):
        if self._loading:
            return
        self.update_profile_preview()
        try:
            fire_key.save_settings({"enabled": self.fire_key_enabled, "mode": self.fire_key_mode,
                                    "trigger": self.fire_key_trigger, "target": self.fire_key_target,
                                    "cps": self.fire_key_cps, "double_delay_ms": self.fire_key_delay})
            if not self.fire_key_enabled:
                fire_key.stop_daemon()
                return
            if fire_key.daemon_pid() is None:
                fire_key.clear_status()
                fire_key.start_daemon()
                self._sources.append(GLib.timeout_add(1500, self.check_fire_key_status))
        except OSError as exception:
            self.show_fire_key_error(str(exception))

    def check_fire_key_status(self):
        if self._destroyed or not self.fire_key_enabled:
            return False
        status = fire_key.read_status()
        if status.startswith("error"):
            self.show_fire_key_error(status.removeprefix("error:").strip())
        elif fire_key.daemon_pid() is None:
            self.show_fire_key_error("Service stopped. Check " + fire_key.LOG_FILE)
        return False

    def show_fire_key_error(self, message):
        if self.fire_key_switch.get_active():
            self.fire_key_switch.set_active(False)
        self.show_feedback("Fire Key could not start: " + message, error=True)

    # ------------------------------------------------------------ Native keys
    def on_key_pressed(self, _window, event):
        if not event.state & Gdk.ModifierType.CONTROL_MASK:
            return False
        if event.keyval in (Gdk.KEY_b, Gdk.KEY_B):
            self.sidebar_toggle.set_active(not self.sidebar_toggle.get_active())
            return True
        if event.keyval in (Gdk.KEY_s, Gdk.KEY_S):
            self.save_local_config()
            return True
        if event.keyval in (Gdk.KEY_Return, Gdk.KEY_KP_Enter):
            self.on_apply_button_clicked(None)
            return True
        if event.keyval in (Gdk.KEY_Tab, Gdk.KEY_ISO_Left_Tab, Gdk.KEY_Page_Down, Gdk.KEY_Page_Up):
            names = [page[0] for page in PAGES]
            reverse = event.keyval in (Gdk.KEY_ISO_Left_Tab, Gdk.KEY_Page_Up) or bool(event.state & Gdk.ModifierType.SHIFT_MASK)
            index = names.index(self.stack.get_visible_child_name())
            self.set_active_navigation(names[(index + (-1 if reverse else 1)) % len(names)])
            return True
        return False

    def on_quit_signal(self):
        self.destroy()
        Gtk.main_quit()
        return False

    def on_destroy(self, *_args):
        self._destroyed = True
        self.stop_theme_reveal()
        self._wallpaper_watcher.close()
        if self._wallpaper_monitor:
            self._wallpaper_monitor.cancel()
        for source in self._sources:
            if GLib.MainContext.default().find_source_by_id(source):
                GLib.source_remove(source)
        for source in [self._responsive_source] + [layout["source"] for layout in self._page_layouts]:
            if source is not None and GLib.MainContext.default().find_source_by_id(source):
                GLib.source_remove(source)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description="Fantech X9 Thor mouse settings")
    parser.add_argument("--config", type=Path, help="Path to the shared driver.conf")
    args = parser.parse_args()
    ui = driver_frontend(config_path=args.config)
    ui.connect("destroy", Gtk.main_quit)
    ui.show_all()
    Gtk.main()
