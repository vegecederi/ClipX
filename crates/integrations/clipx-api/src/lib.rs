//! Local REST API of ClipX.
//!
//! This crate is a transport layer: it translates HTTP into calls to the existing ClipX
//! services and holds no business logic of its own. It does not depend on the UI.
//!
//! - [`server`]: binding, serving and graceful shutdown.
//! - [`controller`]: turning the server on and off while the application runs.
//! - [`token`] and [`auth`]: the access token and its verification.
//! - [`routes`]: one module per resource. New resources (downloads, conversion,
//!   compression, trimming) get a module there and are mounted in `routes::protected`,
//!   which puts them behind authentication and into the OpenAPI document. The service
//!   handles they need belong in [`ApiState`].
//!
//! The server only listens on the loopback interface. Everything under `/api/v1` except
//! the health check requires `Authorization: Bearer <token>`.

pub mod auth;
pub mod controller;
pub mod error;
pub mod routes;
pub mod server;
pub mod token;

pub use controller::{ApiController, ApiFailure, ApiStatus};
pub use routes::{ApiState, router};
pub use server::{ApiServer, start};
