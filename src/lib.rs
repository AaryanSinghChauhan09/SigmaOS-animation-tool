#![forbid(unsafe_code)]
//! SigmaOS-animation-tool: real desktop animation settings.
//!
//! Reads/writes animation-related gsettings keys (GNOME
//! `org.gnome.desktop.interface enable-animations`, GTK
//! `gtk-enable-animations`, GNOME Shell overview-animation), plus
//! reduced-motion detection via `org.gnome.desktop.interface
//! enable-animations` and the XDG `prefers-reduced-motion` hint.
//!
//! Env overrides (tests):
//!   SIGMAOS_GSETTINGS — gsettings binary
//!   SIGMAOS_XDG_CONFIG_HOME — for prefers-reduced-motion lookup

use std::fmt;
use std::path::PathBuf;
use std::process::Command;

/// A managed animation setting (schema, key, kind).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AnimSetting {
    pub schema: &'static str,
    pub key: &'static str,
    pub label: &'static str,
}

/// Settings we manage — boolean toggles across known schemas.
pub const SETTINGS: &[AnimSetting] = &[
    AnimSetting {
        schema: "org.gnome.desktop.interface",
        key: "enable-animations",
        label: "GNOME desktop animations",
    },
    AnimSetting {
        schema: "org.gnome.desktop.wm.preferences",
        key: "enable-animations",
        label: "Window manager animations",
    },
    AnimSetting {
        schema: "org.gnome.shell",
        key: "enable-animations",
        label: "GNOME Shell animations",
    },
];

#[derive(Debug)]
pub enum AnimError {
    Io(std::io::Error),
    Gsettings(String),
}

impl fmt::Display for AnimError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "{e}"),
            Self::Gsettings(m) => write!(f, "gsettings: {m}"),
        }
    }
}

impl std::error::Error for AnimError {}

impl From<std::io::Error> for AnimError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}

fn gs_bin() -> String {
    std::env::var("SIGMAOS_GSETTINGS").unwrap_or_else(|_| "gsettings".into())
}

fn run(args: &[&str]) -> Result<String, AnimError> {
    let out = Command::new(gs_bin()).args(args).output()?;
    if !out.status.success() {
        return Err(AnimError::Gsettings(
            String::from_utf8_lossy(&out.stderr).trim().to_string(),
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn parse_bool(s: &str) -> Option<bool> {
    match s.trim() {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}

/// Look up a managed setting by "schema key" or label.
pub fn find_setting(name: &str) -> Option<&'static AnimSetting> {
    SETTINGS
        .iter()
        .find(|s| format!("{} {}", s.schema, s.key) == name || s.label == name)
        .or_else(|| {
            // Allow bare key match when unambiguous.
            let matches: Vec<_> = SETTINGS.iter().filter(|s| s.key == name).collect();
            if matches.len() == 1 {
                Some(matches[0])
            } else {
                None
            }
        })
}

/// Get a boolean setting; Ok(None) if the schema/key is unavailable.
pub fn get(setting: &AnimSetting) -> Result<Option<bool>, AnimError> {
    match run(&["get", setting.schema, setting.key]) {
        Ok(raw) => Ok(parse_bool(&raw)),
        Err(e) => {
            // Missing schema/key → treat as unavailable, not fatal.
            if e.to_string().contains("No such")
                || e.to_string().contains("not installed")
                || e.to_string().contains("No such schema")
            {
                Ok(None)
            } else {
                Err(e)
            }
        }
    }
}

/// Set a boolean setting.
pub fn set(setting: &AnimSetting, enabled: bool) -> Result<(), AnimError> {
    run(&[
        "set",
        setting.schema,
        setting.key,
        if enabled { "true" } else { "false" },
    ])?;
    Ok(())
}

/// Snapshot of all managed settings (skips unavailable ones).
pub fn snapshot() -> Result<Vec<(AnimSetting, bool)>, AnimError> {
    let mut out = Vec::new();
    for s in SETTINGS {
        if let Some(v) = get(s)? {
            out.push((*s, v));
        }
    }
    Ok(out)
}

/// Read the freedesktop `prefers-reduced-motion` hint from
/// `$XDG_CONFIG_HOME/gtk-3.0/settings.ini` or gtk-4.0 equivalent.
/// Returns Some(true) if reduced motion is preferred.
pub fn prefers_reduced_motion() -> Option<bool> {
    let base = std::env::var_os("SIGMAOS_XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    for sub in ["gtk-4.0/settings.ini", "gtk-3.0/settings.ini"] {
        let p = base.join(sub);
        if let Ok(text) = std::fs::read_to_string(&p) {
            for line in text.lines() {
                let t = line.trim();
                if let Some(v) = t.strip_prefix("gtk-enable-animations=") {
                    return Some(v.trim() == "0" || v.trim().eq_ignore_ascii_case("false"));
                }
                if t.starts_with("gtk-enable-animations") {
                    // [Settings] gtk-enable-animations = false (spaced)
                    if let Some((_, v)) = t.split_once('=') {
                        return Some(v.trim() == "0" || v.trim().eq_ignore_ascii_case("false"));
                    }
                }
            }
        }
    }
    None
}

/// Enable/disable ALL managed animation settings at once.
pub fn set_all(enabled: bool) -> Result<Vec<String>, AnimError> {
    let mut failed = Vec::new();
    for s in SETTINGS {
        if set(s, enabled).is_err() {
            failed.push(format!("{} {}", s.schema, s.key));
        }
    }
    Ok(failed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_find_setting() {
        let s = find_setting("org.gnome.desktop.interface enable-animations").unwrap();
        assert_eq!(s.label, "GNOME desktop animations");
        // bare key is ambiguous (3 settings share enable-animations)
        assert!(find_setting("enable-animations").is_none());
        assert!(find_setting("nope").is_none());
    }

    #[test]
    fn test_parse_bool_local() {
        assert_eq!(parse_bool("true"), Some(true));
        assert_eq!(parse_bool("false"), Some(false));
        assert_eq!(parse_bool("x"), None);
    }
}
