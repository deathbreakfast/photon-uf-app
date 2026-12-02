// Ada searches an order's key, opens the event, and sees which handlers handled it and when
// it was published.
import { test, expect, seedAuth, open, byTestId } from "../fixtures";

test("story.ada.trace_one_order_event", async ({ page }) => {
  const { fixtures } = await seedAuth(page, "ada");
  await open(page, "/photon/events");
  const search = page.getByPlaceholder("Event id or key");
  await search.fill(fixtures.order_key);
  await search.press("Enter");
  const links = byTestId(page, "photon-events-table").locator('a[href^="/photon/events/"]');
  await expect(links.first()).toBeVisible({ timeout: 60_000 });
  await links.first().click();

  await expect(byTestId(page, "photon-event-meta")).toBeVisible({ timeout: 60_000 });
  await expect(byTestId(page, "photon-event-meta").locator("time[datetime]")).toBeVisible();
  await expect(byTestId(page, "photon-delivery-send-confirmation")).toHaveAttribute(
    "data-state",
    "Handled",
    { timeout: 60_000 },
  );
  await expect(byTestId(page, "photon-delivery-warehouse")).toBeVisible();
});
