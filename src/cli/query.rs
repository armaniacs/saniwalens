//! Query-string percent-decoding and typed parameter parsing matching CLI
//! semantics, shared by the CLI-adjacent surfaces that take windowed
//! parameters (the native GUI's `get_view` IPC builds the same windows the
//! CLI flags declare).
//!
//! Moved from the retired web server (`src/web/query.rs`, PBI 17): only the
//! parameter parsing survived — routing, auth, and the HTTP error mapping
//! did not. Failures carry the machine-readable `code` the surfaces quote,
//! never an HTTP status.

use std::collections::BTreeMap;

use crate::adapter::harness::Harness;
use crate::cli::views::sessions::{SessionSort, parse_sort};
use crate::core::bucket::{Bucket, JST_OFFSET_SECS};
use crate::core::period::{self, TimeRange, WindowPair};
use crate::core::scope::ScopeFilter;

/// A typed parameter parse failure: the stable `code` the CLI/GUI surfaces
/// quote plus the human message. Every use here was the web server's
/// `400 BadRequest`; the status mapping retired with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParamError {
    /// Stable machine-readable code (`invalid_query`, `invalid_scope`, …).
    pub code: &'static str,
    /// Human message carrying the rejected value and the vocabulary.
    pub message: String,
}

impl std::fmt::Display for ParamError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for ParamError {}

fn bad_request(code: &'static str, message: String) -> ParamError {
    ParamError { code, message }
}

fn hex_nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

fn decode_percent(input: &str, plus_as_space: bool) -> Result<String, ParamError> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' if plus_as_space => {
                out.push(b' ');
                i += 1;
            }
            b'%' => {
                let (Some(&h), Some(&l)) = (bytes.get(i + 1), bytes.get(i + 2)) else {
                    return Err(bad_request(
                        "invalid_query",
                        "malformed percent-encoding".to_string(),
                    ));
                };
                let (Some(hi), Some(lo)) = (hex_nibble(h), hex_nibble(l)) else {
                    return Err(bad_request(
                        "invalid_query",
                        "malformed percent-encoding".to_string(),
                    ));
                };
                out.push((hi << 4) | lo);
                i += 3;
            }
            byte => {
                out.push(byte);
                i += 1;
            }
        }
    }
    String::from_utf8(out).map_err(|_| {
        bad_request(
            "invalid_query",
            "invalid UTF-8 in percent-encoded text".to_string(),
        )
    })
}

/// Percent-decode a query component (`%XX` UTF-8 bytes and `+` -> `' '`).
fn percent_decode(input: &str) -> Result<String, ParamError> {
    decode_percent(input, true)
}

/// Parse a query string (with or without leading `?`) into percent-decoded
/// key/value pairs.
pub fn parse_query(query: &str) -> Result<BTreeMap<String, String>, ParamError> {
    let trimmed = query.strip_prefix('?').unwrap_or(query);
    let mut params = BTreeMap::new();
    if trimmed.is_empty() {
        return Ok(params);
    }
    for pair in trimmed.split('&') {
        if pair.is_empty() {
            continue;
        }
        let (raw_key, raw_val) = pair.split_once('=').unwrap_or((pair, ""));
        let key = percent_decode(raw_key)?;
        let val = percent_decode(raw_val)?;
        params.insert(key, val);
    }
    Ok(params)
}

/// Extract a non-empty parameter value, treating absent or `""` as `None`.
fn non_empty_param<'a>(params: &'a BTreeMap<String, String>, key: &str) -> Option<&'a str> {
    params
        .get(key)
        .map(String::as_str)
        .filter(|s| !s.is_empty())
}

/// Parse `?scope=` using `ScopeFilter::parse`, defaulting empty/absent to `All`.
pub fn parse_scope_param(params: &BTreeMap<String, String>) -> Result<ScopeFilter, ParamError> {
    match non_empty_param(params, "scope") {
        None => Ok(ScopeFilter::All),
        Some(value) => ScopeFilter::parse(value).ok_or_else(|| {
            bad_request(
                "invalid_scope",
                format!("unknown scope '{value}' (global | project | project:<slug>)"),
            )
        }),
    }
}

/// Parse optional `?harness=` using `Harness::parse`.
pub fn parse_harness_param(
    params: &BTreeMap<String, String>,
) -> Result<Option<Harness>, ParamError> {
    match non_empty_param(params, "harness") {
        None => Ok(None),
        Some(value) => Harness::parse(value).map(Some).ok_or_else(|| {
            bad_request(
                "invalid_harness",
                format!("unknown harness '{value}' ({})", Harness::label_list()),
            )
        }),
    }
}

/// Parse `?last=` / `?since=` / `?until=` using `core::period::resolve` at an
/// explicit `now_epoch_secs` clock value.
pub fn parse_window_params_at(
    params: &BTreeMap<String, String>,
    now_epoch_secs: i64,
) -> Result<TimeRange, ParamError> {
    let since = non_empty_param(params, "since");
    let until = non_empty_param(params, "until");
    let last = non_empty_param(params, "last");
    period::resolve(since, until, last, now_epoch_secs, JST_OFFSET_SECS)
        .map_err(|message| bad_request("invalid_window", message))
}

/// Parse `?last=` / `?since=` / `?until=` into a `trend` comparison pair at an
/// explicit `now_epoch` clock value (`core::period::resolve_pair`).
pub fn parse_pair_window(
    params: &BTreeMap<String, String>,
    now_epoch: i64,
) -> Result<WindowPair, ParamError> {
    let since = non_empty_param(params, "since");
    let until = non_empty_param(params, "until");
    let last = non_empty_param(params, "last");
    period::resolve_pair(since, until, last, now_epoch, JST_OFFSET_SECS)
        .map_err(|message| bad_request("invalid_window", message))
}

/// Parse optional `?by=` granularity (`year|month|week|day|hour`).
pub fn parse_bucket(params: &BTreeMap<String, String>) -> Result<Option<Bucket>, ParamError> {
    match non_empty_param(params, "by") {
        None => Ok(None),
        Some(value) => Bucket::parse(value).map(Some).ok_or_else(|| {
            bad_request(
                "invalid_bucket",
                format!("unknown --by value '{value}' (year|month|week|day|hour)"),
            )
        }),
    }
}

/// Parse optional `?sort=` for sessions (`tokens|duration|friction`, default `tokens`).
pub fn parse_session_sort(params: &BTreeMap<String, String>) -> Result<SessionSort, ParamError> {
    parse_sort(non_empty_param(params, "sort"))
        .map_err(|err| bad_request("invalid_sort", err.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percent_decode_handles_encoded_colons_spaces_utf8_and_rejects_malformed() {
        assert_eq!(
            percent_decode("project%3Amy-app").unwrap(),
            "project:my-app"
        );
        assert_eq!(
            percent_decode("hello+world%20%2B").unwrap(),
            "hello world +"
        );
        assert_eq!(
            percent_decode("%E6%97%A5%E6%9C%AC%E8%AA%9E").unwrap(),
            "日本語"
        );

        for bad in ["%ZZ", "%", "%2", "abc%2g", "%FF%FE"] {
            let err = percent_decode(bad).unwrap_err();
            assert_eq!(
                err.code, "invalid_query",
                "expected invalid_query for {bad:?}"
            );
        }
    }

    #[test]
    fn parse_query_decodes_keys_values_and_empty_fields() {
        let params = parse_query("harness=claude&scope=project%3Amy-app&last=&since=").unwrap();
        assert_eq!(params.get("harness").map(String::as_str), Some("claude"));
        assert_eq!(
            params.get("scope").map(String::as_str),
            Some("project:my-app")
        );
        assert_eq!(non_empty_param(&params, "last"), None);
        assert_eq!(non_empty_param(&params, "since"), None);
        assert!(parse_query("").unwrap().is_empty());
        assert_eq!(parse_query("bad=%ZZ").unwrap_err().code, "invalid_query");
    }

    #[test]
    fn parse_scope_and_harness_match_cli_vocabularies() {
        assert_eq!(
            parse_scope_param(&BTreeMap::new()).unwrap(),
            ScopeFilter::All
        );
        assert_eq!(
            parse_scope_param(&parse_query("scope=").unwrap()).unwrap(),
            ScopeFilter::All
        );
        assert_eq!(
            parse_scope_param(&parse_query("scope=global").unwrap()).unwrap(),
            ScopeFilter::Global
        );
        assert_eq!(
            parse_scope_param(&parse_query("scope=project").unwrap()).unwrap(),
            ScopeFilter::Project(None)
        );
        assert_eq!(
            parse_scope_param(&parse_query("scope=project%3Amy-app").unwrap()).unwrap(),
            ScopeFilter::Project(Some("my-app".to_string()))
        );
        for bad in ["scope=project:", "scope=all", "scope=bogus"] {
            let params = parse_query(bad).unwrap();
            assert_eq!(
                parse_scope_param(&params).unwrap_err().code,
                "invalid_scope"
            );
        }

        assert_eq!(parse_harness_param(&BTreeMap::new()).unwrap(), None);
        assert_eq!(
            parse_harness_param(&parse_query("harness=").unwrap()).unwrap(),
            None
        );
        assert_eq!(
            parse_harness_param(&parse_query("harness=opencode").unwrap()).unwrap(),
            Some(Harness::Opencode)
        );
        assert_eq!(
            parse_harness_param(&parse_query("harness=unknown").unwrap())
                .unwrap_err()
                .code,
            "invalid_harness"
        );
    }

    #[test]
    fn parse_window_params_enforces_period_rules_and_mutual_exclusion() {
        assert_eq!(
            parse_window_params_at(&BTreeMap::new(), 1_700_000_000).unwrap(),
            TimeRange::ALL
        );
        let rolling =
            parse_window_params_at(&parse_query("last=7d").unwrap(), 1_700_000_000).unwrap();
        assert_eq!(rolling.end, Some(1_700_000_000));
        assert_eq!(rolling.start, Some(1_700_000_000 - 7 * 86_400));

        let dated = parse_window_params_at(
            &parse_query("since=2026-10-01&until=2026-10-07").unwrap(),
            1_700_000_000,
        )
        .unwrap();
        assert_eq!(dated.start, Some(1_790_780_400));
        assert_eq!(dated.end, Some(1_791_385_199));

        for bad in [
            "last=7d&since=2026-10-01",
            "last=7d&until=2026-10-07",
            "since=2026-10-07&until=2026-10-01",
            "since=2026/10/01",
            "last=7",
        ] {
            let params = parse_query(bad).unwrap();
            assert_eq!(
                parse_window_params_at(&params, 1_700_000_000)
                    .unwrap_err()
                    .code,
                "invalid_window",
                "expected invalid_window for {bad}"
            );
        }
    }

    #[test]
    fn parse_pair_window_mirrors_cli_trend_pair_rules() {
        let now = 1_700_000_000_i64;
        // Default (no params) -> 7d rolling pair
        let default_pair = parse_pair_window(&BTreeMap::new(), now).unwrap();
        assert_eq!(
            default_pair,
            period::resolve_pair(None, None, None, now, JST_OFFSET_SECS).unwrap()
        );

        // Explicit --since + --until
        let dated = parse_pair_window(
            &parse_query("since=2026-10-01&until=2026-10-07").unwrap(),
            1_800_000_000,
        )
        .unwrap();
        assert_eq!(
            dated,
            period::resolve_pair(
                Some("2026-10-01"),
                Some("2026-10-07"),
                None,
                1_800_000_000,
                JST_OFFSET_SECS
            )
            .unwrap()
        );

        // until without since, last combined with dates, invalid span/date -> invalid_window
        for bad in [
            "until=2026-10-07",
            "last=7d&since=2026-10-01",
            "last=7d&until=2026-10-07",
            "since=2026/10/01",
            "last=bad",
        ] {
            let params = parse_query(bad).unwrap();
            assert_eq!(
                parse_pair_window(&params, 1_800_000_000).unwrap_err().code,
                "invalid_window",
                "expected invalid_window for {bad}"
            );
        }
    }

    #[test]
    fn parse_bucket_and_session_sort_match_cli_vocabularies() {
        use crate::cli::views::sessions::SessionSort;
        use crate::core::bucket::Bucket;

        assert_eq!(parse_bucket(&BTreeMap::new()).unwrap(), None);
        assert_eq!(parse_bucket(&parse_query("by=").unwrap()).unwrap(), None);
        assert_eq!(
            parse_bucket(&parse_query("by=day").unwrap()).unwrap(),
            Some(Bucket::Day)
        );
        assert_eq!(
            parse_bucket(&parse_query("by=week").unwrap()).unwrap(),
            Some(Bucket::Week)
        );
        assert_eq!(
            parse_bucket(&parse_query("by=fortnight").unwrap())
                .unwrap_err()
                .code,
            "invalid_bucket"
        );

        assert_eq!(
            parse_session_sort(&BTreeMap::new()).unwrap(),
            SessionSort::Tokens
        );
        assert_eq!(
            parse_session_sort(&parse_query("sort=").unwrap()).unwrap(),
            SessionSort::Tokens
        );
        assert_eq!(
            parse_session_sort(&parse_query("sort=duration").unwrap()).unwrap(),
            SessionSort::Duration
        );
        assert_eq!(
            parse_session_sort(&parse_query("sort=friction").unwrap()).unwrap(),
            SessionSort::Friction
        );
        assert_eq!(
            parse_session_sort(&parse_query("sort=cost").unwrap())
                .unwrap_err()
                .code,
            "invalid_sort"
        );
    }
}
