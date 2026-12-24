# Simul8:Push

**Website: [simul8.sentin8.dev](https://simul8.sentin8.dev/)** - the product pages, the per-service design of record, and the security model.

The APNs and FCM push provider endpoint simulator (COMM-5).

## 1. Summary

Simul8:Push serves the two device-push provider endpoints `sentin8:push`
already calls:

- **APNs**: `POST /3/device/{token}` with `apns-topic`, `apns-push-type`, the
  `aps` JSON body, and the `apns-id` response header.
- **FCM v1**: `POST /v1/projects/{project}/messages:send` with the
  `{ message: { token, notification, data } }` body.

An environment's `push.providers` row whose `config.host` names the simulator
(APNs) or whose project reaches the simulator (FCM) gets the provider's
response shape unchanged.

## 2. Motivation

`sentin8:push` had `apns` and `fcm` adapters with no provider endpoint to
exercise them against; delivery could only be tested live.

## 3. Architecture & High-Level Design

```mermaid
graph TD
    PUSH["sentin8:push (provider row)"] -->|"POST host/3/device/{token}"| APNS["/3/device/{token}"]
    PUSH -->|"POST v1/projects/{p}/messages:send"| FCM["/v1/projects/{p}/messages:send"]
    APNS --> RUN[("push.runs")]
    FCM --> RUN
    OP["operator console / Dash"] --> MGMT["shared management surface"]
```

## 4. Key Traits and Data Structures

- **APNs provider shape**: bearer auth, `apns-topic`/`apns-push-type`/
  `apns-priority` headers, an `apns-id` header on success, and the provider's
  `{ "reason": ... }` error JSON.
- **FCM v1 message shape**: `{ message: { token, notification, data } }`, and
  the `{ "name": "projects/{p}/messages/{id}" }` success response.

## 5. Rationale, Trade-offs, and Alternatives

- **Why the providers' own paths**: the adapters hardcode the provider host and
  path; a sandbox environment's name resolution points them at the simulator.
- **Why deterministic message ids**: the same token + payload always yields the
  same `apns-id` / FCM message id, so a test can assert on it.

## 6. Internal Implementation & Invariants

- Deterministic synthetic ids (`apns_id_for`, `fcm_message_id`).
- A scripted `outcomes` entry can mark a token `unregistered` (410/404),
  `rate_limited` (429), or `unavailable` (503) to exercise the adapter's
  permanent/retryable split.
- Every interaction is recorded in the run log and audit journal.

## 7. Unresolved Questions / Future Designs

- Web Push / VAPID (COMM-9) lands with the browser push scenario set.

## Documentation map

`README.md`, `DESIGN.md`, `BUSINESS.md`. Design of record:
`../design/sentin8-simul8-simulators-design.md` §2.1 COMM-5.
