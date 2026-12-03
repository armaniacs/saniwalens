import { test, expect, type Page, type Route } from "@playwright/test";
import { makeTempHome } from "../helpers/seed.js";
import { startWeb, stopWeb, type WebServer } from "../helpers/server.js";
import { gotoWithExchange } from "../helpers/auth.js";

let srv!: WebServer;

test.beforeEach(async () => {
  const home = await makeTempHome("confirm-modal-keys");
  srv = await startWeb(home);
});

test.afterEach(async () => {
  await stopWeb(srv);
});

/**
 * The generated briefing the stub serves. Any version after 1 changes a
 * heading line so a regeneration is visible in the preview text.
 */
function briefingPayload(version: number) {
  const heading = version === 1 ? "Current state" : "Current state v2";
  const briefing = [
    "# saniwalens analysis",
    "",
    `## ${heading}`,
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
    await route.fulfill({
      status: 200,
      contentType: "application/json",
      body: JSON.stringify(briefingPayload(requests.length)),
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

/** An edited draft that keeps none of the generated headings: the skeleton confirm's trigger. */
const SKELETON_DRAFT = "plain notes only\n- no headings here";

/**
 * Leave the optimize tab while an armed modal covers the page. The overlay
 * blocks real clicks on the nav (that is its job), so the departure is
 * dispatched on the nav tab itself: the state-level tab switch the modal
 * lifecycle must survive. `#nav-tab-optimize` returns.
 */
async function switchTab(page: Page, tab: string) {
  await page.locator(`#nav-tab-${tab}`).evaluate((el) => (el as HTMLElement).click());
}

/**
 * The whole plan pipeline in routes: a start that accepts at once, an event
 * stream that ends as soon as it opens, and a result with one applicable
 * change. The apply route counts what the client sent ― the dry-run preview
 * is expected, a real apply must never happen in these tests. `delayMs`
 * holds the dry-run response back so a test can leave the tab while it is
 * in flight.
 */
async function stubPlanPipeline(page: Page, jobId: string, delayMs = 0) {
  const target = "/tmp/saniwalens-e2e-confirm/synthetic-skill/SKILL.md";
  await page.route("**/api/optimize/plan", async (route) => {
    await route.fulfill({
      status: 200,
      contentType: "application/json",
      body: JSON.stringify({ job_id: jobId }),
    });
  });
  await page.route(`**/api/jobs/${jobId}/events`, async (route) => {
    await route.fulfill({
      status: 200,
      contentType: "text/event-stream",
      body: "event: done\ndata: {}\n\n",
    });
  });
  await page.route(`**/api/optimize/plans/${jobId}`, async (route) => {
    await route.fulfill({
      status: 200,
      contentType: "application/json",
      body: JSON.stringify({
        job_id: jobId,
        plan_path: `/tmp/saniwalens-e2e-confirm/plans/plan-${jobId}.md`,
        applicable: [
          {
            path: target,
            expected_sha256: "0".repeat(64),
            before_text: "before\n",
            after_text: "after\n",
            diff: [
              { kind: "del", text: "before" },
              { kind: "add", text: "after" },
            ],
          },
        ],
        proposal_only: [],
      }),
    });
  });
  const applies: { dry_run: boolean }[] = [];
  await page.route("**/api/optimize/apply", async (route) => {
    const body = (route.request().postDataJSON() ?? {}) as { dry_run?: boolean };
    applies.push({ dry_run: Boolean(body.dry_run) });
    if (delayMs > 0) {
      await new Promise((resolve) => setTimeout(resolve, delayMs));
    }
    await route.fulfill({
      status: 200,
      contentType: "application/json",
      body: JSON.stringify({ dry_run: true, would_apply: [target] }),
    });
  });
  return applies;
}

test("Escape declines the skeleton confirm and returns focus to the plan button", async ({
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
  await expect(page.locator(".briefing-text")).toContainText("Current state");

  const planButton = page.getByRole("button", { name: "Generate plan from the edited briefing" });
  const modal = page.locator(".modal-overlay[role=dialog]");
  await applyDraft(page, SKELETON_DRAFT);

  await planButton.click();
  await expect(modal).toBeVisible();
  // Initial focus sits on the safe side: Back declines, never the plan.
  const back = modal.getByRole("button", { name: "Back", exact: true });
  await expect(back).toBeFocused();

  // Escape takes the decline path: the modal closes and no plan request
  // goes out.
  await page.keyboard.press("Escape");
  await expect(modal).toHaveCount(0);
  expect(planRequests).toHaveLength(0);
  // Focus is back on the trigger that armed the confirm.
  await expect(planButton).toBeFocused();

  // The confirm is ask-again, not one-shot: re-arming works.
  await planButton.click();
  await expect(modal).toBeVisible();
  await expect(back).toBeFocused();
  await page.keyboard.press("Escape");
  await expect(modal).toHaveCount(0);
  expect(planRequests).toHaveLength(0);
});

test("Tab cycles inside the confirm and never reaches the page behind it", async ({ page }) => {
  await stubBriefing(page);
  await openOptimize(page);
  await page.getByRole("button", { name: "Generate briefing" }).click();
  await expect(page.locator(".briefing-text")).toContainText("Current state");
  await applyDraft(page, SKELETON_DRAFT);

  const modal = page.locator(".modal-overlay[role=dialog]");
  await page.getByRole("button", { name: "Generate plan from the edited briefing" }).click();
  await expect(modal).toBeVisible();
  const back = modal.getByRole("button", { name: "Back", exact: true });
  const go = modal.getByRole("button", { name: "Generate the plan anyway" });
  await expect(back).toBeFocused();

  // Back -> ok (wrap forward), ok -> back (natural order), and the shift
  // direction wraps the same way. The cycle stays on the dialog's two
  // controls; the tablist and the fields behind the overlay are unreachable.
  await page.keyboard.press("Tab");
  await expect(go).toBeFocused();
  await page.keyboard.press("Tab");
  await expect(back).toBeFocused();
  await page.keyboard.press("Shift+Tab");
  await expect(go).toBeFocused();
  await page.keyboard.press("Shift+Tab");
  await expect(back).toBeFocused();
  await expect(go).toBeEnabled();
});

test("Escape declines the discard confirm and keeps the draft", async ({ page }) => {
  const briefRequests = await stubBriefing(page);
  await openOptimize(page);
  await page.getByRole("button", { name: "Generate briefing" }).click();
  await expect(page.locator(".briefing-text")).toContainText("Current state");
  await applyDraft(page, "# saniwalens analysis\n\n## Mine\n- edited");

  const genButton = page.getByRole("button", { name: "Generate briefing" });
  const modal = page.locator(".modal-overlay[role=dialog]");
  await genButton.click();
  await expect(modal).toBeVisible();
  await expect(modal).toContainText("will be discarded and the briefing regenerated");
  const back = modal.getByRole("button", { name: "Back", exact: true });
  await expect(back).toBeFocused();

  // Escape declines: the draft survives, no re-render was asked for.
  await page.keyboard.press("Escape");
  await expect(modal).toHaveCount(0);
  expect(briefRequests).toHaveLength(1);
  await expect(page.locator(".briefing-preview .pill")).toHaveText("Edited");
  await expect(genButton).toBeFocused();
});

test("Escape declines the apply confirm and the apply request never goes out", async ({ page }) => {
  const applies = await stubPlanPipeline(page, "job-e2e-modal-escape");
  await openOptimize(page);
  await page.getByRole("button", { name: "Generate plan" }).click();
  await expect(page.locator(".opt-change")).toBeVisible();

  const applyButton = page.getByRole("button", { name: "Apply selected (1)" });
  const modal = page.locator(".modal-overlay[role=dialog]");
  await applyButton.click();
  await expect(modal).toBeVisible();
  await expect(modal).toContainText("1 file(s) will be updated");
  const back = modal.getByRole("button", { name: "Back", exact: true });
  await expect(back).toBeFocused();

  // Tab once: the cycle reaches the apply button and stops there.
  await page.keyboard.press("Tab");
  await expect(modal.getByRole("button", { name: "Apply with backup" })).toBeFocused();

  // Escape declines: the modal closes, only the dry-run preview ever went
  // out, and focus is back on the Apply trigger.
  await page.keyboard.press("Escape");
  await expect(modal).toHaveCount(0);
  expect(applies).toEqual([{ dry_run: true }]);
  await expect(applyButton).toBeFocused();

  // Re-clicking re-arms the modal: the confirm is a fresh decision (its own
  // dry-run rides along, still nothing but previews).
  await applyButton.click();
  await expect(modal).toBeVisible();
  await expect(back).toBeFocused();
  await page.keyboard.press("Escape");
  await expect(modal).toHaveCount(0);
  expect(applies).toHaveLength(2);
  expect(applies.every((a) => a.dry_run)).toBe(true);
});

test("leaving the optimize tab disarms the briefing confirm without running anything", async ({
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
  await expect(page.locator(".briefing-text")).toContainText("Current state");

  const planButton = page.getByRole("button", { name: "Generate plan from the edited briefing" });
  const modal = page.locator(".modal-overlay[role=dialog]");
  await applyDraft(page, SKELETON_DRAFT);
  await planButton.click();
  await expect(modal).toBeVisible();

  // Leave for another tab: the armed confirm must not survive the round
  // trip.
  await switchTab(page, "overview");
  await expect(modal).toHaveCount(0);
  await switchTab(page, "optimize");
  await expect(page.locator(".briefing-preview .pill")).toHaveText("Edited");
  await expect(modal).toHaveCount(0);
  expect(planRequests).toHaveLength(0);

  // Coming back asks for a fresh decision: the plan button re-arms the
  // confirm, and nothing runs until it is accepted.
  await planButton.click();
  await expect(modal).toBeVisible();
  expect(planRequests).toHaveLength(0);
  await modal.getByRole("button", { name: "Back", exact: true }).click();
  await expect(modal).toHaveCount(0);
  expect(planRequests).toHaveLength(0);
});

test("leaving the optimize tab disarms the apply preview, and returning asks for a fresh click", async ({
  page,
}) => {
  const applies = await stubPlanPipeline(page, "job-e2e-modal-nav", 400);
  await openOptimize(page);
  await page.getByRole("button", { name: "Generate plan" }).click();
  await expect(page.locator(".opt-change")).toBeVisible();

  const applyButton = page.getByRole("button", { name: "Apply selected (1)" });
  const modal = page.locator(".modal-overlay[role=dialog]");

  // An arm that lands after the departure is dropped too: the dry-run is
  // still in flight when the user leaves, and its response must not arm a
  // modal for a context they can no longer see. (The dry-run route holds
  // the response back, so the request is observable before the leave, and
  // the departure wait is that response's arrival, not a fixed sleep.)
  const dryRunLanded = page.waitForResponse("**/api/optimize/apply");
  await applyButton.click();
  await expect.poll(() => applies.length).toBe(1);
  await switchTab(page, "overview");
  await dryRunLanded;
  await switchTab(page, "optimize");
  await expect(page.locator(".opt-change")).toBeVisible();
  await expect(modal).toHaveCount(0);
  expect(applies).toEqual([{ dry_run: true }]);

  // An arm that exists at the departure is dropped as well: armed modal,
  // leave, come back, and the modal is not re-presented. (The re-click
  // fired its own dry-run: two previews, and still nothing but dry-runs.)
  await applyButton.click();
  await expect(modal).toBeVisible();
  expect(applies).toHaveLength(2);
  await switchTab(page, "overview");
  await expect(modal).toHaveCount(0);
  await switchTab(page, "optimize");
  await expect(page.locator(".opt-change")).toBeVisible();
  await expect(modal).toHaveCount(0);

  // A fresh click re-arms: the flow restarts, nothing auto-runs.
  await applyButton.click();
  await expect(modal).toBeVisible();
  const back = modal.getByRole("button", { name: "Back", exact: true });
  await expect(back).toBeFocused();
  await page.keyboard.press("Escape");
  await expect(modal).toHaveCount(0);
  expect(applies).toHaveLength(3);
  expect(applies.every((a) => a.dry_run)).toBe(true);
});
