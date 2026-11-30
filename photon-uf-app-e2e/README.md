# photon-uf-app-e2e

Leptos lab host + Playwright for [`photon-app`](../photon-app/) `PhotonRoutes`.

Mounts the same pages a product host would under `/photon`, with lab-only mem
Valence, session injection, and an in-process mem Photon runtime.
**Do not copy this boot into a production host.**

## Run

```bash
export CARGO_BUILD_JOBS=1
export CARGO_TARGET_DIR=target-photon-uf-app
# From the photon-uf-app workspace root.
cargo leptos end-to-end --project photon-uf-app-e2e
```

Do not interrupt the end-to-end run. It stops on its own when Playwright finishes.

Site: `http://127.0.0.1:3190` · seed: `POST /api/test/seed-data`

Boundary integration (no browser):

```bash
cargo test -p photon-uf-app-e2e --features ssr --test boundary_contract
```

## Scenarios

| ID | Asserts |
|----|---------|
| `e2e.auth.anonymous_gate` | Anon gated; no dashboard |
| `e2e.auth.no_admin` | Outsider authenticated; dashboard loads with nothing they can view |
| `e2e.access.*` | No access rows in lists; Access tab; viewer inspects events; outsider denied and requests access |
| `e2e.auth.admin_dashboard` / `e2e.dashboard.load_happy` | Admin sees the four stat cards, Events in 24 h past the 412-event bulk topic, and five recent events |
| `e2e.dashboard.*` | Needs attention lists the failing and stalled fixtures (not the paused one); a reader who sees only healthy subscriptions gets "Every subscription is keeping up"; no sideways scroll at 390px |
| `e2e.topics.*` | Table with key badge, owner, counts and worst health; search by name only; schema fields with the Personal badge and View JSON; subscribers with health; Events tab fixed to the topic; a topic with no events; unknown topic |
| `e2e.subs.*` | Index→detail; unknown subscription |
| `e2e.events.*` | Index→detail; unknown event |
