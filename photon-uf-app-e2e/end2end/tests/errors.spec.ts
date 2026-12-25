import {
  test,
  expect,
  seedAuth,
  open,
  byTestId,
  setReadFault,
  subPath,
  topicPath,
  type Page,
} from "./fixtures";

const STORE_SENTENCE =
  "Photon's event store didn't answer. Events are still being published and handled; this page just can't read them right now.";

async function expectNoServerText(page: Page) {
  await expect(page.locator("body")).not.toContainText("error running server function");
  await expect(page.locator("body")).not.toContainText("Failed to load");
}

test.describe("e2e.errors", () => {
  test.afterEach(async ({ page }) => {
    await setReadFault(page, false);
  });

  test("e2e.errors.subscriptions_load_error_then_try_again", async ({ page }) => {
    await seedAuth(page, "admin");
    await open(page, "/photon");
    await expect(page.getByTestId("photon-dashboard")).toBeVisible({ timeout: 60_000 });
    await setReadFault(page, true);
    // Client navigation, so the list loads from the browser and meets the fault.
    await page.getByTestId("photon-dashboard").getByRole("button", { name: "All subscriptions" }).click();
    await expect(page).toHaveURL(/\/photon\/subscriptions$/);
    const error = byTestId(page, "photon-list-error");
    await expect(error).toContainText("Couldn't load subscriptions", { timeout: 60_000 });
    await expect(error).toContainText(STORE_SENTENCE);
    await expectNoServerText(page);

    await setReadFault(page, false);
    await error.getByTestId("photon-list-error-retry").click();
    await expect(page.getByTestId("photon-subscriptions-table")).toBeVisible({ timeout: 60_000 });
    await expect(byTestId(page, "photon-list-error")).toHaveCount(0);
  });

  test("e2e.errors.events_load_error_keeps_the_search", async ({ page }) => {
    const { fixtures } = await seedAuth(page, "admin");
    await open(page, "/photon/events");
    await expect(byTestId(page, "photon-events")).toBeVisible({ timeout: 60_000 });
    await setReadFault(page, true);
    const search = page.getByPlaceholder("Event id or key");
    await search.fill(fixtures.search_key);
    await search.press("Enter");
    await expect(page).toHaveURL(new RegExp(`[?&]q=${fixtures.search_key}`));
    const error = byTestId(page, "photon-list-error");
    await expect(error).toContainText("Couldn't load events", { timeout: 60_000 });
    await expect(error).toContainText(STORE_SENTENCE);
    await expectNoServerText(page);

    await setReadFault(page, false);
    await error.getByTestId("photon-list-error-retry").click();
    await expect(byTestId(page, "photon-events-caption")).toHaveText("3 events · newest first", {
      timeout: 60_000,
    });
    // The search survived the failure.
    await expect(search).toHaveValue(fixtures.search_key);
    await expect(page).toHaveURL(new RegExp(`[?&]q=${fixtures.search_key}`));
  });

  test("e2e.errors.topics_load_error", async ({ page }) => {
    await seedAuth(page, "admin");
    await open(page, "/photon");
    await expect(page.getByTestId("photon-dashboard")).toBeVisible({ timeout: 60_000 });
    await setReadFault(page, true);
    await page.getByTestId("nav-photon-topics").first().click();
    await expect(page).toHaveURL(/\/photon\/topics$/);
    const error = byTestId(page, "photon-list-error");
    await expect(error).toContainText("Couldn't load topics", { timeout: 60_000 });
    await setReadFault(page, false);
    await error.getByTestId("photon-list-error-retry").click();
    await expect(page.getByTestId("photon-topics-table")).toBeVisible({ timeout: 60_000 });
    await expect(byTestId(page, "photon-list-error")).toHaveCount(0);
  });

  test("e2e.errors.missing_topic_names_the_close_one", async ({ page }) => {
    const { fixtures } = await seedAuth(page, "admin");
    const typo = fixtures.orders_topic.replace(/s$/, "");
    await open(page, topicPath(typo));
    const missing = byTestId(page, "photon-not-found");
    await expect(missing).toContainText(`No topic called ${typo}`, { timeout: 60_000 });
    await expect(byTestId(page, "photon-not-found")).toContainText(
      `Topic names are case-sensitive: ${fixtures.orders_topic}, not ${typo}.`,
      { timeout: 60_000 },
    );
    await missing.getByRole("button", { name: "Back to Topics" }).click();
    await expect(page).toHaveURL(/\/photon\/topics$/);
  });

  test("e2e.errors.missing_subscription_has_a_way_back", async ({ page }) => {
    await seedAuth(page, "admin");
    await open(page, subPath("test.photon.e2e.orders:warehous"));
    const missing = byTestId(page, "photon-not-found");
    await expect(missing).toContainText("No subscription called test.photon.e2e.orders:warehous", {
      timeout: 60_000,
    });
    await expect(missing).toContainText("It may have been renamed or removed from the code.");
    await missing.getByRole("button", { name: "Back to Subscriptions" }).click();
    await expect(page).toHaveURL(/\/photon\/subscriptions$/);
  });

  test("e2e.errors.missing_event_has_a_way_back", async ({ page }) => {
    await seedAuth(page, "admin");
    await open(page, "/photon/events/ev-not-a-real-id");
    const missing = byTestId(page, "photon-not-found");
    await expect(missing).toContainText("No event with id ev-not-a-real-id", { timeout: 60_000 });
    await expect(missing).toContainText("Event ids older than the retention are gone for good.");
    await missing.getByRole("button", { name: "Search events" }).click();
    await expect(page).toHaveURL(/\/photon\/events$/);
  });

  test("e2e.errors.pausing_what_someone_just_paused", async ({ page, context }) => {
    const { fixtures } = await seedAuth(page, "admin");
    await open(page, subPath(fixtures.subscription_id));
    await page.getByTestId("photon-sub-action-pause").click({ timeout: 60_000 });
    const dialog = byTestId(page, "photon-pause-dialog");
    await expect(dialog).toBeVisible();

    // Someone else (here, a second tab) pauses it first.
    const other = await context.newPage();
    await open(other, subPath(fixtures.subscription_id));
    await other.getByTestId("photon-sub-action-pause").click({ timeout: 60_000 });
    await byTestId(other, "photon-pause-dialog").getByTestId("photon-pause-confirm").click();
    await expect(byTestId(other, "photon-subscription-paused")).toBeVisible({ timeout: 30_000 });

    await dialog.getByTestId("photon-pause-confirm").click();
    const bar = dialog.locator('[data-testid="photon-error-bar"]:not(style)');
    await expect(bar).toContainText("admin paused e2e-ops-handler a moment ago", {
      timeout: 30_000,
    });
    await expect(bar).toContainText("Reload to see its current state.");
    await expectNoServerText(page);

    // Leave it running for the next spec.
    await other.getByTestId("photon-sub-action-resume").click();
    await byTestId(other, "photon-pause-dialog").getByTestId("photon-pause-confirm").click();
    await expect(byTestId(other, "photon-subscription-paused")).toHaveCount(0, { timeout: 30_000 });
    await other.close();
  });
});
