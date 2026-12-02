---
description: Origin is not ours to write to — pushes, PRs, and any visible write to origin require the user's explicit per-action permission
---

# Remote Origin Discipline — Read-Only Until Explicitly Permitted

`origin` (`lambdalisue/cclens`) is someone else's repository; `fork`
(`armaniacs/saniwalens`) is the user's own. A write to `origin` notifies its
maintainer and becomes part of the public record even if the PR is closed
afterwards. Treat `origin` as read-only by default.

## The rule

Never write to `origin` — `git push` (including force-push), branch creation
or deletion, `gh pr create` / `close` / `comment` / `review`, issues,
releases — unless the user explicitly permits that exact action, in that
moment.

- **Explicit permission means the user's own words name the action and the
  target.** "commitして" permits the local commit only. "PRつくった？" is a
  status question — answer it, do not act on it. Clicking a menu option the
  agent composed counts only when that option names the remote and the action
  and carries no "Recommended" marking.
- **Ask without recommending.** When work looks ready to publish, state the
  branch state and wait. The remote target is its own question, never bundled
  into a general "shall I make a PR?".
- **A grant is per-action.** "push して" is one push of the named branch; it
  does not extend to PR creation, comments, or further pushes.
- **`gh` defaults to origin here.** When a PR or API write to the fork is
  approved, pass `--repo armaniacs/saniwalens` explicitly; bare `gh` commands
  resolve to `origin`.
- **`fork` is gentler, not free.** It is the user's repo, but a push still
  publishes; confirm the first push of new work, then do not re-ask for
  routine re-pushes the user has already ordered.

Background: PR #41 against `origin` was opened (and later closed with an
apology) because the agent inferred a "convention" from merged PR history and
bundled the origin target into a recommended option. Incident date:
2026-12-02.
