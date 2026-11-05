//! Finds the string literals in a Rust file, with their exact byte ranges.
//!
//! This uses Rust's real lexer rules (`proc_macro2`) rather than a text search, so identifiers,
//! comments and paths are never touched, and strings inside macro calls (`format!`, `println!`,
//! `json!`) are still seen. Doc comments are excluded: the lexer turns them into `#[doc]` literals
//! whose span is the comment itself, so they fail the opening-quote test below.

use std::ops::Range;

use proc_macro2::{TokenStream, TokenTree};

const BOM: &str = "\u{feff}";

/// The byte range of every string literal in `src`, quotes included, in file order.
pub fn string_literals(src: &str) -> Result<Vec<Range<usize>>, String> {
    let (skip, body) = match src.strip_prefix(BOM) {
        Some(rest) => (BOM.len(), rest),
        None => (0, src),
    };
    let stream: TokenStream = body.parse().map_err(|e| format!("can't lex: {e}"))?;
    let mut found = Vec::new();
    walk(stream, body, &mut found);
    found.sort_by_key(|r: &Range<usize>| r.start);
    Ok(found.into_iter().map(|r| r.start + skip..r.end + skip).collect())
}

fn walk(stream: TokenStream, src: &str, found: &mut Vec<Range<usize>>) {
    for token in stream {
        match token {
            TokenTree::Group(group) => walk(group.stream(), src, found),
            TokenTree::Literal(literal) => {
                let range = literal.span().byte_range();
                if src.get(range.clone()).is_some_and(opens_a_string) {
                    found.push(range);
                }
            }
            TokenTree::Ident(_) | TokenTree::Punct(_) => {}
        }
    }
}

/// Whether this token text is a string, byte string or C string, raw or not.
fn opens_a_string(text: &str) -> bool {
    let rest = text.strip_prefix(['b', 'c']).unwrap_or(text);
    let rest = rest.strip_prefix('r').map_or(rest, |raw| raw.trim_start_matches('#'));
    rest.starts_with('"')
}

/// The text inside a literal's quotes, for a whole-literal comparison.
pub fn inner(literal: &str) -> &str {
    let rest = literal.strip_prefix(['b', 'c']).unwrap_or(literal);
    let rest = match rest.strip_prefix('r') {
        Some(raw) => raw.trim_matches('#'),
        None => rest,
    };
    rest.strip_prefix('"').and_then(|r| r.strip_suffix('"')).unwrap_or(rest)
}

/// Line number (from 1) of a byte offset.
pub fn line_of(src: &str, offset: usize) -> usize {
    src.as_bytes().iter().take(offset).filter(|b| **b == b'\n').count() + 1
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(src: &str) -> Vec<&str> {
        string_literals(src).unwrap().into_iter().map(|r| &src[r]).collect()
    }

    #[test]
    fn finds_strings_in_code_and_macros_but_not_names_or_comments() {
        let src = r##"
            /// GridCraft doc comment
            // GridCraft line comment
            /* GridCraft block comment */
            fn gridcraft_name() { let GridCraft = 'G'; println!("GridCraft {}", r#"raw "GridCraft""#); }
            const B: &[u8] = b"GridCraft";
        "##;
        assert_eq!(texts(src), [r#""GridCraft {}""#, r###"r#"raw "GridCraft""#"###, r#"b"GridCraft""#]);
    }

    #[test]
    fn offsets_survive_non_ascii_text_a_bom_and_windows_line_endings() {
        let src = "\u{feff}// é ü\r\nconst A: &str = \"→ GridCraft\";\r\nconst B: &str = \"日本語\";\r\n";
        assert_eq!(texts(src), ["\"→ GridCraft\"", "\"日本語\""]);
    }

    #[test]
    fn inner_strips_every_kind_of_quote() {
        assert_eq!(inner(r#""a""#), "a");
        assert_eq!(inner(r##"r#"a"#"##), "a");
        assert_eq!(inner(r#"b"a""#), "a");
    }

    #[test]
    fn a_file_that_does_not_lex_is_an_error_not_an_empty_list() {
        assert!(string_literals("fn f( {").is_err());
    }
}
