//! saniwalens GUI backend: a thin Tauri IPC translation layer over the
//! `saniwalens` library crate (`docs/specs/gui.md`). The window-facing logic
//! lives here so unit tests can run without a display; `main.rs` is a shell
//! that only calls [`run`].

/// Build the Tauri app and run its event loop. IPC commands land with the
/// next slice's task; this is the workspace skeleton the rest hangs from.
pub fn run() {
    tauri::Builder::default()
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
