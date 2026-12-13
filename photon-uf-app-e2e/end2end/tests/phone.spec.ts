import {
  test,
  expect,
  seedAuth,
  open,
  byTestId,
  expectNoSideScroll,
  eventPath,
  subPath,
} from "./fixtures";

test.describe("e2e.phone", () => {
  test.beforeEach(async ({ page }) => {
    await page.setViewportSize({ width: 390, height: 844 });
  });

  test("e2e.phone.dashboard", async ({ page }) => {
    await seedAuth(page, "kenji");
    await open(page, "/photon");
    await expect(page.getByTestId("photon-needs-attention")).toBeVisible({ timeout: 60_000 });
    await expect(byTestId(page, "photon-yours-badge").first()).toBeVisible({ timeout: 60_000 });
    await expectNoSideScroll(page);
  });

  test("e2e.phone.subscriptions", async ({ page }) => {
    await seedAuth(page, "ada");
    await open(page, "/photon/subscriptions");
    await expect(page.getByTestId("photon-subscriptions-table")).toBeVisible({ timeout: 60_000 });
    // At phone width the table renders each row as a card button, not a link.
    await expect(
      page.getByTestId("photon-subscriptions-table").getByRole("button").filter({ hasText: "Health" }).first(),
    ).toBeVisible({ timeout: 60_000 });
    await expectNoSideScroll(page);
  });

  test("e2e.phone.subscription", async ({ page }) => {
    const { fixtures } = await seedAuth(page, "admin");
    await open(page, subPath(fixtures.failing_subscription_id));
    await expect(byTestId(page, "photon-subscription-health")).toBeVisible({ timeout: 60_000 });
    await expectNoSideScroll(page);
  });

  test("e2e.phone.events", async ({ page }) => {
    const { fixtures } = await seedAuth(page, "admin");
    await open(page, `/photon/events?q=${fixtures.search_key}`);
    await expect(byTestId(page, "photon-events-caption")).toBeVisible({ timeout: 60_000 });
    await expectNoSideScroll(page);
  });

  test("e2e.phone.event", async ({ page }) => {
    const { fixtures } = await seedAuth(page, "admin");
    await open(page, eventPath(fixtures.order_event_id));
    await expect(byTestId(page, "photon-event-meta")).toBeVisible({ timeout: 60_000 });
    await expect(byTestId(page, "photon-event-deliveries")).toBeVisible();
    await expectNoSideScroll(page);
  });
});
