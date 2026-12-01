import { test, expect, seedAuth, waitForHydrated, type Page } from "./fixtures";

async function openDashboard(page: Page) {
  await page.goto("/photon", { waitUntil: "domcontentloaded" });
  await waitForHydrated(page);
  const dash = page.getByTestId("photon-dashboard");
  await expect(dash).toBeVisible({ timeout: 60_000 });
  return dash;
}

/** A stat card's number, read from the grid's text ("Events in 24 h\n412"). */
async function statValue(page: Page, label: string): Promise<number> {
  const text = await page.getByTestId("photon-stats").innerText();
  const match = text.match(new RegExp(`${label}\\s*([\\d,]+)`));
  return match ? Number(match[1].replace(/,/g, "")) : NaN;
}

/** Subscription names listed on Needs attention. */
async function attentionNames(page: Page): Promise<string[]> {
  const rows = page.getByTestId("photon-needs-attention-row");
  return rows.evaluateAll((els) =>
    els.map((el) => el.querySelector("a")?.textContent?.trim() ?? ""),
  );
}

test.describe("e2e.dashboard", () => {
  test("e2e.dashboard.load_happy", async ({ page }) => {
    const seeded = await seedAuth(page, "admin");
    const dash = await openDashboard(page);
    await expect(dash.getByText("Photon", { exact: true }).first()).toBeVisible();
    const stats = page.getByTestId("photon-stats");
    await expect(stats).toBeVisible({ timeout: 60_000 });
    for (const label of ["Events in 24 h", "Topics", "Subscriptions", "Need attention"]) {
      await expect(stats.getByText(label, { exact: true })).toBeVisible();
    }
    // The real count: the bulk topic alone has more than the old 100-row cap.
    expect(await statValue(page, "Events in 24 h")).toBeGreaterThanOrEqual(
      seeded.fixtures.bulk_total,
    );

    const recent = page.getByTestId("photon-recent-events");
    await expect(recent.getByTestId("photon-recent-event-row")).toHaveCount(5, {
      timeout: 60_000,
    });
    for (const header of ["Event", "Topic", "Key", "Published"]) {
      await expect(recent.getByRole("columnheader", { name: header, exact: true })).toBeVisible();
    }
    await expect(recent.locator('a[href^="/photon/events/"]').first()).toBeVisible();
  });

  test("e2e.dashboard.needs_attention_lists_failing_and_stalled", async ({ page }) => {
    await seedAuth(page, "admin");
    await openDashboard(page);
    // The stalled fixture turns Stalled two seconds after boot; reload until it has.
    await expect
      .poll(
        async () => {
          await page.reload({ waitUntil: "domcontentloaded" });
          await waitForHydrated(page);
          await expect(page.getByTestId("photon-needs-attention-table")).toBeVisible({
            timeout: 60_000,
          });
          return attentionNames(page);
        },
        { timeout: 60_000 },
      )
      .toEqual(expect.arrayContaining(["e2e-stalled", "e2e-failing"]));

    const names = await attentionNames(page);
    // Paused and healthy subscriptions stay on the Subscriptions page.
    expect(names).not.toContain("e2e-backlog");
    expect(names).not.toContain("e2e-ops-handler");
    const card = page.getByTestId("photon-needs-attention");
    const healths = await card
      .locator('[data-testid="photon-health-badge"]:not(style)')
      .evaluateAll((els) => els.map((el) => el.getAttribute("data-health")));
    expect(healths.length).toBe(names.length);
    for (const h of healths) {
      expect(["failing", "stalled"]).toContain(h);
    }

    const failing = card.getByTestId("photon-needs-attention-row").filter({ hasText: "e2e-failing" });
    await expect(failing).toContainText(/\d+ waiting · \d+ failed in 24 h/);
    await expect(failing).toContainText("Failing");
    const stalled = card.getByTestId("photon-needs-attention-row").filter({ hasText: "e2e-stalled" });
    await expect(stalled).toContainText(/\d+ waiting · nothing handled (yet|since \S+)/);
    await expect(stalled).toContainText("Stalled");
    expect(await statValue(page, "Need attention")).toBeGreaterThanOrEqual(2);

    await card.getByRole("button", { name: "All subscriptions" }).click();
    await expect(page).toHaveURL(/\/photon\/subscriptions$/);
  });

  test("e2e.dashboard.everything_keeping_up", async ({ page }) => {
    // Can view only the healthy ops handler, so nothing the reader can see needs attention.
    await seedAuth(page, "ops_viewer");
    await openDashboard(page);
    const empty = page.getByTestId("photon-needs-attention-empty");
    await expect(empty).toBeVisible({ timeout: 60_000 });
    await expect(empty).toContainText("Every subscription is keeping up");
    await expect(page.getByTestId("photon-needs-attention-row")).toHaveCount(0);
    // The count agrees: failing and stalled subscriptions the reader can't see don't count.
    await expect(page.getByTestId("photon-stats")).toBeVisible({ timeout: 60_000 });
    expect(await statValue(page, "Need attention")).toBe(0);
  });

  test("e2e.dashboard.phone_390", async ({ page }) => {
    await page.setViewportSize({ width: 390, height: 844 });
    await seedAuth(page, "admin");
    await openDashboard(page);
    await expect(page.getByTestId("photon-needs-attention")).toBeVisible();
    await expect(page.getByTestId("photon-stats")).toBeVisible({ timeout: 60_000 });
    await expect(page.getByTestId("photon-recent-event-row").first()).toBeVisible({
      timeout: 60_000,
    });
    const overflow = await page.evaluate(
      () => document.documentElement.scrollWidth - window.innerWidth,
    );
    expect(overflow).toBeLessThanOrEqual(1);
  });
});
