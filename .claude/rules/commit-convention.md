---
description: Conventional Commits format and scope convention for this repo
---

# Commit Convention — Conventional Commits

All commits follow [Conventional Commits](https://www.conventionalcommits.org/).

## Format

```
<type>(<scope>): <subject>

<body>

<footer>
```

- `subject`: imperative mood, lower-case start, no trailing period, ≤ 70 chars.
- `body`: focus on **why**, not what — the diff already shows what.
- Breaking changes: `BREAKING CHANGE:` in the footer, or `type!`.

## Allowed types

Single source of truth is `ALLOWED_TYPES` in
`.github/scripts/commit_title_lint.py` (mirrored by the `PR title
convention` CI check) — `feat`, `fix`, `refactor`, `perf`, `test`,
`docs`, `build`, `ci`, `chore`. Do not restate the list here; update the
script and this pointer stays correct.

## Scope convention

Scope is **derived from the area actually touched**, not chosen from a frozen
list — the module layout is still emerging, so this doc does not pin it down
prematurely. Rules:

- Use the lowercase name of the module or surface the change centers on (for
  example the Cargo module under `src/`, or `spec` for `SPEC.md`).
- A change spanning several areas with one purpose may omit the scope:
  `refactor: ...`.
- Keep scopes stable once they appear — reuse an existing scope rather than
  coining a synonym. When a genuinely new top-level area lands, that is the
  signal to add it here in the same change.

Do not invent a scope for a stage that does not exist yet. If a change does not
fit any existing scope and is not introducing a new area, omit the scope.

## PR titles

Same shape as a commit, enforced by CI as the `PR title convention` check
(`.github/scripts/commit_title_lint.py`): compose and lint the title before
pushing with `python3 .github/scripts/commit_title_lint.py "<title>"`.
The subject must start lowercase (`char::islower()` — a CJK opening character
fails, seen on PR #45). Retitling fires a fresh check; rerunning an older run
replays its push-time payload, so prefer the fresh run.
