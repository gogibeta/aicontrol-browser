// Vendored Aicontrol launch runtime (renamed from the upstream launcher).
// External-only build: the browser is always supplied via AICONTROL_EXECUTABLE;
// nothing here downloads anything.
export { Aicontrol, NewBrowser } from "./sync_api.js";
export { launchOptions } from "./utils.js";
export { VirtualDisplay } from "./virtdisplay.js";
