# WITS Tools cross-machine handoff

## Start here

Vince approved two independent tracks. Taskbar Groups should reconnect the intended window after it is recreated. The Vault should eventually become a standalone, portable, mounted-volume system. The last instruction was to finish the two Taskbar Groups items in progress and then hold. Automatic reconnection is implemented and tested against disposable native windows. The full packaged-app restart on an interactive Windows desktop is still pending. **Resume with that check. The Vault milestone remains on hold.**

This handoff describes the current code. The earlier [Taskbar Groups feasibility handoff](taskbar-grouping-handoff.md) describes the original manual grouping design. Read [AGENTS.md](../AGENTS.md), [README.md](../README.md), and [DESIGN.md](../DESIGN.md) before editing. Chat updates should list pending work and open questions as numbered items.

## Bring the working copy to the new machine

1. The source branch was `feat/vault`, based on commit `8b90cabf9d22ae8230601c3551b686ecb83e4aab` (`feat(taskbar): implement pause and resume functionality for taskbar projects`). The reconnection code was uncommitted when this handoff was written. The companion [patch](wits-tools-resume.patch) contains those five source-file changes.
2. Transfer this Markdown and its companion patch together. On the destination, inspect `git status --short --branch` and the branch history before applying anything. Use a clean checkout or a separate worktree at the recorded commit. If the code is already present on the destination, skip application.
3. From the repository root, with the patch in `docs/`, run:

   ```powershell
   git apply --check docs/wits-tools-resume.patch
   git apply docs/wits-tools-resume.patch
   git diff --check
   ```

4. Keep the destination machine's app data separate. The patch carries code only. Use disposable projects and windows for restart testing. A saved HWND and process tuple from one Windows session or machine is not suitable as a live-window fixture on another.

## Taskbar Groups

### Agreed behavior

- Keep `taskbar-projects.json`. Exact identities are still required for safe native restoration. An exact identity combines the window handle, process ID, thread ID, and process start time.
- Keep a separate persistent rule for recognizing a replacement. An unrelated window from the same app must remain outside the project. Keep ambiguous assignments pending and let the user select the intended window.
- **Restore** returns native taskbar buttons and saves a pause across WITS restarts. **Resume grouping** resumes the project. **Forget assignments** explicitly removes the saved memberships while keeping the project.
- Preserve project IDs and names. Old JSON can acquire a rule while the original window can still be verified. A legacy record that holds only a dead window identity needs a one-time selection to establish a new rule.

### Implemented behavior and navigation

| File | What to inspect |
| --- | --- |
| [taskbar_grouping.rs](../src-tauri/src/taskbar_grouping.rs) | `TaskbarState::apply`, `reconnect`, `monitor_membership`, and `recover_on_startup`. The monitor retries saved projects after startup, including when no group has live members. Native grouping still uses the existing recovery path. |
| [projects.rs](../src-tauri/src/taskbar_grouping/projects.rs) | Backward-compatible JSON fields, locked writes, exact members, selectors, and persisted ambiguity. `refresh_members` updates a stale handle only for a unique, unclaimed match. Matching also respects competing saved rules. |
| [native.rs](../src-tauri/src/taskbar_grouping/native.rs) | Exact identity and selector extraction. The selector uses the full executable path, window class, and exact caption. The test helper starts real windows in another process because the production picker excludes WITS-owned windows. |
| [recovery.rs](../src-tauri/src/taskbar_grouping/recovery.rs) | Recovery journals and original AppUserModelID restoration. Keep exact live identities here. |
| [taskbar-grouping.ts](../src/api/taskbar-grouping.ts) and [TaskbarGroupingPage.vue](../src/pages/taskbar-grouping/TaskbarGroupingPage.vue) | Typed project response and inline message for ambiguous windows. An explicit selection that matches one stale rule can replace that pending slot. |

Known boundaries:

1. An exact caption is a practical matching signal. Captions can change with the active file, browser page, or application update. If the caption changes, the rule can stay pending. Two unrelated windows may also share the same caption at different times. Explain this limitation before promising universal workspace or profile recognition.
2. If multiple matching windows are observed, the ambiguity is persisted. Closing one candidate does not automatically select the survivor. Selecting the intended matching window can resolve that slot.
3. The automated restart fixture creates fresh backend state while real external test windows stay open. It does not launch, quit, and relaunch the packaged WITS application through Explorer and the tray.

### Verification already run

| Check | Result |
| --- | --- |
| `cargo test --locked --manifest-path src-tauri/Cargo.toml --lib taskbar_grouping::` | 8 passed. Covers native handles, fresh backend resume, a unique replacement, different titles, persisted ambiguity, explicit selection, and pause or recovery behavior. |
| `cargo fmt --manifest-path src-tauri/Cargo.toml --check` and `git diff --check` | Passed. Git reported working-copy line-ending conversion notices. |
| `bun run build` | Passed. The previous shell used the installed Bun executable directly because its Volta launcher did not work. Use the destination's normal Bun command if available. |
| Playwright smoke check | At 440 px and 1,400 px, the pending-match message was visible and the project could open its window-selection flow. IPC was mocked. |
| Packaged WITS restart on an interactive Windows desktop | Pending. The reported WITS-only restart failure has not been reproduced end to end. |

### Next Windows check

1. Build or install the patched WITS version on a disposable interactive Windows desktop using the [README development and release commands](../README.md#development-and-release). Record the Windows build, WITS revision, and whether the WITS and target processes are elevated.
2. Open two disposable target windows and assign them to a saved project. Confirm the native grouped taskbar button and both members before the restart.
3. Use WITS **Quit** from the tray. Closing the main window can keep WITS alive. Keep both target windows open, wait for the old WITS process to exit, then relaunch it. Check that the group and both members return, including after the background retry interval.
4. Close and recreate one target window with the same executable, class, and caption. Check that its slot reconnects and the other member stays in the group. Repeat with two matching candidates and confirm the assignment stays pending. Verify that selecting the intended candidate resolves it.
5. Repeat with **Restore** before quit. Reopen WITS and verify that the project remains paused and the normal taskbar buttons remain. Choose **Resume grouping** and verify reconnection. Keep the crash and graceful-quit cases separate when collecting evidence.
6. If the first restart fails, trace project load, pause state, prior WITS or recovery worker detection, native eligibility, the startup resume call, and journal restoration in that order. Record the branch at which control stopped and the smallest reproduction. Keep the normal Windows taskbar usable and collect diagnostics from the test instance.

## Vault plan and limits

1. Build and maintain a WITS-owned engine independently of VeraCrypt. Use VeraCrypt as the architecture and feature reference. The first cutover delivers file-backed Windows volumes for create, mount, read, write, seek, and dismount.
2. Keep dismounted containers portable between supported installations. Allow intact older backups to open. Verify the contents of the opened container as data is read and report verification failures. The first release does not maintain an external record of the newest full copy.
3. Require a crash-consistent write and recovery path. Before choosing the storage component, prove the Windows mount path with synthetic large media, seek, flush, remount, and busy dismount. Confirm the signing and install path in a disposable administrator-enabled Windows environment. The source session lacked that environment.
4. Cut over only after guided direct v1 migration passes. Authenticate the old Vault, transfer into the new encrypted volume without a separate plaintext export, reopen and verify the destination, and preserve the original Vault, reader, and fixtures. Check cancellation, interruption, insufficient space, Unicode paths, and empty folders.
5. Plan device and partition encryption, hidden volumes, system-drive encryption, pre-boot authentication, and recovery as later capabilities. No Vault code was changed in the Taskbar Groups slice.

The [approved plan](https://chatgpt.com/space/page_6386570d9024819180becd5e70ab6dda) and [architecture and release checks](https://chatgpt.com/space/page_cba6601f1630819180a8650679f31ca1) contain the decision history and the wider roadmap. The essentials are included here for an agent without access to those Pages.

## Open questions and stopping point

1. Does the packaged WITS-only restart reproduce the original failure on the destination Windows desktop? If so, which startup step drops the group?
2. Do the intended target apps expose stable window identifiers that could improve matching when titles change or when unrelated windows reuse a title? This is future engineering work, unless the interactive test shows it is required to fix the current workflow.
3. Which Windows storage component meets the Vault's signing, mount, and durability checks? Leave this open while the Vault milestone is on hold.

**Next action:** Run and report the packaged Taskbar Groups restart check. Resolve a reproducible regression within that scope before moving on. Wait for Vince to release the hold on the next milestone.
