# Windows taskbar grouping feasibility

## Decision

Phase 1 is complete on the tested laptop. A shared AppUserModelID placed three installed apps under one native Windows taskbar button, and each window remained selectable in both Windows switchers. The independent recovery probe restored three separate taskbar buttons after the writer was killed. Phase 2 implements the feature in WITS Tools using the [handoff](taskbar-grouping-handoff.md#2-build-the-first-version-after-the-feasibility-test-passes). The remaining native checks apply as the feature code lands.

## Recorded run

- Windows 11 26H2, build `26300.10075`. An Explorer taskbar window was detectable from the test session. Taskbar combination, pins, and virtual desktop settings were not verified.
- Three disposable Windows Forms windows ran in separate PowerShell processes. Two had explicit, distinct window AppUserModelIDs. The third had no explicit window AppUserModelID. These fixtures provide a test of cross-process calls under this session's permissions.
- Firefox was not found in the app inventory or the installation paths checked. The desktop automation inventory did not expose the taskbar or Task View as a targetable window.

| Check | Observed result |
| --- | --- |
| Apply shared AppUserModelID | All three windows returned the shared value on readback. |
| Restore AppUserModelID | Both original explicit values were restored. Readback confirmed the third override was cleared. |
| Partial application | With one override applied, the test rejected a mismatched owner for the next window. Rollback restored the first window's original value. |
| Remove and restore taskbar items | `ITaskbarList::DeleteTab` and `ITaskbarList::AddTab` completed without an HRESULT error for all three handles. |
| Abrupt controller termination | The override was still readable two seconds after the controller that wrote it had terminated. A surviving controller restored the original value and verified the readback. |

The termination result establishes that writer exit alone does not immediately clear the override. The visible effect on the taskbar and any longer-term shell behavior remain unverified. Any design that uses these overrides needs to demonstrate independent recovery.

## Independent crash recovery

The probe saves the original AppUserModelIDs before applying the group. A separate recovery process opens a handle to the writer and signals readiness before the writer changes a window. When the writer dies, recovery checks that each surviving fixture still has the same handle, owner, and test override before restoring its original value.

In the recorded run, the probe killed the writer after all three disposable windows accepted the shared ID. The recovery process restored both explicit IDs and cleared the override on the third window. The parent independently verified all three results in 222 ms from the kill request.

A focused observation run skipped the separate taskbar API experiments. The recovery process restored all three original values in 147 ms. Vince confirmed that the single grouped button became three separate taskbar buttons while the fixture windows were still open. Explorer restart remains a release check.

## Installed-app run

- In the restricted test shell, setting the explicit window AppUserModelID returned `E_ACCESSDENIED` on WeCom, Lark, VS Code, WhatsApp, and WITS Tools. Each original value was verified by readback.
- Outside that sandbox, each of the five apps accepted an individual test override. Its original value was restored and verified immediately.
- A second run outside the sandbox held one shared explicit AppUserModelID on WeCom, Lark, and VS Code for 30 seconds. Lark was minimized at baseline. All three returned the shared value at the end of the interval. The controller cleared the overrides and verified the original property state for all three.
- WhatsApp and WITS Tools served as comparison windows during the shared-ID run. Their property values matched the baseline. Explorer stayed running.
- During the 60-second rerun, Vince observed WeCom, Lark, and VS Code under one native taskbar button and shared a screenshot of the Windows thumbnail flyout showing all three windows. Lark was minimized at baseline. The button displayed the WeCom icon, and the flyout used the original app icons and window titles. No WITS project host or picker was part of the probe.
- At the end of the rerun, the controller verified the shared value on all three members, then restored and verified their original property values. The comparison windows matched their baseline. The screenshot captures the grouped state. The before and after slot totals, including pinned shortcuts, still need to be recorded.
- During a 90-second rerun, Vince confirmed that WeCom, Lark, and VS Code each appeared and could be selected individually in both Alt+Tab and Win+Tab while grouping was active. Lark and VS Code were minimized at the start. This was a live observation. After the run, the controller verified restoration for all three window properties.

## Remaining checks for the feature

1. Record the Windows build, taskbar combination setting, pins, display arrangement, and virtual desktop settings. Capture the baseline with three unpinned apps from the available set: WeCom, Lark, WhatsApp, VS Code, and WITS Tools.
2. Compare the total slot count before and during grouping, including any WITS host button. Verify that selecting the group button opens the picker and that the picker adds no duplicate entry to Alt+Tab or Task View. Repeat with pinned shortcuts and check the configured switcher scope on another virtual desktop.
3. Check visible restoration for single-member removal, ungrouping, Restore all, explicit Quit, and partial failure. Exercise main-window close separately. Check process termination without a surviving in-process handler and Explorer restart when an interruptible test desktop is available.

## Reproduce the API checks

From the repository root in PowerShell 7:

```powershell
& .\scripts\taskbar-grouping-probe.ps1
```

Run `& .\scripts\taskbar-grouping-probe.ps1 -RecoveryOnly -Observe` to see the baseline, grouped state, and recovered state without the other taskbar API experiments. The script changes only its own fixture windows. It closes them and removes the temporary recovery files at the end.
