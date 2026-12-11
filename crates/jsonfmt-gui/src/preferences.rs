//! Remembered preferences (v0.3.0, ADR 0016, docs/GUI.md "Settings").
//!
//! Six preferences live in a small `settings.toml` in the per-user configuration folder:
//! theme, default indentation, sort keys, CSV formula safety, the sidebar's expanded state in
//! wide windows, and the editor split. Nothing else is ever written: no document, output,
//! clipboard text, file path, query or comparison.
//!
//! The file is a subset of TOML (`key = value` lines, `#` comments) read by hand, so no parser
//! dependency is needed. Reading is forgiving and bounded: a missing file gives the defaults,
//! an unreadable or oversized file gives the defaults with a notice, and an invalid or unknown
//! entry affects only itself. Writing goes through the core's atomic file replacement
//! (`write_output_file`: a temporary file in the same folder, flushed, then renamed), so a
//! failed save leaves the previous file intact, and a [`SaveGate`] makes sure an older save
//! can never replace a newer one, whatever order the worker threads finish in.

use std::ffi::OsString;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use jsonfmt_core::infrastructure::fs::write_output_file;
use jsonfmt_core::{CsvFormulaPolicy, DomainError, IndentStyle, IoOperation};

use crate::app::{SPLIT_MAX, SPLIT_MIN, ThemeChoice};

/// Larger files are not settings written by SyntaxDesk; they are ignored, not parsed.
pub const MAX_BYTES: u64 = 16 * 1024;

/// The format version written to the file. Readers ignore keys they do not know, so a newer
/// file still gives its known values to an older app.
const VERSION: u32 = 1;

/// The remembered preferences, with the application defaults.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Preferences {
    pub theme: ThemeChoice,
    pub indent: IndentStyle,
    pub sort_keys: bool,
    pub csv_formula: CsvFormulaPolicy,
    /// The user's choice for wide windows; narrow windows collapse the sidebar on their own
    /// without changing it.
    pub sidebar_expanded: bool,
    /// Share of the input panel, within [`SPLIT_MIN`, `SPLIT_MAX`].
    pub split: f32,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            theme: ThemeChoice::default(),
            indent: IndentStyle::default(),
            sort_keys: false,
            csv_formula: CsvFormulaPolicy::default(),
            sidebar_expanded: true,
            split: 0.5,
        }
    }
}

impl Preferences {
    /// The file contents for these preferences.
    pub fn to_toml(self) -> String {
        let indent = match self.indent {
            IndentStyle::Spaces(n) => n.to_string(),
            IndentStyle::Tab => "\"tab\"".to_string(),
        };
        format!(
            "# SyntaxDesk settings, written by the app. Only these preferences are stored.\n\
             version = {VERSION}\n\
             theme = \"{}\"\n\
             indent = {indent}\n\
             sort_keys = {}\n\
             csv_formulas = \"{}\"\n\
             sidebar = \"{}\"\n\
             split = {}\n",
            theme_name(self.theme),
            self.sort_keys,
            formula_name(self.csv_formula),
            if self.sidebar_expanded {
                "expanded"
            } else {
                "collapsed"
            },
            // Two decimals are plenty for a divider position and keep the file tidy.
            (self.split * 100.0).round() / 100.0,
        )
    }
}

fn theme_name(theme: ThemeChoice) -> &'static str {
    match theme {
        ThemeChoice::System => "system",
        ThemeChoice::Light => "light",
        ThemeChoice::Dark => "dark",
    }
}

fn formula_name(policy: CsvFormulaPolicy) -> &'static str {
    match policy {
        CsvFormulaPolicy::Escape => "escape",
        CsvFormulaPolicy::Reject => "reject",
        CsvFormulaPolicy::Off => "off",
    }
}

/// The preferences in `text` and the keys whose values were invalid (they keep their
/// defaults). Unknown keys, comments and anything after a `[table]` header are ignored; a key
/// given twice takes its last valid value.
pub fn parse(text: &str) -> (Preferences, Vec<String>) {
    let mut prefs = Preferences::default();
    let mut invalid = Vec::new();
    for line in text.trim_start_matches('\u{feff}').lines() {
        let line = line.trim();
        if line.starts_with('[') {
            break; // Keys below belong to a table, not to the settings.
        }
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        let value = value_of(value);
        let ok = match key {
            "theme" => set(&mut prefs.theme, value.and_then(theme_of)),
            "indent" => set(&mut prefs.indent, value.and_then(indent_of)),
            "sort_keys" => set(&mut prefs.sort_keys, value.and_then(bool_of)),
            "csv_formulas" => set(&mut prefs.csv_formula, value.and_then(formula_of)),
            "sidebar" => set(
                &mut prefs.sidebar_expanded,
                value.and_then(|v| match v {
                    Value::Str("expanded") => Some(true),
                    Value::Str("collapsed") => Some(false),
                    _ => None,
                }),
            ),
            "split" => set(&mut prefs.split, value.and_then(split_of)),
            _ => true, // `version` and keys of newer versions.
        };
        if !ok && !invalid.iter().any(|k| k == key) {
            invalid.push(key.to_string());
        }
    }
    (prefs, invalid)
}

fn set<T>(slot: &mut T, value: Option<T>) -> bool {
    value.map(|v| *slot = v).is_some()
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Value<'a> {
    Str(&'a str),
    Bare(&'a str),
}

/// A basic string (`"…"`, no escapes) or a bare value, without a trailing `# comment`.
fn value_of(raw: &str) -> Option<Value<'_>> {
    let raw = raw.trim();
    if let Some(rest) = raw.strip_prefix('"') {
        let end = rest.find('"')?;
        let after = rest[end + 1..].trim();
        if !(after.is_empty() || after.starts_with('#')) || rest[..end].contains('\\') {
            return None;
        }
        Some(Value::Str(&rest[..end]))
    } else {
        let bare = raw.split('#').next().unwrap_or("").trim();
        (!bare.is_empty()).then_some(Value::Bare(bare))
    }
}

fn theme_of(v: Value<'_>) -> Option<ThemeChoice> {
    match v {
        Value::Str("system") => Some(ThemeChoice::System),
        Value::Str("light") => Some(ThemeChoice::Light),
        Value::Str("dark") => Some(ThemeChoice::Dark),
        _ => None,
    }
}

/// 1–16 spaces (validated by the core, like `--indent`) or `"tab"`.
fn indent_of(v: Value<'_>) -> Option<IndentStyle> {
    match v {
        Value::Str("tab") => Some(IndentStyle::Tab),
        Value::Bare(n) => IndentStyle::spaces(n.parse().ok()?).ok(),
        Value::Str(_) => None,
    }
}

fn bool_of(v: Value<'_>) -> Option<bool> {
    match v {
        Value::Bare("true") => Some(true),
        Value::Bare("false") => Some(false),
        _ => None,
    }
}

fn formula_of(v: Value<'_>) -> Option<CsvFormulaPolicy> {
    match v {
        Value::Str("escape") => Some(CsvFormulaPolicy::Escape),
        Value::Str("reject") => Some(CsvFormulaPolicy::Reject),
        Value::Str("off") => Some(CsvFormulaPolicy::Off),
        _ => None,
    }
}

fn split_of(v: Value<'_>) -> Option<f32> {
    let Value::Bare(s) = v else { return None };
    let split: f32 = s.parse().ok()?;
    (split.is_finite() && (SPLIT_MIN..=SPLIT_MAX).contains(&split)).then_some(split)
}

/// The result of reading the settings file at start-up.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Loaded {
    pub prefs: Preferences,
    /// Shown in the status bar when the file could not be used completely.
    pub notice: Option<String>,
}

/// Reads at most [`MAX_BYTES`] + 1 bytes from `path`. Runs once before the first frame, so
/// the window opens in the remembered theme without a flash of the default one.
pub fn load(path: &Path) -> Loaded {
    let unusable = |why: String| Loaded {
        prefs: Preferences::default(),
        notice: Some(format!(
            "Settings were not loaded ({why}); using the defaults."
        )),
    };
    let mut bytes = Vec::new();
    let read = std::fs::File::open(path)
        .and_then(|f| f.take(MAX_BYTES + 1).read_to_end(&mut bytes).map(|_| ()));
    match read {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Loaded::default(),
        Err(e) => unusable(format!("{}: {e}", path.display())),
        Ok(()) if bytes.len() as u64 > MAX_BYTES => {
            unusable(format!("{} is larger than 16 KiB", path.display()))
        }
        Ok(()) => {
            // Invalid UTF-8 spoils only the line it is on.
            let (prefs, invalid) = parse(&String::from_utf8_lossy(&bytes));
            Loaded {
                prefs,
                notice: (!invalid.is_empty()).then(|| {
                    format!(
                        "Some settings were invalid and use their defaults: {}.",
                        invalid.join(", ")
                    )
                }),
            }
        }
    }
}

/// Serializes saves of one settings file: a save of an older generation that arrives after a
/// newer one has been written is skipped.
#[derive(Debug, Clone, Default)]
pub struct SaveGate(Arc<Mutex<u64>>);

/// Two gates are equal when they guard the same file (they share their state).
impl PartialEq for SaveGate {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl SaveGate {
    /// Writes `contents` to `path` (creating its folder) unless a save of the same or a later
    /// `generation` has already been written. Returns whether this save was written.
    ///
    /// # Errors
    /// The folder cannot be created or the file cannot be replaced; the previous file is then
    /// unchanged.
    pub fn save(&self, path: &Path, generation: u64, contents: &str) -> Result<bool, DomainError> {
        let mut written = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if generation <= *written {
            return Ok(false);
        }
        if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
            std::fs::create_dir_all(dir)
                .map_err(|e| DomainError::io(IoOperation::Write, Some(dir.to_path_buf()), &e))?;
        }
        write_output_file(path, contents.as_bytes(), true)?;
        *written = generation;
        Ok(true)
    }
}

/// The operating systems with a settings location (tested on every platform).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    Windows,
    MacOs,
    Linux,
}

impl Platform {
    pub const CURRENT: Self = if cfg!(windows) {
        Self::Windows
    } else if cfg!(target_os = "macos") {
        Self::MacOs
    } else {
        Self::Linux
    };
}

/// Where the settings file lives, or `None` (nothing is remembered) when the environment does
/// not name an absolute per-user folder. Debug builds accept `SYNTAXDESK_SETTINGS` as the file
/// path, so tests and manual checks never touch the real profile.
pub fn location() -> Option<PathBuf> {
    #[cfg(debug_assertions)]
    if let Some(path) = std::env::var_os("SYNTAXDESK_SETTINGS") {
        return Some(PathBuf::from(path));
    }
    location_for(Platform::CURRENT, |key| std::env::var_os(key))
}

/// The settings path on `os`, given its environment.
///
/// * Windows: `%APPDATA%\SyntaxDesk\settings.toml`
/// * macOS: `~/Library/Application Support/SyntaxDesk/settings.toml`
/// * Linux and others: `$XDG_CONFIG_HOME/syntaxdesk/settings.toml`, or
///   `~/.config/syntaxdesk/settings.toml` when `XDG_CONFIG_HOME` is unset or relative.
pub fn location_for(os: Platform, env: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    // Checked by the rules of `os`, not of the build host, so every platform is testable.
    let absolute = |key: &str| {
        env(key).map(PathBuf::from).filter(|p| match os {
            Platform::Windows => is_windows_absolute(p),
            Platform::MacOs | Platform::Linux => p.to_string_lossy().starts_with('/'),
        })
    };
    let dir = match os {
        Platform::Windows => absolute("APPDATA")?.join("SyntaxDesk"),
        Platform::MacOs => absolute("HOME")?.join("Library/Application Support/SyntaxDesk"),
        Platform::Linux => absolute("XDG_CONFIG_HOME")
            .or_else(|| absolute("HOME").map(|h| h.join(".config")))?
            .join("syntaxdesk"),
    };
    Some(dir.join("settings.toml"))
}

/// `C:\…` or `\\server\…`, checked textually so the Windows rule is testable everywhere.
fn is_windows_absolute(p: &Path) -> bool {
    let s = p.to_string_lossy();
    let b = s.as_bytes();
    (b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && matches!(b[2], b'\\' | b'/'))
        || s.starts_with("\\\\")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all_values() -> Preferences {
        Preferences {
            theme: ThemeChoice::Light,
            indent: IndentStyle::Spaces(13),
            sort_keys: true,
            csv_formula: CsvFormulaPolicy::Off,
            sidebar_expanded: false,
            split: 0.62,
        }
    }

    #[test]
    fn written_files_read_back_identically() {
        let mut prefs = all_values();
        assert_eq!(parse(&prefs.to_toml()), (prefs, vec![]));
        for indent in (1..=IndentStyle::MAX_SPACES)
            .map(IndentStyle::Spaces)
            .chain([IndentStyle::Tab])
        {
            for theme in ThemeChoice::ALL {
                for csv_formula in CsvFormulaPolicy::ALL {
                    prefs = Preferences {
                        indent,
                        theme,
                        csv_formula,
                        ..prefs
                    };
                    assert_eq!(parse(&prefs.to_toml()).0, prefs);
                }
            }
        }
        assert_eq!(parse("").0, Preferences::default());
    }

    #[test]
    fn the_file_format_is_documented_toml() {
        assert_eq!(
            all_values().to_toml(),
            "# SyntaxDesk settings, written by the app. Only these preferences are stored.\n\
             version = 1\n\
             theme = \"light\"\n\
             indent = 13\n\
             sort_keys = true\n\
             csv_formulas = \"off\"\n\
             sidebar = \"collapsed\"\n\
             split = 0.62\n"
        );
        assert!(Preferences::default().to_toml().contains("indent = 2\n"));
        assert!(
            Preferences {
                indent: IndentStyle::Tab,
                ..Preferences::default()
            }
            .to_toml()
            .contains("indent = \"tab\"\n")
        );
    }

    #[test]
    fn invalid_values_keep_their_defaults_and_are_reported() {
        let (prefs, invalid) = parse(
            "theme = \"purple\"\nindent = 0\nsort_keys = yes\ncsv_formulas = escape\n\
             sidebar = \"hidden\"\nsplit = 0.9\n",
        );
        assert_eq!(prefs, Preferences::default());
        assert_eq!(
            invalid,
            [
                "theme",
                "indent",
                "sort_keys",
                "csv_formulas",
                "sidebar",
                "split"
            ]
        );
        for bad in ["17", "-1", "2.5", "\"2\"", "\"Tab\"", "", "99999999999"] {
            let (p, invalid) = parse(&format!("indent = {bad}"));
            assert_eq!(p.indent, IndentStyle::Spaces(2), "{bad}");
            assert_eq!(invalid, ["indent"], "{bad}");
        }
        for bad in ["NaN", "inf", "0.2", "0.8", "half"] {
            assert_eq!(parse(&format!("split = {bad}")).0.split, 0.5, "{bad}");
        }
    }

    #[test]
    fn partially_corrupted_files_keep_every_valid_line() {
        let text = "\u{feff}# comment\n\
                    theme = \"dark\"   # trailing comment\n\
                    garbage line without equals\n\
                    indent = \"tab\n\
                    \u{fffd}\u{fffd} = \"x\"\n\
                    sort_keys = true\n\
                    future_option = 42\n\
                    version = 99\n\
                    theme = \"light\"\n\
                    [table]\n\
                    split = 0.3\n";
        let (prefs, invalid) = parse(text);
        assert_eq!(prefs.theme, ThemeChoice::Light, "the last valid value wins");
        assert!(prefs.sort_keys);
        assert_eq!(prefs.indent, IndentStyle::Spaces(2));
        assert_eq!(prefs.split, 0.5, "keys inside a table are not settings");
        assert_eq!(invalid, ["indent"]);
    }

    #[test]
    fn load_handles_missing_oversized_unreadable_and_non_utf8_files() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        assert_eq!(load(&path), Loaded::default(), "missing: silent defaults");

        std::fs::write(&path, "theme = \"dark\"\n".repeat(2000)).unwrap();
        let big = load(&path);
        assert_eq!(big.prefs, Preferences::default());
        assert!(big.notice.unwrap().contains("larger than 16 KiB"));

        let mut bytes = b"theme = \"dark\"\nindent = 4\xff\xfe\nsort_keys = true\n".to_vec();
        bytes.extend_from_slice(b"split = 0.4\n");
        std::fs::write(&path, bytes).unwrap();
        let mixed = load(&path);
        assert_eq!(mixed.prefs.theme, ThemeChoice::Dark);
        assert!(mixed.prefs.sort_keys);
        assert_eq!(mixed.prefs.split, 0.4);
        assert_eq!(mixed.prefs.indent, IndentStyle::Spaces(2));
        assert!(mixed.notice.unwrap().contains("indent"));

        // A folder where the file should be cannot be read.
        let folder = dir.path().join("folder.toml");
        std::fs::create_dir(&folder).unwrap();
        let unreadable = load(&folder);
        assert_eq!(unreadable.prefs, Preferences::default());
        assert!(
            unreadable
                .notice
                .unwrap()
                .starts_with("Settings were not loaded")
        );
    }

    #[test]
    fn saves_replace_the_file_and_never_go_back_to_an_older_generation() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir
            .path()
            .join("nested")
            .join("SyntaxDesk")
            .join("settings.toml");
        let gate = SaveGate::default();
        let dark = Preferences {
            theme: ThemeChoice::Dark,
            ..Preferences::default()
        };
        assert!(
            gate.save(&path, 2, &dark.to_toml()).unwrap(),
            "creates the folders"
        );
        assert_eq!(load(&path).prefs, dark);
        // A slower save of an older state finishes later: skipped.
        assert!(
            !gate
                .save(&path, 1, &Preferences::default().to_toml())
                .unwrap()
        );
        assert!(
            !gate
                .save(&path, 2, &Preferences::default().to_toml())
                .unwrap()
        );
        assert_eq!(load(&path).prefs, dark);
        assert!(gate.save(&path, 3, &all_values().to_toml()).unwrap());
        assert_eq!(load(&path).prefs, all_values());
        // No temporary files are left behind.
        let names: Vec<_> = std::fs::read_dir(path.parent().unwrap())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(names, [OsString::from("settings.toml")]);
    }

    #[test]
    fn a_failed_save_keeps_the_previous_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        let gate = SaveGate::default();
        gate.save(&path, 1, &all_values().to_toml()).unwrap();
        // The folder of a second file is a regular file: the save fails.
        let blocked = path.join("settings.toml");
        assert!(gate.save(&blocked, 2, "theme = \"dark\"\n").is_err());
        assert_eq!(load(&path).prefs, all_values());
        // A failed save does not block later ones.
        assert!(
            gate.save(&path, 3, &Preferences::default().to_toml())
                .unwrap()
        );
    }

    #[test]
    fn concurrent_saves_end_with_the_newest_generation() {
        let dir = tempfile::tempdir().unwrap();
        let path = Arc::new(dir.path().join("settings.toml"));
        let gate = SaveGate::default();
        let threads: Vec<_> = (1..=16u8)
            .map(|n| {
                let (gate, path) = (gate.clone(), Arc::clone(&path));
                std::thread::spawn(move || {
                    let prefs = Preferences {
                        indent: IndentStyle::Spaces(n),
                        ..Preferences::default()
                    };
                    gate.save(&path, u64::from(n), &prefs.to_toml()).unwrap();
                })
            })
            .collect();
        for t in threads {
            t.join().unwrap();
        }
        assert_eq!(load(&path).prefs.indent, IndentStyle::Spaces(16));
    }

    #[test]
    fn locations_on_every_platform() {
        let env = |pairs: &'static [(&'static str, &'static str)]| {
            move |key: &str| {
                pairs
                    .iter()
                    .find(|(k, _)| *k == key)
                    .map(|(_, v)| OsString::from(v))
            }
        };
        assert_eq!(
            location_for(
                Platform::Windows,
                env(&[("APPDATA", r"C:\Users\u\AppData\Roaming")])
            ),
            Some(
                PathBuf::from(r"C:\Users\u\AppData\Roaming")
                    .join("SyntaxDesk")
                    .join("settings.toml")
            )
        );
        assert_eq!(location_for(Platform::Windows, env(&[])), None);
        assert_eq!(
            location_for(Platform::Windows, env(&[("APPDATA", "relative")])),
            None
        );
        assert_eq!(
            location_for(Platform::MacOs, env(&[("HOME", "/Users/u")])),
            Some(PathBuf::from(
                "/Users/u/Library/Application Support/SyntaxDesk/settings.toml"
            ))
        );
        assert_eq!(
            location_for(
                Platform::Linux,
                env(&[("HOME", "/home/u"), ("XDG_CONFIG_HOME", "/cfg")])
            ),
            Some(PathBuf::from("/cfg/syntaxdesk/settings.toml"))
        );
        // XDG requires an absolute path; otherwise the documented fallback.
        for xdg in [
            &[("HOME", "/home/u")][..],
            &[("HOME", "/home/u"), ("XDG_CONFIG_HOME", "rel")],
        ] {
            let pairs: &'static [(&'static str, &'static str)] = xdg;
            assert_eq!(
                location_for(Platform::Linux, env(pairs)),
                Some(PathBuf::from("/home/u/.config/syntaxdesk/settings.toml"))
            );
        }
        assert_eq!(location_for(Platform::Linux, env(&[])), None);
    }
}
