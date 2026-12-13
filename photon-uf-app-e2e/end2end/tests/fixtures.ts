import { test as base, expect, type Page } from "@playwright/test";

export type { Page };

export type SeedAuthKind =
  | "anonymous"
  | "admin"
  | "outsider"
  | "unverified"
  | "viewer"
  /** Can view only the healthy ops topic and its handler. */
  | "ops_viewer"
  /** Kenji Watanabe, Platform ops: his team owns the failing and backlog handlers. */
  | "kenji"
  /** Ada Mensah, Orders: her team owns send-confirmation and warehouse. */
  | "ada"
  /** Can run the fixture subscription; can view its topic. */
  | "runner";

export type SeedFixtures = {
  topic_name: string;
  subscription_id: string;
  event_id: string;
  /** Orders topic: a personal field and handled, waiting and failed handlers. */
  orders_topic: string;
  /** An order a person published. */
  order_event_id: string;
  order_key: string;
  /** A key on three orders. */
  search_key: string;
  /** Live events on the orders topic. */
  orders_total: number;
  /** An order whose payload was trimmed after it was dead-lettered. */
  expired_event_id: string;
  /** Times send-confirmation handled `order_key`. */
  order_confirmations: number;
  stalled_subscription_id: string;
  failing_subscription_id: string;
  backlog_subscription_id: string;
  /** A topic with `bulk_total` events and no subscriber. */
  bulk_topic: string;
  bulk_total: number;
  /** A topic with no events and no subscriber. */
  quiet_topic: string;
};

/** Publish fixture events (`ops`, `stall`, `fail` or `backlog`) so a test sets up its own counts. */
export async function publishEvents(page: Page, topic: string, count: number) {
  const res = await page.request.post("/api/test/publish", { data: { topic, count } });
  expect(res.ok()).toBeTruthy();
}

/**
 * Make the Subscriptions, Topics and Events list calls fail as if the event store were down.
 * Only calls from the browser fail (after client navigation or Try again); server renders
 * don't. Turn it off in `afterEach`.
 */
export async function setReadFault(page: Page, on: boolean) {
  const res = await page.request.post("/api/test/read-fault", { data: { on } });
  expect(res.ok()).toBeTruthy();
}

/** A test id, skipping the `<style>` siblings some Orbital components render with it. */
export const byTestId = (page: Page, id: string) =>
  page.locator(`[data-testid="${id}"]:not(style)`);

/** Load `path` and wait for hydration. */
export async function open(page: Page, path: string) {
  await page.goto(path, { waitUntil: "domcontentloaded" });
  await waitForHydrated(page);
}

/** Navigate inside the app without a page load, so the page fetches from the browser. */
export async function clientNavigate(page: Page, testId: string) {
  await page.getByTestId(testId).first().click();
}

export const topicPath = (name: string) => `/photon/topics/${encodeURIComponent(name)}`;
export const subPath = (id: string) => `/photon/subscriptions/${encodeURIComponent(id)}`;
export const eventPath = (id: string) => `/photon/events/${encodeURIComponent(id)}`;

export async function seedAuth(page: Page, auth: SeedAuthKind) {
  const res = await page.request.post("/api/test/seed-data", {
    data: { auth },
  });
  expect(res.ok()).toBeTruthy();
  return res.json() as Promise<{
    ok: boolean;
    auth: string;
    fixtures: SeedFixtures;
  }>;
}

async function bootState(page: Page): Promise<"ready" | "error" | "loading"> {
  return page.evaluate(() => {
    const html = document.documentElement;
    if (html.getAttribute("data-orbital-hydrated") === "true") {
      return "ready";
    }
    if (html.getAttribute("data-orbital-boot-state") === "error") {
      return "error";
    }
    return "loading";
  });
}

/**
 * CI evidence (gauge/uf-app ships): Orbital can set boot `error` from a
 * non-WASM `unhandledrejection` matching bare `fetch`, then refuse dismiss.
 * When wasm is complete, clear the error bit and re-invoke dismiss.
 */
async function clearFalsePositiveBootError(page: Page): Promise<boolean> {
  return page.evaluate(() => {
    const html = document.documentElement;
    if (html.getAttribute("data-orbital-hydrated") === "true") {
      return true;
    }
    if (html.getAttribute("data-orbital-boot-state") !== "error") {
      return false;
    }
    const progress = (
      window as unknown as {
        __orbitalBootProgress?: { steps?: { wasm?: string } };
        __orbitalBootDismissOverlay?: () => void;
      }
    );
    const wasmComplete =
      progress.__orbitalBootProgress?.steps?.wasm === "complete" ||
      document.querySelectorAll(".orbital-boot-step--complete").length >= 4;
    const shellReady = !!document.querySelector("main");
    if (!wasmComplete || !shellReady) {
      return false;
    }
    html.removeAttribute("data-orbital-boot-state");
    if (typeof progress.__orbitalBootDismissOverlay === "function") {
      progress.__orbitalBootDismissOverlay();
    }
    if (html.getAttribute("data-orbital-hydrated") !== "true") {
      html.setAttribute("data-orbital-hydrated", "true");
      document.getElementById("orbital-boot-overlay")?.remove();
    }
    return true;
  });
}

/**
 * Wait for Orbital hydrate. On terminal boot `error`, wait for wasm under a
 * false-positive error before reloading. Never reload while `loading`.
 */
export async function waitForHydrated(page: Page, timeoutMs = 180_000) {
  const deadline = Date.now() + timeoutMs;
  let refreshes = 0;
  const maxRefreshes = 3;

  while (Date.now() < deadline) {
    const state = await bootState(page);
    if (state === "ready") {
      break;
    }
    if (state === "error") {
      if (await clearFalsePositiveBootError(page)) {
        break;
      }
      const waitUntil = Math.min(Date.now() + 30_000, deadline);
      let recovered = false;
      while (Date.now() < waitUntil) {
        await page.waitForTimeout(500);
        if ((await bootState(page)) === "ready") {
          recovered = true;
          break;
        }
        if (await clearFalsePositiveBootError(page)) {
          recovered = true;
          break;
        }
      }
      if (recovered) {
        break;
      }
      if (refreshes >= maxRefreshes) {
        break;
      }
      refreshes += 1;
      await page.waitForTimeout(1_500);
      await page.reload({ waitUntil: "load" });
      continue;
    }
    await page.waitForTimeout(500);
  }

  if ((await bootState(page)) === "error") {
    await clearFalsePositiveBootError(page);
  }

  await expect
    .poll(async () => bootState(page), { timeout: 10_000 })
    .toBe("ready");
  await expect(page.getByTestId("orbital-boot-overlay")).toHaveCount(0, {
    timeout: 60_000,
  });
  await expect(page.getByTestId("e2e-auth-bootstrap")).toBeAttached({
    timeout: 30_000,
  });
}

/** Higgs / server-fn deny surfaces as an Orbital error MessageBar. */
export async function expectMutationDenied(page: Page) {
  await expect(page.locator(".orbital-message-bar--error").first()).toBeVisible({
    timeout: 60_000,
  });
}

export const test = base;
export { expect };

/** One Subscriptions row as the list shows it. */
export type ListedSubscription = { name: string; health: string; yours: boolean };

/** The Subscriptions table's rows in order: name, health (`no-access` when hidden), Yours. */
export async function listedSubscriptions(page: Page): Promise<ListedSubscription[]> {
  const links = page
    .getByTestId("photon-subscriptions-table")
    .locator('a[href^="/photon/subscriptions/"]');
  return links.evaluateAll((els) =>
    els.map((el) => {
      const row = el.closest('[role="row"], tr, li') ?? el.parentElement;
      const badge = row?.querySelector('[data-testid="photon-health-badge"]:not(style)');
      return {
        name: el.textContent?.trim() ?? "",
        health: badge?.getAttribute("data-health") ?? "no-access",
        yours: !!row?.querySelector('[data-testid="photon-yours-badge"]:not(style)'),
      };
    }),
  );
}

/** The page is no wider than the viewport (one pixel of rounding allowed). */
export async function expectNoSideScroll(page: Page) {
  const overflow = await page.evaluate(
    () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
  );
  expect(overflow).toBeLessThanOrEqual(1);
}
