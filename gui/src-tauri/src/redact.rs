//! Path scrubbing for user-facing GUI errors (moved from the retired web
//! server's failure module, PBI 17).
//!
//! Store paths and the home directory must never reach the window: the scrub
//! replaces the resolved store path and the home directory verbatim wherever
//! they appear, masks whole tokens that are paths (leading `/`, Windows
//! drives, any backslash), and masks an absolute path hiding inside a token
//! after punctuation. Prose separators (`and/or`, `a/b`) survive: the path
//! must start after a non-alphanumeric character.

use std::path::Path;

/// Scrub local filesystem paths out of an error message before it reaches
/// the window.
pub fn redact_paths(raw: &str, store_path: Option<&Path>, home: Option<&str>) -> String {
    if raw.contains("CANTOPEN") || raw.contains("unable to open database") {
        return "unable to open database".to_string();
    }
    let raw = match store_path {
        Some(path) => raw.replace(&path.display().to_string(), "[store]"),
        None => raw.to_string(),
    };
    let raw = match home {
        Some(home) if !home.is_empty() => raw.replace(home, "[home]"),
        _ => raw,
    };
    let mut scrubbed: Vec<String> = Vec::new();
    // Whether the previous token was masked as (part of) a path. A path that
    // holds whitespace splits into several tokens, and the later ones still
    // carry a '/' ("Projects/app.db"): masked too. Prose with a slash right
    // after a path ("read/write") is therefore over-masked — the safe side
    // of the ambiguity.
    let mut after_path = false;
    for tok in raw.split_whitespace() {
        let unquoted = tok.trim_matches(|c| matches!(c, '\'' | '"' | ',' | ';' | '(' | ')' | ':'));
        let looks_unix_path = unquoted.starts_with('/') && unquoted.len() > 1;
        let looks_win_path = unquoted.len() >= 3
            && unquoted.as_bytes()[0].is_ascii_alphabetic()
            && unquoted.as_bytes()[1] == b':'
            && (unquoted.as_bytes()[2] == b'\\' || unquoted.as_bytes()[2] == b'/');
        if looks_unix_path || looks_win_path || unquoted.contains('\\') {
            scrubbed.push("[path]".to_string());
            after_path = true;
            continue;
        }
        // The verbatim home layer fired inside this token; whatever follows
        // it is a fragment under the home directory, so nothing survives.
        if tok.starts_with("[home]") {
            scrubbed.push("[home]".to_string());
            after_path = true;
            continue;
        }
        if let Some(idx) = tok.find('/') {
            let prose = tok[..idx]
                .chars()
                .next_back()
                .is_some_and(|c| c.is_ascii_alphanumeric());
            if !prose {
                scrubbed.push(format!("{}[path]", &tok[..idx]));
                after_path = true;
                continue;
            }
        }
        if after_path && tok.contains('/') {
            scrubbed.push("[path]".to_string());
            continue;
        }
        after_path = false;
        scrubbed.push(tok.to_string());
    }
    scrubbed.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verbatim_store_path_and_home_become_placeholders() {
        let redacted = redact_paths(
            "read /home/synth-user/projects/x.jsonl failed; store /tmp/synth/store.db",
            Some(Path::new("/tmp/synth/store.db")),
            Some("/home/synth-user"),
        );
        assert_eq!(redacted, "read [home] failed; store [store]");
    }

    #[test]
    fn home_with_whitespace_is_still_redacted() {
        let redacted = redact_paths(
            "cannot read /Users/Synth User/x",
            None,
            Some("/Users/Synth User"),
        );
        assert_eq!(redacted, "cannot read [home]");
    }

    #[test]
    fn bare_absolute_tokens_are_masked_but_prose_slashes_survive() {
        assert_eq!(
            redact_paths("cannot open /tmp/synth/store.db", None, None),
            "cannot open [path]"
        );
        assert_eq!(
            redact_paths("read and/or write a/b values", None, None),
            "read and/or write a/b values"
        );
    }

    #[test]
    fn cantopen_collapses_to_the_fixed_message() {
        assert_eq!(
            redact_paths("CANTOPEN: /tmp/synth/store.db", None, None),
            "unable to open database"
        );
        assert_eq!(
            redact_paths("unable to open database file", None, None),
            "unable to open database"
        );
    }
}
