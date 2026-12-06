# Embedded JS Assets Are Build Inputs

The JS under `src/web/assets/` is embedded via `include_str!` in
`src/web/assets.rs`, and Rust-side tests assert on the embedded bytes
(`tests/web_asset_contracts.rs`). After any `src/web/assets/**` change —
including comment-only edits and i18n key additions — run the full
`cargo test`, not just `web-check`: the JS-only gates cannot see what the
binary embeds (real case: a new i18n key passed `web-check` and tripped the
Rust dead-key gate; repaired in `f65d21e`).
