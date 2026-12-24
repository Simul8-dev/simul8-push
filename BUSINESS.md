# Simul8:Push - Business Requirements & Functionality

> Audience: product owners, business analysts, and anyone evaluating what
> Simul8:Push **does for the business**. For architecture read `README.md`;
> for wire-level detail read `DESIGN.md`.

## 1. Business Purpose

- Deliver push notifications in a demo or test without APNs or FCM accounts.
- Exercise the platform's push delivery, device registration, and token
  invalidation flows end to end.
- Test provider failure behaviour (unregistered, rate-limited, unavailable)
  deterministically.

## 2. Business Scope (What the Service Provides)

| Capability | What it does |
|---|---|
| APNs endpoint | Accepts `/3/device/{token}` and returns the provider's `apns-id` |
| FCM endpoint | Accepts `messages:send` and returns the provider's message name |
| Scripted outcomes | Refuses a token with a chosen provider status |

### What the service does NOT own

| Concern | Owner |
|---|---|
| Device registry, delivery cases, retries | Sentin8:Push |
| Message content and channel selection | Sentin8:Post |

## 3. Business Capabilities

| Area | Business rule |
|---|---|
| Provider fidelity | Each endpoint answers the provider's own JSON and status |
| Determinism | The same token + payload yields the same provider id |
| Recording | Every interaction is recorded and journaled |

## 4. Business Events (Outbound)

| Event | When it fires |
|---|---|
| `simul8:push:notification:accepted` | A push notification is accepted |
| `simul8:push:notification:rejected` | A scripted outcome rejects a token |

## 5. Business Rules & Invariants

1. A missing provider credential is refused the way the provider refuses it.
2. Every interaction is recorded.
3. Provider ids are deterministic.

## 6. Target-User Roles & Use Cases

| Persona | What they do with Simul8:Push |
|---|---|
| Developer | Points a `push.providers` row at the simulator |
| QA | Marks a token unregistered and asserts device cleanup |

## 7. KPIs / Success Criteria

| KPI | Target |
|---|---|
| Provider fidelity | The APNs/FCM adapter receives its expected shape |
| Determinism | The same input produces the same provider id |

## 8. Dependencies & Reliance on Other Services

Sentin8:Auth (identity), Shield (authorization), Sentin8:Bus (events),
Sentin8:Sys (audit).

## 9. Acceptance Criteria

1. The APNs adapter receives a 200 with an `apns-id`.
2. The FCM adapter receives the `{ name }` success shape.
3. A scripted `unregistered` outcome produces the provider's token-invalid status.
4. Every interaction is recorded.

## 10. Open Business Questions

- Web Push / VAPID support.
