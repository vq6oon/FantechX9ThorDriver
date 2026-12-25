//! Read the desktop's Material colors. The built-in palettes keep the window
//! usable without Quickshell, matugen, a wallpaper or a settings schema.
use crate::config::{Theme, config_home};
use gtk::{gdk, gio, glib, prelude::*};
use serde_json::Value;
use std::{
    collections::{BTreeMap, HashMap},
    env, fs,
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

// CSS role, preferred and alternate Material roles, dark and light fallbacks.
const ROLES: &[(&str, &str, &str, &str, &str)] = &[
    ("bg", "background", "surface", "#131318", "#fcf8ff"),
    (
        "bg_alt",
        "surface_container_low",
        "surface",
        "#1c1b20",
        "#f6f2fa",
    ),
    (
        "surface",
        "surface_container",
        "surface_container_low",
        "#201f25",
        "#f0ecf4",
    ),
    (
        "surface_high",
        "surface_container_high",
        "surface_container",
        "#2a292f",
        "#eae7ef",
    ),
    (
        "subtle",
        "surface_container_highest",
        "surface_container_high",
        "#35343a",
        "#e5e1e9",
    ),
    ("border", "outline_variant", "outline", "#47464f", "#c8c5d0"),
    (
        "border_strong",
        "outline",
        "outline_variant",
        "#928f99",
        "#797680",
    ),
    ("text", "on_surface", "on_background", "#e5e1e9", "#1c1b20"),
    (
        "text_sub",
        "on_surface_variant",
        "on_surface",
        "#c8c5d0",
        "#47464f",
    ),
    (
        "hover",
        "surface_container_highest",
        "surface_container_high",
        "#35343a",
        "#e5e1e9",
    ),
    (
        "active",
        "surface_variant",
        "surface_container_highest",
        "#47464f",
        "#d8d5df",
    ),
    (
        "sel",
        "secondary_container",
        "primary_container",
        "#474459",
        "#e4dff9",
    ),
    (
        "sel_text",
        "on_secondary_container",
        "on_primary_container",
        "#e4dff9",
        "#474459",
    ),
    ("accent", "primary", "secondary", "#c6c0ff", "#5c5891"),
    (
        "accent_hover",
        "primary_fixed",
        "secondary_fixed",
        "#e4dfff",
        "#454078",
    ),
    (
        "on_accent",
        "on_primary",
        "on_secondary",
        "#2e295f",
        "#ffffff",
    ),
    ("secondary", "secondary", "primary", "#c8c3dc", "#5f5b71"),
    ("tertiary", "tertiary", "secondary", "#ebb8cf", "#7b5266"),
    ("error", "error", "primary", "#ffb4ab", "#ba1a1a"),
    (
        "error_container",
        "error_container",
        "primary_container",
        "#93000a",
        "#ffdad6",
    ),
    (
        "on_error",
        "on_error_container",
        "on_primary_container",
        "#ffdad6",
        "#410002",
    ),
];

fn hex(value: &Value) -> Option<&str> {
    value.as_str().filter(|s| {
        s.len() == 7 && s.starts_with('#') && s[1..].bytes().all(|b| b.is_ascii_hexdigit())
    })
}

fn colors(data: &Value) -> &Value {
    data.get("colors").unwrap_or(data)
}
fn variant(dark: bool) -> &'static str {
    if dark { "dark" } else { "light" }
}

fn color<'a>(colors: &'a Value, key: &str, mode: &str) -> Option<&'a str> {
    let value = colors.get(key).or_else(|| colors[mode].get(key))?;
    let value = value
        .get(mode)
        .or_else(|| value.get("default"))
        .unwrap_or(value);
    hex(value.get("color").unwrap_or(value))
}

fn channels(rgb: &str) -> [f64; 3] {
    [1, 3, 5].map(|i| u8::from_str_radix(&rgb[i..i + 2], 16).unwrap() as f64)
}

fn luminance(rgb: &str) -> f64 {
    let [r, g, b] = channels(rgb).map(|byte| {
        let v = byte / 255.;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    });
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

fn outline(start: &str, surface: &str, text: &str) -> String {
    let (a, b) = (channels(start), channels(text));
    let bg = luminance(surface) + 0.05;
    for step in 0..=20 {
        let mix = step as f64 / 20.;
        let [r, g, b] = [0, 1, 2].map(|i| (a[i] + (b[i] - a[i]) * mix).round_ties_even() as u8);
        let mixed = format!("#{r:02x}{g:02x}{b:02x}");
        let fg = luminance(&mixed) + 0.05;
        if fg.max(bg) / fg.min(bg) >= 3. {
            return mixed;
        }
    }
    text.to_owned()
}

#[derive(PartialEq, Eq, Debug)]
pub struct Palette {
    pub dark: bool,
    pub colors: BTreeMap<&'static str, String>,
}

impl Palette {
    fn new(data: &Value, dark: bool) -> Self {
        let lookup = |key| color(colors(data), key, variant(dark));
        let mut map: BTreeMap<_, _> = ROLES
            .iter()
            .map(|&(role, primary, alt, d, l)| {
                (
                    role,
                    lookup(primary)
                        .or_else(|| lookup(alt))
                        .unwrap_or(if dark { d } else { l })
                        .to_string(),
                )
            })
            .collect();
        map.insert(
            "border_strong",
            outline(&map["border_strong"], &map["surface_high"], &map["text"]),
        );
        if !dark {
            map.insert("accent_hover", map["accent"].clone());
        }
        Self { dark, colors: map }
    }

    pub fn paint(&self, cr: &gtk::cairo::Context, key: &str, alpha: f64) {
        let [r, g, b] = channels(&self.colors[key]).map(|c| c / 255.);
        cr.set_source_rgba(r, g, b, alpha);
    }

    fn css(&self, config: &Value) -> String {
        let template = concat!(
            include_str!("../ui_theme/css/controls.css"),
            "\n",
            include_str!("../ui_theme/css/layout.css")
        );
        let fonts = config["appearance"]["fonts"]
            .as_object()
            .filter(|f| !f.is_empty())
            .or_else(|| config["fonts"].as_object());
        let mut css = String::with_capacity(template.len());
        let mut parts = template.split('$');
        css.push_str(parts.next().unwrap());
        for part in parts {
            let (name, rest) = part.split_at(
                part.find(|c: char| !c.is_ascii_alphabetic() && c != '_')
                    .unwrap_or(part.len()),
            );
            if let Some(role) = name.strip_prefix("font_") {
                let family = fonts
                    .and_then(|map| map.get(role))
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty() && !s.contains(char::is_control))
                    .unwrap_or("Google Sans Flex");
                css.push_str(&family.replace('\\', "\\\\").replace('"', "\\\""));
            } else {
                css.push_str(&self.colors[name]);
            }
            css.push_str(rest);
        }
        css
    }
}

fn setting(schema: &str, key: &str) -> Option<glib::GString> {
    let source = gio::SettingsSchemaSource::default()?.lookup(schema, true)?;
    source
        .has_key(key)
        .then(|| gio::Settings::new(schema).string(key))
}

fn system_dark(data: &Value) -> bool {
    match data["mode"].as_str() {
        Some("dark") => true,
        Some("light") => false,
        _ => data["is_dark_mode"]
            .as_bool()
            .or_else(|| hex(&colors(data)["background"]).map(|s| luminance(s) < 0.18))
            .unwrap_or_else(|| {
                setting("org.gnome.desktop.interface", "color-scheme").as_deref()
                    != Some("prefer-light")
            }),
    }
}

fn wallpaper(config: &Value) -> Option<PathBuf> {
    if let Some(path) = config["background"]["wallpaperPath"]
        .as_str()
        .filter(|s| !s.is_empty() && !s.contains('\0'))
    {
        return Some(path.into()); // Also watch a new path while the image is being written.
    }
    ["picture-uri-dark", "picture-uri"]
        .into_iter()
        .find_map(|key| {
            let uri = setting("org.gnome.desktop.background", key)?;
            gio::File::for_uri(&uri)
                .path()
                .filter(|path| path.is_file())
        })
}

type Stamp = Option<(u64, SystemTime)>;
fn stamp(path: &Path) -> Stamp {
    let meta = path.metadata().ok()?;
    Some((meta.len(), meta.modified().ok()?))
}

fn json(path: &Path) -> Value {
    fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

pub struct Desktop {
    pub config_path: PathBuf,
    pub palette_path: PathBuf,
    config: Value,
    shell: Value,
    signatures: [Stamp; 3],
    wallpaper: Option<PathBuf>,
    stale: bool,
    extracted: HashMap<bool, Value>,
    dark: bool,
}

impl Desktop {
    pub fn new() -> Self {
        let mut desktop = Self {
            config_path: config_home().join("illogical-impulse/config.json"),
            palette_path: env::var_os("XDG_STATE_HOME")
                .filter(|s| !s.is_empty())
                .map(PathBuf::from)
                .unwrap_or_else(|| glib::home_dir().join(".local/state"))
                .join("quickshell/user/generated/colors.json"),
            config: Value::Null,
            shell: Value::Null,
            signatures: [None; 3],
            wallpaper: None,
            stale: false,
            extracted: HashMap::new(),
            dark: true,
        };
        desktop.refresh();
        desktop
    }

    pub fn refresh(&mut self) -> bool {
        let config = stamp(&self.config_path);
        let shell = stamp(&self.palette_path);
        if config != self.signatures[0] {
            self.config = json(&self.config_path);
        }
        if shell != self.signatures[1] {
            self.shell = json(&self.palette_path);
        }
        let path = wallpaper(&self.config);
        let image = path.as_deref().and_then(stamp);
        let dark = system_dark(&self.shell);
        let signatures = [config, shell, image];
        if self.signatures == signatures && path == self.wallpaper && dark == self.dark {
            return false;
        }
        // A new wallpaper can arrive before Quickshell publishes its colors.
        if shell != self.signatures[1] {
            self.stale = false;
        } else if image != self.signatures[2] || path != self.wallpaper {
            self.stale = true;
        }
        self.signatures = signatures;
        self.wallpaper = path;
        self.dark = dark;
        self.extracted.clear();
        true
    }

    pub fn resolve(&self, mode: Theme) -> (Palette, Option<PathBuf>) {
        let dark = match mode {
            Theme::Dark => true,
            Theme::Light => false,
            Theme::System => self.dark,
        };
        let shell = colors(&self.shell);
        let mismatch = shell["background"].is_string() && dark != self.dark;
        let missing = shell.as_object().is_none_or(|map| map.is_empty());
        let mut source = if mismatch { &Value::Null } else { &self.shell };
        let mut extract = None;
        if mismatch || missing || self.stale {
            if let Some(data) = self.extracted.get(&dark) {
                if colors(data).as_object().is_some_and(|map| !map.is_empty()) {
                    source = data;
                }
            } else if self.signatures[2].is_some() {
                extract = self.wallpaper.clone();
            }
        }
        (Palette::new(source, dark), extract)
    }

    pub fn cache(&mut self, dark: bool, data: Value) {
        self.extracted.insert(dark, data);
    }
}

pub async fn extract(wallpaper: &Path, dark: bool) -> Value {
    let args = [
        "matugen",
        "--mode",
        variant(dark),
        "--json",
        "hex",
        "--dry-run",
        "--prefer",
        "saturation",
        "--source-color-index",
        "0",
        "image",
    ];
    let mut args = args.map(std::ffi::OsStr::new).to_vec();
    args.push(wallpaper.as_os_str());
    let flags = gio::SubprocessFlags::STDOUT_PIPE | gio::SubprocessFlags::STDERR_SILENCE;
    let Ok(child) = gio::Subprocess::newv(&args, flags) else {
        return Value::Null;
    };
    match glib::future_with_timeout(Duration::from_secs(12), child.communicate_future(None)).await {
        Ok(Ok((Some(bytes), _))) if child.is_successful() => {
            serde_json::from_slice(&bytes).unwrap_or_default()
        }
        Err(_) => {
            child.force_exit();
            Value::Null
        }
        _ => Value::Null,
    }
}

#[derive(Default)]
pub struct Styles {
    css: String,
    provider: Option<gtk::CssProvider>,
}

impl Styles {
    pub fn apply(&mut self, palette: &Palette, desktop: &Desktop) -> Result<(), glib::Error> {
        if let Some(settings) = gtk::Settings::default()
            && settings.is_gtk_application_prefer_dark_theme() != palette.dark
        {
            settings.set_gtk_application_prefer_dark_theme(palette.dark);
        }
        let css = palette.css(&desktop.config);
        if css == self.css {
            return Ok(());
        }
        let screen = gdk::Screen::default().expect("GTK initialized without a screen");
        let provider = gtk::CssProvider::new();
        provider.load_from_data(css.as_bytes())?;
        if let Some(old) = self.provider.replace(provider.clone()) {
            gtk::StyleContext::remove_provider_for_screen(&screen, &old);
        }
        gtk::StyleContext::add_provider_for_screen(
            &screen,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
        self.css = css;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn flat_nested_and_invalid_colors() {
        let data = json!({"colors":{"background":"#feffff", "primary":{"light":{"color":"#abcd12"}}, "light":{"secondary":"#fedabc"}, "surface":"#000;"}});
        assert!(!system_dark(&data));
        let p = Palette::new(&data, false);
        assert_eq!(p.colors["accent_hover"], "#abcd12");
        assert_eq!(p.colors["secondary"], "#fedabc");
        assert_eq!(p.colors["surface"], "#f0ecf4");
        let css = p.css(&json!({"appearance":{"fonts":{"main":"Testing Font"}}}));
        assert!(!css.contains('$'));
        assert!(css.contains("Testing Font"));
        assert_eq!(Palette::new(&Value::Null, true).colors["bg"], "#131318");
    }

    #[test]
    fn visible_outlines() {
        let c = outline("#000000", "#000000", "#ffffff");
        assert!((luminance(&c) + 0.05) / 0.05 >= 3.);
    }
}
