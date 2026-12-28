use std::{
    env, fs,
    io::{self, Write},
    path::{Path, PathBuf},
    ptr::{null, null_mut},
};
use windows_sys::{
    core::{w, PCWSTR},
    Win32::{
        Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS},
        System::Registry::*,
    },
};

const PREFERENCES: PCWSTR = w!("Software\\CopyGlow");
const RUN: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const RUN_VALUE: PCWSTR = w!("CopyGlow");
const PERSONALIZE: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Theme {
    System = 0,
    Light = 1,
    Dark = 2,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Position {
    Right = 0,
    Left = 1,
    Above = 2,
    Below = 3,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    Flat = 0,
    Glossy = 1,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Preferences {
    pub style: Style,
    pub text: bool,
    pub size: u32,
    pub opacity: u32,
    pub position: Position,
    pub enabled: bool,
    pub theme: Theme,
}

impl Preferences {
    fn from_values(
        enabled: Option<u32>,
        theme: Option<u32>,
        position: Option<u32>,
        style: Option<u32>,
        text: Option<u32>,
        size: Option<u32>,
        opacity: Option<u32>,
    ) -> Self {
        Self {
            // v0.8 stored only the style. Preserve its original content on upgrade.
            text: match text {
                Some(0) => false,
                Some(1) => true,
                _ => style != Some(1),
            },
            size: size.filter(|v| (75..=200).contains(v)).unwrap_or(100),
            opacity: opacity.filter(|v| (50..=100).contains(v)).unwrap_or(90),
            style: match style {
                Some(1) => Style::Glossy,
                _ => Style::Flat,
            },
            enabled: enabled != Some(0),
            position: match position {
                Some(1) => Position::Left,
                Some(2) => Position::Above,
                Some(3) => Position::Below,
                _ => Position::Right,
            },
            theme: match theme {
                Some(1) => Theme::Light,
                Some(2) => Theme::Dark,
                _ => Theme::System,
            },
        }
    }

    fn parse(contents: &str) -> Self {
        let value = |key: &str| {
            contents.lines().find_map(|line| {
                let (name, value) = line.split_once('=')?;
                if name.trim() == key {
                    value.trim().parse().ok()
                } else {
                    None
                }
            })
        };
        Self::from_values(
            value("Enabled"),
            value("Theme"),
            value("Position"),
            value("Style"),
            value("Text"),
            value("Size"),
            value("Opacity"),
        )
    }

    pub fn dark(self) -> bool {
        match self.theme {
            Theme::System => read_dword(PERSONALIZE, w!("AppsUseLightTheme")) == Some(0),
            Theme::Light => false,
            Theme::Dark => true,
        }
    }
}

fn read_dword(path: PCWSTR, key: PCWSTR) -> Option<u32> {
    let mut value = 0u32;
    let mut bytes = 4;
    let result = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            path,
            key,
            RRF_RT_REG_DWORD,
            null_mut(),
            (&mut value as *mut u32).cast(),
            &mut bytes,
        )
    };
    (result == ERROR_SUCCESS && bytes == 4).then_some(value)
}

pub enum Store {
    Registry,
    Portable(PathBuf),
}

impl Store {
    pub fn detect() -> Self {
        if let Ok(exe) = env::current_exe() {
            let data = exe.with_file_name("data");
            if data.is_dir() {
                return Self::Portable(data.join("settings.ini"));
            }
        }
        Self::Registry
    }

    pub fn load(&self) -> Preferences {
        match self {
            Self::Registry => Preferences::from_values(
                read_dword(PREFERENCES, w!("Enabled")),
                read_dword(PREFERENCES, w!("Theme")),
                read_dword(PREFERENCES, w!("Position")),
                read_dword(PREFERENCES, w!("Style")),
                read_dword(PREFERENCES, w!("Text")),
                read_dword(PREFERENCES, w!("Size")),
                read_dword(PREFERENCES, w!("Opacity")),
            ),
            Self::Portable(path) => {
                Preferences::parse(&fs::read_to_string(path).unwrap_or_default())
            }
        }
    }

    pub fn save(&self, prefs: Preferences) -> bool {
        match self {
            Self::Portable(path) => save_file(path, prefs).is_ok(),
            Self::Registry => unsafe {
                let mut key = null_mut();
                if RegCreateKeyExW(
                    HKEY_CURRENT_USER,
                    PREFERENCES,
                    0,
                    null(),
                    REG_OPTION_NON_VOLATILE,
                    KEY_SET_VALUE,
                    null(),
                    &mut key,
                    null_mut(),
                ) != ERROR_SUCCESS
                {
                    return false;
                }
                let write = |name, value: u32| {
                    RegSetValueExW(key, name, 0, REG_DWORD, value.to_le_bytes().as_ptr(), 4)
                        == ERROR_SUCCESS
                };
                let saved = write(w!("Enabled"), prefs.enabled as u32)
                    && write(w!("Theme"), prefs.theme as u32)
                    && write(w!("Position"), prefs.position as u32)
                    && write(w!("Style"), prefs.style as u32)
                    && write(w!("Text"), prefs.text as u32)
                    && write(w!("Size"), prefs.size)
                    && write(w!("Opacity"), prefs.opacity);
                RegCloseKey(key);
                saved
            },
        }
    }
}

fn save_file(path: &Path, prefs: Preferences) -> io::Result<()> {
    let temp = path.with_extension(format!("{}.tmp", std::process::id()));
    let mut file = fs::File::create_new(&temp)?;
    let result = (|| {
        writeln!(
            file,
            "Enabled={}\nTheme={}\nPosition={}\nStyle={}\nText={}\nSize={}\nOpacity={}",
            prefs.enabled as u32,
            prefs.theme as u32,
            prefs.position as u32,
            prefs.style as u32,
            prefs.text as u32,
            prefs.size,
            prefs.opacity
        )?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}

pub fn autostart_enabled() -> bool {
    let mut bytes = 0u32;
    let result = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            RUN,
            RUN_VALUE,
            RRF_RT_REG_SZ,
            null_mut(),
            null_mut(),
            &mut bytes,
        )
    };
    result == ERROR_SUCCESS && bytes > 2
}

pub fn set_autostart(enabled: bool) -> bool {
    unsafe {
        if enabled {
            let Ok(exe) = env::current_exe() else {
                return false;
            };
            let command: Vec<u16> = format!("\"{}\" --background", exe.display())
                .encode_utf16()
                .chain([0])
                .collect();
            let mut key = null_mut();
            if RegCreateKeyExW(
                HKEY_CURRENT_USER,
                RUN,
                0,
                null(),
                REG_OPTION_NON_VOLATILE,
                KEY_SET_VALUE,
                null(),
                &mut key,
                null_mut(),
            ) != ERROR_SUCCESS
            {
                return false;
            }
            let saved = RegSetValueExW(
                key,
                RUN_VALUE,
                0,
                REG_SZ,
                command.as_ptr().cast(),
                (command.len() * 2) as u32,
            ) == ERROR_SUCCESS;
            RegCloseKey(key);
            saved
        } else {
            let mut key = null_mut();
            let open = RegOpenKeyExW(HKEY_CURRENT_USER, RUN, 0, KEY_SET_VALUE, &mut key);
            if open == ERROR_FILE_NOT_FOUND {
                return true;
            }
            if open != ERROR_SUCCESS {
                return false;
            }
            let deleted = RegDeleteValueW(key, RUN_VALUE);
            RegCloseKey(key);
            deleted == ERROR_SUCCESS || deleted == ERROR_FILE_NOT_FOUND
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_or_invalid_values_keep_independent_defaults() {
        let defaults = Preferences {
            enabled: true,
            theme: Theme::System,
            position: Position::Right,
            style: Style::Flat,
            text: true,
            size: 100,
            opacity: 90,
        };
        assert!(!Preferences::parse("Style=1").text);
        assert!(Preferences::parse("Style=1\nText=1").text);
        assert_eq!(Preferences::parse("Size=0\nOpacity=200"), defaults);
        assert_eq!(Preferences::parse(""), defaults);
        assert_eq!(
            Preferences::parse("Enabled=bad\nTheme=42\nPosition=4\nStyle=2"),
            defaults
        );
        assert_eq!(
            Preferences::parse("Theme = 2\r\n"),
            Preferences {
                theme: Theme::Dark,
                ..defaults
            }
        );
        assert_eq!(
            Preferences::parse("Enabled=0"),
            Preferences {
                enabled: false,
                ..defaults
            }
        );
    }

    #[test]
    fn portable_file_can_be_replaced_and_reloaded() -> io::Result<()> {
        let path = env::temp_dir().join(format!("copyglow-test-{}", std::process::id()));
        fs::create_dir(&path)?;
        let file = path.join("settings.ini");
        for (theme, position, style) in [
            (Theme::System, Position::Right, Style::Flat),
            (Theme::Light, Position::Left, Style::Glossy),
            (Theme::Dark, Position::Above, Style::Flat),
            (Theme::System, Position::Below, Style::Glossy),
        ] {
            let prefs = Preferences {
                enabled: theme != Theme::Light,
                text: theme != Theme::System,
                size: 135,
                opacity: 75,
                position,
                style,
                theme,
            };
            save_file(&file, prefs)?;
            assert_eq!(Preferences::parse(&fs::read_to_string(&file)?), prefs);
        }
        fs::remove_dir_all(path)
    }
}
