//! Fleenup home directory resolution and `settings.toml` read/write.
//!
//! Layout (D5 / T03):
//! - `FLEENUP_HOME` defaults to `~/.fleenup` (or `$USERPROFILE/.fleenup` on
//!   Windows, falling back to a relative `.fleenup`).
//! - `settings.toml` lives at `$FLEENUP_HOME/settings.toml` and currently holds
//!   only the global default toolchain version (`default = "x.y.z"`).

use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Resolved location of the fleenup home directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FleenupHome {
    pub home: PathBuf,
}

impl FleenupHome {
    /// Resolve from the process environment.
    ///
    /// Precedence: `FLEENUP_HOME` > `$HOME/.fleenup` > `$USERPROFILE/.fleenup`
    /// > relative `.fleenup`.
    pub fn from_env() -> Self {
        Self::resolve(
            std::env::var_os("FLEENUP_HOME"),
            std::env::var_os("HOME"),
            std::env::var_os("USERPROFILE"),
        )
    }

    /// Pure resolution logic (injectable for tests).
    fn resolve(
        fleenup_home: Option<std::ffi::OsString>,
        home: Option<std::ffi::OsString>,
        user_profile: Option<std::ffi::OsString>,
    ) -> Self {
        let home = fleenup_home
            .map(PathBuf::from)
            .or_else(|| home.map(|h| PathBuf::from(h).join(".fleenup")))
            .or_else(|| user_profile.map(|h| PathBuf::from(h).join(".fleenup")))
            .unwrap_or_else(|| PathBuf::from(".fleenup"));
        Self { home }
    }

    /// Path to `settings.toml` inside this home.
    pub fn settings_path(&self) -> PathBuf {
        self.home.join("settings.toml")
    }
}

/// Global fleenup settings (`~/.fleenup/settings.toml`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Settings {
    /// The default toolchain version name (e.g. `"0.0.11"`), if configured.
    pub default: Option<String>,
}

/// An error reading or writing `settings.toml`.
#[derive(Debug)]
pub struct SettingsError {
    path: PathBuf,
    kind: SettingsErrorKind,
}

#[derive(Debug)]
enum SettingsErrorKind {
    Io(io::Error),
    /// A line could not be parsed as a supported `key = "value"` entry.
    Malformed {
        line: usize,
        text: String,
    },
    /// The `default` key appeared more than once.
    DuplicateDefault {
        line: usize,
    },
    /// The `default` value is empty.
    EmptyDefault {
        line: usize,
    },
}

impl SettingsError {
    fn new(path: &Path, kind: SettingsErrorKind) -> Self {
        Self {
            path: path.to_path_buf(),
            kind,
        }
    }

    fn io(path: &Path, err: io::Error) -> Self {
        Self::new(path, SettingsErrorKind::Io(err))
    }

    fn malformed(path: &Path, line: usize, text: &str) -> Self {
        Self::new(
            path,
            SettingsErrorKind::Malformed {
                line,
                text: text.to_string(),
            },
        )
    }

    fn duplicate_default(path: &Path, line: usize) -> Self {
        Self::new(path, SettingsErrorKind::DuplicateDefault { line })
    }

    fn empty_default(path: &Path, line: usize) -> Self {
        Self::new(path, SettingsErrorKind::EmptyDefault { line })
    }
}

impl fmt::Display for SettingsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.kind {
            SettingsErrorKind::Io(err) => {
                write!(f, "failed to read {}: {err}", self.path.display())
            }
            SettingsErrorKind::Malformed { line, text } => write!(
                f,
                "malformed settings at {}:{}: {text}",
                self.path.display(),
                line
            ),
            SettingsErrorKind::DuplicateDefault { line } => write!(
                f,
                "duplicate `default` key at {}:{}",
                self.path.display(),
                line
            ),
            SettingsErrorKind::EmptyDefault { line } => write!(
                f,
                "empty `default` value at {}:{}",
                self.path.display(),
                line
            ),
        }
    }
}

impl std::error::Error for SettingsError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match &self.kind {
            SettingsErrorKind::Io(err) => Some(err),
            _ => None,
        }
    }
}

impl Settings {
    /// Load settings from `path`. A missing file is treated as empty settings.
    pub fn load(path: &Path) -> Result<Self, SettingsError> {
        let text = match fs::read_to_string(path) {
            Ok(text) => text,
            Err(err) if err.kind() == io::ErrorKind::NotFound => {
                return Ok(Self::default());
            }
            Err(err) => return Err(SettingsError::io(path, err)),
        };
        Self::parse(path, &text)
    }

    /// Parse settings from TOML-like text (minimal subset: `key = "value"`).
    fn parse(path: &Path, text: &str) -> Result<Self, SettingsError> {
        let mut settings = Self::default();
        for (idx, raw_line) in text.lines().enumerate() {
            let line_no = idx + 1;
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let (key, value) =
                parse_kv(line).ok_or_else(|| SettingsError::malformed(path, line_no, raw_line))?;
            match key {
                "default" => {
                    if settings.default.is_some() {
                        return Err(SettingsError::duplicate_default(path, line_no));
                    }
                    if value.is_empty() {
                        return Err(SettingsError::empty_default(path, line_no));
                    }
                    settings.default = Some(value.to_string());
                }
                _ => {
                    // Unknown but well-formed keys are ignored for forward
                    // compatibility: a newer fleenup may write keys an older
                    // reader must still accept.
                }
            }
        }
        Ok(settings)
    }

    /// Write settings to `path`, creating the parent directory if needed.
    pub fn save(&self, path: &Path) -> Result<(), SettingsError> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|err| SettingsError::io(path, err))?;
        }
        let mut out = String::new();
        if let Some(default) = &self.default {
            out.push_str("default = \"");
            out.push_str(&escape_toml_string(default));
            out.push_str("\"\n");
        }
        fs::write(path, out).map_err(|err| SettingsError::io(path, err))
    }
}

/// Parse a single `key = "value"` line. Returns the key and the unescaped
/// value.
fn parse_kv(line: &str) -> Option<(&str, String)> {
    let (key, rest) = line.split_once('=')?;
    let key = key.trim();
    if key.is_empty() {
        return None;
    }
    let rest = rest.trim();
    let value = parse_quoted_string(rest)?;
    Some((key, value))
}

/// Parse a quoted TOML basic string value (supports `\"` and `\\`).
fn parse_quoted_string(s: &str) -> Option<String> {
    if !s.starts_with('"') || !s.ends_with('"') || s.len() < 2 {
        return None;
    }
    let inner = &s[1..s.len() - 1];
    let mut out = String::new();
    let mut chars = inner.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            let next = chars.next()?;
            match next {
                '"' => out.push('"'),
                '\\' => out.push('\\'),
                _ => return None,
            }
        } else if ch == '"' {
            return None;
        } else {
            out.push(ch);
        }
    }
    Some(out)
}

fn escape_toml_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            _ => out.push(ch),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsString;

    /// Unique temp directory for one test (pid + unix-epoch nanos).
    fn temp_home(tag: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "fleenup-test-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ))
    }

    #[test]
    fn resolve_prefers_fleenup_home_env() {
        let home = FleenupHome::resolve(
            Some(OsString::from("/custom/fleenup")),
            Some(OsString::from("/home/alice")),
            Some(OsString::from("C:/Users/alice")),
        );
        assert_eq!(home.home, PathBuf::from("/custom/fleenup"));
    }

    #[test]
    fn resolve_falls_back_to_home_then_user_profile() {
        let home = FleenupHome::resolve(None, Some(OsString::from("/home/alice")), None);
        assert_eq!(home.home, PathBuf::from("/home/alice/.fleenup"));

        let home = FleenupHome::resolve(None, None, Some(OsString::from("C:/Users/alice")));
        assert_eq!(home.home, PathBuf::from("C:/Users/alice/.fleenup"));

        let home = FleenupHome::resolve(None, None, None);
        assert_eq!(home.home, PathBuf::from(".fleenup"));
    }

    #[test]
    fn settings_path_is_under_home() {
        let home = FleenupHome {
            home: PathBuf::from("/tmp/fleenup-home"),
        };
        assert_eq!(
            home.settings_path(),
            PathBuf::from("/tmp/fleenup-home/settings.toml")
        );
    }

    #[test]
    fn load_missing_file_returns_empty_settings() {
        let path = temp_home("missing").join("settings.toml");
        let settings = Settings::load(&path).unwrap();
        assert_eq!(settings, Settings::default());
    }

    #[test]
    fn load_reads_default_from_file() {
        let dir = temp_home("home");
        let settings_path = dir.join("settings.toml");
        std::fs::create_dir_all(&dir).expect("mkdir");
        std::fs::write(&settings_path, "default = \"0.0.11\"\n").expect("write");

        let loaded = Settings::load(&settings_path).expect("load");
        assert_eq!(loaded.default.as_deref(), Some("0.0.11"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn parse_default_version() {
        let settings =
            Settings::parse(Path::new("settings.toml"), "default = \"0.0.11\"\n").unwrap();
        assert_eq!(settings.default.as_deref(), Some("0.0.11"));
    }

    #[test]
    fn parse_ignores_comments_and_blank_lines() {
        let text = "\n# comment\n  \n  default = \"0.0.10\"  \n";
        let settings = Settings::parse(Path::new("settings.toml"), text).unwrap();
        assert_eq!(settings.default.as_deref(), Some("0.0.10"));
    }

    #[test]
    fn parse_ignores_unknown_key() {
        let settings =
            Settings::parse(Path::new("settings.toml"), "channel = \"stable\"\n").unwrap();
        assert_eq!(settings.default, None);
    }

    #[test]
    fn parse_rejects_duplicate_default() {
        let err = Settings::parse(
            Path::new("settings.toml"),
            "default = \"0.0.10\"\ndefault = \"0.0.11\"\n",
        )
        .unwrap_err();
        assert!(err.to_string().contains("duplicate `default`"));
    }

    #[test]
    fn parse_rejects_empty_default() {
        let err = Settings::parse(Path::new("settings.toml"), "default = \"\"\n").unwrap_err();
        assert!(err.to_string().contains("empty `default`"));
    }

    #[test]
    fn parse_rejects_malformed_line() {
        let err = Settings::parse(Path::new("settings.toml"), "default 0.0.11\n").unwrap_err();
        assert!(err.to_string().contains("malformed settings"));
    }

    #[test]
    fn save_and_load_round_trip() {
        let dir = temp_home("roundtrip");
        let path = dir.join("nested").join("settings.toml");
        let settings = Settings {
            default: Some("0.0.11".to_string()),
        };
        settings.save(&path).unwrap();
        let loaded = Settings::load(&path).unwrap();
        assert_eq!(loaded, settings);

        // Overwrite with empty settings (no default).
        let empty = Settings::default();
        empty.save(&path).unwrap();
        let loaded_empty = Settings::load(&path).unwrap();
        assert_eq!(loaded_empty, empty);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn save_writes_expected_format() {
        let dir = temp_home("format");
        let path = dir.join("settings.toml");
        let settings = Settings {
            default: Some("0.0.11".to_string()),
        };
        settings.save(&path).unwrap();
        let text = fs::read_to_string(&path).unwrap();
        assert_eq!(text, "default = \"0.0.11\"\n");
        let _ = fs::remove_dir_all(&dir);
    }
}
