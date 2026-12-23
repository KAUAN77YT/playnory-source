use std::fs;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemePreset {
    Black,
    Purple,
    Blue,
    Green,
    Red,
    Pink,
    Orange,
    Cyan,
    White,
}

impl ThemePreset {
    pub const ALL: [Self; 9] = [
        Self::Black,
        Self::Purple,
        Self::Blue,
        Self::Green,
        Self::Red,
        Self::Pink,
        Self::Orange,
        Self::Cyan,
        Self::White,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Black => "Preto minimalista",
            Self::Purple => "Roxo Playnory",
            Self::Blue => "Azul",
            Self::Green => "Verde",
            Self::Red => "Vermelho",
            Self::Pink => "Rosa",
            Self::Orange => "Laranja",
            Self::Cyan => "Ciano",
            Self::White => "Branco",
        }
    }

    fn key(self) -> &'static str {
        match self {
            Self::Black => "black",
            Self::Purple => "purple",
            Self::Blue => "blue",
            Self::Green => "green",
            Self::Red => "red",
            Self::Pink => "pink",
            Self::Orange => "orange",
            Self::Cyan => "cyan",
            Self::White => "white",
        }
    }

    fn from_key(value: &str) -> Self {
        match value {
            "purple" => Self::Purple,
            "blue" => Self::Blue,
            "green" => Self::Green,
            "red" => Self::Red,
            "pink" => Self::Pink,
            "orange" => Self::Orange,
            "cyan" => Self::Cyan,
            "white" => Self::White,
            _ => Self::Black,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppearanceMode {
    Dark,
    Light,
}

impl AppearanceMode {
    fn key(self) -> &'static str {
        match self {
            Self::Dark => "dark",
            Self::Light => "light",
        }
    }

    fn from_key(value: &str) -> Self {
        if value == "light" {
            Self::Light
        } else {
            Self::Dark
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct AppearanceSettings {
    pub preset: ThemePreset,
    pub mode: AppearanceMode,
    custom_accent: Option<u32>,
}

impl Default for AppearanceSettings {
    fn default() -> Self {
        Self {
            preset: ThemePreset::Black,
            mode: AppearanceMode::Dark,
            custom_accent: None,
        }
    }
}

impl AppearanceSettings {
    pub fn load() -> Self {
        let Some(path) = settings_path() else {
            return Self::default();
        };
        let Ok(contents) = fs::read_to_string(path) else {
            return Self::default();
        };

        let mut settings = Self::default();
        for line in contents.lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            match key.trim() {
                "preset" => settings.preset = ThemePreset::from_key(value.trim()),
                "mode" => settings.mode = AppearanceMode::from_key(value.trim()),
                "custom_accent" => {
                    let value = value.trim().trim_start_matches('#');
                    settings.custom_accent = if value.len() == 6 && value.chars().all(|c| c.is_ascii_hexdigit()) {
                        u32::from_str_radix(value, 16).ok()
                    } else {
                        None
                    };
                }
                _ => {}
            }
        }
        settings
    }

    pub fn save(&self) {
        let Some(path) = settings_path() else {
            return;
        };
        let Some(parent) = path.parent() else {
            return;
        };
        if fs::create_dir_all(parent).is_err() {
            return;
        }

        let custom = self.custom_accent
            .map(|value| format!("#{value:06X}"))
            .unwrap_or_default();
        let contents = format!(
            "preset={}\nmode={}\ncustom_accent={}\n",
            self.preset.key(),
            self.mode.key(),
            custom
        );
        let _ = fs::write(path, contents);
    }

    pub fn set_custom_accent(&mut self, value: &str) -> bool {
        let value = value.trim().trim_start_matches('#');
        if value.len() != 6 || !value.chars().all(|c| c.is_ascii_hexdigit()) {
            return false;
        }
        let Ok(parsed) = u32::from_str_radix(value, 16) else {
            return false;
        };
        self.custom_accent = Some(parsed);
        true
    }

    pub fn clear_custom_accent(&mut self) {
        self.custom_accent = None;
    }

    pub fn colors(self) -> Colors {
        let mut colors = match self.mode {
            AppearanceMode::Dark => Colors {
                background: 0x0A0B0D,
                panel: 0x111317,
                card: 0x171A20,
                hover: 0x191D24,
                active: 0x1F232B,
                border: 0x22262F,
                text: 0xECEEF2,
                muted: 0x8B92A0,
                accent: 0xE6E8EC,
                accent_text: 0x0A0B0D,
            },
            AppearanceMode::Light => Colors {
                background: 0xF4F5F7,
                panel: 0xFFFFFF,
                card: 0xEAECF0,
                hover: 0xE1E4E9,
                active: 0xDDE1E8,
                border: 0xD5D9E1,
                text: 0x171A20,
                muted: 0x626B7A,
                accent: 0x181A20,
                accent_text: 0xFFFFFF,
            },
        };

        if let Some(accent) = self.custom_accent {
            colors.accent = accent;
            colors.accent_text = contrast_text(accent);
            return colors;
        }

        let accent = match self.preset {
            ThemePreset::Black => None,
            ThemePreset::Purple => Some(0x7C5CFF),
            ThemePreset::Blue => Some(0x2563EB),
            ThemePreset::Green => Some(0x1F8A5B),
            ThemePreset::Red => Some(0xD93848),
            ThemePreset::Pink => Some(0xE04F9F),
            ThemePreset::Orange => Some(0xE86A17),
            ThemePreset::Cyan => Some(0x0891B2),
            ThemePreset::White => Some(0x181A20),
        };

        if let Some(accent) = accent {
            colors.accent = accent;
            colors.accent_text = contrast_text(accent);
        }
        colors
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

#[derive(Clone, Copy)]
pub struct Colors {
    pub background: u32,
    pub panel: u32,
    pub card: u32,
    pub hover: u32,
    pub active: u32,
    pub border: u32,
    pub text: u32,
    pub muted: u32,
    pub accent: u32,
    pub accent_text: u32,
}

impl Colors {
    pub fn from_preset(preset: ThemePreset) -> Self {
        AppearanceSettings {
            preset,
            ..AppearanceSettings::default()
        }
        .colors()
    }
}

fn contrast_text(color: u32) -> u32 {
    let red = ((color >> 16) & 0xFF) as f32 / 255.0;
    let green = ((color >> 8) & 0xFF) as f32 / 255.0;
    let blue = (color & 0xFF) as f32 / 255.0;
    let luminance = 0.2126 * red + 0.7152 * green + 0.0722 * blue;
    if luminance > 0.58 { 0x0A0B0D } else { 0xFFFFFF }
}

fn settings_path() -> Option<PathBuf> {
    let root = std::env::var_os("APPDATA").map(PathBuf::from)?;
    Some(root.join("Playnory").join("settings").join("appearance.ini"))
}
