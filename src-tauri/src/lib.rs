//! Registers the native commands and plugins for the desktop workspace.
mod api_tester;
mod browser;
pub mod crawler;
mod downloader;
mod http_transfer;
mod markdown_editor;
mod vault;
mod visual_editor;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let browser_handle: fn(tauri::ipc::Invoke<tauri::Wry>) -> bool = tauri::generate_handler![
        browser::browser_open,
        browser::browser_prepare_close,
        browser::browser_cancel_close,
        browser::browser_finish_close,
    ];
    let browser_toolbar: fn(tauri::ipc::Invoke<tauri::Wry>) -> bool =
        tauri::generate_handler![browser::browser_toolbar];
    let handle: fn(tauri::ipc::Invoke<tauri::Wry>) -> bool = tauri::generate_handler![
        markdown_editor::commands::editor_open,
        markdown_editor::commands::editor_export_package,
        markdown_editor::commands::editor_save,
        // Keep image operations scoped to the editor session.
        markdown_editor::commands::editor_stage_image,
        markdown_editor::commands::editor_read_image,
        markdown_editor::commands::editor_reset,
        markdown_editor::commands::editor_recovery_info,
        markdown_editor::commands::editor_restore,
        markdown_editor::commands::editor_update_recovery,
        visual_editor::visual_pick_file,
        visual_editor::visual_export_board_png,
        visual_editor::editor_created_times,
        visual_editor::visual_open,
        visual_editor::visual_save,
        visual_editor::visual_read_draft,
        visual_editor::visual_write_draft,
        // Keep HTTP execution behind the API Tester command.
        api_tester::api_tester_send,
        // Keep crawls, media transfers, and capture sessions behind typed native commands.
        crawler::commands::crawler_start,
        crawler::commands::crawler_jobs,
        crawler::commands::crawler_results,
        crawler::commands::crawler_stop,
        crawler::commands::crawler_delete,
        crawler::commands::crawler_export,
        crawler::commands::crawler_pick_folder,
        crawler::commands::crawler_download,
        crawler::commands::crawler_downloads,
        crawler::commands::crawler_cancel_download,
        crawler::commands::crawler_open_capture_browser,
        crawler::commands::crawler_capture_browser_sources,
        crawler::commands::crawler_shutdown,
        // Keep the file queue and browser handoff behind native commands.
        downloader::downloader_status,
        downloader::downloader_enqueue,
        downloader::downloader_retry,
        downloader::downloader_cancel,
        downloader::downloader_reveal,
        downloader::downloader_remove_history,
        downloader::downloader_open_capture,
        downloader::downloader_confirm_capture,
        downloader::downloader_shutdown,
        // Keep Vault transfers and installer handoff in the native process.
        vault::vault_action,
        vault::vault_cancel,
    ];
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(markdown_editor::EditorState::default())
        .manage(crawler::commands::DesktopState::default())
        .manage(downloader::StateData::default())
        .manage(vault::VaultState::new(vault::Launch::detect()))
        .setup(|app| {
            browser::recover(app.handle());
            Ok(())
        })
        // Only the workspace can invoke commands. Remote capture windows have no app IPC.
        .invoke_handler(move |invoke: tauri::ipc::Invoke<tauri::Wry>| {
            if invoke.message.webview().label() == browser::LABEL {
                return browser_toolbar(invoke);
            }
            if invoke.message.webview().label() != "main" {
                invoke
                    .resolver
                    .reject("Application commands are unavailable in the capture browser.");
                return true;
            }
            match invoke.message.command() {
                "browser_open"
                | "browser_prepare_close"
                | "browser_cancel_close"
                | "browser_finish_close" => browser_handle(invoke),
                _ => handle(invoke),
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
