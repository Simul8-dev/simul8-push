// SPDX-FileCopyrightText: Copyright Logically Magic Inc. <hello@logicallymagic.com>
// SPDX-FileCopyrightText: Copyright Hamid Jahanzad <Hamid@Jahanzad.com>
// SPDX-FileCopyrightText: Copyright Contributors to the Simul8:Push
// SPDX-License-Identifier: Apache-2.0

//! Simul8:Push handlers - the shared management surface helpers plus the
//! simulator endpoints (the APNs and FCM provider paths live in `providers`).

use axum::http::StatusCode;
use axum::Json;
use uuid::Uuid;

/// The shared service state.
#[derive(Clone)]
pub struct AppState {
    /// The shared simulator runtime state.
    pub runtime: simul8::runtime::SimulatorState,
    /// The environment the protocol endpoints answer for.
    pub env_id: Option<Uuid>,
}

impl sentin8::shield::admin::HasPolicyAdmin for AppState {
    fn policy_admin(&self) -> &sentin8::shield::admin::SharedAdminState {
        &self.runtime.admin
    }
}

impl simul8::runtime::HasSimulatorState for AppState {
    fn simulator_state(&self) -> &simul8::runtime::SimulatorState {
        &self.runtime
    }
}

/// The scripted outcome for a simulator, when an active scenario declares one
/// for this recipient.
///
/// A scenario script may carry `outcomes: [{ "match": "...", "outcome": "permanent|rate_limited|unavailable" }]`.
/// When no scenario is active or nothing matches, the simulator answers the
/// provider's success path.
pub async fn outcome_for(state: &AppState, simulator: &str, match_value: &str) -> Option<String> {
    let env_id = state.env_id?;
    let scenario = simul8::runtime::active_scenario(&state.runtime, env_id, simulator).await?;
    let outcomes = scenario.script.get("outcomes")?.as_array()?;
    for entry in outcomes {
        let matches = entry
            .get("match")
            .and_then(|v| v.as_str())
            .map(|m| m == match_value)
            .unwrap_or(false);
        if matches {
            return entry
                .get("outcome")
                .and_then(|v| v.as_str())
                .map(str::to_string);
        }
    }
    None
}

/// Record one simulated interaction in this family's run log and audit
/// journal. Returns the run id (nil when there is no environment to attribute
/// it to).
pub async fn record_simulated(
    state: &AppState,
    simulator: &str,
    request: serde_json::Value,
    response: serde_json::Value,
    outcome: &str,
) -> Uuid {
    let Some(env_id) = state.env_id else {
        return Uuid::nil();
    };
    match simul8::runtime::record_run(
        &state.runtime,
        env_id,
        simulator,
        None,
        &request,
        &response,
        outcome,
    )
    .await
    {
        Ok(id) => id,
        Err(e) => {
            tracing::warn!(error = ?e, simulator, "simul8-push: run record failed");
            Uuid::nil()
        }
    }
}

/// `GET /v1/health` - liveness probe.
#[utoipa::path(get, path = "/v1/health", tag = "health",
    responses((status = 200, description = "Service is alive")))]
pub async fn health() -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "status": "ok",
        "service": "simul8:push",
        "version": sentin8::build_info::id(),
        "build": sentin8::build_info::build_hash(),
    }))
}

/// `POST /v1/push/test` - drive a push provider endpoint from the operator
/// console or a test without an HTTP adapter.
pub async fn push_test(
    axum::extract::State(state): axum::extract::State<AppState>,
    headers: axum::http::HeaderMap,
    Json(req): Json<serde_json::Value>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let provider = req
        .get("provider")
        .and_then(|v| v.as_str())
        .unwrap_or("apns")
        .to_string();
    if let Err((status, msg)) =
        simul8::runtime::gate_protocol(&state.runtime, state.env_id, &headers, &provider).await
    {
        return Err((status, msg));
    }
    let provider = req
        .get("provider")
        .and_then(|v| v.as_str())
        .unwrap_or("apns");
    let token = req
        .get("token")
        .and_then(|v| v.as_str())
        .ok_or((StatusCode::UNPROCESSABLE_ENTITY, "token is required".to_string()))?;

    if let Some(outcome) = outcome_for(&state, provider, token).await {
        return Err((
            StatusCode::SERVICE_UNAVAILABLE,
            format!("scripted outcome: {outcome}"),
        ));
    }

    let run_id = record_simulated(
        &state,
        provider,
        serde_json::json!({ "token": token, "title": req.get("title"), "body": req.get("body") }),
        serde_json::json!({ "accepted": true }),
        "accepted",
    )
    .await;

    Ok(Json(serde_json::json!({
        "accepted": true,
        "provider": provider,
        "run_id": run_id,
        "simulated": true,
    })))
}
