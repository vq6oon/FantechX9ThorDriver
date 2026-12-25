use super::{
    App, Horizontal, Page, Vertical, accessible, bind, class, label, preview::Preview, styled,
};
use crate::{
    config::{Button, COLORS, Config, DPIS, Effect, Mode, Wheel, dpi_index, rgb},
    fire,
};
use gtk::{
    gdk,
    glib::{self, Propagation},
    prelude::*,
};
use std::{
    cell::Cell,
    fmt::Display,
    rc::{Rc, Weak},
};

pub(super) struct Pages {
    layouts: [Layout; 4],
    profiles: [gtk::Box; 6],
    speed: gtk::Box,
    colors: gtk::Box,
    pub fire_switch: gtk::Switch,
    behavior: gtk::Box,
    cps: gtk::Box,
    delay: gtk::Box,
}

fn section(page: &gtk::Box, title: &str, hint: &str) -> (gtk::Box, gtk::Box) {
    let section = styled(gtk::Box::new(Vertical, 4), "section-block");
    section.pack_start(&label(title, "section-title", false), false, false, 0);
    if !hint.is_empty() {
        section.pack_start(&label(hint, "section-hint", true), false, false, 0);
    }
    let rows = styled(gtk::Box::new(Vertical, 0), "row-list");
    section.pack_start(&rows, false, false, 0);
    page.pack_start(&section, false, false, 0);
    (section, rows)
}

fn row(parent: &gtk::Box, title: &str, control: &impl IsA<gtk::Widget>, hint: &str) -> gtk::Box {
    let row = styled(gtk::Box::new(Horizontal, 16), "setting-row");
    let labels = gtk::Box::new(Vertical, 4);
    labels.set_hexpand(true);
    labels.pack_start(&label(title, "setting-label", true), false, false, 0);
    if !hint.is_empty() {
        labels.pack_start(&label(hint, "setting-description", true), false, false, 0);
    }
    row.pack_start(&labels, true, true, 0);
    control.set_valign(gtk::Align::Center);
    accessible(control, title);
    if !control.is::<gtk::Switch>() {
        control.set_size_request(160, -1);
    }
    row.pack_end(control, false, false, 0);
    parent.pack_start(&row, false, false, 0);
    row
}

fn combo<T: Copy + Display + 'static>(
    app: &Weak<App>,
    items: &'static [T],
    active: T,
    title: impl Fn(T) -> String,
    changed: impl Fn(&Rc<App>, T) + 'static,
) -> gtk::ComboBoxText {
    let combo = gtk::ComboBoxText::new();
    for &item in items {
        combo.append(Some(&item.to_string()), &title(item));
    }
    combo.set_active_id(Some(&active.to_string()));
    combo.connect_changed(bind(app, move |app, combo: &gtk::ComboBoxText| {
        if let Some(index) = combo.active() {
            changed(app, items[index as usize]);
        }
    }));
    combo
}

fn scroll_step(scale: &gtk::Scale, event: &gdk::EventScroll, acc: &Cell<f64>) -> Propagation {
    use gdk::ScrollDirection::*;
    let step = match event.direction() {
        Up => 1.,
        Down => -1.,
        Smooth => {
            acc.set(acc.get() - event.delta().1);
            if acc.get().abs() < 1. {
                return Propagation::Stop;
            }
            acc.replace(0.).signum()
        }
        _ => return Propagation::Stop,
    };
    scale.set_value(scale.value().round() + step);
    Propagation::Stop
}

fn dpi_page(
    app: &Weak<App>,
    cfg: &Config,
    page: &gtk::Box,
) -> ([gtk::Box; 6], [gtk::RadioButton; 6]) {
    let (_, rows) = section(
        page,
        "Sensitivity",
        "Select a profile. Its switch includes it in the DPI button's cycle.",
    );
    let first = gtk::RadioButton::with_label("Profile 1");
    let radios: [gtk::RadioButton; 6] = std::array::from_fn(|i| {
        if i == 0 {
            first.clone()
        } else {
            gtk::RadioButton::with_label_from_widget(&first, &format!("Profile {}", i + 1))
        }
    });
    radios[cfg.active].set_active(true);
    let profiles = std::array::from_fn(|i| {
        let n = i + 1;
        let profile = cfg.profiles[i];
        let card = styled(gtk::Box::new(Vertical, 0), "setting-row");
        card.style_context().add_class("profile-row");
        card.style_context().add_class(&format!("profile-{n}"));
        let top = gtk::Box::new(Horizontal, 10);
        let radio = &radios[i];
        radio.set_tooltip_text(Some(&format!("Select profile {n} as the active profile")));
        radio.set_hexpand(true);
        radio.connect_toggled(bind(app, move |app, radio: &gtk::RadioButton| {
            if radio.is_active() {
                app.edit(|cfg| cfg.active = i);
            }
        }));
        top.pack_start(radio, true, true, 0);
        let badge = styled(
            gtk::Label::new(Some(&format!("{} DPI", profile.dpi))),
            "dpi-badge",
        );
        badge.set_width_chars(8);
        top.pack_start(&badge, false, false, 0);
        let color = styled(gtk::ColorButton::new(), "profile-color");
        let title = format!("Profile {n} LED color");
        color.set_title(&title);
        color.set_tooltip_text(Some(&title));
        accessible(&color, &title);
        let [r, g, b] = profile.color.map(|v| f64::from(v) / 255.);
        color.set_rgba(&gdk::RGBA::new(r, g, b, 1.));
        color.connect_color_set(bind(app, move |app, color: &gtk::ColorButton| {
            app.edit(|cfg| cfg.profiles[i].color = rgb(&color.rgba()));
        }));
        top.pack_start(&color, false, false, 0);
        let enabled = gtk::Switch::new();
        enabled.set_valign(gtk::Align::Center);
        enabled.set_active(profile.enabled);
        enabled.set_tooltip_text(Some(&format!("Include profile {n} in the DPI cycle")));
        accessible(&enabled, &format!("Include profile {n} in cycle"));
        enabled.connect_active_notify(bind(app, move |app, switch: &gtk::Switch| {
            app.edit(|cfg| cfg.profiles[i].enabled = switch.is_active());
        }));
        top.pack_start(&enabled, false, false, 0);
        card.pack_start(&top, false, false, 0);

        let scale = gtk::Scale::with_range(Horizontal, 0., (DPIS.len() - 1) as f64, 1.);
        scale.set_draw_value(false);
        scale.set_round_digits(0);
        scale.set_value(dpi_index(profile.dpi) as f64);
        accessible(&scale, &format!("Profile {n} DPI"));
        let tooltip = |v| format!("{v} DPI · drag, scroll or use arrow keys");
        scale.set_tooltip_text(Some(&tooltip(profile.dpi)));
        scale.connect_value_changed(bind(app, move |app, scale: &gtk::Scale| {
            let dpi = DPIS[scale.value().round() as usize];
            badge.set_text(&format!("{dpi} DPI"));
            scale.set_tooltip_text(Some(&tooltip(dpi)));
            app.edit(|cfg| cfg.profiles[i].dpi = dpi);
        }));
        let acc = Cell::new(0.);
        scale.connect_scroll_event(move |scale, event| scroll_step(scale, event, &acc));
        card.pack_start(&scale, false, false, 0);
        rows.pack_start(&card, false, false, 1);
        card
    });
    page.pack_start(&label("200–4800 DPI · supported hardware steps only. Profile colors are independent of the app theme.", "section-hint", true), false, false, 0);
    (profiles, radios)
}

fn buttons_page(app: &Weak<App>, cfg: &Config, page: &gtk::Box) {
    let (_, rows) = section(
        page,
        "Button assignments",
        "Physical button on the left, reported action on the right.",
    );
    for button in [
        Button::Left,
        Button::Right,
        Button::Middle,
        Button::Forward,
        Button::Backward,
    ] {
        let index = button as usize;
        let control = combo(
            app,
            Button::ALL,
            cfg.buttons[index],
            |b| format!("{} click", b.title()),
            move |app, target| {
                app.preview_button.set(button);
                app.edit(|cfg| cfg.buttons[index] = target);
            },
        );
        row(&rows, &format!("{} button", button.title()), &control, "");
    }
    let (_, rows) = section(
        page,
        "Scroll wheel",
        "Use the wheel for scrolling or system volume.",
    );
    let wheel = combo(
        app,
        Wheel::ALL,
        cfg.wheel,
        |w| w.to_string(),
        |app, v| app.edit(|cfg| cfg.wheel = v),
    );
    row(&rows, "Wheel mode", &wheel, "");
}

fn lighting_page(app: &Weak<App>, cfg: &Config, page: &gtk::Box) -> (gtk::Box, gtk::Box) {
    let (_, rows) = section(
        page,
        "Lighting effect",
        "These settings change the mouse LEDs, not the desktop colors.",
    );
    let effect = combo(
        app,
        Effect::ALL,
        cfg.effect,
        |e| e.to_string(),
        |app, v| app.edit(|cfg| cfg.effect = v),
    );
    row(&rows, "Effect", &effect, "");
    let speed = combo(
        app,
        &[1, 2, 3, 4, 5, 6],
        cfg.speed,
        |v| match v {
            1 => "1 · Slowest".into(),
            6 => "6 · Fastest".into(),
            _ => v.to_string(),
        },
        |app, v| app.edit(|cfg| cfg.speed = v),
    );
    let speed = row(
        &rows,
        "Effect speed",
        &speed,
        "Applies to fixed and cyclic effects.",
    );
    let (colors, rows) = section(
        page,
        "Effect colors",
        "Choose the colors available to the animated effects.",
    );
    let flow = styled(gtk::FlowBox::new(), "color-options");
    flow.set_selection_mode(gtk::SelectionMode::None);
    flow.set_min_children_per_line(2);
    flow.set_max_children_per_line(4);
    flow.set_homogeneous(true);
    for (i, name) in COLORS.iter().enumerate() {
        let check = gtk::CheckButton::with_label(name);
        check.set_active(cfg.colors[i]);
        check.connect_toggled(bind(app, move |app, check: &gtk::CheckButton| {
            app.edit(|cfg| cfg.colors[i] = check.is_active());
        }));
        flow.add(&check);
    }
    rows.pack_start(&flow, false, false, 0);
    (speed, colors)
}

fn fire_page(
    app: &Weak<App>,
    cfg: fire::Settings,
    page: &gtk::Box,
) -> (gtk::Switch, gtk::Box, gtk::Box, gtk::Box) {
    let (_, rows) = section(
        page,
        "Background service",
        "Fire Key changes take effect immediately, without Apply.",
    );
    let enabled = gtk::Switch::new();
    enabled.set_active(cfg.enabled);
    enabled.connect_active_notify(bind(app, |app, switch: &gtk::Switch| {
        app.edit_fire(|cfg| cfg.enabled = switch.is_active());
    }));
    row(
        &rows,
        "Enable Fire Key",
        &enabled,
        "Keeps running after this window is closed.",
    );
    let (_, rows) = section(page, "Click behavior", "");
    let mode = combo(
        app,
        Mode::ALL,
        cfg.mode,
        |v| v.to_string(),
        |app, v| app.edit_fire(|cfg| cfg.mode = v),
    );
    let name = |b: Button| format!("{} button", b.title());
    let trigger = combo(app, Button::ALL, cfg.trigger, name, |app, v| {
        app.edit_fire(|cfg| cfg.trigger = v)
    });
    let target = combo(app, Button::ALL, cfg.target, name, |app, v| {
        app.edit_fire(|cfg| cfg.target = v)
    });
    row(&rows, "Mode", &mode, "");
    row(
        &rows,
        "Trigger button",
        &trigger,
        "The physical button that activates Fire Key.",
    );
    row(&rows, "Output click", &target, "");
    let cps = gtk::SpinButton::with_range(1., 50., 1.);
    cps.set_value(cfg.cps.into());
    cps.connect_value_changed(bind(app, |app, spin: &gtk::SpinButton| {
        app.edit_fire(|cfg| cfg.cps = spin.value_as_int() as u8)
    }));
    let cps = row(
        &rows,
        "Clicks per second",
        &cps,
        "1–50 CPS · auto-clicker modes only.",
    );
    let delay = gtk::SpinButton::with_range(5., 100., 5.);
    delay.set_value(cfg.delay.into());
    delay.connect_value_changed(bind(app, |app, spin: &gtk::SpinButton| {
        app.edit_fire(|cfg| cfg.delay = spin.value_as_int() as u8)
    }));
    let delay = row(
        &rows,
        "Double-click delay",
        &delay,
        "5–100 ms · double-click mode only.",
    );
    page.pack_start(
        &label(
            "Requires permission to access the mouse and /dev/uinput.",
            "section-hint",
            true,
        ),
        false,
        false,
        0,
    );
    (enabled, rows, cps, delay)
}

impl Pages {
    pub fn new(app: &Weak<App>, stack: &gtk::Stack, cfg: &Config, fire: fire::Settings) -> Self {
        let dpi = gtk::Box::new(Vertical, 20);
        let (profiles, radios) = dpi_page(app, cfg, &dpi);
        let buttons = gtk::Box::new(Vertical, 24);
        buttons_page(app, cfg, &buttons);
        let lighting = gtk::Box::new(Vertical, 24);
        let (speed, colors) = lighting_page(app, cfg, &lighting);
        let service = gtk::Box::new(Vertical, 24);
        let (fire_switch, behavior, cps, delay) = fire_page(app, fire, &service);
        let content = [dpi, buttons, lighting, service];
        let layouts = Page::ALL.map(|page| {
            let preview = Preview::new(app, page, &radios);
            let layout = Layout::new(&content[page as usize], preview);
            stack.add_titled(&layout.paned, page.title(), page.title());
            layout
        });
        Self {
            layouts,
            profiles,
            speed,
            colors,
            fire_switch,
            behavior,
            cps,
            delay,
        }
    }

    pub fn refresh(&self, cfg: &Config, fire: fire::Settings, button: Button) {
        for (index, row) in self.profiles.iter().enumerate() {
            class(row, "active-profile", index == cfg.active);
        }
        self.speed.set_sensitive(cfg.effect.animated());
        self.colors.set_sensitive(cfg.effect.animated());
        self.behavior.set_sensitive(fire.enabled);
        self.cps.set_sensitive(fire.mode != Mode::Double);
        self.delay.set_sensitive(fire.mode == Mode::Double);
        for layout in &self.layouts {
            layout.preview.refresh(cfg, fire, button);
        }
    }

    pub fn compact(&self, compact: bool) {
        for layout in &self.layouts {
            layout.compact(compact);
        }
    }
}

struct Layout {
    paned: gtk::Paned,
    primary: gtk::ScrolledWindow,
    detail: gtk::ScrolledWindow,
    preview: Preview,
}

fn scrolled(content: &gtk::Box) -> gtk::ScrolledWindow {
    let scroller = gtk::ScrolledWindow::new(gtk::Adjustment::NONE, gtk::Adjustment::NONE);
    scroller.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    scroller.set_overlay_scrolling(true);
    scroller.add(content);
    scroller
}

impl Layout {
    fn new(content: &gtk::Box, preview: Preview) -> Self {
        content.set_margin_bottom(4);
        let primary = scrolled(content);
        let detail = scrolled(&preview.panel);
        let paned = styled(gtk::Paned::new(Horizontal), "page-layout");
        paned.set_wide_handle(true);
        paned.pack1(&primary, true, true);
        paned.pack2(&detail, false, true);
        // Only reset the split on a size or orientation change. Keep manual adjustments.
        let last = Cell::new(None);
        let queued = Rc::new(Cell::new(false));
        paned.connect_size_allocate(move |paned, rect| {
            let size = Some((rect.width(), rect.height(), paned.orientation()));
            if last.replace(size) == size || queued.replace(true) {
                return;
            }
            let (weak, queued) = (paned.downgrade(), queued.clone());
            glib::idle_add_local_once(move || {
                queued.set(false);
                let Some(paned) = weak.upgrade() else { return };
                if paned.orientation() == Vertical {
                    paned.set_position(94);
                    return;
                }
                let margins = paned.style_context().margin(gtk::StateFlags::NORMAL);
                let width = paned.allocated_width() - i32::from(margins.left + margins.right);
                let gap = paned.handle_window().map_or(16, |w| w.width());
                let detail = (width * 34 / 100).clamp(330, 420);
                paned.set_position((width - detail - gap).max(0));
            });
        });
        Self {
            paned,
            primary,
            detail,
            preview,
        }
    }

    fn compact(&self, compact: bool) {
        if (self.paned.orientation() == Vertical) == compact {
            return;
        }
        self.paned.remove(&self.primary);
        self.paned.remove(&self.detail);
        self.paned
            .set_orientation(if compact { Vertical } else { Horizontal });
        self.paned.pack1(
            if compact { &self.detail } else { &self.primary },
            !compact,
            true,
        );
        self.paned.pack2(
            if compact { &self.primary } else { &self.detail },
            compact,
            true,
        );
        self.preview.compact(compact);
    }
}
