// Ines pastes an event id from a support ticket and lands on that event.
import { test, expect, seedAuth, open, byTestId } from "../fixtures";

test("story.ines.look_up_an_event_from_a_support_ticket", async ({ page }) => {
  const { fixtures } = await seedAuth(page, "admin");
  await open(page, "/photon/events");
  const search = page.getByPlaceholder("Event id or key");
  await search.fill(fixtures.order_event_id);
  await search.press("Enter");
  await expect(page).toHaveURL(new RegExp(`/photon/events/${fixtures.order_event_id}$`), {
    timeout: 60_000,
  });
  await expect(byTestId(page, "photon-event-meta")).toContainText(fixtures.orders_topic, {
    timeout: 60_000,
  });
});
