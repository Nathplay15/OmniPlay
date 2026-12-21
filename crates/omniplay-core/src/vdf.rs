//! Minimal parser for Valve KeyValues (VDF/ACF) text files, enough to
//! read Steam's `libraryfolders.vdf` and `appmanifest_*.acf` files.
//!
//! Format: quoted keys and values, nested blocks in braces. Comments
//! start with `//`. This is a small hand-written parser on purpose: the
//! core stays dependency-light.

use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Str(String),
    Map(BTreeMap<String, Value>),
}

impl Value {
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::Str(s) => Some(s),
            Value::Map(_) => None,
        }
    }

    pub fn get(&self, key: &str) -> Option<&Value> {
        match self {
            Value::Map(map) => map
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(key))
                .map(|(_, v)| v),
            Value::Str(_) => None,
        }
    }

    pub fn as_map(&self) -> Option<&BTreeMap<String, Value>> {
        match self {
            Value::Map(map) => Some(map),
            Value::Str(_) => None,
        }
    }
}

struct Parser<'a> {
    chars: std::iter::Peekable<std::str::Chars<'a>>,
}

impl<'a> Parser<'a> {
    fn skip_ws_and_comments(&mut self) {
        loop {
            match self.chars.peek() {
                Some(c) if c.is_whitespace() => {
                    self.chars.next();
                }
                Some('/') => {
                    // Possible // comment; consume the line.
                    let mut clone = self.chars.clone();
                    clone.next();
                    if clone.next() == Some('/') {
                        for c in self.chars.by_ref() {
                            if c == '\n' {
                                break;
                            }
                        }
                    } else {
                        break;
                    }
                }
                _ => break,
            }
        }
    }

    fn parse_string(&mut self) -> Option<String> {
        self.skip_ws_and_comments();
        match self.chars.next()? {
            '"' => {
                let mut out = String::new();
                while let Some(c) = self.chars.next() {
                    match c {
                        '"' => return Some(out),
                        '\\' => match self.chars.next() {
                            Some('n') => out.push('\n'),
                            Some('t') => out.push('\t'),
                            Some(other) => out.push(other),
                            None => return None,
                        },
                        other => out.push(other),
                    }
                }
                None
            }
            // Unquoted token (rare in Steam files, but cheap to support).
            first => {
                let mut out = String::new();
                out.push(first);
                while let Some(&c) = self.chars.peek() {
                    if c.is_whitespace() || c == '{' || c == '}' {
                        break;
                    }
                    out.push(c);
                    self.chars.next();
                }
                Some(out)
            }
        }
    }

    fn parse_block(&mut self) -> Option<BTreeMap<String, Value>> {
        let mut map = BTreeMap::new();
        loop {
            self.skip_ws_and_comments();
            match self.chars.peek() {
                None => return Some(map),
                Some('}') => {
                    self.chars.next();
                    return Some(map);
                }
                _ => {}
            }
            let key = self.parse_string()?;
            self.skip_ws_and_comments();
            if self.chars.peek() == Some(&'{') {
                self.chars.next();
                let inner = self.parse_block()?;
                map.insert(key, Value::Map(inner));
            } else {
                let value = self.parse_string()?;
                map.insert(key, Value::Str(value));
            }
        }
    }
}

/// Parse a whole KeyValues document into its root map.
pub fn parse(input: &str) -> Option<BTreeMap<String, Value>> {
    let mut parser = Parser {
        chars: input.chars().peekable(),
    };
    parser.parse_block()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_appmanifest_shape() {
        let doc = r#"
        "AppState"
        {
            "appid"     "570"
            "name"      "Dota 2"
            "installdir" "dota 2 beta"
            // a comment
            "StateFlags" "4"
        }
        "#;
        let root = parse(doc).unwrap();
        let app = root.get("AppState").unwrap();
        assert_eq!(app.get("appid").unwrap().as_str(), Some("570"));
        assert_eq!(app.get("name").unwrap().as_str(), Some("Dota 2"));
        assert_eq!(app.get("installdir").unwrap().as_str(), Some("dota 2 beta"));
    }

    #[test]
    fn parses_library_folders_shape() {
        let doc = r#"
        "libraryfolders"
        {
            "0" { "path" "/home/user/.steam/steam" }
            "1" { "path" "/mnt/games/SteamLibrary" }
        }
        "#;
        let root = parse(doc).unwrap();
        let folders = root.get("libraryfolders").unwrap().as_map().unwrap();
        assert_eq!(folders.len(), 2);
        assert_eq!(
            folders["1"].get("path").unwrap().as_str(),
            Some("/mnt/games/SteamLibrary")
        );
    }
}
