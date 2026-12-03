// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::theme::ui_tokens::*;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    Rust,
    TypeScript,
    Python,
    Json,
    Yaml,
    Toml,
    Shell,
    HtmlXml,
    Css,
    Sql,
    Markdown,
    Go,
    CStyle,
    PlainText,
}

impl Language {
    pub fn from_filename(name: &str) -> Self {
        let lower = name.to_lowercase();
        if lower == "dockerfile" || lower == "makefile" || lower.ends_with(".env") {
            return Self::Shell;
        }
        let ext = Path::new(&lower)
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("");
        match ext {
            "rs" => Self::Rust,
            "ts" | "tsx" | "js" | "jsx" | "mjs" | "cjs" | "vue" => Self::TypeScript,
            "py" | "pyi" => Self::Python,
            "json" | "jsonc" => Self::Json,
            "yml" | "yaml" => Self::Yaml,
            "toml" => Self::Toml,
            "sh" | "bash" | "zsh" | "fish" | "conf" | "ini" | "service" => Self::Shell,
            "html" | "htm" | "xml" | "svg" => Self::HtmlXml,
            "css" | "scss" | "sass" | "less" => Self::Css,
            "sql" => Self::Sql,
            "md" | "markdown" => Self::Markdown,
            "go" => Self::Go,
            "c" | "h" | "cpp" | "cc" | "hpp" | "java" | "kt" | "cs" => Self::CStyle,
            _ => Self::PlainText,
        }
    }

    pub fn display_name(&self) -> &'static str {
        match self {
            Self::Rust => "Rust",
            Self::TypeScript => "TS/JS",
            Self::Python => "Python",
            Self::Json => "JSON",
            Self::Yaml => "YAML",
            Self::Toml => "TOML",
            Self::Shell => "Shell",
            Self::HtmlXml => "HTML/XML",
            Self::Css => "CSS",
            Self::Sql => "SQL",
            Self::Markdown => "Markdown",
            Self::Go => "Go",
            Self::CStyle => "C/C++",
            Self::PlainText => "Plain Text",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenKind {
    Plain,
    Keyword,
    String,
    Comment,
    Number,
    Type,
    Key,
    Punctuation,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    pub text: String,
    pub kind: TokenKind,
}

pub fn token_color(kind: TokenKind) -> u32 {
    match kind {
        TokenKind::Plain => TEXT_PRIMARY,
        TokenKind::Keyword => 0xc084fc,
        TokenKind::String => SUCCESS_BRIGHT,
        TokenKind::Comment => TEXT_DIM,
        TokenKind::Number => AMBER_TEXT,
        TokenKind::Type => BLUE_400,
        TokenKind::Key => 0x38bdf8,
        TokenKind::Punctuation => TEXT_MUTED,
    }
}

fn is_keyword(word: &str, lang: Language) -> bool {
    match lang {
        Language::Rust => matches!(
            word,
            "fn" | "let"
                | "mut"
                | "pub"
                | "struct"
                | "enum"
                | "impl"
                | "trait"
                | "use"
                | "mod"
                | "match"
                | "if"
                | "else"
                | "for"
                | "while"
                | "loop"
                | "return"
                | "async"
                | "await"
                | "move"
                | "self"
                | "Self"
                | "super"
                | "crate"
                | "where"
                | "type"
                | "const"
                | "static"
                | "true"
                | "false"
        ),
        Language::TypeScript => matches!(
            word,
            "function"
                | "const"
                | "let"
                | "var"
                | "if"
                | "else"
                | "for"
                | "while"
                | "return"
                | "import"
                | "export"
                | "from"
                | "async"
                | "await"
                | "type"
                | "interface"
                | "class"
                | "extends"
                | "new"
                | "try"
                | "catch"
                | "throw"
                | "true"
                | "false"
                | "null"
                | "undefined"
        ),
        Language::Python => matches!(
            word,
            "def"
                | "class"
                | "if"
                | "elif"
                | "else"
                | "for"
                | "while"
                | "return"
                | "import"
                | "from"
                | "as"
                | "with"
                | "try"
                | "except"
                | "finally"
                | "raise"
                | "async"
                | "await"
                | "pass"
                | "in"
                | "is"
                | "not"
                | "and"
                | "or"
                | "True"
                | "False"
                | "None"
        ),
        Language::Shell => matches!(
            word,
            "if" | "then"
                | "else"
                | "elif"
                | "fi"
                | "for"
                | "in"
                | "do"
                | "done"
                | "while"
                | "case"
                | "esac"
                | "function"
                | "export"
                | "local"
                | "return"
                | "exit"
                | "echo"
                | "true"
                | "false"
        ),
        Language::Go => matches!(
            word,
            "func"
                | "package"
                | "import"
                | "var"
                | "const"
                | "type"
                | "struct"
                | "interface"
                | "if"
                | "else"
                | "for"
                | "range"
                | "return"
                | "go"
                | "defer"
                | "select"
                | "switch"
                | "case"
                | "true"
                | "false"
                | "nil"
        ),
        Language::CStyle => matches!(
            word,
            "if" | "else"
                | "for"
                | "while"
                | "return"
                | "struct"
                | "class"
                | "enum"
                | "public"
                | "private"
                | "void"
                | "int"
                | "bool"
                | "char"
                | "const"
                | "static"
                | "include"
                | "true"
                | "false"
                | "null"
                | "nullptr"
        ),
        Language::Sql => matches!(
            word.to_ascii_uppercase().as_str(),
            "SELECT"
                | "FROM"
                | "WHERE"
                | "INSERT"
                | "INTO"
                | "VALUES"
                | "UPDATE"
                | "SET"
                | "DELETE"
                | "CREATE"
                | "TABLE"
                | "DROP"
                | "ALTER"
                | "JOIN"
                | "LEFT"
                | "INNER"
                | "ON"
                | "AND"
                | "OR"
                | "NOT"
                | "NULL"
                | "ORDER"
                | "BY"
                | "LIMIT"
        ),
        Language::Json | Language::Yaml | Language::Toml => {
            matches!(word, "true" | "false" | "null" | "yes" | "no")
        }
        Language::HtmlXml | Language::Css | Language::Markdown | Language::PlainText => false,
    }
}

fn line_comment_prefix(lang: Language) -> Option<&'static str> {
    match lang {
        Language::Rust | Language::TypeScript | Language::Go | Language::CStyle => Some("//"),
        Language::Python | Language::Yaml | Language::Toml | Language::Shell => Some("#"),
        Language::Sql => Some("--"),
        _ => None,
    }
}

pub fn tokenize_line(line: &str, lang: Language) -> Vec<Token> {
    if line.is_empty() {
        return Vec::new();
    }
    let chars: Vec<char> = line.chars().collect();
    let len = chars.len();
    let mut i = 0usize;
    let mut tokens = Vec::new();
    let comment_prefix = line_comment_prefix(lang);

    while i < len {
        // Line comments
        if let Some(prefix) = comment_prefix {
            let p_chars: Vec<char> = prefix.chars().collect();
            if i + p_chars.len() <= len && chars[i..(i + p_chars.len())] == p_chars[..] {
                let rest: String = chars[i..].iter().collect();
                tokens.push(Token {
                    text: rest,
                    kind: TokenKind::Comment,
                });
                break;
            }
        }

        // Quoted strings
        let ch = chars[i];
        if ch == '"' || ch == '\'' || ch == '`' {
            let quote = ch;
            let start = i;
            i += 1;
            while i < len {
                if chars[i] == '\\' && i + 1 < len {
                    i += 2;
                    continue;
                }
                if chars[i] == quote {
                    i += 1;
                    break;
                }
                i += 1;
            }
            let text: String = chars[start..i].iter().collect();
            // In JSON, `"key":` is a Key
            let mut look = i;
            while look < len && chars[look] == ' ' {
                look += 1;
            }
            let kind = if lang == Language::Json && look < len && chars[look] == ':' {
                TokenKind::Key
            } else {
                TokenKind::String
            };
            tokens.push(Token { text, kind });
            continue;
        }

        // Numbers
        if ch.is_ascii_digit() {
            let start = i;
            while i < len
                && (chars[i].is_ascii_alphanumeric() || chars[i] == '.' || chars[i] == '_')
            {
                i += 1;
            }
            tokens.push(Token {
                text: chars[start..i].iter().collect(),
                kind: TokenKind::Number,
            });
            continue;
        }

        // Identifiers / keywords / keys
        if ch.is_ascii_alphabetic() || ch == '_' {
            let start = i;
            while i < len
                && (chars[i].is_ascii_alphanumeric() || chars[i] == '_' || chars[i] == '-')
            {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();
            let mut look = i;
            while look < len && chars[look] == ' ' {
                look += 1;
            }
            let is_kv_key = matches!(lang, Language::Yaml | Language::Toml | Language::Css)
                && look < len
                && (chars[look] == ':' || chars[look] == '=');

            let kind = if is_kv_key {
                TokenKind::Key
            } else if is_keyword(&word, lang) {
                TokenKind::Keyword
            } else if word.chars().next().is_some_and(|c| c.is_ascii_uppercase())
                && matches!(
                    lang,
                    Language::Rust | Language::TypeScript | Language::Go | Language::CStyle
                )
            {
                TokenKind::Type
            } else {
                TokenKind::Plain
            };
            tokens.push(Token { text: word, kind });
            continue;
        }

        // Punctuation
        if ch.is_ascii_punctuation() {
            tokens.push(Token {
                text: ch.to_string(),
                kind: TokenKind::Punctuation,
            });
            i += 1;
            continue;
        }

        // Whitespace / Unicode text run
        let start = i;
        while i < len
            && !chars[i].is_ascii_alphanumeric()
            && !chars[i].is_ascii_punctuation()
            && chars[i] != '_'
        {
            i += 1;
        }
        tokens.push(Token {
            text: chars[start..i].iter().collect(),
            kind: TokenKind::Plain,
        });
    }

    tokens
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_languages_from_filenames() {
        assert_eq!(Language::from_filename("main.rs"), Language::Rust);
        assert_eq!(Language::from_filename("config.yaml"), Language::Yaml);
        assert_eq!(Language::from_filename("package.json"), Language::Json);
        assert_eq!(Language::from_filename("Dockerfile"), Language::Shell);
    }

    #[test]
    fn tokenizes_rust_and_json_lines() {
        let rust_tokens = tokenize_line("pub fn hello() -> String { // hi", Language::Rust);
        assert!(rust_tokens
            .iter()
            .any(|t| t.text == "pub" && t.kind == TokenKind::Keyword));
        assert!(rust_tokens
            .iter()
            .any(|t| t.text == "String" && t.kind == TokenKind::Type));
        assert!(rust_tokens
            .iter()
            .any(|t| t.text == "// hi" && t.kind == TokenKind::Comment));

        let json_tokens = tokenize_line(r#"  "port": 2221"#, Language::Json);
        assert!(json_tokens
            .iter()
            .any(|t| t.text == "\"port\"" && t.kind == TokenKind::Key));
        assert!(json_tokens
            .iter()
            .any(|t| t.text == "2221" && t.kind == TokenKind::Number));
    }
}
