//! Buffers a candidate right press until it becomes a click, drag, or hold.

use std::cell::RefCell;
use std::io;
use std::ptr::{null, null_mut};
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use tauri::AppHandle;
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::Security::{
    GetSidSubAuthority, GetSidSubAuthorityCount, GetTokenInformation, TOKEN_MANDATORY_LABEL,
    TOKEN_QUERY, TokenIntegrityLevel,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP,
    MOUSEINPUT, SendInput, VK_ESCAPE,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetCursorPos, GetForegroundWindow, GetMessageW,
    GetSystemMetrics, GetWindowThreadProcessId, HC_ACTION, KillTimer, LLMHF_INJECTED, MSG,
    MSLLHOOKSTRUCT, SM_SWAPBUTTON, SetTimer, SetWindowsHookExW, UnhookWindowsHookEx, WH_MOUSE_LL,
    WM_MOUSEMOVE, WM_RBUTTONDOWN, WM_RBUTTONUP, WM_TIMER, WindowFromPoint,
};

use super::{Layout, Project, Session, Shared};

const HOLD: Duration = Duration::from_millis(250);
const POLL_MS: u32 = 10;

thread_local! {
    static HOOK: RefCell<Option<Hook>> = const { RefCell::new(None) };
}

enum Press {
    Idle,
    Pending {
        anchor: POINT,
        started: Instant,
        tolerance: i32,
        foreground: usize,
        projects: Arc<[Project]>,
    },
    Open(Session),
    SwallowRelease,
}

struct Hook {
    shared: Arc<Shared>,
    integrity: u32,
    next_id: u32,
    timer: usize,
    press: Press,
    finished: Option<(Session, Option<usize>)>,
}

impl Hook {
    fn accept(&self) -> bool {
        self.shared.enabled.load(Relaxed) && self.shared.ready.load(Relaxed)
    }

    fn pointer(&mut self, message: u32, point: POINT) -> bool {
        match message {
            WM_RBUTTONDOWN
                if matches!(self.press, Press::Idle)
                    && self.accept()
                    && !self.shared.picking.load(Relaxed) =>
            {
                let Some(projects) = self
                    .shared
                    .projects
                    .try_lock()
                    .ok()
                    .map(|projects| projects.clone())
                else {
                    return false;
                };
                // Preserve swapped buttons and let elevated or unknown targets
                // receive original input. SendInput cannot replay across UIPI.
                if projects.is_empty()
                    || unsafe { GetSystemMetrics(SM_SWAPBUTTON) } != 0
                    || !can_replay(point, self.integrity)
                {
                    return false;
                }
                let dpi = super::dpi_at(point);
                if self.timer == 0 {
                    self.timer = unsafe { SetTimer(null_mut(), 0, POLL_MS, None) };
                    if self.timer == 0 {
                        return false;
                    }
                }
                self.press = Press::Pending {
                    anchor: point,
                    started: Instant::now(),
                    tolerance: (6 * dpi / 96).max(3),
                    foreground: unsafe { GetForegroundWindow() } as usize,
                    projects,
                };
                true
            }
            WM_MOUSEMOVE => {
                if let Press::Pending {
                    anchor, tolerance, ..
                } = self.press
                    && ((point.x - anchor.x).abs() > tolerance
                        || (point.y - anchor.y).abs() > tolerance)
                {
                    self.forward_held_down();
                }
                false
            }
            WM_RBUTTONUP => match std::mem::replace(&mut self.press, Press::Idle) {
                Press::Pending { .. } => {
                    if !replay(&[MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP]) {
                        self.shared.ready.store(false, Relaxed);
                    }
                    true
                }
                Press::Open(session) => {
                    let selected =
                        if self.accept() && self.shared.cancelled.load(Relaxed) != session.id {
                            session.selection_at(point)
                        } else {
                            None
                        };
                    self.finished = Some((session, selected));
                    true
                }
                Press::SwallowRelease => true,
                Press::Idle => false,
            },
            _ => false,
        }
    }

    fn forward_held_down(&mut self) {
        self.press = if replay(&[MOUSEEVENTF_RIGHTDOWN]) {
            Press::Idle
        } else {
            self.shared.ready.store(false, Relaxed);
            Press::SwallowRelease
        };
    }

    fn tick(&mut self, app: &AppHandle) {
        if let Some((session, picked)) = self.finished.take() {
            session.close(app, picked);
        }
        if let Press::Open(session) = &self.press {
            let choice = self.shared.choice.swap(0, Relaxed);
            let index = choice as u32 as usize;
            if (choice >> 32) as u32 == session.id
                && index < session.count()
                && self.accept()
                && self.shared.cancelled.load(Relaxed) != session.id
            {
                if let Press::Open(session) =
                    std::mem::replace(&mut self.press, Press::SwallowRelease)
                {
                    session.close(app, Some(index));
                }
                return;
            }
        }
        match &self.press {
            Press::Pending { foreground, .. }
                if !self.accept() || unsafe { GetForegroundWindow() } as usize != *foreground =>
            {
                self.forward_held_down();
            }
            Press::Pending {
                anchor,
                started,
                tolerance,
                projects,
                ..
            } if started.elapsed() >= HOLD => {
                let Some(layout) = Layout::around(*anchor) else {
                    self.forward_held_down();
                    return;
                };
                self.next_id = self.next_id.wrapping_add(1).max(1);
                let session = Session {
                    id: self.next_id,
                    anchor: *anchor,
                    tolerance: *tolerance,
                    layout,
                    projects: projects.clone(),
                    selected: None,
                };
                session.show(app);
                self.press = Press::Open(session);
            }
            Press::Open(session)
                if !self.accept()
                    || self.shared.cancelled.load(Relaxed) == session.id
                    || unsafe { GetAsyncKeyState(i32::from(VK_ESCAPE)) } < 0 =>
            {
                if let Press::Open(session) =
                    std::mem::replace(&mut self.press, Press::SwallowRelease)
                {
                    session.close(app, None);
                }
            }
            _ => {
                if let Press::Open(session) = &mut self.press {
                    let mut point = POINT::default();
                    if unsafe { GetCursorPos(&mut point) } != 0 {
                        session.update(app, point);
                    }
                }
            }
        }
    }

    fn stop_idle_timer(&mut self) {
        if self.timer != 0
            && self.finished.is_none()
            && matches!(self.press, Press::Idle | Press::SwallowRelease)
        {
            unsafe { KillTimer(null_mut(), self.timer) };
            self.timer = 0;
        }
    }
}

pub(super) fn start(app: AppHandle, shared: Arc<Shared>) -> Result<()> {
    let (ready, outcome) = std::sync::mpsc::sync_channel(1);
    std::thread::Builder::new()
        .name("project-wheel-input".to_owned())
        .spawn(move || {
            let result = install(&shared);
            match result {
                Ok(hook) => {
                    shared.hooked.store(true, Relaxed);
                    let _ = ready.send(Ok(()));
                    let mut message = MSG::default();
                    while unsafe { GetMessageW(&mut message, null_mut(), 0, 0) } > 0 {
                        if message.message == WM_TIMER {
                            HOOK.with(|slot| {
                                if let Some(hook) = slot.borrow_mut().as_mut() {
                                    hook.tick(&app);
                                    hook.stop_idle_timer();
                                }
                            });
                        } else {
                            unsafe { DispatchMessageW(&message) };
                        }
                    }
                    unsafe {
                        UnhookWindowsHookEx(hook);
                    }
                    shared.hooked.store(false, Relaxed);
                }
                Err(error) => {
                    let _ = ready.send(Err(error));
                }
            }
        })?;
    outcome
        .recv()
        .context("The project wheel input thread exited.")?
}

fn install(shared: &Arc<Shared>) -> Result<windows_sys::Win32::UI::WindowsAndMessaging::HHOOK> {
    let integrity = process_integrity(unsafe { GetCurrentProcess() })
        .context("Could not check Windows input permissions.")?;
    HOOK.with(|slot| {
        *slot.borrow_mut() = Some(Hook {
            shared: shared.clone(),
            integrity,
            next_id: 0,
            timer: 0,
            press: Press::Idle,
            finished: None,
        });
    });
    let module = unsafe { GetModuleHandleW(null()) };
    let hook = unsafe { SetWindowsHookExW(WH_MOUSE_LL, Some(mouse), module, 0) };
    if hook.is_null() {
        return Err(io::Error::last_os_error().into());
    }
    Ok(hook)
}

unsafe extern "system" fn mouse(code: i32, message: WPARAM, data: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32
        && matches!(message as u32, WM_MOUSEMOVE | WM_RBUTTONDOWN | WM_RBUTTONUP)
    {
        let info = unsafe { &*(data as *const MSLLHOOKSTRUCT) };
        if info.flags & LLMHF_INJECTED == 0
            && HOOK.with(|slot| {
                slot.try_borrow_mut()
                    .ok()
                    .and_then(|mut state| {
                        state
                            .as_mut()
                            .map(|hook| hook.pointer(message as u32, info.pt))
                    })
                    .unwrap_or(false)
            })
        {
            return 1;
        }
    }
    unsafe { CallNextHookEx(null_mut(), code, message, data) }
}

fn replay(flags: &[u32]) -> bool {
    // At most two events. If Windows only accepts the down event of a short
    // click, send its matching up separately to avoid leaving a button held.
    let mut inputs = [INPUT::default(); 2];
    for (&flag, input) in flags.iter().zip(&mut inputs) {
        input.r#type = INPUT_MOUSE;
        input.Anonymous = INPUT_0 {
            mi: MOUSEINPUT {
                dwFlags: flag,
                ..Default::default()
            },
        };
    }
    let size = std::mem::size_of::<INPUT>() as i32;
    let count = flags.len() as u32;
    let sent = unsafe { SendInput(count, inputs.as_ptr(), size) };
    sent == count || (count == 2 && sent == 1 && unsafe { SendInput(1, &inputs[1], size) } == 1)
}

fn can_replay(point: POINT, own_integrity: u32) -> bool {
    let window = unsafe { WindowFromPoint(point) };
    let mut pid = 0;
    if unsafe { GetWindowThreadProcessId(window, &mut pid) } == 0 {
        return false;
    }
    if pid == std::process::id() {
        return true;
    }
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if handle.is_null() {
        return false;
    }
    let target = process_integrity(handle);
    unsafe { CloseHandle(handle) };
    target.is_some_and(|level| level <= own_integrity)
}

fn process_integrity(process: HANDLE) -> Option<u32> {
    let mut token = null_mut();
    if unsafe { OpenProcessToken(process, TOKEN_QUERY, &mut token) } == 0 {
        return None;
    }
    let mut buffer = [0usize; 16];
    let mut used = 0;
    let ok = unsafe {
        GetTokenInformation(
            token,
            TokenIntegrityLevel,
            buffer.as_mut_ptr().cast(),
            std::mem::size_of_val(&buffer) as u32,
            &mut used,
        )
    } != 0;
    let level = ok.then(|| unsafe {
        let sid = (*(buffer.as_ptr().cast::<TOKEN_MANDATORY_LABEL>()))
            .Label
            .Sid;
        let last = *GetSidSubAuthorityCount(sid) - 1;
        *GetSidSubAuthority(sid, u32::from(last))
    });
    unsafe { CloseHandle(token) };
    level
}
