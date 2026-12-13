import {
  test,
  expect,
  seedAuth,
  open,
  byTestId,
  listedSubscriptions,
  type ListedSubscription,
  type Page,
} from "./fixtures";

async function subscriptionsAs(page: Page, who: "kenji" | "ada"): Promise<ListedSubscription[]> {
  await seedAuth(page, who);
  await open(page, "/photon/subscriptions");
  await expect(page.getByTestId("photon-subscriptions-table")).toBeVisible({ timeout: 60_000 });
  await expect(byTestId(page, "photon-yours-badge").first()).toBeVisible({ timeout: 60_000 });
  return listedSubscriptions(page);
}

/** Within each health, every Yours row comes before every other row. */
function expectYoursLeadEachHealth(rows: ListedSubscription[]) {
  const seenOther = new Set<string>();
  for (const row of rows) {
    if (!row.yours) {
      seenOther.add(row.health);
    } else {
      expect(seenOther.has(row.health), `${row.name} is below a row that isn't yours`).toBe(false);
    }
  }
}

test.describe("e2e.yours_first", () => {
  test("e2e.yours_first.two_teams_see_their_own_first", async ({ page }) => {
    const kenji = await subscriptionsAs(page, "kenji");
    expect(kenji.filter((r) => r.yours).map((r) => r.name).sort()).toEqual([
      "e2e-backlog",
      "e2e-failing",
    ]);
    expectYoursLeadEachHealth(kenji);

    const ada = await subscriptionsAs(page, "ada");
    expect(ada.filter((r) => r.yours).map((r) => r.name).sort()).toEqual([
      "send-confirmation",
      "warehouse",
    ]);
    expectYoursLeadEachHealth(ada);

    // Same subscriptions, different order.
    expect(ada.map((r) => r.name).sort()).toEqual(kenji.map((r) => r.name).sort());
    expect(ada.map((r) => r.name)).not.toEqual(kenji.map((r) => r.name));
  });

  test("e2e.yours_first.order_holds_under_a_filter", async ({ page }) => {
    await seedAuth(page, "ada");
    await open(page, "/photon/subscriptions?health=paused");
    await expect(page.getByTestId("photon-subscriptions-table")).toBeVisible({ timeout: 60_000 });
    await expect(byTestId(page, "photon-yours-badge").first()).toBeVisible({ timeout: 60_000 });
    const rows = await listedSubscriptions(page);
    expect(rows.length).toBeGreaterThan(0);
    expect(rows.every((r) => r.health === "paused")).toBe(true);
    expect(rows[0]).toMatchObject({ name: "warehouse", yours: true });
  });

  test("e2e.yours_first.needs_attention_marks_yours", async ({ page }) => {
    await seedAuth(page, "kenji");
    await open(page, "/photon");
    const failing = page
      .getByTestId("photon-needs-attention-row")
      .filter({ hasText: "e2e-failing" });
    await expect(failing).toBeVisible({ timeout: 60_000 });
    await expect(failing.locator('[data-testid="photon-yours-badge"]:not(style)')).toHaveText("Yours");
    const fraud = page.getByTestId("photon-needs-attention-row").filter({ hasText: "fraud-check" });
    await expect(fraud).toBeVisible();
    await expect(fraud.locator('[data-testid="photon-yours-badge"]:not(style)')).toHaveCount(0);
  });

  test("e2e.yours_first.admins_default_ownership_is_not_yours", async ({ page }) => {
    await seedAuth(page, "admin");
    await open(page, "/photon/subscriptions");
    await expect(page.getByTestId("photon-subscriptions-table")).toBeVisible({ timeout: 60_000 });
    await expect(page.locator('a[href^="/photon/subscriptions/"]').first()).toBeVisible({
      timeout: 60_000,
    });
    await expect(byTestId(page, "photon-yours-badge")).toHaveCount(0);
  });
});
