/** Runs WITS Tools browser tests against its local Vite instance. */
import { defineBrowserPilot } from "playwright-toolkit";

export default defineBrowserPilot({
  testDir: "./e2e",
  baseURL: "http://127.0.0.1:4175",
  command: "node node_modules/vite/bin/vite.js --host 127.0.0.1 --port 4175 --strictPort",
});
