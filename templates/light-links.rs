//! Help links (Help menu, About). Freehold: upstream's Discord, website, repository and other-apps links
//! are gone; what is left points at Freehold's help and problem-report pages.

/// Freehold's help page.
pub const HELP: &str = "{help_url}";
/// Where problems are reported.
pub const FEEDBACK: &str = "{report_url}";
/// The page a link command falls back to.
pub const WEBSITE: &str = HELP;

/// (UI command id, menu label, URL) for each link, in Help-menu order.
pub const LINKS: &[(&str, &str, &str)] = &[("app.help", "{display} Help", HELP), ("app.feedback", "Send Feedback…", FEEDBACK)];

/// The URL behind a link command id.
pub fn url_of(cmd: &str) -> Option<&'static str> {
    LINKS.iter().find(|(id, _, _)| *id == cmd).map(|(_, _, u)| *u)
}

/// Open `url` in the user's browser (through the host's `open_url` service).
pub fn open(app: &mut crate::LightcraftApp, url: &str) -> Result<serde_json::Value, String> {
    let open = app.services.open_url.as_mut().ok_or("can't open links here")?;
    open(url)?;
    Ok(serde_json::json!({ "url": url }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_are_https_and_freeholds_own() {
        for (id, label, url) in LINKS {
            assert!(url.starts_with("https://"), "{id}");
            assert!(!label.is_empty());
            assert_eq!(url_of(id), Some(*url));
            for word in [concat!("art", "craft"), concat!("dis", "cord"), concat!("story", "told")] {
                assert!(!url.to_lowercase().contains(word) && !label.to_lowercase().contains(word), "{id}: {url} {label}");
            }
        }
        assert!(url_of(concat!("app.dis", "cord")).is_none());
    }
}
