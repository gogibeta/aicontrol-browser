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
export function generateFingerprint(window, config) {
    if (window) {
        const { fingerprint } = FP_GENERATOR.getFingerprint(config);
        handleWindowSize(fingerprint, window[0], window[1]);
        return fingerprint;
    }
    return FP_GENERATOR.getFingerprint(config).fingerprint;
}
