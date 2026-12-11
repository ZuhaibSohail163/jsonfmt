//! Highlighting tokenizers against the real conversion output (v0.3.0): every golden XML,
//! YAML and TypeScript file is classified line by line, with ranges on char boundaries, in
//! order, and with the constructs the converters write recognized. Also every prefix of
//! every line (a preview can end anywhere) is safe.
#![allow(clippy::unwrap_used, clippy::expect_used)] // test code

mod common;

use common::*;
use jsonfmt_core::domain::{
    Token, TokenKind, tokenize_typescript_line, tokenize_xml_line, tokenize_yaml_line,
};

fn goldens(extension: &str) -> Vec<(String, String)> {
    let mut files: Vec<(String, String)> = std::fs::read_dir(fixtures_dir().join("expected"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == extension))
        .map(|p| {
            let name = p.file_name().unwrap().to_string_lossy().into_owned();
            (name, std::fs::read_to_string(&p).unwrap())
        })
        .collect();
    files.sort();
    assert!(!files.is_empty(), "no .{extension} goldens");
    files
}

/// Ranges are non-empty, ordered, non-overlapping and on char boundaries.
fn check(line: &str, tokens: &[Token]) {
    let mut last = 0;
    for t in tokens {
        assert!(
            t.range.start >= last && t.range.start < t.range.end,
            "{line:?}: {t:?}"
        );
        assert!(t.range.end <= line.len(), "{line:?}: {t:?}");
        assert!(line.is_char_boundary(t.range.start) && line.is_char_boundary(t.range.end));
        last = t.range.end;
    }
}

fn has(tokens: &[Token], kind: TokenKind) -> bool {
    tokens.iter().any(|t| t.kind == kind)
}

fn every_prefix(line: &str, tokenize: fn(&str) -> Vec<Token>) {
    for (cut, _) in line.char_indices() {
        check(&line[..cut], &tokenize(&line[..cut]));
    }
}

#[test]
fn xml_goldens() {
    for (name, text) in goldens("xml") {
        for line in text.lines() {
            let tokens = tokenize_xml_line(line);
            check(line, &tokens);
            if line.trim_start().starts_with('<') {
                assert!(has(&tokens, TokenKind::Tag), "{name}: {line:?}");
            }
            every_prefix(line, tokenize_xml_line);
        }
    }
}

#[test]
fn yaml_goldens() {
    for (name, text) in goldens("yaml") {
        for line in text.lines() {
            let tokens = tokenize_yaml_line(line);
            check(line, &tokens);
            // The converter quotes every key: a line with `": ` or ending in `":` has one.
            if line.contains("\": ") || line.ends_with("\":") {
                assert!(has(&tokens, TokenKind::Key), "{name}: {line:?}");
            }
            assert!(!has(&tokens, TokenKind::Comment), "{name}: {line:?}");
            every_prefix(line, tokenize_yaml_line);
        }
    }
}

#[test]
fn typescript_goldens() {
    for (name, text) in goldens("ts") {
        for line in text.lines() {
            let tokens = tokenize_typescript_line(line);
            check(line, &tokens);
            let trimmed = line.trim_start();
            if trimmed.starts_with("export") {
                assert!(has(&tokens, TokenKind::Keyword), "{name}: {line:?}");
                assert!(has(&tokens, TokenKind::Type), "{name}: {line:?}");
            } else if trimmed.starts_with("//") {
                assert_eq!(tokens.len(), 1, "{name}: {line:?}");
                assert_eq!(tokens[0].kind, TokenKind::Comment);
            } else if trimmed.ends_with(';') && trimmed.contains(':') {
                assert_eq!(tokens[0].kind, TokenKind::Key, "{name}: {line:?}");
            }
            every_prefix(line, tokenize_typescript_line);
        }
    }
}
