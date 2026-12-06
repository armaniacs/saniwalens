# CLI View Addition ― The Acceptance Criteria Every View PBI Carries

The view-landing rule lives in `docs/specs/architecture.md` (one file per view
under `src/cli/views/`, shell keeps dispatch) and is enforced by
`tests/cli_mod_line_budget.rs` (budget), `tests/cli_help_golden.rs` (`--help`
capture + JSON contract), and the view's own golden test — not by this file.

Every PBI that adds a `Command` variant (a view) states, in its acceptance
criteria: the view file under `src/cli/views/` in the same PR; the `--help`
capture row; the JSON golden; the spec updates. For the full template, see the
history of the last view-addition PBI.
