import { FingerprintGenerator, } from "fingerprint-generator";
import BROWSERFORGE_DATA from "./mappings/browserforge.config.js";
export const SUPPORTED_OS = ["linux", "macos", "windows"];
const FP_GENERATOR = new FingerprintGenerator({
    browsers: ["firefox"],
    operatingSystems: SUPPORTED_OS,
});
function randrange(min, max) {
    return Math.floor(Math.random() * (max - min + 1)) + min;
}
function _castToProperties(aicontrolData, castEnum, bfDict, ffVersion) {
    for (let [key, data] of Object.entries(bfDict)) {
        if (!data)
            continue;
        const typeKey = castEnum[key];
        if (!typeKey)
            continue;
        if (typeof data === "object" && !Array.isArray(data)) {
            _castToProperties(aicontrolData, typeKey, data, ffVersion);
            continue;
        }
        if (typeKey.startsWith("screen.") && typeof data === "number" && data < 0) {
            data = 0;
        }
        if (ffVersion && typeof data === "string") {
            data = data.replaceAll(/(?<!\d)(1[0-9]{2})(\.0)(?!\d)/gi, `${ffVersion}$2`);
        }
        aicontrolData[typeKey] = data;
    }
}
function handleScreenXY(aicontrolData, fpScreen) {
    if ("window.screenY" in aicontrolData)
        return;
    const screenX = fpScreen.screenX;
    if (!screenX) {
        aicontrolData["window.screenX"] = 0;
        aicontrolData["window.screenY"] = 0;
        return;
    }
    if (screenX >= -50 && screenX <= 50) {
        aicontrolData["window.screenY"] = screenX;
        return;
    }
    const screenY = fpScreen.availHeight - fpScreen.outerHeight;
    if (screenY === 0) {
        aicontrolData["window.screenY"] = 0;
    }
    else if (screenY > 0) {
        aicontrolData["window.screenY"] = randrange(0, screenY);
    }
    else {
        aicontrolData["window.screenY"] = randrange(screenY, 0);
    }
}
export function fromBrowserforge(fingerprint, ffVersion) {
    const aicontrolData = {};
    _castToProperties(aicontrolData, BROWSERFORGE_DATA, { ...fingerprint }, ffVersion);
    handleScreenXY(aicontrolData, fingerprint.screen);
    return aicontrolData;
}
function handleWindowSize(fp, outerWidth, outerHeight) {
    const sc = { ...fp.screen, screenY: undefined };
    sc.screenX += Math.floor((sc.width - outerWidth) / 2);
    sc.screenY = Math.floor((sc.height - outerHeight) / 2);
    if (sc.innerWidth) {
        sc.innerWidth = Math.max(outerWidth - sc.outerWidth + sc.innerWidth, 0);
    }
    if (sc.innerHeight) {
        sc.innerHeight = Math.max(outerHeight - sc.outerHeight + sc.innerHeight, 0);
    }
    sc.outerWidth = outerWidth;
    sc.outerHeight = outerHeight;
    fp.screen = sc;
}
// BrowserForge occasionally emits absurd geometry (e.g. 4437x1248 screen,
// outer window larger than the available screen). Clamp to a coherent,
// common desktop geometry so screen/avail/outer/inner agree with each other.
export function sanitizeScreenGeometry(fp) {
    const sc = fp?.screen;
    if (!sc) return fp;
    if (!(sc.width >= 1024 && sc.width <= 2560) || !(sc.height >= 600 && sc.height <= 1600)
        || sc.width / sc.height > 2.4 || sc.width / sc.height < 1.2) {
        sc.width = 1920; sc.height = 1080;
        sc.availWidth = 1920; sc.availHeight = 1053;
        sc.availLeft = 0; sc.availTop = 0;
    }
    sc.availWidth = Math.min(sc.availWidth || sc.width, sc.width);
    sc.availHeight = Math.min(sc.availHeight || sc.height, sc.height);
    if (sc.outerWidth > sc.availWidth) {
        const dw = sc.outerWidth - (sc.innerWidth || sc.outerWidth);
        sc.outerWidth = sc.availWidth;
        sc.innerWidth = Math.max(320, sc.outerWidth - Math.max(0, dw));
    }
    if (sc.outerHeight > sc.availHeight) {
        const dh = sc.outerHeight - (sc.innerHeight || sc.outerHeight);
        sc.outerHeight = sc.availHeight;
        sc.innerHeight = Math.max(240, sc.outerHeight - Math.max(0, dh));
    }
    if (sc.innerWidth >= sc.outerWidth) sc.innerWidth = Math.max(320, sc.outerWidth - 16);
    if (sc.innerHeight >= sc.outerHeight) sc.innerHeight = Math.max(240, sc.outerHeight - 86);
    return fp;
}
export function generateFingerprint(window, config) {
    if (window) {
        const { fingerprint } = FP_GENERATOR.getFingerprint(config);
        handleWindowSize(fingerprint, window[0], window[1]);
        return sanitizeScreenGeometry(fingerprint);
    }
    return sanitizeScreenGeometry(FP_GENERATOR.getFingerprint(config).fingerprint);
}
