// SPDX-FileCopyrightText: Copyright Logically Magic Inc. <hello@logicallymagic.com>
// SPDX-FileCopyrightText: Copyright Hamid Jahanzad <Hamid@Jahanzad.com>
// SPDX-FileCopyrightText: Copyright Contributors to the Simul8:Push
// SPDX-License-Identifier: Apache-2.0

//! # Simul8:Push - the APNs and FCM provider endpoints
//!
//! Owns the outside-world protocols of COMM-4 and COMM-10 (design of record
//! §2.1):
//!
//! - **APNs**: `POST /3/device/{token}` with `apns-topic`, `apns-push-type`,
//!   the `aps` JSON body, and the `apns-id` response header.
//! - **FCM v1**: `POST /v1/projects/{project}/messages:send` with the
//!   `{ message: { token, notification, data } }` body.
//!
//! Design reference: `simul8/DESIGN.md` and
//! `../design/sentin8-simul8-simulators-design.md` §2.1, §4.

#![deny(missing_docs)]
#![forbid(unsafe_code)]

/// HTTP handlers: the management helpers and simulator endpoints.
pub mod handlers;
/// OpenAPI spec assembly.
pub mod openapi;
/// Service self-registration declarations.
pub mod registration;
/// The APNs and FCM provider endpoints (COMM-5).
pub mod providers;
/// Axum state construction and the router.
pub mod server;
