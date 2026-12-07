//! Minimal, defensive parser for Valve's text KeyValues ("VDF") format, as used by
//! `libraryfolders.vdf`, `loginusers.vdf`, `registry.vdf`, `localconfig.vdf` and `appmanifest_*.acf`.
//!
//! Supports quoted and unquoted tokens, `\\ \" \n \t` escapes, `//` comments, nested objects and
//! trailing `[$CONDITION]` markers (ignored). Keys are matched case-insensitively, as Steam does.
//! Nesting depth is bounded so a hostile file cannot overflow the stack.

use std::fmt;
use std::path::Path;

/// Maximum object nesting depth accepted.
pub const MAX_DEPTH: usize = 64;
/// Maximum file size read by [`Vdf::read_file`] (localconfig.vdf can be several MiB).
pub const MAX_FILE_SIZE: u64 = 64 * 1024 * 1024;

/// A VDF value: a string or an ordered list of key/value pairs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Vdf {
    /// String leaf.
    Str(String),
    /// Object; duplicate keys are kept in file order.
    Obj(Vec<(String, Vdf)>),
}

/// Parse failure with 1-based line number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VdfError {
    /// Line where the problem was found.
    pub line: usize,
    /// What went wrong.
    pub message: String,
}

impl fmt::Display for VdfError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "VDF line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for VdfError {}

impl Vdf {
    /// Parse a whole document. The root is an object of the top-level pairs.
    pub fn parse(text: &str) -> Result<Vdf, VdfError> {
        let mut p = Parser {
            chars: text.char_indices().peekable(),
            text,
            line: 1,
        };
        let pairs = p.pairs(0, false)?;
        Ok(Vdf::Obj(pairs))
    }

    /// Read and parse a file (bounded size, lossy UTF-8).
    pub fn read_file(path: &Path) -> std::io::Result<Vdf> {
        let meta = std::fs::metadata(path)?;
        if meta.len() > MAX_FILE_SIZE {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "VDF file too large",
            ));
        }
        let bytes = std::fs::read(path)?;
        let text = String::from_utf8_lossy(&bytes);
        let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
        Vdf::parse(text).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
    }

    /// First child with this key (case-insensitive).
    pub fn get(&self, key: &str) -> Option<&Vdf> {
        match self {
            Vdf::Obj(pairs) => pairs
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(key))
                .map(|(_, v)| v),
            Vdf::Str(_) => None,
        }
    }

    /// Follow a path of keys.
    pub fn at(&self, path: &[&str]) -> Option<&Vdf> {
        path.iter().try_fold(self, |node, key| node.get(key))
    }

    /// String value at a path of keys.
    pub fn str_at(&self, path: &[&str]) -> Option<&str> {
        self.at(path).and_then(Vdf::as_str)
    }

    /// The string, if this is a leaf.
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Vdf::Str(s) => Some(s),
            Vdf::Obj(_) => None,
        }
    }

    /// Child pairs, empty for a leaf.
    pub fn entries(&self) -> &[(String, Vdf)] {
        match self {
            Vdf::Obj(pairs) => pairs,
            Vdf::Str(_) => &[],
        }
    }
}

struct Parser<'a> {
    chars: std::iter::Peekable<std::str::CharIndices<'a>>,
    text: &'a str,
    line: usize,
}

enum Tok {
    Str(String),
    Open,
    Close,
}

impl Parser<'_> {
    fn err<T>(&self, message: impl Into<String>) -> Result<T, VdfError> {
        Err(VdfError {
            line: self.line,
            message: message.into(),
        })
    }

    fn bump(&mut self) -> Option<char> {
        let c = self.chars.next().map(|(_, c)| c);
        if c == Some('\n') {
            self.line += 1;
        }
        c
    }

    fn skip_trivia(&mut self) {
        while let Some(&(i, c)) = self.chars.peek() {
            if c.is_whitespace() {
                self.bump();
            } else if self.text[i..].starts_with("//") {
                while let Some(&(_, c)) = self.chars.peek() {
                    if c == '\n' {
                        break;
                    }
                    self.bump();
                }
            } else {
                break;
            }
        }
    }

    /// Next token, skipping `[$CONDITION]` markers.
    fn token(&mut self) -> Result<Option<Tok>, VdfError> {
        loop {
            self.skip_trivia();
            let Some(&(_, c)) = self.chars.peek() else {
                return Ok(None);
            };
            match c {
                '{' => {
                    self.bump();
                    return Ok(Some(Tok::Open));
                }
                '}' => {
                    self.bump();
                    return Ok(Some(Tok::Close));
                }
                '"' => {
                    self.bump();
                    return self.quoted().map(|s| Some(Tok::Str(s)));
                }
                '[' => {
                    while let Some(c) = self.bump() {
                        if c == ']' {
                            break;
                        }
                    }
                }
                _ => {
                    let mut s = String::new();
                    while let Some(&(_, c)) = self.chars.peek() {
                        if c.is_whitespace() || matches!(c, '{' | '}' | '"') {
                            break;
                        }
                        s.push(c);
                        self.bump();
                    }
                    return Ok(Some(Tok::Str(s)));
                }
            }
        }
    }

    fn quoted(&mut self) -> Result<String, VdfError> {
        let mut s = String::new();
        loop {
            match self.bump() {
                None => return self.err("unterminated string"),
                Some('"') => return Ok(s),
                Some('\\') => match self.bump() {
                    Some('\\') => s.push('\\'),
                    Some('"') => s.push('"'),
                    Some('n') => s.push('\n'),
                    Some('t') => s.push('\t'),
                    Some(other) => {
                        s.push('\\');
                        s.push(other);
                    }
                    None => return self.err("unterminated string"),
                },
                Some(c) => s.push(c),
            }
        }
    }

    fn pairs(&mut self, depth: usize, nested: bool) -> Result<Vec<(String, Vdf)>, VdfError> {
        if depth > MAX_DEPTH {
            return self.err("nesting too deep");
        }
        let mut out = Vec::new();
        loop {
            let key = match self.token()? {
                None if nested => return self.err("missing closing brace"),
                None => return Ok(out),
                Some(Tok::Close) if nested => return Ok(out),
                Some(Tok::Close) => return self.err("unexpected closing brace"),
                Some(Tok::Open) => return self.err("expected key, found opening brace"),
                Some(Tok::Str(k)) => k,
            };
            let value = match self.token()? {
                Some(Tok::Str(v)) => Vdf::Str(v),
                Some(Tok::Open) => Vdf::Obj(self.pairs(depth + 1, true)?),
                Some(Tok::Close) | None => {
                    return self.err(format!("missing value for key {key:?}"));
                }
            };
            out.push((key, value));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_libraryfolders_new_format() {
        let v = Vdf::parse(
            r#""libraryfolders"
{
	"0"
	{
		"path"		"C:\\Program Files (x86)\\Steam"
		"apps"
		{
			"228980"		"123"
		}
	}
	"1" { "path" "D:\\SteamLibrary" }
}"#,
        )
        .unwrap();
        assert_eq!(
            v.str_at(&["libraryfolders", "0", "path"]),
            Some(r"C:\Program Files (x86)\Steam")
        );
        assert_eq!(
            v.str_at(&["LibraryFolders", "1", "PATH"]),
            Some(r"D:\SteamLibrary")
        );
        assert_eq!(
            v.at(&["libraryfolders", "0", "apps"])
                .unwrap()
                .entries()
                .len(),
            1
        );
    }

    #[test]
    fn comments_conditions_unquoted_and_escapes() {
        let v = Vdf::parse(
            "// header\n\"a\" { key value [$WIN32]\n \"q\" \"say \\\"hi\\\"\\n\" // trailing\n \"odd\" \"\\x\" }",
        )
        .unwrap();
        assert_eq!(v.str_at(&["a", "key"]), Some("value"));
        assert_eq!(v.str_at(&["a", "q"]), Some("say \"hi\"\n"));
        assert_eq!(v.str_at(&["a", "odd"]), Some("\\x"));
    }

    #[test]
    fn duplicate_keys_keep_first_for_get() {
        let v = Vdf::parse(r#""r" { "k" "1" "k" "2" }"#).unwrap();
        assert_eq!(v.str_at(&["r", "k"]), Some("1"));
        assert_eq!(v.get("r").unwrap().entries().len(), 2);
    }

    #[test]
    fn rejects_malformed() {
        for bad in [
            r#""a" {"#,
            r#""a" "#,
            r#""a" { "b" }"#,
            "}",
            r#""a" "unterminated"#,
        ] {
            assert!(Vdf::parse(bad).is_err(), "{bad:?} should fail");
        }
        let e = Vdf::parse("\"a\"\n{\n\"b\"\n}").unwrap_err();
        assert_eq!(e.line, 4);
    }

    #[test]
    fn depth_is_bounded() {
        let deep = "\"k\" {".repeat(MAX_DEPTH + 5) + &"}".repeat(MAX_DEPTH + 5);
        assert!(Vdf::parse(&deep).unwrap_err().message.contains("deep"));
        let ok = "\"k\" {".repeat(10) + &"}".repeat(10);
        assert!(Vdf::parse(&ok).is_ok());
    }

    #[test]
    fn empty_document() {
        assert_eq!(Vdf::parse("  // nothing\n").unwrap(), Vdf::Obj(vec![]));
    }
}
