#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[path = "../ui.rs"]
mod ui;

fn main() {
    if let Err(error) = ui::run() {
        eprintln!("khoai-fish-ui: {error}");
        std::process::exit(1);
    }
}
