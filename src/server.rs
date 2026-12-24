// SPDX-FileCopyrightText: Copyright Logically Magic Inc. <hello@logicallymagic.com>
// SPDX-FileCopyrightText: Copyright Hamid Jahanzad <Hamid@Jahanzad.com>
// SPDX-FileCopyrightText: Copyright Contributors to the Simul8:Push
// SPDX-License-Identifier: Apache-2.0

//! Axum state and router for Simul8:Push (`simul8/DESIGN.md` §2.1).

use std::collections::HashMap;
use std::sync::Arc;

use axum::routing::{get, post};

use crate::handlers::AppState;

/// The simulator ids this family owns.
pub const SIMULATORS: &[&str] = &["apns", "fcm"];

/// The schema this family owns.
pub const SCHEMA: &str = "mail";

/// Build the service state.
///
/// # Errors
///
/// Returns the error from any boot step the shell surfaces.
pub async fn build_state(core: sentin8::shell::ServiceCore) -> anyhow::Result<AppState> {
    let workload_registry =
        match sentin8::auth::workload_registry::WorkloadMap::boot_load("simul8:push").await {
            Ok(map) => map,
            Err(e) => {
                tracing::warn!(error = %e, "simul8-push: workload registry unavailable at boot");
                sentin8::auth::workload_registry::WorkloadMap::boot_load_empty("simul8:push")
            }
        };

    let runtime = simul8::runtime::SimulatorState {
        config: Arc::new(simul8::runtime::SimulatorConfig::new(
            "simul8:push",
            simul8::contracts::SimulatorFamily::Push,
            SIMULATORS,
            SCHEMA,
        )
            .declaring(simul8::contracts::ProviderConfigDeclaration {
                provider_kind: "apns".to_string(),
                config_keys: vec!["host".to_string(), "topic".to_string()],
                target: "push.providers.config.host".to_string(),
                description: "A push provider row naming the simulator as the APNs endpoint".to_string(),
            })
            .declaring(simul8::contracts::ProviderConfigDeclaration {
                provider_kind: "fcm".to_string(),
                config_keys: vec!["host".to_string(), "project_id".to_string()],
                target: "push.providers.config.host".to_string(),
                description: "A push provider row naming the simulator as the FCM endpoint".to_string(),
            })),
        pool: core.pool.clone(),
        shell_config: core.config.clone(),
        workload_registry,
        policy: core.admin.policy.clone(),
        admin: core.admin.clone(),
        scenarios: Arc::new(tokio::sync::RwLock::new(HashMap::new())),
        opt_ins: Arc::new(tokio::sync::RwLock::new(HashMap::new())),
    };

    let env_id = std::env::var("SIMUL8_PUSH_ENV_ID")
        .ok()
        .and_then(|v| uuid::Uuid::parse_str(v.trim()).ok());

    // Load this environment's opt-in at boot (best effort; the
    // enabled rows below remain the gate authority).
    simul8::runtime::boot_load_opt_in(&runtime, env_id).await;

    Ok(AppState { runtime, env_id })
}

/// Add this service's routes onto the shell-provided router.
pub fn routes(router: axum::Router<AppState>) -> axum::Router<AppState> {
    router
        .route("/v1/health", get(crate::handlers::health))
        // APNs: the device-token path the adapter posts to.
        .route("/3/device/{token}", post(crate::providers::apns_send))
        // FCM v1: the project messages:send path the adapter posts to.
        .route(
            "/v1/projects/{project}/messages:send",
            post(crate::providers::fcm_send),
        )
        // Operator / test helper.
        .route("/v1/push/test", post(crate::handlers::push_test))
        .merge(simul8::runtime::management_routes(axum::Router::new()))
        .route(
            "/v1/admin/policy-sets",
            get(sentin8::shield::admin::list_policy_sets::<AppState>),
        )
        .route(
            "/v1/admin/policy-sets/{name}",
            get(sentin8::shield::admin::get_policy_set::<AppState>)
                .put(sentin8::shield::admin::put_policy_set::<AppState>)
                .delete(sentin8::shield::admin::delete_policy_set::<AppState>),
        )
        .route(
            "/v1/admin/policy-sets/{name}/test",
            post(sentin8::shield::admin::test_policy_set::<AppState>),
        )
}
