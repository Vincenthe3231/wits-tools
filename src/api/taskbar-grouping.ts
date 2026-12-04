/** Defines the native taskbar group operations available to the Windows workspace. */
import { invoke } from "@tauri-apps/api/core";

// Treat the window ID as opaque and obtain it from the current window list.
export type TaskbarWindow = {
  id: string;
  title: string;
  appName: string | null;
  groupId: string | null;
};

export const taskbarGrouping = {
  listWindows: () => invoke<TaskbarWindow[]>("taskbar_list_windows"),
  applyGroup: (windowIds: string[]) =>
    invoke<string>("taskbar_apply_group", { windowIds }),
  restoreGroup: (groupId: string) =>
    invoke<void>("taskbar_restore_group", { groupId }),
  restoreAll: () => invoke<void>("taskbar_restore_all"),
};
