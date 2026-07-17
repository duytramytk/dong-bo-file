#![allow(dead_code)]
// Khối xây dựng cho Pha 2 (Scanner/Planner). Tạm cho phép dead_code.

use crate::domain::path::NormalizedRelativePath;
use serde::{Deserialize, Serialize};

/// Quy tắc loại trừ theo cú pháp gần `.gitignore` (02-User-Flows §6).
/// Hỗ trợ: glob `*`/`**`/`?`, hậu tố thư mục `/`, và phủ định `!`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExcludeRule {
    pub pattern: String,
    #[serde(default)]
    pub enabled: bool,
}

impl ExcludeRule {
    pub fn new(pattern: impl Into<String>) -> Self {
        ExcludeRule {
            pattern: pattern.into(),
            enabled: true,
        }
    }

    /// Quy tắc mặc định của hệ thống (02-User-Flows §6).
    pub fn system_defaults() -> Vec<ExcludeRule> {
        [
            "*.tmp",
            "*.log",
            "node_modules/",
            "target/",
            ".git/",
            "**/.DS_Store",
            "Thumbs.db",
            "desktop.ini",
        ]
        .iter()
        .map(|p| ExcludeRule::new(*p))
        .collect()
    }
}

/// Bộ matcher áp dụng danh sách rule theo thứ tự; rule phủ định (`!`) ghi đè.
pub struct ExcludeMatcher {
    rules: Vec<(String, bool)>,
}

impl ExcludeMatcher {
    pub fn from_rules(rules: &[ExcludeRule]) -> Self {
        let rules = rules
            .iter()
            .filter(|r| r.enabled)
            .map(|r| {
                let p = r.pattern.trim().to_string();
                let negate = p.starts_with('!');
                (p, negate)
            })
            .collect();
        ExcludeMatcher { rules }
    }

    /// Trả về true nếu path bị loại trừ.
    pub fn is_excluded(&self, rel: &NormalizedRelativePath) -> bool {
        let path = rel.as_str();
        let mut excluded = false;
        for (raw, negate) in &self.rules {
            let pat = raw.trim_start_matches('!');
            if match_pattern(pat, path) {
                excluded = !*negate;
            }
        }
        excluded
    }
}

/// So khớp glob đơn giản với đường dẫn relative (separator `/`).
/// `**` khớp bất kỳ chuỗi (kể cả qua nhiều thư mục);
/// `*` khớp trong một segment; `?` khớp một ký tự; hậu tố `/` = chỉ thư mục.
fn match_pattern(pattern: &str, path: &str) -> bool {
    let dir_only = pattern.ends_with('/');
    let pattern = pattern.trim_end_matches('/');
    if pattern.is_empty() {
        return false;
    }
    if dir_only {
        // Quy tắc thư mục: loại cả thư mục đó và mọi thứ bên dưới.
        if path == pattern {
            return true;
        }
        return path.starts_with(&format!("{pattern}/"));
    }
    glob_match(pattern, path)
}

fn glob_match(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let t: Vec<char> = text.chars().collect();
    glob_match_rec(&p, 0, &t, 0)
}

fn glob_match_rec(p: &[char], pi: usize, t: &[char], ti: usize) -> bool {
    let mut pi = pi;
    let mut ti = ti;
    while pi < p.len() {
        match p[pi] {
            '*' if pi + 1 < p.len() && p[pi + 1] == '*' => {
                // `**`: bỏ qua dấu `*` kép và khớp mọi thứ (kể cả rỗng).
                pi += 2;
                // `**/` cũng khớp segment rỗng.
                if pi < p.len() && p[pi] == '/' {
                    pi += 1;
                }
                for skip in ti..=t.len() {
                    if glob_match_rec(p, pi, t, skip) {
                        return true;
                    }
                }
                return false;
            }
            '*' => {
                for skip in ti..=t.len() {
                    if glob_match_rec(p, pi + 1, t, skip) {
                        return true;
                    }
                }
                return false;
            }
            '?' => {
                if ti >= t.len() {
                    return false;
                }
                pi += 1;
                ti += 1;
            }
            c => {
                if ti >= t.len() || t[ti] != c {
                    return false;
                }
                pi += 1;
                ti += 1;
            }
        }
    }
    ti == t.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rel(s: &str) -> NormalizedRelativePath {
        NormalizedRelativePath::from_relative_str(s).unwrap()
    }

    #[test]
    fn excludes_by_extension() {
        let m = ExcludeMatcher::from_rules(&[ExcludeRule::new("*.tmp")]);
        assert!(m.is_excluded(&rel("a/b.tmp")));
        assert!(!m.is_excluded(&rel("a/b.txt")));
    }

    #[test]
    fn excludes_directory() {
        let m = ExcludeMatcher::from_rules(&[ExcludeRule::new("node_modules/")]);
        assert!(m.is_excluded(&rel("node_modules/x.js")));
        assert!(!m.is_excluded(&rel("node_modules.txt")));
    }

    #[test]
    fn negation_overrides() {
        let m =
            ExcludeMatcher::from_rules(&[ExcludeRule::new("*.log"), ExcludeRule::new("!keep.log")]);
        assert!(!m.is_excluded(&rel("keep.log")));
        assert!(m.is_excluded(&rel("other.log")));
    }

    #[test]
    fn double_star() {
        let m = ExcludeMatcher::from_rules(&[ExcludeRule::new("**/.DS_Store")]);
        assert!(m.is_excluded(&rel(".DS_Store")));
        assert!(m.is_excluded(&rel("a/b/.DS_Store")));
    }

    #[test]
    fn question_mark() {
        let m = ExcludeMatcher::from_rules(&[ExcludeRule::new("file?.txt")]);
        assert!(m.is_excluded(&rel("file1.txt")));
        assert!(!m.is_excluded(&rel("file12.txt")));
    }
}
