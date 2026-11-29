import { firefox, } from "playwright-core";
import { attachNoViewportDefault, launchOptions, spoofsWindowDimensions, syncAttachVD, } from "./utils.js";
import { VirtualDisplay } from "./virtdisplay.js";
export async function Aicontrol(launch_options = {}) {
    const { headless, user_data_dir, ...launchOptions } = launch_options;
    return NewBrowser(firefox, headless, {}, user_data_dir ?? false, false, launchOptions);
}
export async function NewBrowser(playwright, headless = false, fromOptions = {}, userDataDir = false, debug = false, launch_options = {}) {
    let virtualDisplay = null;
    // Normalize headless to boolean and prepare options for launchOptions function
    const normalizedHeadless = headless === "virtual" ? false : headless || false;
    if (headless === "virtual") {
        virtualDisplay = new VirtualDisplay(debug);
        launch_options.virtual_display = await virtualDisplay.get();
    }
    if (!fromOptions || Object.keys(fromOptions).length === 0) {
        fromOptions = await launchOptions({
            debug,
            ...launch_options,
            headless: normalizedHeadless,
        });
    }
    const noViewportDefault = spoofsWindowDimensions(fromOptions);
    if (typeof userDataDir === "string") {
        if (noViewportDefault && !("viewport" in fromOptions)) {
            fromOptions = { ...fromOptions, viewport: null };
        }
        const context = await playwright.launchPersistentContext(userDataDir, fromOptions);
        return syncAttachVD(context, virtualDisplay);
    }
    const browser = await playwright.launch(fromOptions);
    if (noViewportDefault) {
        attachNoViewportDefault(browser);
    }
    return syncAttachVD(browser, virtualDisplay);
}
