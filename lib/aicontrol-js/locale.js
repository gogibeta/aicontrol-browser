import * as fs from "node:fs";
import * as path from "node:path";
import { fileURLToPath } from "node:url";
import tags from "language-tags";
import maxmind from "maxmind";
import { InvalidLocale, MissingRelease, NotInstalledGeoIPExtra, UnknownIPLocation, UnknownLanguage, UnknownTerritory, } from "./exceptions.js";
import { validateIP } from "./ip.js";
import { GitHubDownloader, INSTALL_DIR, webdl } from "./pkgman.js";
import { getAsBooleanFromENV } from "./utils.js";
import { LeakWarning } from "./warnings.js";
const currentDir = import.meta.dirname ?? path.dirname(fileURLToPath(import.meta.url));
export const ALLOW_GEOIP = true;
class Locale {
    language;
    region;
    script;
    constructor(language, region, script) {
        this.language = language;
        this.region = region;
        this.script = script;
    }
    asString() {
        if (this.region) {
            return `${this.language}-${this.region}`;
        }
        return this.language;
    }
    asConfig() {
        if (!this.region) {
            throw new Error("Region is required for config");
        }
        const data = {
            "locale:region": this.region,
            "locale:language": this.language,
        };
        if (this.script) {
            data["locale:script"] = this.script;
        }
        return data;
    }
}
class Geolocation {
    locale;
    longitude;
    latitude;
    timezone;
    accuracy;
    constructor(locale, longitude, latitude, timezone, accuracy) {
        this.locale = locale;
        this.longitude = longitude;
        this.latitude = latitude;
        this.timezone = timezone;
        this.accuracy = accuracy;
    }
    asConfig() {
        const data = {
            "geolocation:longitude": this.longitude,
            "geolocation:latitude": this.latitude,
            timezone: this.timezone,
            ...this.locale.asConfig(),
        };
        if (this.accuracy !== undefined) {
            data["geolocation:accuracy"] = this.accuracy;
        }
        return data;
    }
}
function verifyLocale(loc) {
    if (tags.check(loc)) {
        return;
    }
    throw InvalidLocale.invalidInput(loc);
}
export function normalizeLocale(locale) {
    verifyLocale(locale);
    const parser = tags(locale);
    if (!parser.region) {
        throw InvalidLocale.invalidInput(locale);
    }
    return new Locale(parser.language()?.format() ?? "en", parser.region()?.format(), parser.language()?.script()?.format());
}
export function handleLocale(locale, ignoreRegion = false) {
    if (locale.length > 3) {
        return normalizeLocale(locale);
    }
    try {
        return SELECTOR.fromRegion(locale);
    }
    catch (e) {
        if (e instanceof UnknownTerritory) {
        }
        else {
            throw e;
        }
    }
    if (ignoreRegion) {
        verifyLocale(locale);
        return new Locale(locale);
    }
    try {
        const language = SELECTOR.fromLanguage(locale);
        LeakWarning.warn("no_region");
        return language;
    }
    catch (e) {
        if (e instanceof UnknownLanguage) {
        }
        else {
            throw e;
        }
    }
    throw InvalidLocale.invalidInput(locale);
}
export function handleLocales(locales, config) {
    if (typeof locales === "string") {
        locales = locales.split(",").map((loc) => loc.trim());
    }
    const intlLocale = handleLocale(locales[0]).asConfig();
    for (const key in intlLocale) {
        config[key] = intlLocale[key];
    }
    if (locales.length < 2) {
        return;
    }
    config["locale:all"] = joinUnique(locales.map((locale) => handleLocale(locale, true).asString()));
}
function joinUnique(seq) {
    const seen = new Set();
    return seq.filter((x) => !seen.has(x) && seen.add(x)).join(", ");
}
const MMDB_FILE = path.join(INSTALL_DIR.toString(), "GeoLite2-City.mmdb");
const MMDB_REPO = "P3TERX/GeoLite.mmdb";
class MaxMindDownloader extends GitHubDownloader {
    checkAsset(asset) {
        if (asset.name.endsWith("-City.mmdb")) {
            return asset.browser_download_url;
        }
        return null;
    }
    missingAssetError() {
        throw new MissingRelease("Failed to find GeoIP database release asset");
    }
}
export function geoipAllowed() {
    if (!ALLOW_GEOIP) {
        throw new NotInstalledGeoIPExtra("Please install the geoip extra to use this feature: pip install aicontrol[geoip]");
    }
}
export async function downloadMMDB() {
    geoipAllowed();
    if (getAsBooleanFromENV("PLAYWRIGHT_SKIP_BROWSER_DOWNLOAD", false)) {
        console.log("Skipping GeoIP database download due to PLAYWRIGHT_SKIP_BROWSER_DOWNLOAD set!");
        return;
    }
    const assetUrl = await new MaxMindDownloader(MMDB_REPO).getAsset();
    const fileStream = fs.createWriteStream(MMDB_FILE);
    await webdl(assetUrl, "Downloading GeoIP database", true, fileStream);
}
export function removeMMDB() {
    if (!fs.existsSync(MMDB_FILE)) {
        console.log("GeoIP database not found.");
        return;
    }
    fs.unlinkSync(MMDB_FILE);
    console.log("GeoIP database removed.");
}
export async function getGeolocation(ip) {
    if (!fs.existsSync(MMDB_FILE)) {
        await downloadMMDB();
    }
    validateIP(ip);
    const reader = await maxmind.open(MMDB_FILE);
    const resp = reader.get(ip);
    const isoCode = resp.country?.iso_code.toUpperCase();
    const location = resp.location;
    if (!location?.longitude ||
        !location?.latitude ||
        !location?.time_zone ||
        !isoCode) {
        throw new UnknownIPLocation(`Unknown IP location: ${ip}`);
    }
    const locale = SELECTOR.fromRegion(isoCode);
    return new Geolocation(locale, location.longitude, location.latitude, location.time_zone);
}
let cachedTerritories = null;
function getTerritories() {
    if (!cachedTerritories) {
        cachedTerritories = JSON.parse(fs.readFileSync(path.join(currentDir, "data-files", "territoryInfo.json"), "utf8"));
    }
    return cachedTerritories;
}
class StatisticalLocaleSelector {
    loadTerritoryData(isoCode) {
        const territory = getTerritories().find((t) => t.type === isoCode);
        if (!territory) {
            throw new UnknownTerritory(`Unknown territory: ${isoCode}`);
        }
        const langPopulations = territory.languages;
        if (!langPopulations || langPopulations.length === 0) {
            throw new Error(`No language data found for region: ${isoCode}`);
        }
        const languages = langPopulations.map((lang) => lang.type);
        const percentages = langPopulations.map((lang) => Number(lang.populationPercent || 0));
        return this.normalizeProbabilities(languages, percentages);
    }
    loadLanguageData(language) {
        const territories = getTerritories().filter((t) => (t.languages || []).some((lp) => lp.type === language));
        if (!territories.length) {
            throw new UnknownLanguage(`No region data found for language: ${language}`);
        }
        const regions = [];
        const percentages = [];
        for (const terr of territories) {
            const region = terr.type;
            const langPop = terr.languages.find((lp) => lp.type === language);
            if (region && langPop) {
                regions.push(region);
                percentages.push(((Number(langPop.populationPercent || 0) *
                    Number(terr.literacyPercent || 0)) /
                    10000) *
                    Number(terr.population || 0));
            }
        }
        if (!regions.length) {
            throw new Error(`No valid region data found for language: ${language}`);
        }
        return this.normalizeProbabilities(regions, percentages);
    }
    normalizeProbabilities(languages, freq) {
        const total = freq.reduce((a, b) => a + b, 0);
        return [languages, freq.map((f) => f / total)];
    }
    weightedRandomChoice(items, weights) {
        if (items.length === 0) {
            throw new Error("items must not be empty");
        }
        if (items.length !== weights.length) {
            throw new Error("items and weights must have the same length");
        }
        let total = 0;
        for (const w of weights) {
            if (w < 0) {
                throw new Error("weights must be non-negative");
            }
            total += w;
        }
        // Fallback to uniform choice if all weights are zero
        if (total === 0) {
            return items[Math.floor(Math.random() * items.length)];
        }
        const r = Math.random() * total;
        let acc = 0;
        for (let i = 0; i < items.length; i++) {
            acc += weights[i];
            if (r < acc) {
                return items[i];
            }
        }
        // Numerical edge case
        return items[items.length - 1];
    }
    fromRegion(region) {
        const [languages, probabilities] = this.loadTerritoryData(region);
        const language = this.weightedRandomChoice(languages, probabilities).replace("_", "-");
        return normalizeLocale(`${language}-${region}`);
    }
    fromLanguage(language) {
        const [regions, probabilities] = this.loadLanguageData(language);
        const region = this.weightedRandomChoice(regions, probabilities);
        return normalizeLocale(`${language}-${region}`);
    }
}
const SELECTOR = new StatisticalLocaleSelector();
