import { test, expect, seedAuth, waitForHydrated, type Page } from "./fixtures";

async function open(page: Page, path: string) {
  await page.goto(path, { waitUntil: "domcontentloaded" });
  await waitForHydrated(page);
}

const subPath = (id: string) => `/photon/subscriptions/${encodeURIComponent(id)}`;
const topicPath = (name: string) => `/photon/topics/${encodeURIComponent(name)}`;

/** Orbital components put their test id on an injected `<style>` too; skip that copy. */
const byTestId = (page: Page, id: string) =>
  page.locator(`[data-testid="${id}"]:not(style)`);

test.describe("e2e.photon_actions", () => {
  test("e2e.photon_actions.publish_test_event", async ({ page }) => {
    const seeded = await seedAuth(page, "admin");
    await open(page, topicPath(seeded.fixtures.topic_name));
    await page.getByTestId("photon-topic-action-publish").click({ timeout: 60_000 });
    const dialog = byTestId(page, "photon-publish-dialog");
    await expect(dialog).toBeVisible();
    await expect(dialog).toContainText("published as you");

    // Not an object: the dialog stays open with the reason.
    const payload = dialog.getByTestId("photon-publish-payload").locator("textarea");
    await payload.fill("[1]");
    await dialog.getByTestId("photon-publish-confirm").click();
    await expect(dialog).toContainText("Payload must be a JSON object", { timeout: 30_000 });

    // The fixture handler accepts only value 42.
    await payload.fill('{"value": 42}');
    await dialog.getByTestId("photon-publish-confirm").click();
    const notice = byTestId(page, "photon-publish-notice");
    await expect(notice).toContainText("Test event published", { timeout: 30_000 });
    const eventId = (await notice.locator("a").textContent())?.trim() ?? "";
    expect(eventId).not.toBe("");
    // The notice links to the stored event.
    await notice.locator("a").click();
    await expect(page).toHaveURL(new RegExp(`/photon/events/${eventId}`), { timeout: 30_000 });
  });

  test("e2e.photon_actions.runner_cannot_publish", async ({ page }) => {
    // Can view on the topic only: Publish shows disabled with a way to ask for Run.
    const seeded = await seedAuth(page, "runner");
    await open(page, topicPath(seeded.fixtures.topic_name));
    const denied = byTestId(page, "photon-topic-action-publish-denied");
    await expect(denied).toBeVisible({ timeout: 60_000 });
    await expect(denied.getByTestId("denied-action-button")).toBeDisabled();
    await expect(denied.getByTestId("denied-action-ask")).toHaveText("Ask for Run access");
    await expect(page.getByTestId("photon-topic-action-publish")).toHaveCount(0);
  });

  test("e2e.photon_actions.redeliver_dead_letter", async ({ page }) => {
    const seeded = await seedAuth(page, "admin");
    await open(page, subPath(seeded.fixtures.failing_subscription_id));
    const rows = byTestId(page, "photon-dead-letter-row");
    await expect(rows.first()).toBeVisible({ timeout: 60_000 });
    await expect(rows.first()).toContainText("SMTP relay refused the connection");
    const before = await rows.count();

    await rows.first().getByTestId("photon-dead-letter-redeliver").click();
    const dialog = byTestId(page, "photon-dead-letter-redeliver-dialog");
    await expect(dialog).toBeVisible();
    await expect(dialog).toContainText("Its checkpoint stays where it is");
    await dialog.getByTestId("photon-dead-letter-redeliver-confirm").click();
    // The fixture handler fails every event, so the redelivery fails and is dead-lettered again.
    // The dialog stays open with the error in plain words (no raw server text).
    await expect(dialog.locator(`[data-testid="photon-error-bar"]:not(style)`)).toBeVisible({ timeout: 30_000 });

    await expect
      .poll(
        async () => {
          await page.reload({ waitUntil: "domcontentloaded" });
          await waitForHydrated(page);
          await expect(rows.first()).toBeVisible({ timeout: 30_000 });
          return rows.count();
        },
        { timeout: 60_000 },
      )
      .toBeGreaterThan(before);
  });

  test("e2e.photon_actions.runner_cannot_redeliver", async ({ page }) => {
    // Can run on the failing subscription: its dead letters read, Redeliver needs Edit.
    const seeded = await seedAuth(page, "runner");
    await open(page, subPath(seeded.fixtures.failing_subscription_id));
    await expect(byTestId(page, "photon-dead-letter-row").first()).toBeVisible({ timeout: 60_000 });
    await expect(page.getByTestId("photon-dead-letter-redeliver")).toHaveCount(0);
    await expect(byTestId(page, "photon-dead-letter-redeliver-dialog")).toHaveCount(0);
    const denied = byTestId(page, "photon-dead-letters-redeliver-denied");
    await expect(denied.getByTestId("denied-action-button")).toBeDisabled();
    await expect(denied.getByTestId("denied-action-ask")).toHaveText("Ask for Edit access");
  });

  test("e2e.photon_actions.viewer_cannot_redeliver", async ({ page }) => {
    // Can view on the failing subscription: its dead letters read, Redeliver (Edit) is disabled.
    const seeded = await seedAuth(page, "viewer");
    await open(page, subPath(seeded.fixtures.failing_subscription_id));
    await expect(byTestId(page, "photon-dead-letter-row").first()).toBeVisible({ timeout: 60_000 });
    await expect(page.getByTestId("photon-dead-letter-redeliver")).toHaveCount(0);
    const denied = byTestId(page, "photon-dead-letters-redeliver-denied");
    await expect(denied.getByTestId("denied-action-button")).toBeDisabled();
    await expect(denied.getByTestId("denied-action-ask")).toHaveText("Ask for Edit access");
  });
});
