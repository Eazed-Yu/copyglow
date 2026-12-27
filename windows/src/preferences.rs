use std::{
    env, fs,
    io::{self, Write},
    path::{Path, PathBuf},
    ptr::{null, null_mut},
};
use windows_sys::{
    core::{w, PCWSTR},
    Win32::{Foundation::ERROR_SUCCESS, System::Registry::*},
};

const PREFERENCES: PCWSTR = w!("Software\\CopyGlow");
const PERSONALIZE: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Theme {
    System = 0,
    Light = 1,
    Dark = 2,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Animation {
    Spring = 0,
    Pulse = 1,
    Lift = 2,
    Dupe = 3,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Preferences {
    pub enabled: bool,
    pub theme: Theme,
    pub animation: Animation,
}

impl Preferences {
    fn from_values(enabled: Option<u32>, theme: Option<u32>, animation: Option<u32>) -> Self {
        Self {
            enabled: enabled != Some(0),
            theme: match theme {
                Some(1) => Theme::Light,
                Some(2) => Theme::Dark,
                _ => Theme::System,
            },
            animation: match animation {
                Some(1) => Animation::Pulse,
                Some(2) => Animation::Lift,
                Some(3) => Animation::Dupe,
                _ => Animation::Spring,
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
        Self::from_values(value("Enabled"), value("Theme"), value("Animation"))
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
                read_dword(PREFERENCES, w!("Animation")),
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
                    && write(w!("Animation"), prefs.animation as u32);
                RegCloseKey(key);
                saved
            },
        }
    }
}

fn save_file(path: &Path, prefs: Preferences) -> io::Result<()> {
    // Replace only after the complete file is on disk, also on removable drives.
    let temp = path.with_extension(format!("{}.tmp", std::process::id()));
    let mut file = fs::File::create_new(&temp)?;
    let result = (|| {
        writeln!(
            file,
            "Enabled={}\nTheme={}\nAnimation={}",
            prefs.enabled as u32, prefs.theme as u32, prefs.animation as u32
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_or_invalid_values_keep_independent_defaults() {
        let defaults = Preferences {
            enabled: true,
            theme: Theme::System,
            animation: Animation::Spring,
        };
        assert_eq!(Preferences::parse(""), defaults);
        assert_eq!(
            Preferences::parse("Enabled=bad\nTheme=42\nAnimation=99"),
            defaults
        );
        assert_eq!(
            Preferences::parse("Theme = 2\r\nAnimation = 3\r\n"),
            Preferences {
                theme: Theme::Dark,
                animation: Animation::Dupe,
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
        for (theme, animation) in [
            (Theme::System, Animation::Spring),
            (Theme::Light, Animation::Pulse),
            (Theme::Dark, Animation::Lift),
            (Theme::Dark, Animation::Dupe),
        ] {
            let prefs = Preferences {
                enabled: theme != Theme::Light,
                theme,
                animation,
            };
            save_file(&file, prefs)?;
            assert_eq!(Preferences::parse(&fs::read_to_string(&file)?), prefs);
        }
        fs::remove_dir_all(path)
    }
}
