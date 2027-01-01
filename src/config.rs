//! exe と同じフォルダの config.ini を読む。ファイルが無ければ Claude デスクトップ向けのデフォルトで動く。
//!
//! ```ini
//! vk = 0x16            ; 拾う仮想キーコード
//! scan = 0xF2          ; 拾うスキャンコード (0 なら vk だけで判定)
//! exe = %LOCALAPPDATA%\AnthropicClaude\claude.exe
//! match_dir =          ; このフォルダ配下の同名 exe のウィンドウを対象にする (省略時は exe のフォルダ)
//! debounce_ms = 400    ; この時間内の連続入力は 1 回として扱う
//! toggle = true        ; 前面のときにもう一度押したら最小化する
//! ```

use std::path::{Path, PathBuf};

pub struct Config {
    pub vk: u32,
    /// 0 なら無視
    pub scan: u32,
    pub exe: PathBuf,
    /// 小文字、末尾 `\` 付き
    pub match_dir: String,
    /// 小文字の exe ファイル名
    pub match_name: String,
    pub debounce_ms: u64,
    pub toggle: bool,
    /// 読み込み時の警告 (起動時にまとめて表示する)
    pub warnings: Vec<String>,
}

const DEFAULT_EXE: &str = r"%LOCALAPPDATA%\AnthropicClaude\claude.exe";

impl Config {
    pub fn path() -> Option<PathBuf> {
        Some(std::env::current_exe().ok()?.parent()?.join("config.ini"))
    }

    pub fn load() -> Self {
        let text = Self::path().and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default();
        Self::parse(&text)
    }

    pub fn parse(text: &str) -> Self {
        let mut vk = 0x16;
        let mut scan = 0xF2;
        let mut exe = DEFAULT_EXE.to_string();
        let mut match_dir: Option<String> = None;
        let mut debounce_ms = 400;
        let mut toggle = true;
        let mut warnings = Vec::new();

        for (i, raw) in text.trim_start_matches('\u{feff}').lines().enumerate() {
            let line = strip_comment(raw).trim();
            if line.is_empty() || line.starts_with('[') {
                continue;
            }
            let Some((key, value)) = line.split_once('=') else {
                warnings.push(format!("{} 行目: `key = value` の形になっていません", i + 1));
                continue;
            };
            let key = key.trim().to_ascii_lowercase();
            let value = unquote(value.trim());
            let mut bad = || warnings.push(format!("{} 行目: {} の値 `{}` が読めません", i + 1, key, value));
            match key.as_str() {
                "vk" => match parse_num(value) { Some(v) => vk = v, None => bad() },
                "scan" => match parse_num(value) { Some(v) => scan = v, None => bad() },
                "debounce_ms" => match parse_num(value) { Some(v) => debounce_ms = v as u64, None => bad() },
                "toggle" => match parse_bool(value) { Some(v) => toggle = v, None => bad() },
                "exe" if !value.is_empty() => exe = value.to_string(),
                "match_dir" if !value.is_empty() => match_dir = Some(value.to_string()),
                "exe" | "match_dir" => {}
                _ => warnings.push(format!("{} 行目: 知らないキー `{}`", i + 1, key)),
            }
        }

        let exe = PathBuf::from(expand_env(&exe));
        let match_name = exe.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
        let dir = match match_dir {
            Some(d) => PathBuf::from(expand_env(&d)),
            None => exe.parent().map(Path::to_path_buf).unwrap_or_default(),
        };
        let mut match_dir = dir.to_string_lossy().to_lowercase();
        if !match_dir.ends_with('\\') {
            match_dir.push('\\');
        }

        Config { vk, scan, exe, match_dir, match_name, debounce_ms, toggle, warnings }
    }

    /// プロセスのフルパスが対象アプリのものか
    pub fn matches(&self, process_path: &str) -> bool {
        let p = process_path.to_lowercase();
        p.starts_with(&self.match_dir) && p.rsplit('\\').next() == Some(self.match_name.as_str())
    }
}

fn strip_comment(s: &str) -> &str {
    let cut = s.find([';', '#']).unwrap_or(s.len());
    &s[..cut]
}

fn unquote(s: &str) -> &str {
    s.strip_prefix('"').and_then(|s| s.strip_suffix('"')).unwrap_or(s)
}

fn parse_num(s: &str) -> Option<u32> {
    match s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        Some(hex) => u32::from_str_radix(hex, 16).ok(),
        None => s.parse().ok(),
    }
}

fn parse_bool(s: &str) -> Option<bool> {
    match s.to_ascii_lowercase().as_str() {
        "true" | "yes" | "on" | "1" => Some(true),
        "false" | "no" | "off" | "0" => Some(false),
        _ => None,
    }
}

/// `%VAR%` を環境変数で置き換える。未定義ならそのまま残す
fn expand_env(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        match after.find('%') {
            Some(end) => {
                let name = &after[..end];
                match std::env::var(name) {
                    Ok(v) if !name.is_empty() => out.push_str(&v),
                    _ => {
                        out.push('%');
                        out.push_str(name);
                        out.push('%');
                    }
                }
                rest = &after[end + 1..];
            }
            None => {
                out.push_str(&rest[start..]);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_target_claude() {
        let c = Config::parse("");
        assert_eq!((c.vk, c.scan, c.debounce_ms, c.toggle), (0x16, 0xF2, 400, true));
        assert!(c.warnings.is_empty());
        let local = std::env::var("LOCALAPPDATA").unwrap();
        assert!(c.matches(&format!(r"{local}\AnthropicClaude\app-1.2.3\claude.exe")));
        assert!(!c.matches(&format!(r"{local}\AnthropicClaude\app-1.2.3\Update.exe")));
        assert!(!c.matches(r"C:\Program Files\Other\claude.exe"));
    }

    #[test]
    fn parses_values_and_comments() {
        let c = Config::parse(
            "\u{feff}[main]\nvk = 0x7B ; F12\nscan=0\n# comment\nexe = \"C:\\Apps\\Foo\\foo.exe\"\ndebounce_ms=250\ntoggle = off\n",
        );
        assert_eq!((c.vk, c.scan, c.debounce_ms, c.toggle), (0x7B, 0, 250, false));
        assert!(c.matches(r"C:\APPS\foo\FOO.EXE"));
        assert!(c.warnings.is_empty());
    }

    #[test]
    fn reports_bad_lines() {
        let c = Config::parse("vk = nope\nwhat = 1\njunk\n");
        assert_eq!(c.vk, 0x16);
        assert_eq!(c.warnings.len(), 3);
    }

    #[test]
    fn bad_values_keep_defaults() {
        let c = Config::parse("vk = 0xZZ\nscan = -1\ndebounce_ms = fast\ntoggle = maybe\n");
        assert_eq!((c.vk, c.scan, c.debounce_ms, c.toggle), (0x16, 0xF2, 400, true));
        assert_eq!(c.warnings.len(), 4);
    }

    #[test]
    fn empty_paths_use_defaults() {
        let c = Config::parse("exe =\nmatch_dir =\n");
        let defaults = Config::parse("");
        assert_eq!((c.exe, c.match_dir), (defaults.exe, defaults.match_dir));
        assert!(c.warnings.is_empty());
    }

    #[test]
    fn match_dir_limits_target_windows() {
        for dir in [r"D:\Apps", r"D:\Apps\"] {
            let c = Config::parse(&format!("exe = foo.exe\nmatch_dir = {dir}\n"));
            assert!(c.matches(r"d:\apps\FOO.exe"));
            assert!(c.matches(r"D:\Apps\1.2.3\foo.exe"));
            assert!(!c.matches(r"D:\Apps\bar.exe"));
            assert!(!c.matches(r"D:\Apps2\foo.exe"));
        }
    }

    #[test]
    fn expands_env() {
        std::env::set_var("XAB_TEST", "X");
        assert_eq!(expand_env("a%XAB_TEST%b%NOPE_XAB%c%"), "aXb%NOPE_XAB%c%");
    }
}
