import { shallowRef } from "vue";

type PickerRequest = { groupId?: string; returnFocus?: HTMLElement; overflow?: string[] };

// The project cards and tray share one dialog, even across workspace routes.
const request = shallowRef<PickerRequest>();

export function useTaskbarWindowPicker() {
  return {
    request,
    openPicker(groupId?: string, returnFocus?: HTMLElement, overflow?: string[]) {
      request.value = { groupId, returnFocus, overflow };
    },
    closePicker() {
      request.value = undefined;
    },
  };
}
