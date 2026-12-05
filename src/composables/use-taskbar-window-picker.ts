import { shallowRef } from "vue";

type PickerRequest = {
  groupId?: string;
  returnFocus?: HTMLElement;
  fallbackFocus?: HTMLElement;
  overflow?: string[];
  remove?: boolean;
};

// The project cards and tray share one dialog, even across workspace routes.
const request = shallowRef<PickerRequest>();

export function useTaskbarWindowPicker() {
  return {
    request,
    openPicker(groupId?: string, returnFocus?: HTMLElement, overflow?: string[]) {
      request.value = { groupId, returnFocus, overflow };
    },
    openRemovalPicker(groupId: string, returnFocus: HTMLElement, fallbackFocus?: HTMLElement) {
      request.value = { groupId, returnFocus, fallbackFocus, remove: true };
    },
    closePicker() {
      request.value = undefined;
    },
  };
}
