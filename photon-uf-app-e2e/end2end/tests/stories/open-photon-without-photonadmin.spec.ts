// Lucas Ferreira can sign in but holds nothing in Photon: the dashboard says how much he
// can see, lists show every name and owner with No access, and he can ask for access.
import { test, expect, seedAuth, open, byTestId, listedSubscriptions, subPath } from "../fixtures";

test("story.lucas.open_photon_without_photonadmin", async ({ page }) => {
  const { fixtures } = await seedAuth(page, "outsider");
  await open(page, "/photon");
  await expect(byTestId(page, "photon-dashboard-partial")).toHaveText(
    /^You can see 0 of \d+ subscriptions and 0 of \d+ topics in full\.$/,
    { timeout: 60_000 },
  );
  const none = byTestId(page, "photon-needs-attention-none-viewable");
  await expect(none).toContainText("Nothing you can view needs attention");
  await none.getByRole("button", { name: "Open Subscriptions" }).click();

  await expect(page).toHaveURL(/\/photon\/subscriptions$/);
  await expect(byTestId(page, "photon-subscriptions-no-access")).toContainText(
    "Health and events show on the ones your teams can view.",
    { timeout: 60_000 },
  );
  await expect
    .poll(async () => (await listedSubscriptions(page)).length, { timeout: 60_000 })
    .toBeGreaterThan(0);
  const rows = await listedSubscriptions(page);
  expect(rows.every((r) => r.health === "no-access")).toBe(true);
  await expect(page.getByTestId("photon-subscriptions-table")).toContainText("No access");
  await expect(page.getByTestId("photon-subscriptions-table")).toContainText("Photon admins");

  await open(page, subPath(fixtures.stalled_subscription_id));
  const denied = page
    .getByTestId("access-denied")
    .filter({ hasText: fixtures.stalled_subscription_id });
  await expect(denied).toBeVisible({ timeout: 60_000 });
  await denied.getByTestId("access-denied-request").click();
  const fields = page.getByTestId("request-access-fields");
  await expect(fields).toBeVisible();
  await fields.getByRole("textbox").last().fill("Checking why my order emails are late");
  await page.getByTestId("request-access-send").click();
  await expect(denied.getByTestId("access-denied-sent")).toBeVisible({ timeout: 60_000 });
});
