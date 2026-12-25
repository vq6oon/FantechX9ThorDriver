mod appearance;
mod pages;
mod preview;
mod shell;

use crate::{
    config::{Button, Config},
    fire,
    usb::{self, Status},
};
use gtk::{
    Orientation::{Horizontal, Vertical},
    gdk::{self, keys::constants as key},
    glib::{self, ControlFlow, Propagation},
    prelude::*,
};
use std::{
    cell::{Cell, RefCell},
    io,
    path::PathBuf,
    rc::{Rc, Weak},
    time::Duration,
};

use appearance::Appearance;
use pages::Pages;
use shell::Shell;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Page {
    Dpi,
    Buttons,
    Lighting,
    Fire,
}

impl Page {
    const ALL: [Self; 4] = [Self::Dpi, Self::Buttons, Self::Lighting, Self::Fire];

    fn title(self) -> &'static str {
        match self {
            Self::Dpi => "DPI & profiles",
            Self::Buttons => "Button mapping",
            Self::Lighting => "RGB lighting",
            Self::Fire => "Fire Key",
        }
    }
    fn icon(self) -> &'static str {
        match self {
            Self::Dpi => "input-mouse-symbolic",
            Self::Buttons => "input-keyboard-symbolic",
            Self::Lighting => "preferences-color-symbolic",
            Self::Fire => "media-playlist-repeat-symbolic",
        }
    }
    fn description(self) -> &'static str {
        match self {
            Self::Dpi => "Fine-tune sensitivity and the profiles your mouse cycles through.",
            Self::Buttons => "Give each button a job. Keep the controls that feel right to you.",
            Self::Lighting => "Choose an effect, set its pace and make it your own.",
            Self::Fire => "Double clicks or repeated clicks, handled by the background service.",
        }
    }
}

fn styled<T: IsA<gtk::Widget>>(widget: T, class: &str) -> T {
    widget.style_context().add_class(class);
    widget
}

fn class(widget: &impl IsA<gtk::Widget>, name: &str, active: bool) {
    let ctx = widget.style_context();
    if active {
        ctx.add_class(name);
    } else {
        ctx.remove_class(name);
    }
}

fn label(text: &str, style: &str, wrap: bool) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.set_xalign(0.);
    if !style.is_empty() {
        label.style_context().add_class(style);
    }
    if wrap {
        label.set_line_wrap(true);
        label.set_line_wrap_mode(gtk::pango::WrapMode::WordChar);
        label.set_width_chars(1);
        label.set_max_width_chars(72);
    }
    label
}

fn icon(name: &str, size: i32) -> gtk::Image {
    let image = gtk::Image::from_icon_name(Some(name), gtk::IconSize::Button);
    image.set_pixel_size(size);
    image
}

fn accessible(widget: &impl IsA<gtk::Widget>, title: &str) {
    if let Some(obj) = widget.accessible() {
        obj.set_name(title);
    }
}

// Widget callbacks must not keep the window alive after the main loop exits.
fn bind<T>(app: &Weak<App>, callback: impl Fn(&Rc<App>, &T) + 'static) -> impl Fn(&T) + 'static {
    let app = app.clone();
    move |widget| {
        if let Some(app) = app.upgrade() {
            callback(&app, widget);
        }
    }
}

struct App {
    window: gtk::Window,
    shell: Shell,
    pages: Pages,
    appearance: Appearance,
    page: Cell<Page>,
    config: RefCell<Config>,
    path: PathBuf,
    fire: Cell<fire::Settings>,
    preview_button: Cell<Button>,
    device: Cell<Status>,
    pending: Cell<bool>,
}

impl App {
    fn new(path: PathBuf, status: Status) -> Rc<Self> {
        let (cfg, error) = match Config::load(&path) {
            Ok(cfg) => (cfg, None),
            Err(e) => (Config::default(), Some(e)),
        };
        let fire = fire::Settings::current();
        let app = Rc::new_cyclic(|weak| {
            let window = gtk::Window::new(gtk::WindowType::Toplevel);
            window.set_title("Fantech X9 Thor");
            window.set_default_size(1280, 820);
            window.set_size_request(820, 620);
            let appearance = Appearance::new(weak, &window, cfg.theme);
            let shell = Shell::new(weak, &window, &appearance.picker);
            let pages = Pages::new(weak, &shell.stack, &cfg, fire);
            Self {
                window,
                shell,
                pages,
                appearance,
                config: RefCell::new(cfg),
                path,
                page: Cell::new(Page::Dpi),
                fire: Cell::new(fire),
                preview_button: Cell::new(Button::Left),
                device: Cell::new(status),
                pending: Cell::new(false),
            }
        });
        app.navigate(Page::Dpi);
        app.set_status(status);
        app.refresh();
        if let Some(e) = error {
            app.shell.message(&format!("Could not read config: {e}. Defaults are available; saving will replace the file."), true);
        }
        let weak = Rc::downgrade(&app);
        app.window.connect_key_press_event(move |_, e| {
            if let Some(app) = weak.upgrade() {
                return app.key(e.keyval(), e.state());
            }
            Propagation::Proceed
        });
        app.window.show_all();
        app.layout(app.shell.workspace.allocated_width());
        app.watch_theme();
        app
    }

    fn navigate(&self, page: Page) {
        self.stop_reveal();
        self.page.set(page);
        self.shell.select(page);
    }

    fn layout(&self, width: i32) {
        self.shell.rail(width < 900);
        self.pages.compact(width < 1200);
    }

    fn key(&self, keyval: gdk::keys::Key, state: gdk::ModifierType) -> Propagation {
        if !state.contains(gdk::ModifierType::CONTROL_MASK) {
            return Propagation::Proceed;
        }
        match keyval {
            key::b | key::B => self.shell.toggle.set_active(!self.shell.toggle.is_active()),
            key::s | key::S => self.save(false),
            key::Return | key::KP_Enter => self.apply(),
            key::Tab | key::ISO_Left_Tab | key::Page_Down | key::Page_Up => {
                let reverse = matches!(keyval, key::ISO_Left_Tab | key::Page_Up)
                    || state.contains(gdk::ModifierType::SHIFT_MASK);
                let count = Page::ALL.len();
                let offset = if reverse { count - 1 } else { 1 };
                self.navigate(Page::ALL[(self.page.get() as usize + offset) % count]);
            }
            _ => return Propagation::Proceed,
        }
        Propagation::Stop
    }

    fn edit(&self, update: impl FnOnce(&mut Config)) {
        update(&mut self.config.borrow_mut());
        self.pending.set(true);
        self.shell.footer.set_text("Unsaved changes");
        self.refresh();
    }

    fn refresh(&self) {
        let cfg = self.config.borrow();
        self.shell.profile.set_text(&format!(
            "Profile {} · {} DPI",
            cfg.active + 1,
            cfg.profiles[cfg.active].dpi
        ));
        self.pages
            .refresh(&cfg, self.fire.get(), self.preview_button.get());
    }

    fn edit_fire(self: &Rc<Self>, update: impl FnOnce(&mut fire::Settings)) {
        let mut cfg = self.fire.get();
        let was_enabled = cfg.enabled;
        update(&mut cfg);
        self.fire.set(cfg);
        self.refresh();
        if let Err(e) = cfg.apply() {
            self.fire_error(&e.to_string());
        } else if cfg.enabled && !was_enabled {
            let weak = Rc::downgrade(self);
            glib::timeout_add_local_once(Duration::from_millis(1500), move || {
                if let Some(app) = weak.upgrade()
                    && app.fire.get().enabled
                    && let Some(e) = fire::error()
                {
                    app.fire_error(&e);
                }
            });
        }
    }

    fn fire_error(&self, error: &str) {
        self.pages.fire_switch.set_active(false);
        self.shell
            .message(&format!("Could not update Fire Key: {error}"), true);
    }

    fn set_status(&self, status: Status) {
        self.device.set(status);
        self.shell.set_status(status);
    }

    fn reconnect(&self) {
        let status = usb::probe();
        self.set_status(status);
        let message = match status {
            Status::Connected => "Mouse reconnected. Your edits are unchanged.",
            Status::Denied => {
                "USB access denied. Install 99-fantech-x9.rules, reload udev and reconnect the mouse."
            }
            Status::Disconnected => {
                "Mouse not found. Reconnect the USB cable; you can still edit and save your config."
            }
        };
        self.shell.message(message, status == Status::Denied);
    }

    fn apply(&self) {
        // A reconnect cannot turn a click on Save locally into a USB write.
        if self.device.get() != Status::Connected {
            self.save(false);
            return;
        }
        if !self.shell.apply.is_sensitive() {
            return;
        }
        self.shell.apply.set_sensitive(false);
        let result = usb::apply(&self.config.borrow());
        self.shell.apply.set_sensitive(true);
        self.set_status(usb::probe());
        self.finish_apply(result);
    }

    fn finish_apply(&self, result: rusb::Result<()>) {
        match result {
            Ok(()) => {
                self.pending.set(false);
                self.save(true);
            }
            Err(e) => self.shell.message(
                &format!(
                    "Could not apply all settings: {e}. Check USB access and reconnect the mouse."
                ),
                true,
            ),
        }
    }

    fn save(&self, applied: bool) {
        let path = self.path.display();
        if let Err(e) = self.config.borrow().save(&self.path) {
            if applied {
                self.shell.footer.set_text("Applied · config not saved");
            }
            let prefix = if applied { "Applied to mouse. " } else { "" };
            self.shell.message(&format!("{prefix}Could not save config to {path}: {e}. Check the path and permissions, then retry with Ctrl+S."), true);
        } else if applied {
            self.shell.footer.set_text("Applied and saved");
            self.shell
                .message(&format!("Applied to mouse and saved to {path}."), false);
        } else {
            self.shell.footer.set_text(if self.pending.get() {
                "Saved locally · not applied"
            } else {
                "Saved locally"
            });
            self.shell.message(
                &format!("Config saved to {path}. Saving does not write to the mouse."),
                false,
            );
        }
    }
}

pub fn run(path: PathBuf) -> io::Result<()> {
    glib::set_prgname(Some("fantech-x9"));
    gtk::init().map_err(|e| io::Error::other(e.to_string()))?;
    gdk::set_program_class("fantech-x9");
    let app = App::new(path, usb::probe());
    app.window.connect_destroy(|_| gtk::main_quit());
    let weak = Rc::downgrade(&app);
    let poll = glib::timeout_add_seconds_local(2, move || {
        let Some(app) = weak.upgrade() else {
            return ControlFlow::Break;
        };
        let status = usb::probe();
        if status != app.device.get() {
            app.set_status(status);
        }
        app.refresh_theme();
        ControlFlow::Continue
    });
    let interrupt = glib::unix_signal_add_local(nix::libc::SIGINT, || {
        gtk::main_quit();
        ControlFlow::Continue
    });
    gtk::main();
    poll.remove();
    interrupt.remove();
    Ok(())
}
