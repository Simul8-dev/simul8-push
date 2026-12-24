// SPDX-FileCopyrightText: Copyright Logically Magic Inc. <hello@logicallymagic.com>
// SPDX-FileCopyrightText: Copyright Hamid Jahanzad <Hamid@Jahanzad.com>
// SPDX-FileCopyrightText: Copyright Contributors to the Simul8:Push
// SPDX-License-Identifier: Apache-2.0

//! The APNs and FCM endpoints (COMM-5, `design/sentin8-simul8-simulators-design.md`
//! §2.1).
//!
//! `sentin8:push` has two provider adapters whose HTTP contracts are fixed by
//! the real providers:
//!
//! - **APNs**: `POST https://{host}/3/device/{token}` with `apns-topic`,
//!   `apns-push-type`, `apns-priority`, the `aps` JSON body, and an
//!   `apns-id` response header on success.
//! - **FCM**: `POST https://fcm.googleapis.com/v1/projects/{project}/messages:send`
//!   with `{ message: { token, notification, data, android, apns } }`.
//!
//! This module serves those exact paths, so an environment's `push.providers`
//! row whose `config.host` names the simulator (APNs) or whose project hits the
//! simulator (FCM) gets the provider's response shape unchanged.

use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::Json;
use serde_json::Value;

use crate::handlers::AppState;

/// `POST /3/device/{token}` - the APNs endpoint (the `host` a `push.providers`
/// row configures).
///
/// A success answers 200 with the `apns-id` header; a bad topic or a bad token
/// answers the provider's own `{ "reason": "..." }` JSON.
pub async fn apns_send(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(token): Path<String>,
    Json(body): Json<Value>,
) -> Result<Response, (StatusCode, String)> {
    if let Some(env_id) = state.env_id {
        if let Err((status, msg)) =
            simul8::runtime::gate_protocol(&state.runtime, env_id, "apns").await
        {
            return Err((status, msg));
        }
    }

    // APNs authenticates with a bearer provider token; a missing one is 403
    // `MissingProviderToken` as the real service answers.
    let has_bearer = headers
        .get(axum::http::header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .map(|v| v.starts_with("Bearer "))
        .unwrap_or(false);
    if !has_bearer {
        return Ok(provider_error(
            StatusCode::FORBIDDEN,
            "MissingProviderToken",
        ));
    }
    let topic = headers
        .get("apns-topic")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");

    // A scripted refusal can mark this token rejected (410 Unregistered) or
    // rate-limited (429), exercising the adapter's permanent/retryable split.
    if let Some(outcome) = crate::handlers::outcome_for(&state, "apns", &token).await {
        let _ = crate::handlers::record_simulated(
            &state,
            "apns",
            serde_json::json!({ "token": token, "topic": topic, "body": body }),
            serde_json::json!({ "reason": outcome }),
            outcome.as_str(),
        )
        .await;
        let (status, reason) = match outcome.as_str() {
            "unregistered" => (StatusCode::GONE, "Unregistered"),
            "rate_limited" => (StatusCode::TOO_MANY_REQUESTS, "TooManyRequests"),
            "unavailable" => (StatusCode::SERVICE_UNAVAILABLE, "ServiceUnavailable"),
            _ => (StatusCode::OK, ""),
        };
        if status != StatusCode::OK {
            return Ok(provider_error(status, reason));
        }
    }

    // The notification id rides the payload (`aps.thread-id` or the top-level
    // `notification_id` the adapter sends) so the recorded response and the
    // apns-id header agree.
    let notification_id = body
        .get("notification_id")
        .and_then(|v| v.as_str())
        .or_else(|| {
            body.pointer("/aps/thread-id")
                .and_then(|v| v.as_str())
        })
        .unwrap_or("");
    let apns_id = apns_id_for(notification_id, &token);

    let run_id = crate::handlers::record_simulated(
        &state,
        "apns",
        serde_json::json!({ "token": token, "topic": topic, "body": body }),
        serde_json::json!({ "apns-id": apns_id }),
        "accepted",
    )
    .await;

    let response = Response::builder()
        .status(StatusCode::OK)
        .header("apns-id", &apns_id)
        .header("content-type", "application/json")
        .body(axum::body::Body::from(
            serde_json::json!({ "simulated": true, "run_id": run_id, "apns_id": apns_id }).to_string(),
        ))
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    Ok(response)
}

/// `POST /v1/projects/{project}/messages:send` - the FCM v1 endpoint.
pub async fn fcm_send(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(project): Path<String>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, (StatusCode, String)> {
    if let Some(env_id) = state.env_id {
        if let Err((status, msg)) =
            simul8::runtime::gate_protocol(&state.runtime, env_id, "fcm").await
        {
            return Err((status, msg));
        }
    }

    let has_bearer = headers
        .get(axum::http::header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .map(|v| v.starts_with("Bearer "))
        .unwrap_or(false);
    if !has_bearer {
        return Err((
            StatusCode::UNAUTHORIZED,
            "Request is missing required authentication credential".to_string(),
        ));
    }
    let token = body
        .pointer("/message/token")
        .and_then(|v| v.as_str())
        .unwrap_or("");

    if let Some(outcome) = crate::handlers::outcome_for(&state, "fcm", token).await {
        let _ = crate::handlers::record_simulated(
            &state,
            "fcm",
            serde_json::json!({ "project": project, "body": body }),
            serde_json::json!({ "outcome": outcome }),
            outcome.as_str(),
        )
        .await;
        let (status, reason) = match outcome.as_str() {
            "unregistered" => (StatusCode::NOT_FOUND, "UNREGISTERED"),
            "rate_limited" => (StatusCode::TOO_MANY_REQUESTS, "QUOTA_EXCEEDED"),
            "unavailable" => (StatusCode::SERVICE_UNAVAILABLE, "UNAVAILABLE"),
            _ => (StatusCode::OK, ""),
        };
        if status != StatusCode::OK {
            return Err((
                status,
                serde_json::json!({
                    "error": { "code": status.as_u16(), "status": reason, "message": reason }
                })
                .to_string(),
            ));
        }
    }

    let name = format!(
        "projects/{}/messages/{:016x}",
        project,
        fcm_message_id(token, &body)
    );
    let run_id = crate::handlers::record_simulated(
        &state,
        "fcm",
        serde_json::json!({ "project": project, "body": body }),
        serde_json::json!({ "name": name }),
        "accepted",
    )
    .await;

    Ok(Json(serde_json::json!({
        "name": name,
        "simulated": true,
        "run_id": run_id,
    })))
}

/// Build the provider's own error shape (`{ "reason": "..." }`).
fn provider_error(status: StatusCode, reason: &str) -> Response {
    Response::builder()
        .status(status)
        .header("content-type", "application/json")
        .body(axum::body::Body::from(
            serde_json::json!({ "reason": reason }).to_string(),
        ))
        .unwrap_or_else(|_| Response::new(axum::body::Body::empty()))
}

/// A deterministic APNs id (UUID-shaped) for a notification and token.
#[must_use]
pub fn apns_id_for(notification_id: &str, token: &str) -> String {
    let h = fnv1a(&format!("{notification_id}:{token}"));
    format!(
        "{:08x}-{:04x}-4{:03x}-8{:03x}-{:012x}",
        (h >> 32) as u32,
        (h >> 16) as u16,
        (h & 0xfff) as u16,
        ((h >> 12) & 0xfff) as u16,
        h & 0xffff_ffff_ffff
    )
}

/// A deterministic numeric FCM message id.
#[must_use]
pub fn fcm_message_id(token: &str, body: &Value) -> u64 {
    fnv1a(&format!("{token}:{body}"))
}

/// FNV-1a 64-bit hash (deterministic synthetic ids).
fn fnv1a(input: &str) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for b in input.as_bytes() {
        hash ^= u64::from(*b);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apns_id_is_stable_and_uuid_shaped() {
        let a = apns_id_for("n1", "token");
        let b = apns_id_for("n1", "token");
        assert_eq!(a, b);
        assert_ne!(a, apns_id_for("n1", "other"));
        assert_eq!(a.len(), 36);
        assert_eq!(a.chars().filter(|c| *c == '-').count(), 4);
    }

    #[test]
    fn fcm_message_id_is_stable() {
        let body = serde_json::json!({"message": {"token": "t"}});
        assert_eq!(fcm_message_id("t", &body), fcm_message_id("t", &body));
    }
}
