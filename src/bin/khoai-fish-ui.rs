#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[path = "../ui.rs"]
mod ui;

fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.as_slice() == ["--update"] {
        if let Err(error) = khoai_fish::core::updater::run_cli() {
            eprintln!("khoai-fish-ui: {error}");
            std::process::exit(1);
        }
        return;
    }
    if args.as_slice() == ["--help"] || args.as_slice() == ["-h"] {
        println!("Usage: khoai-fish-ui [--update]");
        return;
    }
    if !args.is_empty() {
        eprintln!("khoai-fish-ui: unknown option");
        std::process::exit(1);
    }
    if let Err(error) = ui::run() {
        eprintln!("khoai-fish-ui: {error}");
        std::process::exit(1);
    }
}
