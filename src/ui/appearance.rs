use super::{App, Horizontal, accessible, bind, class, icon, styled};
use crate::{
    config::Theme,
    theme::{self, Desktop, Palette, Styles},
};
use gtk::{
    cairo::{self, Context},
    gdk, gio,
    glib::{self, ControlFlow},
    prelude::*,
};
use std::{
    cell::{Cell, RefCell},
    f64::consts::TAU,
    rc::{Rc, Weak},
    time::Duration,
};

pub(super) struct Appearance {
    pub picker: gtk::Overlay,
    pub palette: RefCell<Palette>,
    scale: gtk::Scale,
    _gesture: gtk::GestureDrag,
    position: Cell<f64>,
    slide: Cell<Option<gtk::TickCallbackId>>,
    reveal: RefCell<Option<(Reveal, gtk::TickCallbackId)>>,
    desktop: RefCell<Desktop>,
    styles: RefCell<Styles>,
    monitors: RefCell<Vec<gio::FileMonitor>>,
    debounce: Cell<Option<glib::SourceId>>,
    generation: Cell<u64>,
}

fn animated(widget: &impl IsA<gtk::Widget>) -> bool {
    widget.is_mapped()
        && widget
            .settings()
            .is_some_and(|s| s.is_gtk_enable_animations())
}

fn slot(scale: &gtk::Scale, index: f64) -> f64 {
    if scale.direction() == gtk::TextDirection::Rtl {
        2. - index
    } else {
        index
    }
}

fn drag(
    app: &Weak<App>,
    press: bool,
) -> impl Fn(&gtk::GestureDrag, Option<&gdk::EventSequence>) + 'static {
    let weak = app.clone();
    move |gesture, seq| {
        let Some(app) = weak.upgrade() else { return };
        let scale = &app.appearance.scale;
        if press {
            gesture.set_state(gtk::EventSequenceState::Claimed);
            app.window.set_focus_visible(false);
            scale.grab_focus();
        }
        if let Some((x, _)) = gesture.point(seq) {
            let index = (x * 3. / f64::from(scale.allocated_width().max(1)))
                .floor()
                .clamp(0., 2.);
            scale.set_value(slot(scale, index));
        }
    }
}

// GTK paints the scale and the window in their default draw handlers. Paint the
// moving indicator and the old palette on top, without stopping other handlers.
fn after_draw(
    widget: &impl IsA<gtk::Widget>,
    app: &Weak<App>,
    draw: fn(&App, &Context) -> Result<(), cairo::Error>,
) {
    let weak = app.clone();
    widget.connect_local("draw", true, move |args| {
        if let Some(app) = weak.upgrade()
            && let Ok(cr) = args[1].get::<Context>()
            && let Err(e) = draw(&app, &cr)
        {
            eprintln!("Could not paint transition: {e}");
        }
        Some(false.to_value())
    });
}

impl Appearance {
    pub fn new(app: &Weak<App>, window: &gtk::Window, mode: Theme) -> Self {
        let desktop = Desktop::new();
        let (palette, _) = desktop.resolve(mode);
        let mut styles = Styles::default();
        if let Err(e) = styles.apply(&palette, &desktop) {
            eprintln!("Could not apply theme: {e}");
        }
        let picker = styled(gtk::Overlay::new(), "theme-picker");
        picker.set_valign(gtk::Align::Center);
        let scale = gtk::Scale::with_range(Horizontal, 0., 2., 1.);
        scale.set_size_request(108, 36);
        scale.set_draw_value(false);
        scale.set_round_digits(0);
        scale.set_has_origin(false);
        scale.set_tooltip_text(Some("Light · System · Dark"));
        let position = mode as usize as f64;
        scale.set_value(position);
        accessible(&scale, &format!("Color scheme: {mode}"));
        scale.connect_value_changed(bind(app, |app, scale: &gtk::Scale| {
            let index = scale.value().round() as usize;
            let mode = Theme::ALL[index];
            if mode == app.config.borrow().theme {
                return;
            }
            app.config.borrow_mut().theme = mode;
            app.slide_to(index as f64);
            accessible(scale, &format!("Color scheme: {mode}"));
            app.shell.footer.set_text("Unsaved changes");
            app.request_theme();
        }));
        after_draw(&scale, app, |app, cr| {
            let a = &app.appearance;
            let width = f64::from(a.scale.allocated_width()) / 3.;
            let height = f64::from(a.scale.allocated_height());
            let x = (slot(&a.scale, a.position.get()) + 0.5) * width;
            a.palette.borrow().paint(cr, "accent", 0.28);
            cr.arc(
                x,
                height / 2.,
                (width.min(height) / 2. - 2.).max(0.),
                0.,
                TAU,
            );
            cr.fill()
        });
        let gesture = gtk::GestureDrag::new(&scale);
        gesture.set_propagation_phase(gtk::PropagationPhase::Capture);
        gesture.connect_begin(drag(app, true));
        gesture.connect_update(drag(app, false));
        gesture.connect_end(drag(app, false));
        picker.add(&scale);
        let symbols = gtk::Box::new(Horizontal, 0);
        symbols.set_homogeneous(true);
        for name in [
            "weather-clear-symbolic",
            "video-display-symbolic",
            "weather-clear-night-symbolic",
        ] {
            symbols.pack_start(&icon(name, 16), true, true, 0);
        }
        picker.add_overlay(&symbols);
        picker.set_overlay_pass_through(&symbols, true);
        after_draw(window, app, |app, cr| {
            if let Some((reveal, _)) = app.appearance.reveal.borrow().as_ref()
                && reveal.matches(&app.window)
            {
                reveal.paint(cr)?;
            }
            Ok(())
        });
        window.connect_unmap(bind(app, |app, _| {
            app.stop_reveal();
            if let Some(tick) = app.appearance.slide.take() {
                tick.remove();
            }
            app.appearance.position.set(app.appearance.scale.value());
        }));
        Self {
            picker,
            scale,
            _gesture: gesture,
            palette: RefCell::new(palette),
            position: Cell::new(position),
            desktop: RefCell::new(desktop),
            styles: RefCell::new(styles),
            generation: Cell::new(0),
            slide: Cell::new(None),
            reveal: RefCell::new(None),
            monitors: RefCell::default(),
            debounce: Cell::new(None),
        }
    }
}

impl Drop for Appearance {
    fn drop(&mut self) {
        if let Some(id) = self.debounce.take() {
            id.remove();
        }
        for monitor in self.monitors.get_mut() {
            monitor.cancel();
        }
    }
}

impl App {
    pub(super) fn watch_theme(self: &Rc<Self>) {
        let a = &self.appearance;
        let desktop = a.desktop.borrow();
        for path in [&desktop.config_path, &desktop.palette_path] {
            let file = gio::File::for_path(path);
            if let Ok(monitor) =
                file.monitor_file(gio::FileMonitorFlags::NONE, gio::Cancellable::NONE)
            {
                let weak = Rc::downgrade(self);
                monitor.connect_changed(move |_, _, _, _| {
                    let Some(app) = weak.upgrade() else { return };
                    if let Some(id) = app.appearance.debounce.take() {
                        id.remove();
                    }
                    let weak = weak.clone();
                    let id = glib::timeout_add_local_once(Duration::from_millis(300), move || {
                        if let Some(app) = weak.upgrade() {
                            app.appearance.debounce.take();
                            app.refresh_theme();
                        }
                    });
                    app.appearance.debounce.set(Some(id));
                });
                a.monitors.borrow_mut().push(monitor);
            }
        }
        drop(desktop);
        self.request_theme();
    }

    pub(super) fn refresh_theme(self: &Rc<Self>) {
        if self.appearance.desktop.borrow_mut().refresh() {
            self.request_theme();
        }
    }

    fn request_theme(self: &Rc<Self>) {
        let a = &self.appearance;
        let generation = a.generation.get() + 1;
        a.generation.set(generation);
        let mode = self.config.borrow().theme;
        let (palette, wallpaper) = a.desktop.borrow().resolve(mode);
        let Some(path) = wallpaper else {
            self.apply_palette(palette);
            return;
        };
        let weak = Rc::downgrade(self);
        glib::MainContext::default().spawn_local(async move {
            let data = theme::extract(&path, palette.dark).await;
            let Some(app) = weak.upgrade() else { return };
            if app.appearance.generation.get() != generation {
                return;
            }
            app.appearance
                .desktop
                .borrow_mut()
                .cache(palette.dark, data);
            let (palette, _) = app.appearance.desktop.borrow().resolve(mode);
            app.apply_palette(palette);
        });
    }

    fn apply_palette(self: &Rc<Self>, palette: Palette) {
        let a = &self.appearance;
        if palette != *a.palette.borrow() {
            self.start_reveal();
        }
        if let Err(e) = a.styles.borrow_mut().apply(&palette, &a.desktop.borrow()) {
            self.shell
                .message(&format!("Could not apply theme: {e}"), true);
            return;
        }
        a.palette.replace(palette);
        self.window.queue_draw();
    }

    fn slide_to(self: &Rc<Self>, target: f64) {
        let a = &self.appearance;
        if let Some(tick) = a.slide.take() {
            tick.remove();
        }
        if !animated(&a.scale) {
            a.position.set(target);
            a.scale.queue_draw();
            return;
        }
        let origin = a.position.get();
        let last = Cell::new(a.scale.frame_clock().map_or(0, |clock| clock.frame_time()));
        let elapsed = Cell::new(0);
        let weak = Rc::downgrade(self);
        a.slide
            .set(Some(a.scale.add_tick_callback(move |scale, clock| {
                let Some(app) = weak.upgrade() else {
                    return ControlFlow::Break;
                };
                let now = clock.frame_time();
                // A slow first GTK restyle should not skip the slide.
                elapsed.set(elapsed.get() + (now - last.replace(now)).clamp(0, 40_000));
                let t = if animated(scale) {
                    (elapsed.get() as f64 / 220_000.).min(1.)
                } else {
                    1.
                };
                app.appearance
                    .position
                    .set(origin + (target - origin) * t * t * (3. - 2. * t));
                scale.queue_draw();
                if t >= 1. {
                    app.appearance.slide.take();
                    ControlFlow::Break
                } else {
                    ControlFlow::Continue
                }
            })));
    }

    fn start_reveal(self: &Rc<Self>) {
        // Capture the current composite before retiring a transition in progress.
        let reveal = Reveal::capture(&self.window, &self.appearance.scale);
        self.stop_reveal();
        let Some(reveal) = reveal else { return };
        class(&self.window, "theme-transition", true);
        let weak = Rc::downgrade(self);
        let tick = self.window.add_tick_callback(move |window, clock| {
            let Some(app) = weak.upgrade() else {
                return ControlFlow::Break;
            };
            let mut active = app.appearance.reveal.borrow_mut();
            if let Some((reveal, _)) = active.as_mut()
                && reveal.advance(window, clock.frame_time())
            {
                return ControlFlow::Continue;
            }
            active.take();
            class(window, "theme-transition", false);
            window.queue_draw();
            ControlFlow::Break
        });
        self.appearance.reveal.replace(Some((reveal, tick)));
    }

    pub(super) fn stop_reveal(&self) {
        if let Some((_, tick)) = self.appearance.reveal.take() {
            tick.remove();
            class(&self.window, "theme-transition", false);
            self.window.queue_draw();
        }
    }
}

struct Reveal {
    snapshot: cairo::Surface,
    mask: cairo::SurfacePattern,
    size: (i32, i32, i32),
    center: (i32, i32),
    inner: f64,
    outer: f64,
    radius: f64,
    start: Cell<Option<i64>>,
}

fn mask() -> Result<cairo::SurfacePattern, cairo::Error> {
    // Scale a small alpha mask instead of rasterizing a full-window gradient every frame.
    let surface = cairo::ImageSurface::create(cairo::Format::A8, 256, 256)?;
    let gradient = cairo::RadialGradient::new(128., 128., 100., 128., 128., 127.);
    gradient.add_color_stop_rgba(0., 0., 0., 0., 0.);
    gradient.add_color_stop_rgba(1., 0., 0., 0., 1.);
    let cr = Context::new(&surface)?;
    cr.set_source(gradient)?;
    cr.paint()?;
    let pattern = cairo::SurfacePattern::create(&surface);
    pattern.set_extend(cairo::Extend::Pad);
    Ok(pattern)
}

impl Reveal {
    fn capture(window: &gtk::Window, scale: &gtk::Scale) -> Option<Self> {
        if !animated(scale) {
            return None;
        }
        window.check_resize();
        let (width, height) = (window.allocated_width(), window.allocated_height());
        let snapshot =
            window
                .window()?
                .create_similar_surface(cairo::Content::ColorAlpha, width, height)?;
        window.draw(&Context::new(&snapshot).ok()?);
        let inner = f64::from(scale.allocated_width()) / 2.;
        let (x, y) =
            scale.translate_coordinates(window, inner as i32, scale.allocated_height() / 2)?;
        let outer = f64::from(x.max(width - x)).hypot(f64::from(y.max(height - y)));
        Some(Self {
            snapshot,
            mask: mask().ok()?,
            size: (width, height, window.scale_factor()),
            center: (x, y),
            inner,
            outer,
            radius: inner,
            start: Cell::new(None),
        })
    }

    fn matches(&self, w: &gtk::Window) -> bool {
        self.size == (w.allocated_width(), w.allocated_height(), w.scale_factor())
    }

    fn paint(&self, cr: &Context) -> Result<(), cairo::Error> {
        if self.start.get().is_none() {
            self.start.set(Some(glib::monotonic_time()));
        }
        let zoom = 100. / self.radius;
        let (x, y) = self.center;
        self.mask.set_matrix(cairo::Matrix::new(
            zoom,
            0.,
            0.,
            zoom,
            128. - f64::from(x) * zoom,
            128. - f64::from(y) * zoom,
        ));
        cr.save()?;
        cr.set_operator(cairo::Operator::Atop);
        cr.set_source_surface(&self.snapshot, 0., 0.)?;
        cr.mask(&self.mask)?;
        cr.restore()
    }

    fn advance(&mut self, window: &gtk::Window, now: i64) -> bool {
        if !self.matches(window) || !animated(window) {
            return false;
        }
        let Some(start) = self.start.get() else {
            return true;
        };
        let t = (now - start).max(0) as f64 / 360_000.;
        if t >= 1. {
            return false;
        }
        // Invalidate just the band between the previous clear area and the new feathered edge.
        let (x, y) = self.center;
        let square = |r| cairo::RectangleInt::new(x - r, y - r, 2 * r, 2 * r);
        let inside = square((self.radius * 0.70) as i32);
        self.radius = self.outer - (self.outer - self.inner) * (1. - t).powf(1.4);
        let damage = cairo::Region::create_rectangle(&square((self.radius * 1.28).ceil() as i32));
        let _ = damage.subtract_rectangle(&inside);
        window.queue_draw_region(&damage);
        true
    }
}
