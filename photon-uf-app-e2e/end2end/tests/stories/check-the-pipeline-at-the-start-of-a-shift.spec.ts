// Kenji Watanabe (Platform ops) opens Photon at the start of a shift: what needs attention
// comes first, his team's rows are marked, and the newest events show when they arrived.
import { test, expect, seedAuth, open, byTestId } from "../fixtures";

test("story.kenji.check_the_pipeline_at_the_start_of_a_shift", async ({ page }) => {
  await seedAuth(page, "kenji");
  await open(page, "/photon");

  const attention = page.getByTestId("photon-needs-attention");
  await expect(attention).toBeVisible({ timeout: 60_000 });
  const failing = page.getByTestId("photon-needs-attention-row").filter({ hasText: "e2e-failing" });
  await expect(failing).toBeVisible({ timeout: 60_000 });
  await expect(failing.locator('[data-testid="photon-yours-badge"]:not(style)')).toBeVisible();

  await expect(page.getByTestId("photon-stats")).toBeVisible();
  // He can view every subscription and topic, so nothing says he sees only part.
  await expect(byTestId(page, "photon-dashboard-partial")).toHaveCount(0);
  await expect(byTestId(page, "photon-recent-events").locator("time[datetime]").first()).toBeVisible({
    timeout: 60_000,
  });

  await attention.getByRole("button", { name: "All subscriptions" }).click();
  await expect(page).toHaveURL(/\/photon\/subscriptions$/);
  await expect(page.getByTestId("photon-subscriptions-table")).toBeVisible({ timeout: 60_000 });
});
