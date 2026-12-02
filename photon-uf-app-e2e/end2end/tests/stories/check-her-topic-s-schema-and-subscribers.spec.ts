// Ada checks the orders topic: its fields, and who reads it with their health and owner.
import { test, expect, seedAuth, open, byTestId, topicPath } from "../fixtures";

test("story.ada.check_her_topics_schema_and_subscribers", async ({ page }) => {
  const { fixtures } = await seedAuth(page, "ada");
  await open(page, topicPath(fixtures.orders_topic));
  await expect(byTestId(page, "photon-topic-title")).toContainText(fixtures.orders_topic, {
    timeout: 60_000,
  });
  await expect(byTestId(page, "photon-topic-schema")).toContainText("customer_email", {
    timeout: 60_000,
  });
  const subscribers = byTestId(page, "photon-topic-subscribers");
  for (const name of ["send-confirmation", "warehouse", "fraud-check"]) {
    await expect(subscribers).toContainText(name, { timeout: 60_000 });
  }
  // Her team owns two of them.
  await expect(subscribers).toContainText("Orders");
});
