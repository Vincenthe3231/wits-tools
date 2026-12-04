/** Owns the native window close listener and waits for the shell's close decision. */
import { isTauri } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import type { UnlistenFn } from "@tauri-apps/api/event";
import { onMounted, onScopeDispose, ref } from "vue";

// A native tray can request Quit through the same authorization as window close.
type TrayClose = {
  quitEvent: string;
  finish: (quit: boolean) => Promise<void>;
};

export function useWindowClose(authorize: () => Promise<boolean>, tray?: TrayClose) {
  const error = ref("");
  let closing = false;
  let disposed = false;
  const unlisten: UnlistenFn[] = [];

  // Release a listener if registration finishes after teardown.
  function retain(stop: UnlistenFn) {
    if (disposed) stop();
    else unlisten.push(stop);
  }

  // Register only in the desktop app because browser previews have no native window.
  onMounted(async () => {
    if (!isTauri()) {
      return;
    }

    const window = getCurrentWindow();
    // Serialize native close and tray Quit while a prompt or save is pending.
    async function close(quit: boolean) {
      if (closing || disposed) return;
      closing = true;
      error.value = "";
      try {
        if (!(await authorize())) return;
        if (tray) await tray.finish(quit);
        else await window.destroy();
      } catch (cause) {
        error.value = String(cause);
      } finally {
        closing = false;
      }
    }

    try {
      retain(await window.onCloseRequested((event) => {
        event.preventDefault();
        return close(false);
      }));
      if (tray && !disposed) retain(await window.listen(tray.quitEvent, () => close(true)));
    } catch (cause) {
      error.value = String(cause);
    }
  });

  // Release the shell's native listener when the application scope ends.
  onScopeDispose(() => {
    disposed = true;
    for (const stop of unlisten) stop();
  });

  return error;
}
