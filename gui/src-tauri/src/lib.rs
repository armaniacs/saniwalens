//! saniwalens GUI backend: a thin Tauri IPC translation layer over the
//! `saniwalens` library crate (`docs/specs/gui.md`). The window-facing logic
//! lives here so unit tests can run without a display; `main.rs` is a shell
//! that only calls [`run`].

// The IPC commands (next task) import the library through this re-export, so
// the dependency is consumed by the crate itself, not only by its tests.
pub use saniwalens;

/// Build the Tauri app and run its event loop. IPC commands land with the
/// next slice's task; this is the workspace skeleton the rest hangs from.
pub fn run() {
    tauri::Builder::default()
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    /// Task 1's deliverable pinned from the consumer side: every seam the GUI
    /// backend will call is reachable from outside the library crate, with
    /// the same parameter vocabulary the web API serves.
    #[test]
    fn library_seams_are_reachable_from_outside_the_crate() {
        assert!(!saniwalens::version().is_empty());
        assert_ne!(saniwalens::version(), "0.0.0");

        let params =
            saniwalens::web::query::parse_query("last=7d&scope=global").expect("query parses");
        let window = saniwalens::web::query::parse_window_params_at(&params, 1_700_000_000)
            .expect("window parses");
        assert_eq!(window.end, Some(1_700_000_000));
        let scope = saniwalens::web::query::parse_scope_param(&params).expect("scope parses");
        assert_eq!(scope, saniwalens::core::scope::ScopeFilter::Global);
        assert_eq!(saniwalens::adapter::harness::Harness::ALL.len(), 3);
    }
}
