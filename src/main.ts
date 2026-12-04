/** Starts Vue after the initial desktop route is resolved. */
import { createApp } from "vue";

import { notify } from "./composables/use-notifications";
import "./styles/app.css";
import "./styles/form-grid.css";
// Load the shared presets once so all tools can use the same interaction timing.
import "./styles/navigation-motion.css";

// The browser window mounts its own toolbar without starting workspace tools.
const windowParams = new URLSearchParams(location.search);
const browserWindow = windowParams.has("private-browser");
const wheelWindow = windowParams.has("taskbar-wheel");
if (wheelWindow) document.documentElement.classList.add("taskbar-wheel-window");
const root = wheelWindow
  ? (await import("./components/taskbar-grouping/TaskbarWheel.vue")).default
  : browserWindow
    ? (await import("./pages/browser/BrowserWindow.vue")).default
    : (await import("./App.vue")).default;
const app = createApp(root);
// Report otherwise unhandled Vue failures without displaying their diagnostic details.
app.config.errorHandler = (cause, _instance, context) => {
  console.error("Unexpected WITS Tools failure", context, cause);
  notify({
    id: "unexpected-app-error",
    severity: "error",
    title: "Something went wrong",
    description: "Try the action again.",
  });
};

// Mount after the initial route settles so the correct tool owns the first interaction.
if (browserWindow || wheelWindow) {
  app.mount("#app");
} else {
  const { router } = await import("./routes");
  app.use(router);
  void router.isReady().then(() => app.mount("#app"));
}
