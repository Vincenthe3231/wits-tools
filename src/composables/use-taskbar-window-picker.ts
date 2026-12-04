import { shallowRef } from "vue";

type PickerRequest = { groupId?: string; returnFocus?: HTMLElement };

// The project cards and tray share one dialog, even across workspace routes.
const request = shallowRef<PickerRequest>();

export function useTaskbarWindowPicker() {
  return {
    request,
    openPicker(groupId?: string, returnFocus?: HTMLElement) {
      request.value = { groupId, returnFocus };
    },
    closePicker() {
      request.value = undefined;
    },
  };
}
