import { test, expect, seedAuth, waitForHydrated, type Page } from "./fixtures";

async function open(page: Page, path: string) {
  await page.goto(path, { waitUntil: "domcontentloaded" });
  await waitForHydrated(page);
}

const topicPath = (name: string) => `/photon/topics/${encodeURIComponent(name)}`;

/** Orbital components put their test id on an injected `<style>` too; skip that copy. */
const byTestId = (page: Page, id: string) => page.locator(`[data-testid="${id}"]:not(style)`);

function topicRow(page: Page, name: string) {
  return page
    .getByTestId("photon-topics-table")
    .locator("tr", { has: page.getByTestId(`topic-${name}`) });
}

async function rowHealth(page: Page, name: string): Promise<string | null> {
  return topicRow(page, name)
    .locator('[data-testid="photon-health-badge"]:not(style)')
    .first()
    .getAttribute("data-health", { timeout: 5_000 })
    .catch(() => null);
}

test.describe("e2e.topics", () => {
  test("e2e.topics.index_happy", async ({ page }) => {
    const { fixtures } = await seedAuth(page, "admin");
    await open(page, "/photon/topics");
    await expect(page.getByTestId("photon-topics")).toBeVisible({ timeout: 60_000 });
    for (const header of ["Topic", "Key", "Owner", "Events in 24 h", "Subscribers"]) {
      await expect(
        page.getByTestId("photon-topics-table").getByText(header, { exact: true }).first(),
      ).toBeVisible({ timeout: 60_000 });
    }

    // Keyed topic, real count, no subscribers so no health.
    const bulk = topicRow(page, fixtures.bulk_topic);
    await expect(bulk).toBeVisible({ timeout: 60_000 });
    await expect(bulk.getByText("Keyed by batch")).toBeVisible();
    await expect(bulk).toContainText(String(fixtures.bulk_total));
    await expect(bulk).toContainText("Photon admins");
    await expect(bulk.locator('[data-testid="photon-health-badge"]:not(style)')).toHaveCount(0);

    // Orders: not keyed, three subscribers and fraud-check dead-letters every order.
    const orders = topicRow(page, fixtures.orders_topic);
    await expect(orders.getByText("Not keyed")).toBeVisible();
    await expect(orders).toContainText("3");
    expect(await rowHealth(page, fixtures.orders_topic)).toBe("failing");

    // The stalled fixture turns Stalled two seconds after boot.
    await expect
      .poll(
        async () => {
          await page.reload({ waitUntil: "domcontentloaded" });
          await waitForHydrated(page);
          await expect(topicRow(page, fixtures.orders_topic)).toBeVisible({ timeout: 60_000 });
          return rowHealth(page, "test.photon.e2e.stall");
        },
        { timeout: 60_000 },
      )
      .toBe("stalled");
    await expect(topicRow(page, fixtures.quiet_topic)).toBeVisible();
    expect(await rowHealth(page, fixtures.quiet_topic)).toBeNull();
  });

  test("e2e.topics.search_matches_names_only", async ({ page }) => {
    const { fixtures } = await seedAuth(page, "admin");
    await open(page, "/photon/topics");
    const table = page.getByTestId("photon-topics-table");
    await expect(topicRow(page, fixtures.orders_topic)).toBeVisible({ timeout: 60_000 });
    const search = table.getByRole("searchbox").or(table.getByRole("textbox")).first();

    await search.fill("orders");
    await expect(topicRow(page, fixtures.orders_topic)).toBeVisible();
    await expect(topicRow(page, fixtures.topic_name)).toHaveCount(0);

    // A schema field name doesn't match: search reads topic names only.
    await search.fill("customer_email");
    await expect(byTestId(page, "photon-topics-no-results")).toBeVisible();
    await expect(topicRow(page, fixtures.orders_topic)).toHaveCount(0);
  });

  test("e2e.topics.detail_happy", async ({ page }) => {
    const { fixtures } = await seedAuth(page, "admin");
    await open(page, topicPath(fixtures.orders_topic));
    const detail = page.getByTestId("photon-topic-detail");
    await expect(detail).toBeVisible({ timeout: 60_000 });
    await expect(detail.getByRole("link", { name: "Topics" }).first()).toBeVisible();
    await expect(page.getByTestId("photon-topic-title")).toHaveText(fixtures.orders_topic);
    await expect(page.getByTestId("photon-topic-caption")).toContainText(
      /Owner: Photon admins · \d+ events? in 24 h/,
      { timeout: 60_000 },
    );
    await expect(page.getByRole("tab", { name: "Overview" })).toBeVisible();
    await expect(page.getByRole("tab", { name: "Events" })).toBeVisible();
    await expect(page.getByRole("tab", { name: "Access" })).toBeVisible();

    // The schema as fields, with the Personal mark on customer_email only.
    const schema = page.getByTestId("photon-topic-schema");
    const email = schema.getByTestId("photon-schema-field-customer_email");
    await expect(email).toBeVisible({ timeout: 60_000 });
    await expect(email.locator('[data-testid="photon-schema-personal"]:not(style)')).toHaveText(
      "Personal",
    );
    await expect(
      schema
        .getByTestId("photon-schema-field-order_id")
        .locator('[data-testid="photon-schema-personal"]:not(style)'),
    ).toHaveCount(0);
    await schema.getByTestId("photon-schema-view-json").click();
    const dialog = byTestId(page, "photon-schema-dialog");
    await expect(dialog).toBeVisible();
    await expect(dialog).toContainText('"x-personal": true');
    await dialog.getByRole("button", { name: "Close" }).click();
    await expect(dialog).toBeHidden();

    // Subscribers with health and owner, not Enabled Yes.
    const subscribers = page.getByTestId("photon-topic-subscribers");
    await expect(subscribers.getByTestId("photon-topic-subscriber-row")).toHaveCount(3, {
      timeout: 60_000,
    });
    const fraud = subscribers.getByTestId("photon-topic-subscriber-row").filter({ hasText: "fraud-check" });
    await expect(fraud).toContainText("Failing");
    await expect(fraud).toContainText("Photon admins");
    await expect(page.getByTestId("photon-topic-no-events")).toHaveCount(0);
  });

  test("e2e.topics.events_tab_lists_this_topic", async ({ page }) => {
    const { fixtures } = await seedAuth(page, "admin");
    await open(page, topicPath(fixtures.bulk_topic));
    await expect(page.getByTestId("photon-topic-schema")).toBeVisible({ timeout: 60_000 });
    await page.evaluate(() => {
      (window as unknown as { __photonTopic?: boolean }).__photonTopic = true;
    });

    await page.getByRole("tab", { name: "Events" }).click();
    const panel = page.getByTestId("photon-events-panel");
    await expect(panel).toBeVisible();
    await expect(byTestId(page, "photon-events-caption")).toHaveText(
      `${fixtures.bulk_total} events · newest first`,
      { timeout: 60_000 },
    );
    await expect(panel.locator('a[href^="/photon/events/"]').first()).toBeVisible();
    await expect(page).toHaveURL(new RegExp(`/photon/topics/${fixtures.bulk_topic.replace(/\./g, "\\.")}`));

    // Back to Overview: the schema is still there, no skeleton, no reload.
    await page.getByRole("tab", { name: "Overview" }).click();
    await expect(page.getByTestId("photon-topic-schema")).toBeVisible();
    await expect(
      page.getByTestId("photon-overview-panel").getByTestId("photon-table-skeleton"),
    ).toHaveCount(0);
    expect(
      await page.evaluate(
        () => (window as unknown as { __photonTopic?: boolean }).__photonTopic === true,
      ),
    ).toBe(true);
  });

  test("e2e.topics.quiet_topic_says_no_events", async ({ page }) => {
    const { fixtures } = await seedAuth(page, "admin");
    await open(page, topicPath(fixtures.quiet_topic));
    const quiet = byTestId(page, "photon-topic-no-events");
    await expect(quiet).toBeVisible({ timeout: 60_000 });
    await expect(quiet).toContainText("No events in the last 24 hours.");
    await expect(page.getByTestId("photon-topic-caption")).toContainText("0 events in 24 h");
    await expect(page.getByTestId("photon-topic-subscribers")).toContainText(
      "No subscriptions read this topic yet",
    );
  });

  test("e2e.topics.not_found_sad", async ({ page }) => {
    await seedAuth(page, "admin");
    await open(page, "/photon/topics/__photon_e2e_no_such_topic__");
    await expect(page.getByTestId("photon-topic-detail")).toBeVisible({ timeout: 60_000 });
    await expect(page.getByTestId("photon-not-found-title")).toContainText(
      "No topic called __photon_e2e_no_such_topic__",
      { timeout: 60_000 },
    );
  });
});
