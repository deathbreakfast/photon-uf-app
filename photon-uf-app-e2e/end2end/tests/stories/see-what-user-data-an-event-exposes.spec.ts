// Ines Okoro (site owner) checks what personal data an order carries: the field is masked
// until she records why she needs it.
import { test, expect, seedAuth, open, byTestId, eventPath } from "../fixtures";

test("story.ines.see_what_user_data_an_event_exposes", async ({ page }) => {
  const { fixtures } = await seedAuth(page, "admin");
  await open(page, eventPath(fixtures.order_event_id));
  const email = byTestId(page, "photon-payload-field-customer_email");
  await expect(email).toBeVisible({ timeout: 60_000 });
  await expect(email).not.toContainText("@example.com");
  await expect(byTestId(page, "photon-reveal-open")).toBeVisible();
});
