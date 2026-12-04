//! Reads Windows taskbar identities and checks that a handle still belongs to the selected window.

use std::io;
use std::mem::ManuallyDrop;
use std::path::Path;

use anyhow::{Result, anyhow, ensure};
use serde::{Deserialize, Serialize};
use windows::Win32::Foundation::{HWND as ShellHwnd, RPC_E_CHANGED_MODE};
use windows::Win32::Storage::EnhancedStorage::PKEY_AppUserModel_ID;
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
use windows::Win32::System::Variant::{VT_EMPTY, VT_LPWSTR};
use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow};
use windows_core::PWSTR;
use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_NO_MORE_FILES, FILETIME, HWND, INVALID_HANDLE_VALUE, LPARAM,
};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::Threading::{
    GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GA_ROOT, GW_OWNER, GWL_EXSTYLE, GetAncestor, GetShellWindow, GetWindow,
    GetWindowLongW, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IsIconic,
    IsWindowVisible, SW_RESTORE, SetForegroundWindow, ShowWindowAsync, WS_EX_APPWINDOW,
    WS_EX_TOOLWINDOW,
};

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
pub(super) struct WindowIdentity {
    handle: usize,
    process_id: u32,
    thread_id: u32,
    process_started: u64,
}

// Initialize COM on the thread doing the Shell calls. A caller that already
// initialized a different apartment keeps ownership of that initialization.
pub(super) fn with_com<T>(operation: impl FnOnce() -> Result<T>) -> Result<T> {
    struct Apartment(bool);

    impl Drop for Apartment {
        fn drop(&mut self) {
            if self.0 {
                unsafe { CoUninitialize() };
            }
        }
    }

    let result = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    if result != RPC_E_CHANGED_MODE {
        result.ok()?;
    }
    let _apartment = Apartment(result.is_ok());
    operation()
}

// A process creation time distinguishes a reused PID from the original owner.
fn process_started(process_id: u32) -> io::Result<u64> {
    let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, process_id) };
    if process.is_null() {
        return Err(io::Error::last_os_error());
    }
    let (mut created, mut exited, mut kernel, mut user) = (
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
    );
    let read =
        unsafe { GetProcessTimes(process, &mut created, &mut exited, &mut kernel, &mut user) };
    let result = if read == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(u64::from(created.dwHighDateTime) << 32 | u64::from(created.dwLowDateTime))
    };
    unsafe { CloseHandle(process) };
    result
}

fn identity(window: HWND) -> io::Result<Option<WindowIdentity>> {
    let mut process_id = 0;
    let thread_id = unsafe { GetWindowThreadProcessId(window, &mut process_id) };
    if thread_id == 0 {
        return Ok(None);
    }
    let process_started = process_started(process_id)?;
    Ok(Some(WindowIdentity {
        handle: window as usize,
        process_id,
        thread_id,
        process_started,
    }))
}

impl WindowIdentity {
    pub(super) fn is_current(self) -> io::Result<bool> {
        Ok(identity(self.handle as HWND)? == Some(self))
    }

    pub(super) fn is_selectable(self) -> bool {
        self.process_id != std::process::id() && selectable(self.handle as HWND)
    }

    pub(super) fn activate(self) -> Result<()> {
        ensure!(
            self.is_current()? && self.is_selectable(),
            "taskbar_window_unavailable"
        );
        let window = self.handle as HWND;
        if unsafe { IsIconic(window) } != 0 {
            ensure!(
                unsafe { ShowWindowAsync(window, SW_RESTORE) } != 0,
                "taskbar_window_activation_failed"
            );
        }
        ensure!(
            unsafe { SetForegroundWindow(window) } != 0,
            "taskbar_window_activation_failed"
        );
        Ok(())
    }

    // Return only the executable name. The picker needs an app label, and it
    // can still show the window title when the process name is unavailable.
    pub(super) fn app_name(self) -> Option<String> {
        let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, self.process_id) };
        if process.is_null() {
            return None;
        }
        let mut path = vec![0; 32_768];
        let mut length = path.len() as u32;
        let read =
            unsafe { QueryFullProcessImageNameW(process, 0, path.as_mut_ptr(), &mut length) };
        unsafe { CloseHandle(process) };
        if read == 0 {
            return None;
        }
        let image = String::from_utf16_lossy(&path[..length as usize]);
        Path::new(&image)
            .file_stem()
            .map(|name| name.to_string_lossy().into_owned())
    }

    fn property_store(self) -> windows_core::Result<IPropertyStore> {
        unsafe { SHGetPropertyStoreForWindow(ShellHwnd(self.handle as HWND)) }
    }

    // Keep the original UTF-16 value and distinguish an unset override from a
    // string. Reject other types before mutating any member of a group.
    pub(super) fn read_app_id(self) -> Result<Option<Vec<u16>>> {
        let store = self.property_store()?;
        let value = unsafe { store.GetValue(&PKEY_AppUserModel_ID)? };
        let raw = unsafe { &*value.Anonymous.Anonymous };
        match raw.vt {
            VT_EMPTY => Ok(None),
            VT_LPWSTR => {
                let text = unsafe { raw.Anonymous.pwszVal };
                if text.is_null() {
                    Err(anyhow!("Windows returned a null taskbar identity."))
                } else {
                    Ok(Some(unsafe { text.as_wide() }.to_vec()))
                }
            }
            _ => Err(anyhow!("Unexpected Windows taskbar identity type.")),
        }
    }

    // SetValue copies the property before returning. The UTF-16 buffer stays
    // alive through that call. The outgoing variant borrows Rust's buffer, so
    // its Drop implementation must not free it with the COM allocator.
    pub(super) fn write_app_id(self, app_id: Option<&[u16]>) -> Result<()> {
        let store = self.property_store()?;
        let mut value = ManuallyDrop::new(PROPVARIANT::default());
        let mut text;
        if let Some(app_id) = app_id {
            text = app_id.to_vec();
            text.push(0);
            unsafe {
                let raw = &mut *value.Anonymous.Anonymous;
                raw.vt = VT_LPWSTR;
                raw.Anonymous.pwszVal = PWSTR(text.as_mut_ptr());
            }
        }
        unsafe { store.SetValue(&PKEY_AppUserModel_ID, &*value)? };
        Ok(())
    }
}

// Exclude shell, tool, and ordinary owned windows. A minimized top-level
// window remains eligible because it retains WS_VISIBLE.
fn selectable(window: HWND) -> bool {
    unsafe {
        let style = GetWindowLongW(window, GWL_EXSTYLE) as u32;
        window != GetShellWindow()
            && IsWindowVisible(window) != 0
            && GetAncestor(window, GA_ROOT) == window
            && style & WS_EX_TOOLWINDOW == 0
            && (GetWindow(window, GW_OWNER).is_null() || style & WS_EX_APPWINDOW != 0)
    }
}

// Collect handles in the FFI callback and do fallible work after returning to Rust.
fn window_handles() -> io::Result<Vec<HWND>> {
    unsafe extern "system" fn collect(window: HWND, output: LPARAM) -> i32 {
        unsafe { &mut *(output as *mut Vec<HWND>) }.push(window);
        1
    }

    let mut handles = Vec::<HWND>::new();
    let enumerated = unsafe { EnumWindows(Some(collect), &mut handles as *mut _ as LPARAM) };
    if enumerated == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(handles)
}

pub(super) fn recovery_windows() -> io::Result<Vec<WindowIdentity>> {
    Ok(window_handles()?
        .into_iter()
        .filter_map(|window| identity(window).ok().flatten())
        .filter(|window| window.process_id != std::process::id())
        .collect())
}

pub(super) fn list() -> io::Result<Vec<(WindowIdentity, String)>> {
    Ok(window_handles()?
        .into_iter()
        .filter_map(|window| {
            if !selectable(window) {
                return None;
            }
            let window_id = identity(window).ok().flatten()?;
            if window_id.process_id == std::process::id() {
                return None;
            }
            let capacity = unsafe { GetWindowTextLengthW(window) }.clamp(0, 32_767) + 1;
            let mut title = vec![0; capacity as usize];
            let length = unsafe { GetWindowTextW(window, title.as_mut_ptr(), capacity) };
            (length > 0).then(|| {
                (
                    window_id,
                    String::from_utf16_lossy(&title[..length as usize]),
                )
            })
        })
        .collect())
}

// Legacy writers may have no journal. Skip fallback when another WITS
// instance is present. Our own recovery workers use locked journals.
pub(super) fn has_other_wits_process() -> io::Result<bool> {
    let executable = std::env::current_exe()?;
    let own_name = executable
        .file_name()
        .ok_or_else(|| io::Error::other("Missing WITS executable name."))?
        .to_string_lossy();
    let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snapshot == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error());
    }
    let mut entry = PROCESSENTRY32W {
        dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    let own_pid = std::process::id();
    let mut next = unsafe { Process32FirstW(snapshot, &mut entry) };
    let result = loop {
        if next == 0 {
            let error = io::Error::last_os_error();
            break if error.raw_os_error() == Some(ERROR_NO_MORE_FILES as i32) {
                Ok(false)
            } else {
                Err(error)
            };
        }
        let end = entry
            .szExeFile
            .iter()
            .position(|&unit| unit == 0)
            .unwrap_or(entry.szExeFile.len());
        let name = String::from_utf16_lossy(&entry.szExeFile[..end]);
        if entry.th32ProcessID != own_pid
            && entry.th32ParentProcessID != own_pid
            && (name.eq_ignore_ascii_case(&own_name) || name.eq_ignore_ascii_case("wits-tools.exe"))
        {
            break Ok(true);
        }
        next = unsafe { Process32NextW(snapshot, &mut entry) };
    };
    unsafe { CloseHandle(snapshot) };
    result
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;
    use std::ptr::{null, null_mut};

    use uuid::Uuid;
    use windows_sys::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow};
    use windows_sys::w;

    use super::super::TaskbarState;
    use super::super::recovery::{
        Member, RecoveryJournal, RecoveryPlan, activation_app_id, reset_missing_identity,
    };
    use super::{HWND, identity, with_com};

    // A disposable native window lets the test verify the actual Shell
    // property without changing any running application's taskbar buttons.
    struct Window(HWND);

    impl Drop for Window {
        fn drop(&mut self) {
            unsafe { DestroyWindow(self.0) };
        }
    }

    #[test]
    fn restore_all_recovers_a_previous_writers_group() -> anyhow::Result<()> {
        with_com(|| {
            let directory = tempfile::tempdir()?;
            let fixture = Window(unsafe {
                CreateWindowExW(
                    0,
                    w!("STATIC"),
                    w!("WITS recovery test"),
                    0,
                    0,
                    0,
                    0,
                    0,
                    null_mut(),
                    null_mut(),
                    null_mut(),
                    null(),
                )
            });
            let window = identity(fixture.0)?.expect("disposable window");
            let original = window.read_app_id()?;
            let activation = Uuid::new_v4();
            let plan = RecoveryPlan {
                group_app_id: activation_app_id(activation),
                members: vec![Member {
                    window,
                    original: original.clone(),
                }],
            };
            let journal = RecoveryJournal::write(directory.path(), activation, &plan)?;
            window.write_app_id(Some(&plan.group_app_id))?;

            // A fresh process cannot restore a live writer's group. Once the
            // writer's lock disappears, the same request must recover it.
            let restarted = TaskbarState::default();
            restarted.restore(None, directory.path(), None)?;
            assert_eq!(
                window.read_app_id()?.as_deref(),
                Some(plan.group_app_id.as_slice())
            );
            drop(journal);
            restarted.restore(None, directory.path(), None)?;
            assert_eq!(window.read_app_id()?, original);
            assert_eq!(directory.path().read_dir()?.count(), 0);

            // Fallback skips active IDs and existing records, and clears only
            // an exact WITS override with no journal.
            let journal = RecoveryJournal::write(directory.path(), activation, &plan)?;
            window.write_app_id(Some(&plan.group_app_id))?;
            reset_missing_identity(window, directory.path(), &HashSet::new())?;
            assert_eq!(window.read_app_id()?, Some(plan.group_app_id.clone()));
            journal.clear()?;
            drop(journal);
            let active = HashSet::from([plan.group_app_id.clone()]);
            reset_missing_identity(window, directory.path(), &active)?;
            assert_eq!(window.read_app_id()?, Some(plan.group_app_id));
            reset_missing_identity(window, directory.path(), &HashSet::new())?;
            assert!(window.read_app_id()?.is_none());
            let app_id: Vec<_> = "Example.NormalApp".encode_utf16().collect();
            window.write_app_id(Some(&app_id))?;
            reset_missing_identity(window, directory.path(), &HashSet::new())?;
            assert_eq!(window.read_app_id()?, Some(app_id));
            window.write_app_id(original.as_deref())?;
            Ok(())
        })
    }
}
