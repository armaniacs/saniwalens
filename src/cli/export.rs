//! Read the store and emit a shareable redacted bundle (`docs/specs/cli.md`).
//!
//! The retired web snapshot (PBI 14) embedded the typed view payloads after
//! scrubbing them; this command assembles the same payloads through the same
//! builders the web endpoints use and scrubs them with the policy it owns
//! outright since that retirement — `redact_export_str` and
//! `shareable_project_name` below are the single copy, shared by the CLI
//! and the GUI's `save_export_bundle` IPC alike.
//!
//! Three scrub layers, safest first: known locations (home, store path — the
//! `failure::redact_paths` policy the failures endpoint already applies
//! server-side), project shapes (the snapshot's mapping, applied to every
//! string so no emit point is missed), and secrets (the snapshot's list).
//! Over-scrubbing prose is the accepted side of each ambiguity.

use anyhow::Result;

use crate::adapter::harness::Harness;
use crate::cli::views::failures::build_failures_payload;
use crate::cli::views::inventory::build_inventory_payload;
use crate::cli::views::overhead::build_overhead_payload;
use crate::cli::views::sessions::{SessionSort, build_sessions_payload};
use crate::cli::views::waste::build_waste_payload;
use crate::core::period::TimeRange;
use crate::core::scope::ScopeFilter;
use crate::session::Session;
use crate::session_env::SessionEnv;

use super::{Align, Format, TableSpec, emit_json};

/// The views the bundle carries: the snapshot's health (sessions plus
/// overhead), waste, and inventory, plus failures — the friction table the
/// export e2e pins as the leak vector.
const BUNDLE_VIEWS: [&str; 5] = ["sessions", "overhead", "waste", "inventory", "failures"];

/// The stable export contract version (`docs/specs/cli.md`, the export
/// contract). A breaking change to the bundle — renaming or removing a
/// contracted field, changing a type — bumps this; additive fields do not.
/// Consumers ignore fields they do not know, so old readers keep working
/// across additive changes.
pub const EXPORT_CONTRACT_VERSION: u64 = 1;

/// Strip anything that could leak a credential or a loopback endpoint: the
/// retired web snapshot's `REDACTIONS` policy, ported literally and in
/// order. The long-hex arm differs deliberately from that JS: its regex
/// backtracking failed to match a hex run glued to a word character (a
/// silent leak), while this port redacts any standalone run of 32 or more
/// hex digits — strictly more scrubbing, never less.
pub(crate) fn redact_export_str(value: &str) -> String {
    let scrubbed = redact_urls(value);
    let scrubbed = redact_exchange(&scrubbed);
    let scrubbed = replace_literal_ci(&scrubbed, "x-saniwalens-token", "[redacted]");
    let scrubbed = replace_literal_ci(&scrubbed, "127.0.0.1", "[redacted]");
    let scrubbed = replace_literal_ci(&scrubbed, "localhost", "[redacted]");
    redact_long_hex(&scrubbed)
}

/// `#exchange=` plus its hex tail (`*`, so a bare marker scrubs too).
fn redact_exchange(value: &str) -> String {
    let marker = "#exchange=";
    let bytes = value.as_bytes();
    let mut out = String::with_capacity(value.len());
    let mut index = 0;
    while index < bytes.len() {
        if starts_literal_ci(&bytes[index..], marker) {
            out.push_str("[redacted]");
            index += marker.len();
            while index < bytes.len() && bytes[index].is_ascii_hexdigit() {
                index += 1;
            }
        } else {
            let next = value[index..].chars().next().unwrap_or('\0');
            if next == '\0' {
                break;
            }
            out.push(next);
            index += next.len_utf8();
        }
    }
    out
}

/// The share-safe form of a project name: the retired snapshot's
/// `shareableProjectName`, ported literally. Concrete paths collapse to their
/// final segment; home-folded slugs lose only their home prefix, because
/// dashes double as in-name characters.
pub(crate) fn shareable_project_name(raw: &str) -> String {
    if raw.is_empty() {
        return String::new();
    }
    let mut scrubbed = strip_home_slug(raw);
    scrubbed = strip_root_slug(&scrubbed);
    if is_concrete_path(&scrubbed) {
        let segments: Vec<&str> = scrubbed
            .split(['/', '\\'])
            .filter(|seg| !seg.is_empty())
            .collect();
        if let Some(last) = segments.last() {
            return last.to_string();
        }
    }
    scrubbed
}

/// `^-(?:Users|home)-[^-]+-?`: the home-folded slug prefix. An empty user
/// segment matches nothing, exactly like the regex.
fn strip_home_slug(value: &str) -> String {
    for prefix in ["-Users-", "-home-"] {
        if let Some(rest) = value.strip_prefix(prefix) {
            let user_len = rest.find('-').unwrap_or(rest.len());
            if user_len == 0 {
                continue;
            }
            let mut stripped = &rest[user_len..];
            stripped = stripped.strip_prefix('-').unwrap_or(stripped);
            return stripped.to_string();
        }
    }
    value.to_string()
}

/// `^-root-`: the root-folded slug prefix.
fn strip_root_slug(value: &str) -> String {
    value.strip_prefix("-root-").unwrap_or(value).to_string()
}

/// `^(?:[A-Za-z]:[\\/]|~[\\/]|\/)`: an absolute, drive-letter, or
/// tilde-rooted path.
fn is_concrete_path(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.first() == Some(&b'/') {
        return true;
    }
    if bytes.len() >= 2 && bytes[0] == b'~' && (bytes[1] == b'/' || bytes[1] == b'\\') {
        return true;
    }
    bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && (bytes[2] == b'/' || bytes[2] == b'\\')
}

/// Case-insensitive literal replacement over bytes: every match boundary is
/// an ASCII needle edge, so slicing there never splits a character, and
/// non-ASCII bytes never equal a folded ASCII needle byte.
fn replace_literal_ci(haystack: &str, needle: &str, replacement: &str) -> String {
    let needle_lower = needle.to_ascii_lowercase();
    let bytes = haystack.as_bytes();
    let mut out = String::with_capacity(haystack.len());
    let mut index = 0;
    while index < bytes.len() {
        let room = bytes.len() - index >= needle_lower.len()
            && bytes[index..index + needle_lower.len()]
                .eq_ignore_ascii_case(needle_lower.as_bytes());
        if room {
            out.push_str(replacement);
            index += needle_lower.len();
        } else {
            let next = haystack[index..].chars().next().unwrap_or('\0');
            if next == '\0' {
                break;
            }
            out.push(next);
            index += next.len_utf8();
        }
    }
    out
}

/// `https?://` through the next whitespace or quote-ish terminator.
fn redact_urls(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = String::with_capacity(value.len());
    let mut index = 0;
    while index < bytes.len() {
        let rest = &bytes[index..];
        let scheme_len = if starts_literal_ci(rest, "https://") {
            8
        } else if starts_literal_ci(rest, "http://") {
            7
        } else {
            0
        };
        if scheme_len > 0 {
            out.push_str("[redacted]");
            index += scheme_len;
            while index < bytes.len() {
                let next = value[index..].chars().next().unwrap_or('\0');
                if next == '\0' || next.is_whitespace() || matches!(next, '"' | '\'' | '<' | '>') {
                    break;
                }
                index += next.len_utf8();
            }
        } else {
            let next = value[index..].chars().next().unwrap_or('\0');
            if next == '\0' {
                break;
            }
            out.push(next);
            index += next.len_utf8();
        }
    }
    out
}

fn starts_literal_ci(haystack: &[u8], needle: &str) -> bool {
    haystack.len() >= needle.len()
        && haystack[..needle.len()].eq_ignore_ascii_case(needle.as_bytes())
}

/// A standalone run of 32 or more hex digits, left-bounded like the regex's
/// `\b` (start of string or a non-word character before it). The right side
/// stays maximal on purpose — see [`redact_export_str`].
fn redact_long_hex(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = String::with_capacity(value.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index].is_ascii_hexdigit() {
            let mut end = index;
            while end < bytes.len() && bytes[end].is_ascii_hexdigit() {
                end += 1;
            }
            let left_ok = index == 0 || !is_word_byte(bytes[index - 1]);
            if end - index >= 32 && left_ok {
                out.push_str("[redacted]");
            } else {
                out.push_str(&value[index..end]);
            }
            index = end;
        } else {
            let next = value[index..].chars().next().unwrap_or('\0');
            if next == '\0' {
                break;
            }
            out.push(next);
            index += next.len_utf8();
        }
    }
    out
}

fn is_word_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

/// Scrub one bundle string: an exact known location first (a bare home
/// directory would otherwise collapse to its user name), then project
/// shapes (so concrete paths collapse exactly like the snapshot's emit
/// points), then leftover location substrings, then secrets. Empty strings
/// stay empty.
fn scrub_bundle_str(value: &str, home: Option<&str>, store: Option<&str>) -> String {
    if value.is_empty() {
        return String::new();
    }
    let mut scrubbed = value.to_string();
    if let Some(home) = home
        && !home.is_empty()
        && home != "/"
        && scrubbed == home
    {
        scrubbed = "[home]".to_string();
    }
    if let Some(store) = store
        && !store.is_empty()
        && scrubbed == store
    {
        scrubbed = "[store]".to_string();
    }
    scrubbed = shareable_project_name(&scrubbed);
    if let Some(home) = home
        && !home.is_empty()
        && home != "/"
    {
        scrubbed = scrubbed.replace(home, "[home]");
    }
    if let Some(store) = store
        && !store.is_empty()
    {
        scrubbed = scrubbed.replace(store, "[store]");
    }
    redact_export_str(&scrubbed)
}

fn scrub_bundle_value(
    value: serde_json::Value,
    home: Option<&str>,
    store: Option<&str>,
) -> serde_json::Value {
    match value {
        serde_json::Value::String(text) => {
            serde_json::Value::String(scrub_bundle_str(&text, home, store))
        }
        serde_json::Value::Array(items) => serde_json::Value::Array(
            items
                .into_iter()
                .map(|item| scrub_bundle_value(item, home, store))
                .collect(),
        ),
        serde_json::Value::Object(map) => serde_json::Value::Object(
            map.into_iter()
                .map(|(key, item)| (key, scrub_bundle_value(item, home, store)))
                .collect(),
        ),
        scalar => scalar,
    }
}

/// Read a bundle's contract version without tripping over evolution: only
/// `meta.version` is consulted, every other key — known or unknown — is
/// ignored, so a bundle with additive fields still parses (forward compat).
/// A missing or non-integer version is a contract violation, not a guessable
/// default; a version newer than [`EXPORT_CONTRACT_VERSION`] is refused with
/// a pointer at the spec, since its shape may carry fields this build does
/// not understand.
pub fn parse_export_version(bundle: &serde_json::Value) -> Result<u64> {
    let version = bundle
        .get("meta")
        .and_then(|meta| meta.get("version"))
        .ok_or_else(|| {
            anyhow::anyhow!("export bundle has no meta.version (see docs/specs/cli.md)")
        })?;
    let version = version.as_u64().ok_or_else(|| {
        anyhow::anyhow!("export bundle meta.version is not an integer (see docs/specs/cli.md)")
    })?;
    if version > EXPORT_CONTRACT_VERSION {
        anyhow::bail!(
            "export bundle version {version} is newer than this build's contract version {EXPORT_CONTRACT_VERSION} (see docs/specs/cli.md)"
        );
    }
    Ok(version)
}

/// Assemble the bundle: every view through its web-endpoint builder, scrubbed
/// whole. The store opens read-only with no refresh — the caller analyzes
/// first, like every other read command.
///
/// `pub` so the GUI's `save_export_bundle` IPC writes the same value the
/// CLI prints (`docs/specs/gui.md` seam table): one builder, two surfaces.
pub fn build_export_bundle(
    sess: &Session,
    harness: &Harness,
    env: &SessionEnv,
) -> Result<serde_json::Value> {
    let window = TimeRange::ALL;
    let filter = ScopeFilter::All;
    let store = &sess.store;
    let mut views = serde_json::Map::with_capacity(BUNDLE_VIEWS.len());
    views.insert(
        "sessions".to_string(),
        serde_json::to_value(build_sessions_payload(store, SessionSort::Tokens, window)?)?,
    );
    views.insert(
        "overhead".to_string(),
        serde_json::to_value(build_overhead_payload(store, window)?)?,
    );
    views.insert(
        "waste".to_string(),
        serde_json::to_value(build_waste_payload(store, &filter, window)?.payload)?,
    );
    views.insert(
        "inventory".to_string(),
        serde_json::to_value(build_inventory_payload(store, &filter, window)?.payload)?,
    );
    views.insert(
        "failures".to_string(),
        serde_json::to_value(build_failures_payload(store, harness, &filter, window)?)?,
    );
    let home = env.home.map(str::to_string);
    let store_display = sess.db_path.display().to_string();
    let bundle = serde_json::json!({
        "meta": {
            "version": EXPORT_CONTRACT_VERSION,
            "harness": harness.label(),
            "views": BUNDLE_VIEWS,
            "redacted": true,
        },
        "views": serde_json::Value::Object(views),
    });
    Ok(scrub_bundle_value(
        bundle,
        home.as_deref(),
        Some(&store_display),
    ))
}

/// Run the `export` command: the redacted bundle on stdout as JSON, or a
/// short human summary naming the guarantee.
pub(crate) fn run_export(
    sess: &Session,
    harness: &Harness,
    env: &SessionEnv,
    format: Format,
) -> Result<()> {
    let bundle = build_export_bundle(sess, harness, env)?;
    if format == Format::Json {
        return emit_json(&bundle);
    }
    let views = BUNDLE_VIEWS.join(", ");
    TableSpec {
        headers: &["key", "value"],
        aligns: &[Align::Left, Align::Left],
        rows: vec![
            vec!["version".to_string(), EXPORT_CONTRACT_VERSION.to_string()],
            vec!["harness".to_string(), harness.label().to_string()],
            vec!["views".to_string(), views],
            vec!["redacted".to_string(), "true".to_string()],
        ],
    }
    .render(format);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secrets_and_endpoints_scrub_like_the_snapshot() {
        for (raw, expected) in [
            ("see https://example.com/a?b=c now", "see [redacted] now"),
            ("HTTP://HOST/x", "[redacted]"),
            ("go #exchange=deadBEEF then", "go [redacted] then"),
            ("header x-saniwalens-Token here", "header [redacted] here"),
            ("at 127.0.0.1:4567/api", "at [redacted]:4567/api"),
            ("via LOCALHOST path", "via [redacted] path"),
            (
                "token 0123456789abcdef0123456789abcdef end",
                "token [redacted] end",
            ),
            ("plain prose stays", "plain prose stays"),
        ] {
            assert_eq!(redact_export_str(raw), expected, "raw: {raw}");
        }
    }

    #[test]
    fn project_shapes_collapse_like_the_snapshot() {
        for (raw, expected) in [
            ("/tmp/saniwalens-e2e/projects/synth-alpha", "synth-alpha"),
            ("-Users-shared-projects-synth-alpha", "projects-synth-alpha"),
            ("-home-yaar-proj", "proj"),
            ("-root-server-app", "server-app"),
            ("C:\\Users\\yaar\\app", "app"),
            ("~/projects/app", "app"),
            ("already-shareable", "already-shareable"),
            ("", ""),
        ] {
            assert_eq!(shareable_project_name(raw), expected, "raw: {raw}");
        }
    }

    #[test]
    fn bundle_scrub_hides_home_store_and_shapes() {
        let value = serde_json::json!({
            "project": "/home/yaar/projects/app",
            "home": "/home/yaar",
            "db": "/home/yaar/state/saniwalens.db",
            "token": "abc123abc123abc123abc123abc123abc123",
            "note": "plain",
        });
        let scrubbed = scrub_bundle_value(
            value,
            Some("/home/yaar"),
            Some("/home/yaar/state/saniwalens.db"),
        );
        // A full project path collapses exactly like the snapshot's emit
        // points; the bare home and the store path become placenames.
        assert_eq!(scrubbed["project"], "app");
        assert_eq!(scrubbed["home"], "[home]");
        assert_eq!(scrubbed["db"], "[store]");
        assert_eq!(scrubbed["token"], "[redacted]");
        assert_eq!(scrubbed["note"], "plain");
    }

    #[test]
    fn export_version_parses_tolerantly_but_rejects_the_unknown() {
        // The current contract reads back.
        let current = serde_json::json!({"meta": {"version": EXPORT_CONTRACT_VERSION}});
        assert_eq!(
            parse_export_version(&current).unwrap(),
            EXPORT_CONTRACT_VERSION
        );
        // Additive fields are ignored (forward compat), at top level and in meta.
        let future_additive = serde_json::json!({
            "meta": {"version": EXPORT_CONTRACT_VERSION, "note": "added later"},
            "extra_view": {"rows": []},
        });
        assert_eq!(
            parse_export_version(&future_additive).unwrap(),
            EXPORT_CONTRACT_VERSION
        );
        // A missing version is a violation, never a guessed default.
        let missing = serde_json::json!({"meta": {"harness": "claude"}});
        assert!(parse_export_version(&missing).is_err());
        let no_meta = serde_json::json!({"views": {}});
        assert!(parse_export_version(&no_meta).is_err());
        // A non-integer version is a violation.
        let wrong_type = serde_json::json!({"meta": {"version": "1"}});
        assert!(parse_export_version(&wrong_type).is_err());
        // A newer contract is refused with a pointer at the spec.
        let newer = serde_json::json!({"meta": {"version": EXPORT_CONTRACT_VERSION + 1}});
        let err = parse_export_version(&newer).unwrap_err();
        assert!(
            err.to_string().contains("docs/specs/cli.md"),
            "the refusal points at the spec: {err}"
        );
    }

    #[test]
    fn scrub_keeps_numbers_numeric() {
        // Redact boundaries: metrics ride through scrubbing as JSON numbers
        // and booleans, never re-typed into strings or markers.
        let value = serde_json::json!({
            "out_tokens": 42,
            "ratio": 1.5,
            "redacted": true,
            "missing": null,
            "rows": [1, 2],
        });
        let scrubbed = scrub_bundle_value(value, Some("/home/yaar"), Some("/db"));
        assert_eq!(scrubbed["out_tokens"], 42);
        assert_eq!(scrubbed["ratio"], 1.5);
        assert_eq!(scrubbed["redacted"], true);
        assert!(scrubbed["missing"].is_null());
        assert_eq!(scrubbed["rows"], serde_json::json!([1, 2]));
    }

    #[test]
    fn bundle_from_a_real_store_carries_no_home_hierarchy() {
        use crate::core::surface::{LoadMode, Scope, Surface};
        use crate::store::{OpenMode, Store};

        // BDD: the e2e seed shapes (project dirs under HOME, folded slugs)
        // reach the bundle only in share-safe form — the export e2e's
        // assertion, pinned here against the same builders the endpoints use.
        let scratch = crate::scratch::ScratchDir::new("saniwalens-export-bundle", "surfaces");
        let home = scratch.join("home").join("yaar");
        let db = scratch.join("store.db");
        let mut store = Store::open(&db, OpenMode::ReadWrite).unwrap();
        store
            .replace_surfaces(&[Surface {
                kind: "skill".to_string(),
                id: "used-skill".to_string(),
                scope: Scope::Global,
                config_path: home
                    .join("skills")
                    .join("used")
                    .join("SKILL.md")
                    .display()
                    .to_string(),
                static_tokens: Some(500),
                startup_tokens: Some(80),
                load_mode: LoadMode::StartupDescription,
                paths: vec![],
                description: Some("see https://internal.example/x for setup".to_string()),
            }])
            .unwrap();
        let harness = Harness::Claude;
        let mut sess = Session {
            harness,
            db_path: db.clone(),
            store,
            language: crate::core::optimize::AdvisorLanguage::default(),
            language_source: crate::session_env::LanguageSource::Default,
        };
        // A session in the e2e seed shape: a project directory under HOME
        // plus a home-folded slug — the exact strings the export e2e pins.
        let project_dir = home
            .join("projects")
            .join("synth-alpha")
            .display()
            .to_string();
        let meta = crate::store::SessionMeta {
            id: "ses_alpha_1".to_string(),
            project: project_dir.clone(),
            slug: "-Users-shared-projects-synth-alpha".to_string(),
            root: project_dir.clone(),
            source_path: "synth".to_string(),
            sub_tokens: 0,
            sub_agent_count: 0,
            start: None,
        };
        sess.store
            .ingest(crate::store::IngestBatch::new(&meta, &[], &[]))
            .unwrap();
        let home_str = home.display().to_string();
        let env = SessionEnv {
            state_home: None,
            home: Some(home_str.as_str()),
            config_home: None,
        };
        let bundle = build_export_bundle(&sess, &harness, &env).unwrap();
        let text = serde_json::to_string(&bundle).unwrap();
        assert!(!text.contains(&home_str), "no home hierarchy leaks: {text}");
        assert!(
            !text.contains("internal.example"),
            "absolute URLs scrub: {text}"
        );
        assert!(
            text.contains("SKILL.md") || text.contains("synth-alpha"),
            "a share-safe tail survives: {text}"
        );
        assert_eq!(bundle["meta"]["redacted"], true);
        assert_eq!(bundle["meta"]["version"], EXPORT_CONTRACT_VERSION);
    }
}
