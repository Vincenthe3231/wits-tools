//! Registers the native commands and plugins for the desktop workspace.
mod api_tester;
mod browser;
pub mod crawler;
mod downloader;
mod http_transfer;
mod markdown_editor;
#[cfg(windows)]
mod taskbar_grouping;
mod vault;
mod visual_editor;

// Dispatch the crash-recovery subprocess before building an application window.
#[cfg(windows)]
pub fn taskbar_recovery_worker_exit_code() -> Option<i32> {
    taskbar_grouping::recovery_worker_exit_code()
}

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
    #[cfg(windows)]
    let taskbar_handle: fn(tauri::ipc::Invoke<tauri::Wry>) -> bool = tauri::generate_handler![
        taskbar_grouping::taskbar_list_windows,
        taskbar_grouping::taskbar_list_projects,
        taskbar_grouping::taskbar_create_project,
        taskbar_grouping::taskbar_delete_project,
        taskbar_grouping::taskbar_apply_group,
        taskbar_grouping::taskbar_activate_member,
        taskbar_grouping::taskbar_remove_member,
        taskbar_grouping::taskbar_restore_group,
        taskbar_grouping::taskbar_resume_project,
        taskbar_grouping::taskbar_forget_assignments,
        taskbar_grouping::taskbar_restore_all,
        taskbar_grouping::taskbar_finish_close,
        taskbar_grouping::wheel::taskbar_wheel_setting,
    ];
    #[cfg(windows)]
    let wheel_handle: fn(tauri::ipc::Invoke<tauri::Wry>) -> bool = tauri::generate_handler![
        taskbar_grouping::taskbar_list_windows,
        taskbar_grouping::taskbar_list_projects,
        taskbar_grouping::taskbar_activate_member,
        taskbar_grouping::wheel::taskbar_wheel_ready,
        taskbar_grouping::wheel::taskbar_wheel_cancel,
        taskbar_grouping::wheel::taskbar_wheel_choose,
        taskbar_grouping::wheel::taskbar_wheel_dismiss,
    ];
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
    let builder = tauri::Builder::default();
    // Keep active taskbar groups tied to the native process.
    #[cfg(windows)]
    let builder = builder
        .manage(taskbar_grouping::TaskbarState::default())
        .manage(taskbar_grouping::wheel::WheelState::default());
    builder
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(markdown_editor::EditorState::default())
        .manage(crawler::commands::DesktopState::default())
        .manage(downloader::StateData::default())
        .manage(vault::VaultState::new(vault::Launch::detect()))
        .setup(|app| {
            browser::recover(app.handle());
            // Apply member-close transitions even when the editor is elsewhere.
            #[cfg(windows)]
            {
                taskbar_grouping::recover_on_startup(app.handle().clone());
                taskbar_grouping::install_tray(app.handle());
                taskbar_grouping::wheel::init(app.handle());
                taskbar_grouping::monitor_membership(app.handle().clone());
            }
            Ok(())
        })
        // Only the workspace can invoke commands. Remote capture windows have no app IPC.
        .invoke_handler(move |invoke: tauri::ipc::Invoke<tauri::Wry>| {
            if invoke.message.webview().label() == browser::LABEL {
                return browser_toolbar(invoke);
            }
            #[cfg(windows)]
            if invoke.message.webview().label() == taskbar_grouping::wheel::LABEL {
                return wheel_handle(invoke);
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
                #[cfg(windows)]
                "taskbar_list_windows"
                | "taskbar_list_projects"
                | "taskbar_create_project"
                | "taskbar_delete_project"
                | "taskbar_apply_group"
                | "taskbar_activate_member"
                | "taskbar_remove_member"
                | "taskbar_restore_group"
                | "taskbar_resume_project"
                | "taskbar_forget_assignments"
                | "taskbar_restore_all"
                | "taskbar_wheel_setting"
                | "taskbar_finish_close" => taskbar_handle(invoke),
                _ => handle(invoke),
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
