//! Read and rewrite the tool's own config file (`docs/specs/cli.md`).
//!
//! With no `--set` the command prints the file; with `--set` it validates
//! and persists through `config_file::apply_config_update`, so the
//! validation wording and the line-preserving upsert can never drift between
//! the CLI and the native GUI, which reads through the same loader. The
//! JSON output is the `ConfigResponse` struct serialized, so a CLI
//! `--format json` and the GUI `get_config` IPC carry the same keys.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::{Context, Result};

use crate::adapter::config_file::{ConfigUpdate, apply_config_update, validate_config_update};
use crate::adapter::harness::Harness;
use crate::session_env::{SessionEnv, config_file_path};

use super::{Align, Format, TableSpec, emit_json};

/// One configured profile as exposed by the shared `ConfigResponse` (served
/// by `saniwalens config` and the GUI `get_config` IPC).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct ConfigProfile {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub harness: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub db: Option<String>,
}

/// Typed response returned by the shared `read_config_data`: the file's own
/// values plus the resolved effective defaults. Served by `saniwalens
/// config --format json` and the GUI `get_config` IPC — the same struct
/// serialized twice, never two shapes paraphrasing each other.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct ConfigResponse {
    pub exists: bool,
    pub path: Option<String>,
    pub default_harness: Option<String>,
    pub language: Option<String>,
    pub profiles: BTreeMap<String, ConfigProfile>,
    pub resolved_default_harness: &'static str,
    pub resolved_language: &'static str,
    pub language_source: &'static str,
}

/// Read the live `config.toml` and resolve the effective defaults through
/// the same precedence the CLI uses (flags aside: file, then builtins).
/// One loader (`config_file::load`) serves every reader, so all surfaces
/// share one parse policy.
pub fn read_config_data(env: &SessionEnv) -> Result<ConfigResponse> {
    let path = config_file_path(env.config_home, env.home);
    let file = match &path {
        Some(path) => crate::adapter::config_file::load(path)?,
        None => None,
    };
    // Same resolver the CLI uses, without flag overrides or the process
    // locale (deterministic for tests, so `resolved_*` answers what the
    // file alone resolves to).
    let resolved = crate::session_env::resolve_cli_with_language(None, None, None, None, env)?;
    let exists = file.is_some();
    let profiles = file
        .as_ref()
        .map(|file| {
            file.profiles
                .iter()
                .map(|(name, profile)| {
                    (
                        name.clone(),
                        ConfigProfile {
                            harness: profile.harness.clone(),
                            db: profile.db.as_ref().map(|db| db.display().to_string()),
                        },
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(ConfigResponse {
        exists,
        path: path.as_ref().map(|path| path.display().to_string()),
        default_harness: file.as_ref().and_then(|file| file.default_harness.clone()),
        language: file.as_ref().and_then(|file| file.language.clone()),
        profiles,
        resolved_default_harness: resolved.harness.label(),
        resolved_language: resolved.language.label(),
        language_source: resolved.language_source.label(),
    })
}

/// Which `config.toml` `db` a harness's store resolution may apply: only the
/// default harness's. A configured `db` names ONE harness's store file, so a
/// switched harness must never resolve to it — its analyze would open (and
/// `ReadWrite` materialize) the wrong store. Pure over its inputs, and the
/// single gate every store-resolving route goes through; `--db` precedence
/// is resolved by the caller, not here. `pub` so the GUI's harness switch
/// applies the same rule.
pub fn config_db_for_harness(
    harness: Harness,
    default_harness: Harness,
    config_db: Option<&Path>,
) -> Option<&Path> {
    (harness == default_harness).then_some(config_db).flatten()
}

/// Fold `--set KEY=VALUE` pairs into an update. Keys are `default_harness`,
/// `language`, or `profile.<name>` (each naming a harness); anything else is
/// refused before the file is even located, so a typo never looks like a
/// missing config dir.
pub(crate) fn build_update(sets: &[String]) -> Result<ConfigUpdate> {
    let mut update = ConfigUpdate::default();
    let mut profiles = BTreeMap::new();
    for arg in sets {
        let (key, value) = arg
            .split_once('=')
            .with_context(|| format!("invalid --set '{arg}' (expected KEY=VALUE)"))?;
        if key == "default_harness" {
            update.default_harness = Some(value.to_string());
        } else if key == "language" {
            update.language = Some(value.to_string());
        } else if let Some(name) = key.strip_prefix("profile.") {
            profiles.insert(name.to_string(), value.to_string());
        } else {
            anyhow::bail!(
                "unknown config key '{key}' (default_harness | language | profile.<name>)"
            );
        }
    }
    if !profiles.is_empty() {
        update.profiles = Some(profiles);
    }
    Ok(update)
}

/// One table row per known value: the file's own fields, then what the file
/// alone resolves to. Absent file values read `(unset)` rather than
/// vanishing, so an empty config still shows its shape.
pub(crate) fn config_rows(data: &ConfigResponse) -> Vec<Vec<String>> {
    let mut rows = vec![
        vec![
            "default_harness".to_string(),
            data.default_harness
                .clone()
                .unwrap_or("(unset)".to_string()),
        ],
        vec![
            "language".to_string(),
            data.language.clone().unwrap_or("(unset)".to_string()),
        ],
    ];
    for (name, profile) in &data.profiles {
        rows.push(vec![
            format!("profile.{name}"),
            profile.harness.clone().unwrap_or("(unset)".to_string()),
        ]);
    }
    rows.push(vec![
        "resolved_default_harness".to_string(),
        data.resolved_default_harness.to_string(),
    ]);
    rows.push(vec![
        "resolved_language".to_string(),
        format!("{} ({})", data.resolved_language, data.language_source),
    ]);
    rows
}

/// Run the `config` command: validate first (values before the file
/// location), persist when `--set` named anything, then print the resulting
/// config.
pub(crate) fn run_config(env: &SessionEnv, sets: Vec<String>, format: Format) -> Result<()> {
    let update = build_update(&sets)?;
    validate_config_update(&update).map_err(|error| anyhow::anyhow!("{error}"))?;
    let touched =
        update.default_harness.is_some() || update.language.is_some() || update.profiles.is_some();
    let path = config_file_path(env.config_home, env.home)
        .with_context(|| "no config file location (no XDG_CONFIG_HOME or HOME)")?;
    if touched {
        apply_config_update(&path, &update)?;
    }
    let data = read_config_data(env)?;
    if format == Format::Json {
        return emit_json(&serde_json::to_value(&data)?);
    }
    TableSpec {
        headers: &["key", "value"],
        aligns: &[Align::Left, Align::Left],
        rows: config_rows(&data),
    }
    .render(format);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_pairs_fold_into_an_update() {
        let update = build_update(&[
            "default_harness=kilocode".to_string(),
            "language=ja".to_string(),
            "profile.work=claude".to_string(),
        ])
        .unwrap();
        assert_eq!(update.default_harness.as_deref(), Some("kilocode"));
        assert_eq!(update.language.as_deref(), Some("ja"));
        let profiles = update.profiles.unwrap();
        assert_eq!(profiles.get("work").map(String::as_str), Some("claude"));
    }

    #[test]
    fn set_pair_without_an_equals_sign_is_refused() {
        let error = build_update(&["default_harness".to_string()]).unwrap_err();
        assert!(
            error
                .to_string()
                .contains("invalid --set 'default_harness'"),
            "unexpected: {error}"
        );
    }

    #[test]
    fn unknown_set_keys_name_the_vocabulary() {
        let error = build_update(&["db=x.db".to_string()]).unwrap_err();
        assert!(
            error.to_string().contains("unknown config key 'db'"),
            "unexpected: {error}"
        );
    }

    #[test]
    fn shared_validation_keeps_the_ipc_wording() {
        // The CLI renders this `Display` into stderr; the GUI maps
        // the same value to its notification. Both sides pin the other here.
        let update = ConfigUpdate {
            default_harness: Some("borg".to_string()),
            ..ConfigUpdate::default()
        };
        let error = validate_config_update(&update).unwrap_err();
        assert_eq!(error.code(), "invalid_harness");
        assert_eq!(
            error.to_string(),
            "unknown harness 'borg' (claude | opencode | kilocode)"
        );
    }
}
