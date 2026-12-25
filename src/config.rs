use configparser::ini::Ini;
use gtk::gdk::RGBA;
use std::{
    env, fmt, fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

pub const DPIS: [u16; 12] = [
    200, 400, 600, 800, 1000, 1200, 1600, 2000, 2400, 3200, 4000, 4800,
];
pub const COLORS: [&str; 7] = ["Yellow", "Blue", "Violet", "Green", "Red", "Cyan", "White"];

// Keep the INI values and the ordering of the corresponding GTK controls together.
macro_rules! choices {
    ($name:ident { $($variant:ident => $label:literal),+ }) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum $name { $($variant),+ }
        impl $name {
            pub const ALL: &'static [Self] = &[$(Self::$variant),+];
            pub fn parse(value: &str) -> Option<Self> {
                match value { $($label => Some(Self::$variant),)+ _ => None }
            }
        }
        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(match self { $(Self::$variant => $label),+ })
            }
        }
    };
}

choices!(Theme { Light => "Light", System => "System", Dark => "Dark" });
choices!(Effect { Fixed => "Fixed", Cyclic => "Cyclic", Static => "Static", Off => "Off" });
choices!(Wheel { Scroll => "Scroll", Volume => "Volume" });
choices!(Button { Left => "left", Middle => "middle", Right => "right", Forward => "forward", Backward => "backward" });
choices!(Mode { Double => "Double Click", Hold => "Auto Clicker (Hold)", Toggle => "Auto Clicker (Toggle)" });

impl Button {
    pub fn title(self) -> String {
        let mut name = self.to_string();
        name[..1].make_ascii_uppercase();
        name
    }
}

impl Effect {
    pub fn animated(self) -> bool {
        matches!(self, Self::Fixed | Self::Cyclic)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Profile {
    pub dpi: u16,
    pub enabled: bool,
    pub color: [u8; 3],
}

pub fn dpi_index(dpi: u16) -> usize {
    (0..DPIS.len())
        .min_by_key(|&i| DPIS[i].abs_diff(dpi))
        .unwrap()
}

pub fn rgb(color: &RGBA) -> [u8; 3] {
    [color.red(), color.green(), color.blue()].map(|v| (v * 255.0).round() as u8)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    pub active: usize, // Zero based internally; profiles in driver.conf are one based.
    pub profiles: [Profile; 6],
    pub effect: Effect,
    pub speed: u8,
    pub colors: [bool; 7],
    pub wheel: Wheel,
    pub buttons: [Button; 5],
    pub theme: Theme,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            active: 2,
            profiles: [
                (200, [255, 255, 0]),
                (600, [0, 0, 255]),
                (1000, [255, 0, 255]),
                (1600, [0, 255, 0]),
                (2400, [255, 0, 0]),
                (4000, [0, 255, 255]),
            ]
            .map(|(dpi, color)| Profile {
                dpi,
                color,
                enabled: true,
            }),
            effect: Effect::Cyclic,
            speed: 1,
            colors: [true; 7],
            wheel: Wheel::Scroll,
            buttons: std::array::from_fn(|i| Button::ALL[i]),
            theme: Theme::System,
        }
    }
}

pub fn config_home() -> PathBuf {
    env::var_os("XDG_CONFIG_HOME")
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| gtk::glib::home_dir().join(".config"))
}

pub fn read_ini(path: &Path) -> io::Result<Ini> {
    let mut ini = Ini::new();
    ini.set_inline_comment_symbols(Some(&[])); // Allow #rrggbb profile colors.
    match fs::read_to_string(path) {
        Ok(s) => {
            if s.contains('\0')
                || s.lines()
                    .map(str::trim)
                    .find(|l| !l.is_empty() && !l.starts_with([';', '#']))
                    .is_some_and(|l| !l.starts_with('['))
            {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "Invalid INI file",
                ));
            }
            ini.read(s)
                .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => (),
        Err(e) => return Err(e),
    }
    Ok(ini)
}

pub fn atomic_write(path: &Path, data: &str) -> io::Result<()> {
    let dest = if path.is_symlink() {
        path.canonicalize()?
    } else {
        path.to_owned()
    };
    if dest.try_exists()? {
        let meta = dest.metadata()?;
        if !meta.is_file() {
            return Err(io::Error::other("Expected a regular file"));
        }
        // Renaming a temporary file only checks directory permissions. Respect
        // the existing file's write permissions without truncating its contents.
        if meta.permissions().readonly() {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        fs::OpenOptions::new().write(true).open(&dest)?;
    }
    let mut tmp = tempfile::NamedTempFile::new_in(dest.parent().unwrap_or(Path::new(".")))?;
    tmp.write_all(data.as_bytes())?;
    tmp.persist(dest)?;
    Ok(())
}

impl Config {
    pub fn load(path: &Path) -> io::Result<Self> {
        let ini = read_ini(path)?;
        let mut cfg = Self::default();
        let num = |section: &str, key: &str, default, min, max| {
            ini.getint(section, key)
                .ok()
                .flatten()
                .unwrap_or(default)
                .clamp(min, max)
        };
        cfg.active = num("Active_Profile", "profile", 3, 1, 6) as usize - 1;
        for (i, p) in cfg.profiles.iter_mut().enumerate() {
            let key = format!("profile_{}", i + 1);
            let dpi = num("Profile_DPIs", &key, p.dpi.into(), 200, 4800);
            p.dpi = DPIS[dpi_index(dpi as u16)];
            p.enabled = num("Profile_States", &key, 1, 0, 1) == 1;
            if let Some(c) = ini
                .get("Profile_Colors", &key)
                .and_then(|s| RGBA::parse(&s).ok())
            {
                p.color = rgb(&c);
            }
        }
        cfg.effect = ini
            .get("Color_Scheme", "type")
            .as_deref()
            .and_then(Effect::parse)
            .unwrap_or(cfg.effect);
        cfg.speed = num("Color_Scheme", "duration", 1, 1, 6) as u8;
        cfg.colors = COLORS.map(|name| num("Cyclic_Colors", name, 1, 0, 1) == 1);
        cfg.wheel = ini
            .get("Scroll_Wheel", "type")
            .as_deref()
            .and_then(Wheel::parse)
            .unwrap_or(cfg.wheel);
        for &source in Button::ALL {
            cfg.buttons[source as usize] = ini
                .get("Button_Config", &source.to_string())
                .as_deref()
                .and_then(Button::parse)
                .unwrap_or(source);
        }
        cfg.theme = ini
            .get("Appearance", "theme")
            .as_deref()
            .and_then(Theme::parse)
            .unwrap_or(cfg.theme);
        Ok(cfg)
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        // Preserve section case and ordering for older versions of the driver.
        let mut text = format!("[Active_Profile]\nprofile = {}\n", self.active + 1);
        for section in ["Profile_DPIs", "Profile_States", "Profile_Colors"] {
            text.push_str(&format!("\n[{section}]\n"));
            for (i, p) in self.profiles.iter().enumerate() {
                let [r, g, b] = p.color;
                let value = match section {
                    "Profile_DPIs" => p.dpi.to_string(),
                    "Profile_States" => (p.enabled as u8).to_string(),
                    _ => format!("rgb({r},{g},{b})"),
                };
                text.push_str(&format!("profile_{} = {value}\n", i + 1));
            }
        }
        text.push_str(&format!(
            "\n[Color_Scheme]\ntype = {}\nduration = {}\n\n[Cyclic_Colors]\n",
            self.effect, self.speed
        ));
        for (name, enabled) in COLORS.iter().zip(self.colors) {
            text.push_str(&format!(
                "{} = {}\n",
                name.to_ascii_lowercase(),
                enabled as u8
            ));
        }
        text.push_str(&format!(
            "\n[Scroll_Wheel]\ntype = {}\n\n[Button_Config]\n",
            self.wheel
        ));
        for (source, target) in Button::ALL.iter().zip(self.buttons) {
            text.push_str(&format!("{source} = {target}\n"));
        }
        text.push_str(&format!("\n[Appearance]\ntheme = {}\n\n", self.theme));
        atomic_write(path, &text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saving_keeps_symlinks_and_respects_read_only_files() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("driver.conf");
        let link = dir.path().join("custom.conf");
        fs::write(&path, "").unwrap();
        std::os::unix::fs::symlink(&path, &link).unwrap();
        Config::default().save(&link).unwrap();
        assert!(link.is_symlink());
        let original = fs::read(&path).unwrap();
        assert!(!original.is_empty());
        let mut permissions = fs::metadata(&path).unwrap().permissions();
        permissions.set_readonly(true);
        fs::set_permissions(&path, permissions).unwrap();
        assert!(atomic_write(&link, "replacement").is_err());
        assert_eq!(fs::read(&path).unwrap(), original);
    }

    #[test]
    fn legacy_ini_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("driver.conf");
        assert_eq!(Config::load(&path).unwrap(), Config::default());
        fs::write(&path, "[Active_Profile]\nProfile = 9\n[Profile_DPIs]\nprofile_2=1400\n[Profile_Colors]\nprofile_1=#ffaa11\n[Button_Config]\nleft=right\n[Appearance]\ntheme=Light\n").unwrap();
        let cfg = Config::load(&path).unwrap();
        assert_eq!(cfg.active, 5);
        assert_eq!(cfg.profiles[1].dpi, 1200);
        assert_eq!(cfg.profiles[0].color, [255, 170, 17]);
        assert_eq!(cfg.buttons[0], Button::Right);
        assert_eq!(cfg.theme, Theme::Light);
        cfg.save(&path).unwrap();
        assert_eq!(Config::load(&path).unwrap(), cfg);
        fs::write(&path, "[broken\n").unwrap();
        assert!(Config::load(&path).is_err());
    }
}
