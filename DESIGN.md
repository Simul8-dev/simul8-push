# Simul8:Push - Detailed Design Document

> Wire-level design of the APNs and FCM push provider endpoints. For the
> overview read `README.md`; business functionality `BUSINESS.md`. Design of
> record: `../../design/sentin8-simul8-simulators-design.md` §2.1.

## 1. Scope & Context

**Owns** COMM-5: the APNs `/3/device` and FCM `messages:send` endpoints. **Does
NOT own** the device registry, delivery cases, or retries (Sentin8:Push).

```mermaid
graph TD
    subgraph PUSH["simul8:push (schema push)"]
        A["providers: APNs + FCM"]
        MGMT["shared management (runtime)"]
    end
    SVC["sentin8:push adapter"] --> A
    A --> DB[("push.runs")]
```

## 2. Runtime Architecture

Boot on `sentin8-shell`; `build_state` builds the shared
`simul8::runtime::SimulatorState` for the push family and resolves the
environment from `SIMUL8_PUSH_ENV_ID`.

## 3. Data Model

Schema `push`, database `simul8`, role `simul8_push_service` (`bypass_rls: false`):
`simulators`, `scenarios`, `runs`, `seeds`, `outbox`, `audit_journal` - every
tenant table `ENABLE` + `FORCE ROW LEVEL SECURITY`.

## 4. API Surface

| Method | Path | Who calls it | Auth |
|---|---|---|---|
| POST | `/3/device/{token}` | APNs adapter (`push.providers` host) | APNs bearer token |
| POST | `/v1/projects/{project}/messages:send` | FCM adapter | OAuth bearer |
| POST | `/v1/push/test` | console / tests | management |
| GET | `/v1/health` | fleet probe | none |
| - | `/v1/simulators`, `/v1/scenarios`, `/v1/runs`, `/v1/reset`, `/v1/admin/*` | console, Dash | `simul8:push:simulator:{read,write}` |

## 5. Cross-Cutting Concerns

Shield authorization, tenant + RLS, outbox events, audit journal.

## 6. Failure Modes & Recovery

| Failure | Behaviour |
|---|---|
| Missing APNs bearer | 403 `MissingProviderToken` |
| Scripted `unregistered` | 410 (APNs) / 404 `UNREGISTERED` (FCM) |
| Scripted `rate_limited` | 429 |
| Scripted `unavailable` | 503 |
| Missing FCM bearer | 401 |

## 7. Concurrency & Performance Model

One transaction per recorded interaction; deterministic ids.

## 8. Invariants, Insecure-Defaults Rejected, Unsafe Rationale

- The same token + payload always yields the same provider id.
- No `unsafe` code.

## 9. Testing Strategy

- Unit: deterministic `apns_id_for` / `fcm_message_id`.
- Integration: each provider endpoint against a live schema.
- E2E: `sentin8:push` against the simulator.

## 10. Open Questions

- Web Push / VAPID (COMM-9).
