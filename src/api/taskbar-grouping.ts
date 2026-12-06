/** Defines the native taskbar group operations available to the Windows workspace. */
import { invoke, isTauri } from "@tauri-apps/api/core";

// Treat the window ID as opaque and obtain it from the current window list.
export type TaskbarWindow = {
  id: string;
  title: string;
  appName: string | null;
  groupId: string | null;
  grouped: boolean;
  elevated: boolean;
};

// Saved project IDs survive across application sessions and window changes.
export type TaskbarProject = { id: string; name: string; active: boolean; paused: boolean; assignedWindowIds: string[]; ambiguousWindowCount: number };

// Keep the editor and close handler on the same Windows capability check.
export function supportsTaskbarGrouping() {
  return isTauri() && /Windows/i.test(navigator.userAgent);
}

export const taskbarGrouping = {
  listWindows: () => invoke<TaskbarWindow[]>("taskbar_list_windows"),
  listProjects: () => invoke<TaskbarProject[]>("taskbar_list_projects"),
  createProject: (name: string) => invoke<string>("taskbar_create_project", { name }),
  deleteProject: (projectId: string) => invoke<void>("taskbar_delete_project", { projectId }),
  applyGroup: (windowIds: string[], projectId?: string) =>
    invoke<string>("taskbar_apply_group", { windowIds, projectId }),
  activateMember: (groupId: string, windowId: string) =>
    invoke<void>("taskbar_activate_member", { groupId, windowId }),
  removeMember: (groupId: string, windowId: string) =>
    invoke<void>("taskbar_remove_member", { groupId, windowId }),
  restoreGroup: (groupId: string) =>
    invoke<void>("taskbar_restore_group", { groupId }),
  // Resume and forget are separate from restoring the current taskbar buttons.
  resumeProject: (projectId: string) => invoke<void>("taskbar_resume_project", { projectId }),
  forgetAssignments: (projectId: string) => invoke<void>("taskbar_forget_assignments", { projectId }),
  restoreAll: () => invoke<void>("taskbar_restore_all"),
  wheelSetting: (enabled?: boolean) => invoke<boolean>("taskbar_wheel_setting", { enabled }),
  // A Windows close may hide the editor, while Quit always restores and exits.
  finishClose: (quit: boolean) => invoke<void>("taskbar_finish_close", { quit }),
};
