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

/** One dialog with a per-call verdict: decline first, flip `accept` to pass. */
function collectDialogs(page: Page, accept: { value: boolean }) {
  const dialogs: { type: string; message: string }[] = [];
  page.on("dialog", (dialog) => {
    dialogs.push({ type: dialog.type(), message: dialog.message() });
    if (accept.value) {
      void dialog.accept();
    } else {
      void dialog.dismiss();
    }
  });
  return dialogs;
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

  await page.getByRole("button", { name: "Edit", exact: true }).click();
  const edited = "plain notes only\n- no headings here";
  await page.locator(".briefing-edit-textarea").fill(edited);
  await page.getByRole("button", { name: "Use this text" }).click();

  const warn = page.locator(".briefing-skeleton-warn");
  await expect(warn).toBeVisible();
  await expect(warn).toContainText("## headings");

  const accept = { value: false };
  const dialogs = collectDialogs(page, accept);
  const planButton = page.getByRole("button", { name: "Generate plan from the edited briefing" });

  // Declining the confirm never starts the run.
  await planButton.click();
  expect(planRequests).toHaveLength(0);
  expect(dialogs).toHaveLength(1);
  expect(dialogs[0].type).toBe("confirm");
  expect(dialogs[0].message).toContain("## headings");

  // Accepting runs the plan with the edited text as-is (never refused).
  accept.value = true;
  await planButton.click();
  await expect.poll(() => planRequests.length).toBe(1);
  expect(dialogs).toHaveLength(2);
  expect(planRequests[0].briefing).toBe(edited);
});

test("regenerating over a dirty draft confirms the discard, then swaps the preview", async ({
  page,
}) => {
  const briefRequests = await stubBriefing(page);
  await openOptimize(page);
  await page.getByRole("button", { name: "Generate briefing" }).click();
  await expect(page.locator(".briefing-text")).toContainText("## Current state");

  await page.getByRole("button", { name: "Edit", exact: true }).click();
  await page.locator(".briefing-edit-textarea").fill("# saniwalens analysis\n\n## Mine\n- edited");
  await page.getByRole("button", { name: "Use this text" }).click();
  await expect(page.locator(".briefing-preview .pill")).toHaveText("Edited");

  const accept = { value: false };
  const dialogs = collectDialogs(page, accept);
  const genButton = page.getByRole("button", { name: "Generate briefing" });

  // Declining keeps the draft: the badge stays, nothing is re-rendered.
  await genButton.click();
  expect(dialogs).toHaveLength(1);
  expect(dialogs[0].message).toContain("Discard the edited briefing");
  expect(briefRequests).toHaveLength(1);
  await expect(page.locator(".briefing-preview .pill")).toHaveText("Edited");

  // Accepting discards the draft and lands the freshly generated text.
  accept.value = true;
  await genButton.click();
  await expect(page.locator(".briefing-text")).toContainText("## Current state v2");
  await expect(page.locator(".briefing-preview .pill")).toHaveCount(0);
  expect(dialogs).toHaveLength(2);
});
