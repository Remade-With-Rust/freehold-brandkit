//! `brandkit scan-binary <exe> --tool <repo>`: the shipped-file guard. Dependencies, generated code
//! and build paths can carry a mark that no source check in this repo would see, so this reads the
//! bytes that actually ship, as UTF-8 and as UTF-16 (Windows version resources are UTF-16).

use std::collections::BTreeMap;

use crate::manifest::{Kit, Tool};

#[derive(Debug, PartialEq, Eq)]
pub struct Hit {
    pub word: String,
    pub offset: usize,
    pub context: String,
}

pub struct Scan {
    pub hits: Vec<Hit>,
    /// Lowercase old-id count: internal names the plan keeps (module paths, env vars). Information only.
    pub old_id_count: usize,
    pub size: usize,
}

pub fn scan_file(kit: &Kit, tool: &Tool, path: &std::path::Path) -> Result<Scan, String> {
    let mut bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let size = bytes.len();
    // The allowed text goes first, so what remains is only what nobody allowed.
    for allowed in allowed_text(tool) {
        blank(&mut bytes, allowed.as_bytes());
        blank(&mut bytes, &utf16(&allowed));
    }
    let mut hits = Vec::new();
    for word in &kit.brand.guard.words {
        find(&bytes, word, false, &mut hits);
    }
    if !tool.names.old_display.is_empty() {
        find(&bytes, &tool.names.old_display, true, &mut hits);
    }
    hits.sort_by_key(|h| h.offset);
    let old_id_count = if tool.names.old_id.is_empty() { 0 } else { count(&bytes, tool.names.old_id.as_bytes()) };
    Ok(Scan { hits, old_id_count, size })
}

fn allowed_text(tool: &Tool) -> Vec<String> {
    let mut all: Vec<String> = ["credit", "copyright"].iter().map(|k| tool.value(k).to_string()).filter(|v| !v.is_empty()).collect();
    all.extend(tool.rules.binary_allow.iter().map(|a| tool.fill(&a.text)));
    // Longest first, so one allowed text inside another can't leave a piece behind.
    all.sort_by_key(|t| std::cmp::Reverse(t.len()));
    all
}

fn utf16(text: &str) -> Vec<u8> {
    text.encode_utf16().flat_map(u16::to_le_bytes).collect()
}

fn blank(bytes: &mut [u8], needle: &[u8]) {
    if needle.is_empty() || bytes.len() < needle.len() {
        return;
    }
    let mut i = 0;
    while i + needle.len() <= bytes.len() {
        if bytes[i] == needle[0] && &bytes[i..i + needle.len()] == needle {
            bytes[i..i + needle.len()].fill(0);
            i += needle.len();
        } else {
            i += 1;
        }
    }
}

fn count(bytes: &[u8], needle: &[u8]) -> usize {
    bytes.windows(needle.len()).filter(|w| *w == needle).count()
}

fn find(bytes: &[u8], word: &str, exact_case: bool, hits: &mut Vec<Hit>) {
    let narrow: Vec<u8> = word.bytes().collect();
    let wide: Vec<u8> = utf16(word);
    for needle in [&narrow, &wide] {
        if needle.is_empty() || bytes.len() < needle.len() {
            continue;
        }
        let first = needle[0];
        for i in 0..=bytes.len() - needle.len() {
            if !same(bytes[i], first, exact_case) {
                continue;
            }
            if needle.iter().enumerate().all(|(j, b)| same(bytes[i + j], *b, exact_case)) {
                hits.push(Hit { word: word.to_string(), offset: i, context: context(bytes, i, needle.len()) });
            }
        }
    }
}

fn same(a: u8, b: u8, exact_case: bool) -> bool {
    if exact_case { a == b } else { a.eq_ignore_ascii_case(&b) }
}

/// The printable text around a hit, so a person can tell a URL from a stray match.
fn context(bytes: &[u8], at: usize, len: usize) -> String {
    let printable = |b: u8| (0x20..0x7f).contains(&b);
    let mut start = at;
    while start > 0 && at - start < 70 && printable(bytes[start - 1]) {
        start -= 1;
    }
    let mut end = at + len;
    while end < bytes.len() && end - at < 90 && printable(bytes[end]) {
        end += 1;
    }
    bytes[start..end].iter().map(|b| if printable(*b) { char::from(*b) } else { '.' }).collect()
}

/// Groups hits by their context so one string found many times prints once.
pub fn summarize(hits: &[Hit]) -> BTreeMap<(String, String), usize> {
    let mut groups = BTreeMap::new();
    for h in hits {
        *groups.entry((h.word.clone(), h.context.clone())).or_insert(0) += 1;
    }
    groups
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_marks_in_utf8_and_utf16_in_any_case() {
        let mut hits = Vec::new();
        let mut bytes = b"..Join the DISCORD..".to_vec();
        bytes.extend(utf16("discord"));
        find(&bytes, "discord", false, &mut hits);
        assert_eq!(hits.len(), 2);
    }

    #[test]
    fn the_old_name_is_exact_case_so_internal_names_pass() {
        let mut hits = Vec::new();
        find(b"gridcraft_engine::x", "GridCraft", true, &mut hits);
        assert!(hits.is_empty());
        find(b"About GridCraft", "GridCraft", true, &mut hits);
        assert_eq!(hits.len(), 1);
    }

    #[test]
    fn blanking_the_allowed_text_leaves_only_what_nobody_allowed() {
        let mut bytes = b"based on GridCraft by the ArtCraft team. And GridCraft alone.".to_vec();
        blank(&mut bytes, b"based on GridCraft by the ArtCraft team");
        let mut hits = Vec::new();
        find(&bytes, "GridCraft", true, &mut hits);
        assert_eq!(hits.len(), 1);
        assert!(hits[0].context.contains("alone"), "{hits:?}");
    }
}
