// pkgman shim (aicontrol) — external-only build.
//
// The upstream package manager (download / install / fetch) is intentionally
// NOT vendored: this build never downloads a browser. The browser is always
// supplied as an external bundle via AICONTROL_EXECUTABLE, prepared by
// lib/aicontrol-executable.js into the cache dir below. Downloads are
// disabled on purpose: webdl / unzip / GitHubDownloader throw, and the
// callers that can live without a download (addons, GeoIP) degrade
// gracefully instead of failing the launch.
//
// What this module DOES provide (the parts the launch path needs):
//   OS_NAME, INSTALL_DIR, LOCAL_DATA, getPath, installedVerStr, launchPath
// (launchPath throws: an external executable is required).
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

const currentDir = path.dirname(fileURLToPath(import.meta.url));

export const OS_NAME =
  process.platform === "win32"
    ? "win"
    : process.platform === "darwin"
      ? "mac"
      : "lin";

function userCacheDir(appName) {
  if (process.platform === "darwin") {
    return path.join(os.homedir(), "Library", "Caches", appName);
  }
  if (process.platform === "win32") {
    const base = process.env.LOCALAPPDATA || path.join(os.homedir(), "AppData", "Local");
    return path.join(base, appName, appName, "Cache");
  }
  return path.join(process.env.XDG_CACHE_HOME || path.join(os.homedir(), ".cache"), appName);
}

// Cache dir for the prepared external bundle, GeoIP database and addons.
// Mirrors lib/config.js aicontrolCacheDir() so both resolve to the same
// directory (e.g. ~/.cache/aicontrol on Linux).
export const INSTALL_DIR = process.env.AICONTROL_INSTALL_DIR
  ? path.resolve(process.env.AICONTROL_INSTALL_DIR)
  : userCacheDir("aicontrol");

export const OS_ARCH_MATRIX = {
  win: ["x86_64", "i686"],
  mac: ["x86_64", "arm64"],
  lin: ["x86_64", "arm64", "i686"],
};

export const LOCAL_DATA = path.join(currentDir, "data-files");

const LAUNCH_FILE = {
  win: "aicontrol.exe",
  mac: "../MacOS/aicontrol",
  lin: "aicontrol-bin",
};

export function getPath(file) {
  if (OS_NAME === "mac") {
    return path.resolve(INSTALL_DIR, "Aicontrol.app", "Contents", "Resources", file);
  }
  return path.join(INSTALL_DIR, file);
}

export function installedVerStr() {
  const versionPath = path.join(INSTALL_DIR, "version.json");
  if (!fs.existsSync(versionPath)) {
    throw new Error(
      `Version information not found at ${versionPath}. ` +
        `Provide the Aicontrol browser via AICONTROL_EXECUTABLE.`
    );
  }
  const versionData = JSON.parse(fs.readFileSync(versionPath, "utf-8"));
  return `${versionData.version}-${versionData.release}`;
}

export function launchPath() {
  // No bundled download exists in this build. The caller must pass an
  // executable_path (the external bundle). Reaching here means the server
  // was started without AICONTROL_EXECUTABLE.
  throw new Error(
    "Aicontrol browser is not installed: an external executable is required. " +
      "Set AICONTROL_EXECUTABLE to an Aicontrol bundle."
  );
}

export function getLaunchFileName() {
  return LAUNCH_FILE[OS_NAME];
}

// --- Downloads: intentionally disabled (external-only build) --------------
export async function webdl() {
  throw new Error(
    "Downloads are disabled in this build: provide the Aicontrol browser, " +
      "GeoIP database and addons externally (AICONTROL_EXECUTABLE)."
  );
}

export async function unzip() {
  throw new Error(
    "Downloads are disabled in this build: provide the Aicontrol browser, " +
      "GeoIP database and addons externally (AICONTROL_EXECUTABLE)."
  );
}

export class GitHubDownloader {
  constructor() {
    throw new Error(
      "Downloads are disabled in this build: provide the Aicontrol browser " +
        "externally (AICONTROL_EXECUTABLE)."
    );
  }
}
