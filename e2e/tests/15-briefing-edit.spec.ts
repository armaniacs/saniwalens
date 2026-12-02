import { test, expect, type Page, type Route } from "@playwright/test";
import { makeTempHome } from "../helpers/seed.js";
import { startWeb, stopWeb, type WebServer } from "../helpers/server.js";
import { gotoWithExchange } from "../helpers/auth.js";

let srv!: WebServer;

test.beforeEach(async () => {
  const home = await makeTempHome("briefing-edit");
  srv = await startWeb(home);
});

test.afterEach(async () => {
  await stopWeb(srv);
});

/**
 * The generated briefing the stub serves. Version 1 is the first render, any
 * later version changes a heading line so a regeneration is visible in the
 * preview text.
 */
function briefingPayload(version: number) {
  const heading = version === 1 ? "## Current state" : "## Current state v2";
  const briefing = [
    "# saniwalens analysis",
    "",
    heading,
    "- a",
    "",
    "## Orders",
    "- none",
  ].join("\n");
  return {
    harness: "opencode",
    mode: "headless",
    scope: "all",
    language: "en",
    briefing,
    directives: [],
    summary: { projects: [], global: { friction: 0, unused: 0, always_on_heavy: 0 } },
    cli_command: `saniwalens optimize --harness opencode --briefing-version v${version}`,
  };
}

/** Fulfill every briefing render; returns the array counting the requests. */
async function stubBriefing(page: Page) {
  const requests: number[] = [];
  await page.route("**/api/optimize/briefing", async (route: Route) => {
    requests.push(requests.length + 1);
    const version = requests.length;
    await route.fulfill({
      status: 200,
      contentType: "application/json",
      body: JSON.stringify(briefingPayload(version)),
    });
  });
  return requests;
}

async function openOptimize(page: Page) {
  await gotoWithExchange(page, srv.launchUrl);
  await page.locator("#nav-tab-optimize").click();
  await expect(page.locator(".directives-box")).toBeVisible();
}

async function applyDraft(page: Page, edited: string) {
  await page.getByRole("button", { name: "Edit", exact: true }).click();
  await page.locator(".briefing-edit-textarea").fill(edited);
  await page.getByRole("button", { name: "Use this text" }).click();
  await expect(page.locator(".briefing-preview .pill")).toHaveText("Edited");
}

test("an applied draft shows the badge and diff and plans with the briefing body", async ({
  page,
}) => {
  await stubBriefing(page);
  const planRequests: Record<string, unknown>[] = [];
  await page.route("**/api/optimize/plan", async (route) => {
    planRequests.push((route.request().postDataJSON() ?? {}) as Record<string, unknown>);
    await route.abort();
  });
  await openOptimize(page);
  await page.getByRole("button", { name: "Generate briefing" }).click();
  await expect(page.locator(".briefing-text")).toContainText("## Current state");
  // Before the edit: no edited badge, and the plain plan label.
  await expect(page.locator(".briefing-preview .pill")).toHaveCount(0);

  await page.getByRole("button", { name: "Edit", exact: true }).click();
  const editor = page.locator(".briefing-edit-textarea");
  await expect(editor).toBeVisible();
  await expect(editor).toHaveAttribute("spellcheck", "false");
  await expect(editor).toHaveAttribute("aria-label", "Edit the briefing text");
  // The editor opens with the generated text, not empty.
  await expect(editor).toHaveValue(/## Current state/);
  const edited = [
    "# saniwalens analysis",
    "",
    "## Current state",
    "- b",
    "",
    "## Orders",
    "- keep skills",
  ].join("\n");
  await editor.fill(edited);
  await page.getByRole("button", { name: "Use this text" }).click();

  // Applied: back to the read-only preview with the edited text, the badge,
  // and the row-diff summary (+2/-2: two replaced lines).
  await expect(page.locator(".briefing-text")).toContainText("- keep skills");
  await expect(page.locator(".briefing-preview .pill")).toHaveText("Edited");
  await expect(page.locator(".briefing-diff summary")).toHaveText("+2/-2 lines");
  // The plan start renames to the edited-briefing action, and the CLI
  // repro command carries the generated-only note.
  await expect(
    page.getByRole("button", { name: "Generate plan from the edited briefing" }),
  ).toBeVisible();
  await expect(page.locator(".briefing-cli-note")).toContainText(
    "reproduces the generated briefing",
  );

  await page.getByRole("button", { name: "Generate plan from the edited briefing" }).click();
  await expect.poll(() => planRequests.length).toBeGreaterThan(0);
  expect(planRequests[0].briefing).toBe(edited);
  expect(planRequests[0].directives).toBeUndefined();
});

test("an edit that keeps none of the generated headings warns and confirms the plan", async ({
  page,
}) => {
  await stubBriefing(page);
  const planRequests: Record<string, unknown>[] = [];
  await page.route("**/api/optimize/plan", async (route) => {
    planRequests.push((route.request().postDataJSON() ?? {}) as Record<string, unknown>);
    await route.abort();
  });
  await openOptimize(page);
  await page.getByRole("button", { name: "Generate briefing" }).click();
  await expect(page.locator(".briefing-text")).toBeVisible();

  const edited = "plain notes only\n- no headings here";
  await applyDraft(page, edited);

  const warn = page.locator(".briefing-skeleton-warn");
  await expect(warn).toBeVisible();
  await expect(warn).toContainText("## headings");

  const planButton = page.getByRole("button", { name: "Generate plan from the edited briefing" });
  const modal = page.locator(".modal-overlay[role=dialog]");

  // Declining the confirm never starts the run: Back closes it, and no
  // plan request goes out.
  await planButton.click();
  await expect(modal).toBeVisible();
  await expect(modal).toContainText("## headings");
  await modal.getByRole("button", { name: "Back" }).click();
  await expect(modal).toHaveCount(0);
  expect(planRequests).toHaveLength(0);

  // Accepting runs the plan with the edited text as-is (never refused).
  await planButton.click();
  await expect(modal).toBeVisible();
  await modal.getByRole("button", { name: "Generate the plan anyway" }).click();
  await expect.poll(() => planRequests.length).toBe(1);
  await expect(modal).toHaveCount(0);
  expect(planRequests[0].briefing).toBe(edited);
});

test("regenerating over a dirty draft confirms the discard, then swaps the preview", async ({
  page,
}) => {
  const briefRequests = await stubBriefing(page);
  await openOptimize(page);
  await page.getByRole("button", { name: "Generate briefing" }).click();
  await expect(page.locator(".briefing-text")).toContainText("## Current state");

  await applyDraft(page, "# saniwalens analysis\n\n## Mine\n- edited");

  const genButton = page.getByRole("button", { name: "Generate briefing" });
  const modal = page.locator(".modal-overlay[role=dialog]");

  // Declining keeps the draft: Back closes the modal, the badge stays, and
  // nothing is re-rendered.
  await genButton.click();
  await expect(modal).toBeVisible();
  await expect(modal).toContainText("will be discarded and the briefing regenerated");
  await modal.getByRole("button", { name: "Back" }).click();
  await expect(modal).toHaveCount(0);
  expect(briefRequests).toHaveLength(1);
  await expect(page.locator(".briefing-preview .pill")).toHaveText("Edited");

  // Accepting discards the draft and lands the freshly generated text.
  await genButton.click();
  await expect(modal).toBeVisible();
  await modal.getByRole("button", { name: "Discard and regenerate" }).click();
  await expect(page.locator(".briefing-text")).toContainText("## Current state v2");
  await expect(page.locator(".briefing-preview .pill")).toHaveCount(0);
  await expect(modal).toHaveCount(0);
  expect(briefRequests).toHaveLength(2);
});

test("canceling the editor reverts the preview to the generated text", async ({
  page,
}) => {
  await stubBriefing(page);
  await openOptimize(page);
  await page.getByRole("button", { name: "Generate briefing" }).click();
  await expect(page.locator(".briefing-text")).toContainText("## Current state");

  // Canceling a first edit leaves no draft: the generated text stays, with
  // no edited badge and no diff summary.
  await page.getByRole("button", { name: "Edit", exact: true }).click();
  await page.locator(".briefing-edit-textarea").fill("half-typed nonsense");
  await page.getByRole("button", { name: "Cancel" }).click();
  await expect(page.locator(".briefing-edit-textarea")).toHaveCount(0);
  await expect(page.locator(".briefing-preview .pill")).toHaveCount(0);
  await expect(page.locator(".briefing-diff")).toHaveCount(0);
  await expect(page.locator(".briefing-text")).toContainText("## Current state");

  // Canceling an edit opened over an applied draft discards the draft too:
  // badge and diff go, and the preview reverts to the generated version.
  await applyDraft(page, "# saniwalens analysis\n\n## Mine\n- edited");
  await page.getByRole("button", { name: "Edit", exact: true }).click();
  await page.locator(".briefing-edit-textarea").fill("revert this as well");
  await page.getByRole("button", { name: "Cancel" }).click();
  await expect(page.locator(".briefing-preview .pill")).toHaveCount(0);
  await expect(page.locator(".briefing-diff")).toHaveCount(0);
  await expect(page.locator(".briefing-text")).toContainText("## Current state");
  await expect(page.locator(".briefing-text")).not.toContainText("## Mine");
});

test("editing through a briefing settle keeps the focus and caret in place", async ({
  page,
}) => {
  // The second render (the one triggered while the editor is open) answers
  // late, so the caret can be placed mid-request and must survive the
  // settle's repaint.
  const briefRequests: number[] = [];
  await page.route("**/api/optimize/briefing", async (route: Route) => {
    briefRequests.push(briefRequests.length + 1);
    if (briefRequests.length === 2) {
      await new Promise((resolve) => setTimeout(resolve, 500));
    }
    await route.fulfill({
      status: 200,
      contentType: "application/json",
      body: JSON.stringify(briefingPayload(briefRequests.length)),
    });
  });
  await openOptimize(page);
  await page.getByRole("button", { name: "Generate briefing" }).click();
  await expect(page.locator(".briefing-text")).toContainText("## Current state");

  await page.getByRole("button", { name: "Edit", exact: true }).click();
  const editor = page.locator(".briefing-edit-textarea");
  await expect(editor).toBeVisible();

  // A regeneration starts while the editor is open (no applied draft, so no
  // discard confirm). While it is in flight, the caret goes to the middle
  // of the text.
  await page.getByRole("button", { name: "Generate briefing" }).click();
  await expect(page.getByRole("button", { name: "Generating briefing..." })).toBeDisabled();
  await editor.focus();
  await editor.evaluate((el) => el.setSelectionRange(2, 16));
  await expect(editor).toBeFocused();
  // The caret was placed mid-request: the settle has not landed yet.
  await expect(page.getByRole("button", { name: "Generating briefing..." })).toBeDisabled();

  // The settle repaints the editor from the mirrored state: the focus and
  // the caret must land back where they were, with the typed text intact.
  await expect(page.getByRole("button", { name: "Generate briefing" })).toBeEnabled();
  await expect(editor).toBeFocused();
  expect(await editor.evaluate((el) => [el.selectionStart, el.selectionEnd])).toEqual([2, 16]);
  await expect(editor).toHaveValue(/## Current state\n/);
});

test("changing the target while editing keeps the focus and caret in place", async ({
  page,
}) => {
  await stubBriefing(page);
  await openOptimize(page);
  await page.getByRole("button", { name: "Generate briefing" }).click();
  await expect(page.locator(".briefing-text")).toContainText("## Current state");

  await page.getByRole("button", { name: "Edit", exact: true }).click();
  const editor = page.locator(".briefing-edit-textarea");
  await expect(editor).toBeVisible();
  await editor.focus();
  await editor.evaluate((el) => el.setSelectionRange(4, 12));
  await expect(editor).toBeFocused();

  // A target change repaints the whole tab; the open editor must come back
  // with its focus and caret, and its text.
  const select = page.locator("#opt-harness");
  const current = await select.inputValue();
  await select.selectOption(current === "claude" ? "opencode" : "claude");
  await expect(editor).toBeFocused();
  expect(await editor.evaluate((el) => [el.selectionStart, el.selectionEnd])).toEqual([4, 12]);
  await expect(editor).toHaveValue(/## Current state/);
});

test("a whitespace-only draft's confirm announces the empty result and still sends", async ({
  page,
}) => {
  await stubBriefing(page);
  const planRequests: Record<string, unknown>[] = [];
  await page.route("**/api/optimize/plan", async (route) => {
    planRequests.push((route.request().postDataJSON() ?? {}) as Record<string, unknown>);
    // The server's real empty-verdict shape (the same body the UI's
    // failure-display path consumes: code + message under `error`).
    await route.fulfill({
      status: 400,
      contentType: "application/json",
      body: JSON.stringify({
        error: {
          code: "briefing_empty",
          message: "the edited briefing must not be empty",
        },
      }),
    });
  });
  await openOptimize(page);
  await page.getByRole("button", { name: "Generate briefing" }).click();
  await expect(page.locator(".briefing-text")).toContainText("## Current state");

  // Every heading stripped down to whitespace: the headings-lost confirm
  // arms, and its copy announces the empty result the server will rule on.
  await applyDraft(page, "   \n  ");

  const planButton = page.getByRole("button", { name: "Generate plan from the edited briefing" });
  const modal = page.locator(".modal-overlay[role=dialog]");
  await planButton.click();
  await expect(modal).toBeVisible();
  await expect(modal).toContainText("the briefing body will be empty");

  // Accepting is never a client-side refusal: the whitespace draft rides
  // verbatim, and the server's 400 briefing_empty lands in the existing
  // plan error area.
  await modal.getByRole("button", { name: "Generate the plan anyway" }).click();
  await expect.poll(() => planRequests.length).toBe(1);
  expect(planRequests[0].briefing).toBe("   \n  ");
  await expect(page.locator(".banner-danger")).toContainText(
    "Plan failed: the edited briefing must not be empty",
  );
});

test("a draft and a directive together refuse the plan start and keep both", async ({
  page,
}) => {
  const briefRequests = await stubBriefing(page);
  const planRequests: Record<string, unknown>[] = [];
  await page.route("**/api/optimize/plan", async (route) => {
    planRequests.push((route.request().postDataJSON() ?? {}) as Record<string, unknown>);
    // The server's real exclusive-verdict shape (the same body the UI's
    // failure-display path consumes: code + message under `error`).
    await route.fulfill({
      status: 400,
      contentType: "application/json",
      body: JSON.stringify({
        error: {
          code: "briefing_directives_conflict",
          message: "send either an edited briefing or directives, not both",
        },
      }),
    });
  });
  const jobRequests: number[] = [];
  await page.route("**/api/jobs/**", async (route) => {
    jobRequests.push(jobRequests.length + 1);
    await route.abort();
  });
  await openOptimize(page);
  await page.getByRole("button", { name: "Generate briefing" }).click();
  await expect(page.locator(".briefing-text")).toContainText("## Current state");

  // The draft is applied first, then the order joins it. The add rebuilds
  // the briefing (second render), and the draft keeps the rebuilt base's
  // "## Current state v2" heading, so the headings-lost confirm (the
  // separate skeleton scenario) stays out of this refusal path.
  const edited = "# saniwalens analysis\n\n## Current state v2\n- edited";
  await applyDraft(page, edited);
  const input = page.locator(".directive-input");
  await input.fill("keep skills");
  await input.press("Enter");
  await expect(page.locator(".directives-list .directive-text")).toHaveText("keep skills");
  await expect.poll(() => briefRequests.length).toBe(2);
  // Adding the order never dropped the applied draft.
  await expect(page.locator(".briefing-preview .pill")).toHaveText("Edited");

  await page.getByRole("button", { name: "Generate plan from the edited briefing" }).click();

  // The start really carried both documents, and the structured error came
  // back onto the plan error region.
  await expect.poll(() => planRequests.length).toBe(1);
  expect(planRequests[0].briefing).toBe(edited);
  expect(planRequests[0].directives).toEqual(["keep skills"]);
  await expect(page.locator(".banner-danger")).toHaveCount(1);
  await expect(page.locator(".banner-danger")).toContainText(
    "Plan failed: send either an edited briefing or directives, not both",
  );
  // No run ever started: no progress track, no job polling, and the plan
  // button is ready again.
  await expect(page.locator(".progress-track")).toHaveCount(0);
  expect(jobRequests).toHaveLength(0);
  await expect(
    page.getByRole("button", { name: "Generate plan from the edited briefing" }),
  ).toBeVisible();
  // The refusal never touches the documents themselves: draft and directive
  // both survive it.
  await expect(page.locator(".briefing-preview .pill")).toHaveText("Edited");
  await expect(page.locator(".directives-list .directive-row")).toHaveCount(1);
});
