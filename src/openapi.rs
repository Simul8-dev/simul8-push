// SPDX-FileCopyrightText: Copyright Logically Magic Inc. <hello@logicallymagic.com>
// SPDX-FileCopyrightText: Copyright Hamid Jahanzad <Hamid@Jahanzad.com>
// SPDX-FileCopyrightText: Copyright Contributors to the Simul8:Push
// SPDX-License-Identifier: Apache-2.0

//! OpenAPI spec for Simul8:Push.

use utoipa::OpenApi;

/// OpenAPI spec for the Simul8:Push simulator.
#[derive(OpenApi)]
#[openapi(
    info(title = "Simul8:Push", version = "1.0.0"),
    paths(crate::handlers::health),
    tags(
        (name = "push", description = "APNs and FCM push provider endpoints"),
        (name = "health", description = "Liveness"),
    )
)]
pub struct PushOpenApi;

/// Serialize the OpenAPI document for the registration dump.
pub fn dump() -> serde_json::Value {
    use utoipa::OpenApi as _;
    serde_json::to_value(PushOpenApi::openapi()).unwrap_or(serde_json::Value::Null)
}
