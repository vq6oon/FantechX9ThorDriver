"""A deliberately schematic, read-only preview of the current settings draft."""

import math

import gi

gi.require_version("Gtk", "3.0")
gi.require_version("Gdk", "3.0")
gi.require_version("PangoCairo", "1.0")
from gi.repository import Gdk, Gtk, Pango, PangoCairo


class MousePreview(Gtk.DrawingArea):
    def __init__(self, owner, page):
        super().__init__()
        self.owner = owner
        self.page = page
        self.set_size_request(180, 250)
        self.set_hexpand(True)
        self.set_tooltip_text("Schematic preview of local settings, not a hardware readback")
        self.get_accessible().set_name("Mouse settings schematic")
        self.connect("draw", self.on_draw)

    def on_draw(self, _widget, cr):
        palette = self.owner.palette
        width, height = self.get_allocated_width(), self.get_allocated_height()
        factor = min(width / 300, height / 290)
        cr.translate((width - 300 * factor) / 2, (height - 290 * factor) / 2)
        cr.scale(factor, factor)
        cr.set_line_width(1.5)
        cr.set_line_cap(1)
        cr.set_line_join(1)

        def color(value, alpha=1):
            rgba = Gdk.RGBA()
            rgba.parse(value)
            cr.set_source_rgba(rgba.red, rgba.green, rgba.blue, alpha)

        def body():
            cr.move_to(104, 41)
            cr.curve_to(119, 29, 181, 29, 196, 41)
            cr.curve_to(214, 55, 222, 97, 226, 129)
            cr.curve_to(232, 165, 239, 188, 224, 223)
            cr.curve_to(212, 253, 184, 270, 150, 271)
            cr.curve_to(116, 270, 88, 253, 76, 223)
            cr.curve_to(61, 188, 68, 165, 74, 129)
            cr.curve_to(78, 97, 86, 55, 104, 41)
            cr.close_path()

        color(palette["border_strong"])
        cr.move_to(150, 5)
        cr.line_to(150, 32)
        cr.stroke()
        body()
        color(palette["surface_high"])
        cr.fill_preserve()
        color(palette["border_strong"])
        cr.stroke()

        selected = None
        if self.page == "buttons":
            selected = self.owner.preview_button
        elif self.page == "firekey" and self.owner.fire_key_enabled:
            selected = self.owner.fire_key_trigger

        # Separate physical left/right buttons; highlights follow edited mappings.
        for side in ("left", "right"):
            cr.save()
            if side == "right":
                cr.translate(300, 0)
                cr.scale(-1, 1)
            cr.move_to(145, 43)
            cr.curve_to(126, 40, 111, 42, 104, 51)
            cr.curve_to(94, 65, 87, 95, 84, 118)
            cr.curve_to(101, 126, 122, 130, 145, 131)
            cr.close_path()
            color(palette["sel"] if selected == side else palette["surface"])
            cr.fill_preserve()
            color(palette["border"])
            cr.stroke()
            cr.restore()

        color(palette["sel"] if selected == "middle" else palette["subtle"])
        self.rounded_rect(cr, 142, 61, 16, 37, 8)
        cr.fill_preserve()
        color(palette["border_strong"])
        cr.stroke()
        for y in (71, 78, 85):
            cr.move_to(147, y)
            cr.line_to(153, y)
        cr.stroke()

        color(palette["border_strong"])
        self.rounded_rect(cr, 142, 115, 16, 11, 4)
        cr.stroke()
        for name, y in (("forward", 136), ("backward", 163)):
            self.rounded_rect(cr, 70, y, 7, 20, 3)
            color(palette["secondary"] if selected == name else palette["border_strong"])
            cr.fill()

        profile = self.owner.current_active_profile - 1
        led = self.owner.profile_color_configs[profile]
        if self.page == "lighting":
            if self.owner.rgb_color_change_scheme == "Off":
                led = palette["border"]
            elif self.owner.rgb_color_change_scheme in ("Cyclic", "Fixed"):
                names = [name for name, enabled in self.owner.cyclic_colors.items() if enabled]
                led = names[0].lower() if names else palette["border"]
        # The bright stroke is the configured hardware LED, not a UI accent.
        color(led, 0.85)
        cr.set_line_width(3)
        cr.move_to(79, 168)
        cr.curve_to(69, 220, 100, 260, 150, 262)
        cr.curve_to(200, 260, 231, 220, 221, 168)
        cr.stroke()

        color(palette["text_sub"])
        layout = self.create_pango_layout("X9")
        description = Pango.FontDescription()
        description.set_family(self.get_pango_context().get_font_description().get_family())
        description.set_absolute_size(25 * Pango.SCALE)
        description.set_weight(Pango.Weight.MEDIUM)
        layout.set_font_description(description)
        text_width, _ = layout.get_pixel_size()
        cr.move_to(150 - text_width / 2, 184)
        PangoCairo.show_layout(cr, layout)
        color(palette["border_strong"])
        cr.set_line_width(1.5)
        cr.arc(150, 229, 2, 0, 2 * math.pi)
        cr.fill()
        return False

    @staticmethod
    def rounded_rect(cr, x, y, width, height, radius):
        cr.new_sub_path()
        for cx, cy, start in (
            (x + width - radius, y + radius, -math.pi / 2),
            (x + width - radius, y + height - radius, 0),
            (x + radius, y + height - radius, math.pi / 2),
            (x + radius, y + radius, math.pi),
        ):
            cr.arc(cx, cy, radius, start, start + math.pi / 2)
        cr.close_path()
