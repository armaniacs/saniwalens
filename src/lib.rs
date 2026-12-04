//! saniwalens — analyze coding-agent usage to find configuration optimizations.
//!
//! The crate is layered (see `docs/specs/architecture.md`): an `adapter` owns the
//! upstream input formats, a pure `core` derives events and aggregates, a `store`
//! persists them, and `report` renders. Modules are added as their contracts gain
//! tests — nothing is scaffolded ahead of a failing test.

pub mod adapter;
pub mod cli;
pub mod core;
#[cfg(test)]
mod scratch;
pub mod session;
pub mod session_env;
pub mod store;
pub mod time;
pub mod web;

/// The version stamped by the root `build.rs` (`git describe`).
pub fn version() -> &'static str {
    env!("SANIWALENS_VERSION")
}

#[cfg(test)]
mod version_tests {
    /// Same pin as the `--version` test in `cli`: the placeholder only ships
    /// where git cannot answer, and this checkout can.
    #[test]
    fn version_is_stamped_and_not_the_placeholder() {
        let version = super::version();
        assert!(!version.is_empty());
        assert_ne!(version, "0.0.0");
    }
}
