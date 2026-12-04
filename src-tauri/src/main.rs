// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // Recovery runs in a separate invocation of this executable without Tauri.
    #[cfg(windows)]
    if let Some(code) = wits_tools_lib::taskbar_recovery_worker_exit_code() {
        std::process::exit(code);
    }
    wits_tools_lib::run()
}
