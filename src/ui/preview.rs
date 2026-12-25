//! The schematic reflects the unsaved draft. The mouse has no settings readback.
use super::{App, Horizontal, Page, Vertical, accessible, class, label, styled};
use crate::{
    config::{Button, COLORS, Config, Effect, rgb},
    fire,
};
use gtk::{
    cairo::{self, Context},
    gdk,
    glib::Propagation,
    pango,
    prelude::*,
};
use std::{
    f64::consts::{FRAC_PI_2, PI, TAU},
    rc::Weak,
};

pub(super) struct Preview {
    pub panel: gtk::Box,
    page: Page,
    summary: gtk::Label,
    drawing: gtk::DrawingArea,
    values: Vec<gtk::Label>,
    shortcuts: Vec<gtk::Button>,
}

impl Preview {
    pub fn new(app: &Weak<App>, page: Page, radios: &[gtk::RadioButton]) -> Self {
        let (title, keys, note): (_, &[&str], _) = match page {
            Page::Dpi => (
                "Profile preview",
                &["Active profile", "Resolution", "Profiles in cycle"],
                "Preview updates as you edit. Apply writes the selected profile and all six DPI settings to the mouse.",
            ),
            Page::Buttons => (
                "Your controls",
                &["Physical button", "Reports as", "Wheel mode"],
                "The highlighted button is the last assignment you edited. Apply writes your mappings to the mouse.",
            ),
            Page::Lighting => (
                "Lighting preview",
                &["Effect", "Speed", "Effect colors"],
                "A still preview of the selected effect. Apply writes the lighting settings to the mouse.",
            ),
            Page::Fire => (
                "Fire Key setup",
                &["Service", "Trigger", "Output", "Mode"],
                "The trigger is highlighted while enabled. This software feature runs independently of the mouse's saved settings.",
            ),
        };
        let panel = styled(gtk::Box::new(Vertical, 12), "detail-pane");
        panel.set_valign(gtk::Align::Start);
        panel.pack_start(&label(title, "detail-title", false), false, false, 0);
        let summary = label("", "setting-description", true);
        summary.set_no_show_all(true);
        panel.pack_start(&summary, false, false, 0);
        let drawing = gtk::DrawingArea::new();
        drawing.set_size_request(180, 250);
        drawing.set_hexpand(true);
        drawing.set_tooltip_text(Some(
            "Schematic preview of local settings, not a hardware readback",
        ));
        accessible(&drawing, "Mouse settings schematic");
        let weak = app.clone();
        drawing.connect_draw(move |area, cr| {
            if let Some(app) = weak.upgrade()
                && let Err(e) = draw(&app, page, area, cr)
            {
                eprintln!("Could not draw mouse preview: {e}");
            }
            Propagation::Proceed
        });
        panel.pack_start(&drawing, false, false, 0);
        let caption = label("Schematic · local settings preview", "detail-caption", true);
        caption.set_xalign(0.5);
        panel.pack_start(&caption, false, false, 0);
        let list = styled(gtk::Box::new(Vertical, 12), "detail-values");
        panel.pack_start(&list, false, false, 0);
        let values = keys
            .iter()
            .map(|key| {
                let row = gtk::Box::new(Horizontal, 8);
                row.pack_start(&label(key, "detail-key", false), true, true, 0);
                let value = label("", "detail-value", true);
                value.set_xalign(1.);
                value.set_max_width_chars(24);
                row.pack_end(&value, true, true, 0);
                list.pack_start(&row, false, false, 0);
                value
            })
            .collect();
        let mut shortcuts = Vec::new();
        if page == Page::Dpi {
            let buttons = gtk::Box::new(Horizontal, 8);
            for (i, radio) in radios.iter().enumerate() {
                let n = i + 1;
                let button = styled(gtk::Button::with_label(&n.to_string()), "profile-shortcut");
                let title = format!("Select profile {n}");
                button.set_tooltip_text(Some(&title));
                accessible(&button, &title);
                let radio = radio.clone();
                button.connect_clicked(move |_| radio.set_active(true));
                buttons.pack_start(&button, true, true, 0);
                shortcuts.push(button);
            }
            panel.pack_start(&buttons, false, false, 4);
        }
        panel.pack_start(&label(note, "detail-caption", true), false, false, 4);
        Self {
            panel,
            page,
            summary,
            drawing,
            values,
            shortcuts,
        }
    }

    pub fn compact(&self, compact: bool) {
        class(&self.panel, "compact-detail", compact);
        self.summary.set_visible(compact);
        // Keep just the title and a single summary in the narrow layout.
        for child in self.panel.children().into_iter().skip(2) {
            child.set_visible(!compact);
        }
    }

    fn update(&self, summary: String, values: &[String]) {
        self.summary.set_text(&summary);
        for (label, text) in self.values.iter().zip(values) {
            label.set_text(text);
        }
        self.drawing.queue_draw();
    }

    pub fn refresh(&self, cfg: &Config, fire: fire::Settings, button: Button) {
        match self.page {
            Page::Dpi => {
                for (i, button) in self.shortcuts.iter().enumerate() {
                    class(button, "selected", cfg.active == i);
                }
                let name = format!("Profile {}", cfg.active + 1);
                let dpi = format!("{} DPI", cfg.profiles[cfg.active].dpi);
                let count = cfg.profiles.iter().filter(|p| p.enabled).count();
                self.update(
                    format!("{name} · {dpi} · {count} profiles in cycle"),
                    &[name, dpi, format!("{count} of 6")],
                );
            }
            Page::Buttons => {
                let from = button.title();
                let to = cfg.buttons[button as usize].title();
                self.update(
                    format!("{from} → {to} · {} wheel", cfg.wheel),
                    &[from, to, cfg.wheel.to_string()],
                );
            }
            Page::Lighting => {
                let count = cfg.colors.iter().filter(|&&v| v).count();
                let speed = if cfg.effect.animated() {
                    cfg.speed.to_string()
                } else {
                    "Not used".into()
                };
                self.update(
                    format!("{} effect · {count} colors selected", cfg.effect),
                    &[cfg.effect.to_string(), speed, format!("{count} selected")],
                );
            }
            Page::Fire => {
                let state = if fire.enabled { "Enabled" } else { "Disabled" };
                let (from, to) = (fire.trigger.title(), fire.target.title());
                self.update(
                    format!("{state} · {} · {from} → {to}", fire.mode),
                    &[state.into(), from, to, fire.mode.to_string()],
                );
            }
        }
    }
}

fn rounded(cr: &Context, x: f64, y: f64, w: f64, h: f64, r: f64) {
    cr.new_sub_path();
    for (cx, cy, start) in [
        (x + w - r, y + r, -FRAC_PI_2),
        (x + w - r, y + h - r, 0.),
        (x + r, y + h - r, FRAC_PI_2),
        (x + r, y + r, PI),
    ] {
        cr.arc(cx, cy, r, start, start + FRAC_PI_2);
    }
    cr.close_path();
}

fn draw(app: &App, page: Page, area: &gtk::DrawingArea, cr: &Context) -> Result<(), cairo::Error> {
    let palette = app.appearance.palette.borrow();
    let color = |name| palette.paint(cr, name, 1.);
    let width = f64::from(area.allocated_width());
    let height = f64::from(area.allocated_height());
    let factor = (width / 300.).min(height / 290.);
    cr.translate((width - 300. * factor) / 2., (height - 290. * factor) / 2.);
    cr.scale(factor, factor);
    cr.set_line_width(1.5);
    cr.set_line_cap(cairo::LineCap::Round);
    cr.set_line_join(cairo::LineJoin::Round);
    color("border_strong");
    cr.move_to(150., 5.);
    cr.line_to(150., 32.);
    cr.stroke()?;
    cr.move_to(104., 41.);
    cr.curve_to(119., 29., 181., 29., 196., 41.);
    cr.curve_to(214., 55., 222., 97., 226., 129.);
    cr.curve_to(232., 165., 239., 188., 224., 223.);
    cr.curve_to(212., 253., 184., 270., 150., 271.);
    cr.curve_to(116., 270., 88., 253., 76., 223.);
    cr.curve_to(61., 188., 68., 165., 74., 129.);
    cr.curve_to(78., 97., 86., 55., 104., 41.);
    cr.close_path();
    color("surface_high");
    cr.fill_preserve()?;
    color("border_strong");
    cr.stroke()?;

    let selected = match page {
        Page::Buttons => Some(app.preview_button.get()),
        Page::Fire if app.fire.get().enabled => Some(app.fire.get().trigger),
        _ => None,
    };
    for side in [Button::Left, Button::Right] {
        cr.save()?;
        if side == Button::Right {
            cr.translate(300., 0.);
            cr.scale(-1., 1.);
        }
        cr.move_to(145., 43.);
        cr.curve_to(126., 40., 111., 42., 104., 51.);
        cr.curve_to(94., 65., 87., 95., 84., 118.);
        cr.curve_to(101., 126., 122., 130., 145., 131.);
        cr.close_path();
        color(if selected == Some(side) {
            "sel"
        } else {
            "surface"
        });
        cr.fill_preserve()?;
        color("border");
        cr.stroke()?;
        cr.restore()?;
    }
    color(if selected == Some(Button::Middle) {
        "sel"
    } else {
        "subtle"
    });
    rounded(cr, 142., 61., 16., 37., 8.);
    cr.fill_preserve()?;
    color("border_strong");
    cr.stroke()?;
    for y in [71., 78., 85.] {
        cr.move_to(147., y);
        cr.line_to(153., y);
    }
    cr.stroke()?;
    rounded(cr, 142., 115., 16., 11., 4.);
    cr.stroke()?;
    for (button, y) in [(Button::Forward, 136.), (Button::Backward, 163.)] {
        rounded(cr, 70., y, 7., 20., 3.);
        color(if selected == Some(button) {
            "secondary"
        } else {
            "border_strong"
        });
        cr.fill()?;
    }

    // Only the LED stroke uses hardware colors. All other colors follow the desktop.
    let cfg = app.config.borrow();
    let led = match (page, cfg.effect) {
        (Page::Lighting, Effect::Off) => None,
        (Page::Lighting, Effect::Fixed | Effect::Cyclic) => cfg
            .colors
            .iter()
            .position(|&v| v)
            .and_then(|i| gdk::RGBA::parse(COLORS[i]).ok())
            .map(|c| rgb(&c)),
        _ => Some(cfg.profiles[cfg.active].color),
    };
    if let Some(led) = led {
        let [r, g, b] = led.map(|v| f64::from(v) / 255.);
        cr.set_source_rgba(r, g, b, 0.85);
    } else {
        palette.paint(cr, "border", 0.85);
    }
    cr.set_line_width(3.);
    cr.move_to(79., 168.);
    cr.curve_to(69., 220., 100., 260., 150., 262.);
    cr.curve_to(200., 260., 231., 220., 221., 168.);
    cr.stroke()?;

    color("text_sub");
    let layout = area.create_pango_layout(Some("X9"));
    let mut font = area.pango_context().font_description().unwrap_or_default();
    font.set_absolute_size(f64::from(25 * pango::SCALE));
    font.set_weight(pango::Weight::Medium);
    layout.set_font_description(Some(&font));
    cr.move_to(150. - f64::from(layout.pixel_size().0) / 2., 184.);
    pangocairo::functions::show_layout(cr, &layout);
    color("border_strong");
    cr.arc(150., 229., 2., 0., TAU);
    cr.fill()
}
