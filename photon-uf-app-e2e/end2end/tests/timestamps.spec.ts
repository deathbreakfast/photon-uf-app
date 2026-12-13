import { test, expect, seedAuth, open, byTestId, eventPath, type Page } from "./fixtures";

/** A `<time datetime>` from Timestamp, and its hover card with the UTC row. */
async function expectTimestampWithCard(page: Page, scope: ReturnType<typeof byTestId>) {
  const time = scope.locator("time[datetime]").first();
  await expect(time).toBeVisible({ timeout: 60_000 });
  const datetime = await time.getAttribute("datetime");
  expect(datetime).toMatch(/^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}/);
  // The label is friendly text, never the raw RFC 3339 string.
  expect((await time.textContent())?.trim()).not.toMatch(/^\d{4}-\d{2}-\d{2}T/);
  await time.hover();
  const utc = page.locator('[data-testid="timestamp-card-utc"]:visible').first();
  await expect(utc).toBeVisible({ timeout: 15_000 });
  await expect(utc).toContainText("UTC");
}

test.describe("e2e.timestamps", () => {
  test("e2e.timestamps.events_list_published", async ({ page }) => {
    const { fixtures } = await seedAuth(page, "admin");
    await open(page, `/photon/events?q=${fixtures.search_key}`);
    const table = byTestId(page, "photon-events-table");
    await expect(table).toBeVisible({ timeout: 60_000 });
    await expectTimestampWithCard(page, table);
  });

  test("e2e.timestamps.event_page_published", async ({ page }) => {
    const { fixtures } = await seedAuth(page, "admin");
    await open(page, eventPath(fixtures.order_event_id));
    const meta = byTestId(page, "photon-event-meta");
    await expectTimestampWithCard(page, meta);
  });

  test("e2e.timestamps.dashboard_and_subscription_times", async ({ page }) => {
    const { fixtures } = await seedAuth(page, "admin");
    await open(page, "/photon");
    await expect(
      byTestId(page, "photon-recent-events").locator("time[datetime]").first(),
    ).toBeVisible({ timeout: 60_000 });

    // The failing handler has a last error time; the backlog one says who paused it and when.
    await open(page, `/photon/subscriptions/${encodeURIComponent(fixtures.failing_subscription_id)}`);
    await expect(
      byTestId(page, "photon-subscription-last-error").locator("time[datetime]"),
    ).toBeVisible({ timeout: 60_000 });
    await open(page, `/photon/subscriptions/${encodeURIComponent(fixtures.backlog_subscription_id)}`);
    await expect(
      byTestId(page, "photon-subscription-paused-at").locator("time[datetime]"),
    ).toBeVisible({ timeout: 60_000 });
  });
});
