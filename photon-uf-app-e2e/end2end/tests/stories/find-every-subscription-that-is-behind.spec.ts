// Kenji filters Subscriptions to the failing ones; his team's handler leads the list.
import { test, expect, seedAuth, open, listedSubscriptions } from "../fixtures";

test("story.kenji.find_every_subscription_that_is_behind", async ({ page }) => {
  await seedAuth(page, "kenji");
  await open(page, "/photon/subscriptions");
  const table = page.getByTestId("photon-subscriptions-table");
  await expect(table).toBeVisible({ timeout: 60_000 });

  await page.getByTestId("photon-health-filter").locator("select").selectOption("failing");
  await expect(page).toHaveURL(/[?&]health=failing/);
  // The list loads again for the filter; wait for its rows, not for an empty gap.
  await expect
    .poll(
      async () => {
        const listed = await listedSubscriptions(page);
        return listed.length > 0 && listed.every((r) => r.health === "failing");
      },
      { timeout: 30_000 },
    )
    .toBe(true);
  const rows = await listedSubscriptions(page);
  expect(rows.length).toBeGreaterThan(0);
  expect(rows.every((r) => r.health === "failing")).toBe(true);
  expect(rows[0]).toMatchObject({ name: "e2e-failing", yours: true });
});
