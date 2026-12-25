use super::{
    App, Horizontal, Page, Status, Vertical, accessible, bind, class, icon, label, styled,
};
use gtk::{glib, prelude::*};
use std::{
    cell::Cell,
    rc::{Rc, Weak},
};

pub(super) struct Shell {
    pub workspace: gtk::Box,
    pub toggle: gtk::ToggleButton,
    pub stack: gtk::Stack,
    pub footer: gtk::Label,
    pub apply: gtk::Button,
    pub profile: gtk::Label,
    sidebar: gtk::Box,
    expanded: Vec<gtk::Widget>,
    rail_status: gtk::Image,
    status_box: gtk::Box,
    status_icon: gtk::Image,
    status: gtk::Label,
    navigation: [gtk::Button; 4],
    heading: gtk::Label,
    description: gtk::Label,
    feedback: gtk::Revealer,
    banner: gtk::Box,
    message: gtk::Label,
    message_icon: gtk::Image,
}

fn nav_item(symbol: &str, title: &str, expanded: &mut Vec<gtk::Widget>) -> gtk::Button {
    let button = styled(gtk::Button::new(), "navigation-item");
    button.set_tooltip_text(Some(title));
    accessible(&button, title);
    let content = gtk::Box::new(Horizontal, 14);
    content.pack_start(
        &icon(symbol, if title == "Reconnect mouse" { 20 } else { 22 }),
        false,
        false,
        0,
    );
    let text = label(title, "", false);
    content.pack_start(&text, true, true, 0);
    expanded.push(text.upcast());
    button.add(&content);
    button
}

impl Shell {
    pub fn new(app: &Weak<App>, window: &gtk::Window, picker: &gtk::Overlay) -> Self {
        let header = gtk::HeaderBar::new();
        header.set_title(Some("Fantech X9 Thor"));
        header.set_subtitle(Some("Mouse settings"));
        header.set_show_close_button(true);
        header.pack_end(picker);
        window.set_titlebar(Some(&header));

        let workspace = styled(gtk::Box::new(Horizontal, 0), "app-workspace");
        window.add(&workspace);
        let sidebar = styled(gtk::Box::new(Vertical, 0), "navigation-drawer");
        sidebar.set_size_request(248, -1);
        sidebar.set_margin_end(12);
        window.connect_focus_visible_notify(bind(app, |a, w: &gtk::Window| {
            class(&a.shell.sidebar, "keyboard-focus", w.gets_focus_visible());
        }));
        let drawer = gtk::Revealer::new();
        drawer.set_transition_type(gtk::RevealerTransitionType::SlideRight);
        drawer.set_transition_duration(360);
        drawer.add(&sidebar);
        drawer.set_reveal_child(true);
        workspace.pack_start(&drawer, false, false, 0);
        let toggle = styled(gtk::ToggleButton::new(), "icon-button");
        toggle.add(&icon("sidebar-show-symbolic", 20));
        toggle.set_active(true);
        toggle.set_tooltip_text(Some("Hide sidebar · Ctrl+B"));
        accessible(&toggle, "Sidebar");
        toggle.connect_toggled(bind(app, move |app, button: &gtk::ToggleButton| {
            app.stop_reveal();
            let visible = button.is_active();
            drawer.set_reveal_child(visible);
            button.set_tooltip_text(Some(if visible {
                "Hide sidebar · Ctrl+B"
            } else {
                "Show sidebar · Ctrl+B"
            }));
        }));
        header.pack_start(&toggle);

        let brand = styled(gtk::Box::new(Horizontal, 12), "drawer-brand");
        brand.pack_start(
            &styled(icon("input-mouse-symbolic", 30), "brand-icon"),
            false,
            false,
            0,
        );
        let brand_text = gtk::Box::new(Vertical, 2);
        brand_text.pack_start(&label("X9 Thor", "brand-title", false), false, false, 0);
        brand_text.pack_start(
            &label("Make it feel like you.", "brand-subtitle", false),
            false,
            false,
            0,
        );
        brand.pack_start(&brand_text, true, true, 0);
        sidebar.pack_start(&brand, false, false, 0);
        let mut expanded = vec![brand_text.upcast()];
        let navigation = Page::ALL.map(|page| {
            let button = nav_item(page.icon(), page.title(), &mut expanded);
            button.connect_clicked(bind(app, move |app, _| app.navigate(page)));
            sidebar.pack_start(&button, false, false, 0);
            button
        });

        sidebar.pack_start(&gtk::Box::new(Vertical, 0), true, true, 0);
        let summary = styled(gtk::Box::new(Vertical, 10), "drawer-summary");
        let profile = label("", "summary-title", true);
        summary.pack_start(&profile, false, false, 0);
        let status_box = styled(gtk::Box::new(Horizontal, 7), "device-status");
        let status_icon = icon("network-wired-symbolic", 14);
        let status = label("Checking mouse…", "", false);
        status_box.pack_start(&status_icon, false, false, 0);
        status_box.pack_start(&status, true, true, 0);
        summary.pack_start(&status_box, false, false, 0);
        summary.pack_start(
            &label("USB · 18F8:0FC0", "device-id", false),
            false,
            false,
            0,
        );
        sidebar.pack_start(&summary, false, false, 0);
        expanded.push(summary.upcast());
        let rail_status = styled(icon("network-wired-symbolic", 20), "rail-status");
        rail_status.set_no_show_all(true);
        sidebar.pack_start(&rail_status, false, false, 0);
        let reconnect = nav_item("view-refresh-symbolic", "Reconnect mouse", &mut expanded);
        reconnect.set_tooltip_text(Some("Reconnect mouse without discarding your edits"));
        reconnect.connect_clicked(bind(app, |app, _| app.reconnect()));
        sidebar.pack_start(&reconnect, false, false, 8);

        let content = styled(gtk::Box::new(Vertical, 0), "content-panel");
        content.set_hexpand(true);
        workspace.pack_start(&content, true, true, 0);
        let page_header = styled(gtk::Box::new(Vertical, 5), "page-header");
        let heading = label("", "page-heading", true);
        let description = label("", "page-description", true);
        page_header.pack_start(&heading, false, false, 0);
        page_header.pack_start(&description, false, false, 0);
        content.pack_start(&page_header, false, false, 0);

        let feedback = gtk::Revealer::new();
        feedback.set_transition_type(gtk::RevealerTransitionType::SlideDown);
        feedback.set_transition_duration(150);
        let banner = styled(gtk::Box::new(Horizontal, 10), "feedback-banner");
        let message_icon = icon("dialog-information-symbolic", 18);
        let message = label("", "", true);
        message.set_hexpand(true);
        let dismiss = styled(gtk::Button::new(), "icon-button");
        dismiss.add(&icon("window-close-symbolic", 16));
        dismiss.set_tooltip_text(Some("Dismiss message"));
        accessible(&dismiss, "Dismiss message");
        dismiss.connect_clicked(bind(app, |app, _| {
            app.shell.feedback.set_reveal_child(false)
        }));
        banner.pack_start(&message_icon, false, false, 0);
        banner.pack_start(&message, true, true, 0);
        banner.pack_end(&dismiss, false, false, 0);
        feedback.add(&banner);
        content.pack_start(&feedback, false, false, 0);

        let stack = gtk::Stack::new();
        stack.set_transition_type(gtk::StackTransitionType::Crossfade);
        stack.set_transition_duration(150);
        stack.set_hhomogeneous(true);
        stack.set_vhomogeneous(true);
        content.pack_start(&stack, true, true, 0);
        let actions = styled(gtk::Box::new(Horizontal, 10), "action-footer");
        let footer = label("Settings loaded", "footer-status", true);
        footer.set_hexpand(true);
        let apply = styled(gtk::Button::new(), "primary-btn");
        apply.connect_clicked(bind(app, |app, _| app.apply()));
        actions.pack_start(&footer, true, true, 0);
        actions.pack_start(&apply, false, false, 0);
        content.pack_end(&actions, false, false, 0);

        // Reparenting panes during allocation loses GTK's queued resize.
        let weak = app.clone();
        let queued = Rc::new(Cell::new(false));
        let last = Cell::new(0);
        workspace.connect_size_allocate(move |_, rect| {
            if last.replace(rect.width()) == rect.width() || queued.replace(true) {
                return;
            }
            let (weak, queued) = (weak.clone(), queued.clone());
            glib::idle_add_local_once(move || {
                queued.set(false);
                if let Some(app) = weak.upgrade() {
                    app.layout(app.shell.workspace.allocated_width());
                }
            });
        });
        Self {
            workspace,
            toggle,
            stack,
            footer,
            apply,
            profile,
            sidebar,
            expanded,
            rail_status,
            status_box,
            status_icon,
            status,
            navigation,
            heading,
            description,
            feedback,
            banner,
            message,
            message_icon,
        }
    }

    pub fn rail(&self, rail: bool) {
        self.sidebar
            .set_size_request(if rail { 64 } else { 248 }, -1);
        class(&self.sidebar, "icon-rail", rail);
        for widget in &self.expanded {
            widget.set_no_show_all(true);
            widget.set_visible(!rail);
        }
        self.rail_status.set_visible(rail);
    }

    pub fn select(&self, page: Page) {
        self.stack.set_visible_child_name(page.title());
        for (item, button) in Page::ALL.into_iter().zip(&self.navigation) {
            class(button, "selected", item == page);
            if let Some(obj) = button.accessible() {
                obj.set_description(if item == page { "Current page" } else { "" });
            }
        }
        self.heading.set_text(page.title());
        self.description.set_text(page.description());
    }

    pub fn message(&self, text: &str, error: bool) {
        self.message.set_text(text);
        class(&self.banner, "error", error);
        self.message_icon.set_icon_name(Some(if error {
            "dialog-warning-symbolic"
        } else {
            "dialog-information-symbolic"
        }));
        self.feedback.set_reveal_child(true);
    }

    pub fn set_status(&self, state: Status) {
        let connected = state == Status::Connected;
        let (text, reason) = match state {
            Status::Connected => (
                "Mouse connected",
                "Apply to mouse and save config · Ctrl+Enter",
            ),
            Status::Denied => (
                "USB access needed",
                "USB permission is required. Install the included udev rule, then reconnect.",
            ),
            Status::Disconnected => (
                "Mouse disconnected",
                "Connect your Fantech X9 Thor to apply. You can still edit and save locally.",
            ),
        };
        self.status.set_text(text);
        class(&self.status_box, "online", connected);
        let name = if connected {
            "network-wired-symbolic"
        } else {
            "network-wired-disconnected-symbolic"
        };
        self.status_icon.set_icon_name(Some(name));
        self.rail_status.set_icon_name(Some(name));
        self.rail_status.set_tooltip_text(Some(text));
        self.status_box.set_tooltip_text(Some(reason));
        self.apply.set_label(if connected {
            "Apply to mouse"
        } else {
            "Save locally"
        });
        self.apply.set_tooltip_text(Some(if connected {
            reason
        } else {
            "Save on this computer only · Ctrl+Enter"
        }));
    }
}
