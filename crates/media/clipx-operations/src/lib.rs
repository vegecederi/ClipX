//! One view over the converter, compressor and trimmer, shared by the interface and the
//! local API.
//!
//! The converter and compressor keep their own queues; [`MediaHub`] sits on their event
//! channels, keeps a snapshot of every job and publishes the changes. Trims requested
//! remotely have no queue in the trimmer, so the hub runs them itself with the
//! trimmer's export function.

mod hub;
mod paths;
mod service;

pub use hub::MediaHub;
