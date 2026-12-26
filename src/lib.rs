//! Read-only Otti Dashboard library.
//!
//! The dashboard reads the infrastructure graph and changes from Otti and live
//! container/probe state from Prometheus. It never writes to either system.

pub mod constant;
pub mod graph;
pub mod live;
pub mod otti;
pub mod server;

/// Reads a trimmed environment variable, treating blank values as absent.
pub(crate) fn get_trimmed_environment_value(name: &str) -> Option<String> {
    std::env::var(name)
        .ok()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
}
