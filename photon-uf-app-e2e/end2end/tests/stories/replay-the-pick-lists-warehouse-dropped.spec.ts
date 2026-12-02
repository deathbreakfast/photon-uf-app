// Ada's team owns warehouse, so she can replay it from a point and see how many events it
// gets again.
import { test, expect, seedAuth, open, byTestId, subPath } from "../fixtures";

test("story.ada.replay_the_pick_lists_warehouse_dropped", async ({ page }) => {
  const { fixtures } = await seedAuth(page, "ada");
  await open(page, subPath(`${fixtures.orders_topic}:warehouse`));
  await expect(byTestId(page, "photon-subscription-health")).toBeVisible({ timeout: 60_000 });

  await page.getByTestId("photon-sub-action-replay").click({ timeout: 60_000 });
  const dialog = byTestId(page, "photon-replay-dialog");
  await expect(dialog).toBeVisible();
  await dialog.getByText("From a sequence number").click();
  await dialog.getByTestId("photon-replay-seq").locator("input").fill("0");
  const preview = byTestId(page, "photon-replay-preview");
  await expect(preview).toContainText(/^\d+ events from .+ to now/, { timeout: 30_000 });
  const count = Number((await preview.textContent())?.match(/^(\d+) events/)?.[1]);
  expect(count).toBeGreaterThan(0);
  await dialog.getByTestId("photon-replay-confirm").click();
  await expect(byTestId(page, "photon-action-notice")).toContainText("Replay started", {
    timeout: 30_000,
  });
});
