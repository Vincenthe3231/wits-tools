# Windows taskbar grouping handoff

## Start here

Build a Windows 11 feature that gives selected windows from different apps one native taskbar button per project. For example, Vince can put a VS Code window, a Firefox window, and a File Explorer window under **Work** while leaving another VS Code window in its normal place. Every member still has to be individually reachable in Alt+Tab and Task View.

**Start with the Windows feasibility test below.** Planning produced two browser simulations. The native Windows mechanism, net taskbar space savings, and recovery after failure still need to be proved. Proceed to the full feature only if the test finds a reliable path for all three release conditions. If a condition fails, report the result and the exact Windows behavior before expanding the implementation.

- [Approved planning brief](https://chatgpt.com/space/page_2213a23981f08191858c5ba44c8dafa7) contains the decisions and interactive previews. This handoff contains the implementation context for a reader without access to the brief.
- [Project grouping preview](taskbar-grouping-preview.html) simulates manual selection, window counts, Alt+Tab and Task View, and the transitions down to one or zero windows. It uses one project and one desktop. Its saved group lasts until page reload.
- [Project wheel preview](taskbar-wheel-preview.html) simulates the follow-up gesture with four sample projects. It uses **0.5 seconds** and a **12 CSS-pixel** movement tolerance for review. The future Windows gesture targets **0.25 seconds**. The preview shows four sectors, so the **More projects** flow is specified below.

## 1. Prove the Windows behavior

Windows already combines multiple windows of the same app through its taskbar settings. The product requirement is a group across independently owned apps. Microsoft documents application-defined grouping with AppUserModelIDs and APIs to add or remove a taskbar item. Those descriptions leave cross-app grouping and recovery on the targeted Windows 11 builds to verify. Treat these as candidates for a small, reversible experiment. A WITS window picker by itself leaves the original Windows taskbar buttons in place. [Windows taskbar settings](https://support.microsoft.com/en-us/windows/experience/personalization/customize-the-taskbar-in-windows) · [Application User Model IDs](https://learn.microsoft.com/en-us/windows/win32/shell/appids) · [Remove a taskbar item](https://learn.microsoft.com/en-us/windows/win32/api/shobjidl_core/nf-shobjidl_core-itaskbarlist-deletetab) · [Add a taskbar item](https://learn.microsoft.com/en-us/windows/win32/api/shobjidl_core/nf-shobjidl_core-itaskbarlist-addtab)

Use a test desktop with disposable windows. Record the Windows build, taskbar combination setting, pinned entries, and virtual desktop settings. Capture the baseline taskbar, Alt+Tab, and Task View. Start with one unpinned window from each of the three apps, then compare the same session after grouping. Count the total occupied native slots, including any persistent WITS launcher or group host added by the feature.

| Release condition | Evidence to collect |
| --- | --- |
| Real space savings | Three separate app entries become one native project entry in the unpinned baseline, with fewer occupied slots overall. Check a pinned setup separately and record the actual savings. Preserve the user's pinned shortcuts. |
| Normal Windows switching | Alt+Tab and Win+Tab still show each window wherever Windows would normally display it. Select each member directly, including a minimized member. Check the configured virtual desktop behavior and confirm the project host adds no duplicate switcher entry. |
| Reliable restoration | Verify single-member removal, ungrouping, Restore all, and explicit Quit. Check partial application failure, WITS process termination, and Explorer restart. Record what restores the taskbar after process termination since an in-process cleanup handler cannot run then. |

Compare normal switching against the user's Windows settings, including desktop scope and any browser tabs already surfaced by Alt+Tab. The project button opens the WITS member picker, while Windows keeps ownership of both shortcuts. The Win32 tool-window style removes a window from both the taskbar and Alt+Tab, so it fails this requirement for group members. [Windows multitasking and Task View](https://support.microsoft.com/en-us/windows/experience/how-to-multitask-in-windows) · [Windows desktop and Alt+Tab settings](https://support.microsoft.com/en-us/accessibility/windows/make-it-easier-to-focus-on-tasks) · [Win32 window styles](https://learn.microsoft.com/en-us/windows/win32/winmsg/extended-window-styles)

**Completion evidence.** Record the method tested, the slot count before and after, the results for both switchers, and the recovery result for each exit or failure case. List any build or setting that is unverified. A browser preview or passing automated test suite cannot substitute for this Windows evidence.

## 2. Build the first version after the feasibility test passes

### Group behavior

- Create a named project and choose specific open windows by hand. Show the app and window title so users can tell two windows from the same app apart. A newly opened or reopened window joins when the user selects it.
- With two or more assigned open windows, show one project button with the live window count. The button opens the member list. Selecting a row brings that window forward. Support visible focus, keyboard navigation, Enter to select, and Esc to dismiss. The existing Windows shortcuts serve as the global keyboard paths.
- With one member left, restore that window's normal app button and keep its project assignment. Adding a second member brings back the project button.
- With zero members, free the project button's slot and keep the project name in WITS Tools. Users can reopen the saved group and choose windows again.

### Tray and recovery

| User action | Expected result |
| --- | --- |
| Close the main WITS Tools window while groups are active | After the existing close checks, keep the grouping service and project buttons active in the system tray. Closing the management window and quitting the process are separate paths. |
| Open WITS Tools from the tray | Reopen the editor and show current live assignments and saved project names. |
| Restore all taskbar buttons | End all current groupings and restore normal buttons. Keep WITS Tools running and preserve the saved project names for reuse. |
| Quit from the tray | When the editor is open, run its existing close checks first. A canceled save or close prompt keeps grouping active. On confirmed quit, restore the normal taskbar buttons and exit, including when the editor is already closed. Use the recovery behavior established in the feasibility test if a shell operation fails. |

### Repository entry points

The planning baseline is `9250a6a`. The repository uses Tauri, Rust, Vue, TypeScript, Vite, and Bun. Follow the source conventions in [README.md](../README.md) and the existing theme and focus rules in [DESIGN.md](../DESIGN.md).

| Area | Starting point |
| --- | --- |
| Setup, shared state, and commands | [Tauri library entry point](../src-tauri/src/lib.rs). Keep commands thin and expose typed frontend commands in [src/api](../src/api/). General IPC is scoped to the main webview. If the picker uses a separate webview, give it only the commands and capabilities it needs. See the [main capability](../src-tauri/capabilities/default.json). |
| Windows dependencies and window lifecycle example | [Cargo manifest](../src-tauri/Cargo.toml) and [browser Windows host](../src-tauri/src/browser/windows_host.rs). The browser host is an example of WITS-owned window lifecycle. Verify third-party window behavior separately. |
| Main window close | [App.vue](../src/App.vue) coordinates the current close checks and tool cleanup. [use-window-close.ts](../src/composables/use-window-close.ts) destroys the native window after authorization. Preserve the existing close checks and keep live grouping state independent of the webview lifecycle. |
| Tool navigation and presentation | [Dashboard tool catalog](../src/const/dashboard/tools.ts), [Vue routes](../src/routes/index.ts), and [DESIGN.md](../DESIGN.md). Use the existing Reka UI controls and semantic tokens, including keyboard focus, forced colors, and reduced motion. |

**Suggested ownership.** Keep live window identity, eligibility, and taskbar restoration in Rust. Persist project names independently of Windows handles. Validate a window again before activation or restoration because a handle can become stale or be reused. Keep updates recoverable when a window closes or a native call fails partway through. Treat the previews as interaction references for the Vue surfaces.

## 3. Verify the first version end to end

- From the normal WITS Tools entry point, create **Work**, add the three cross-app windows, pick each member, and verify that a second VS Code window stays individually accessible.
- Remove or close members until the project goes from three to two to one to zero. Verify its count, its native button or the remaining app button, and the saved project name at each step. Reopen an app and assign it manually to the saved project.
- Recheck Alt+Tab and Task View in the supported Windows configurations. Cover minimized windows, pinned apps, multiple displays, and virtual desktop settings where applicable. Record the configurations actually exercised.
- Close the editor, reopen it through the tray, use Restore all, then test Quit separately. Verify native taskbar recovery after an interruption and confirm existing save and close flows still work.
- Run the repository checks below. Use the Tauri desktop app for native behavior and record the Windows results separately from build and unit-test results.

```powershell
bun run build
bun test
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo test --locked --manifest-path src-tauri/Cargo.toml
bun run tauri dev
```

## 4. Follow-up wheel

The first version's extra is the live count. The wheel is a follow-up with its own Windows input feasibility test, using the same project and window data as the taskbar feature.

1. **Trigger.** The gesture is opt-in across the Windows desktop. Hold the right mouse button substantially still for **0.25 seconds**. Allow slight jitter. Movement beyond the tolerance before the wheel opens cancels that press until release, even if the pointer returns to its starting position. When no projects qualify, let the right button follow normal Windows behavior.
2. **Choose.** Open the wheel at the pointer and shift it inward near a screen edge. Once open, moving over a sector highlights that project. Release to open its window list, then choose a window. Release in the center, between sectors, or outside the wheel to cancel. Escape and loss of focus also cancel. Keep an accessible click path and keyboard navigation.
3. **Eligibility and overflow.** Include named projects with at least two open windows. Show up to six projects directly. With seven or more, put five projects on the wheel and use the sixth sector for **More projects**. It opens a keyboard-accessible list of the remaining projects and their counts. Selecting one opens the same member picker as a direct sector.
4. **Visual direction.** Use WITS Tools moss and cream surfaces with a dark radial overlay, readable labels, a bright selected sector, and visible keyboard focus. Carry the name and count into the window list. Keep motion brief and respect reduced motion, scaling, and theme contrast.
5. **Native check.** Test short clicks and right-drags across common apps when the gesture is on and off, especially near the 0.25-second threshold. Confirm a recognized hold leaves no stuck button, duplicate click, or unintended context menu. Check monitor edges and mixed scaling. Browser checks verified the interaction at 0.5 seconds. The final duration and native coexistence still need Windows testing. [Windows mouse input](https://learn.microsoft.com/en-us/windows/win32/learnwin32/mouse-clicks) · [Windows context menus](https://learn.microsoft.com/en-us/windows/win32/menurc/wm-contextmenu) · [Low-level mouse callback](https://learn.microsoft.com/en-us/windows/win32/winmsg/lowlevelmouseproc)
