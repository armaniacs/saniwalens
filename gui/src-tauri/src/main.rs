// Thin binary shell: all logic lives in the library so tests skip the window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    saniwalens_gui_lib::run();
}
