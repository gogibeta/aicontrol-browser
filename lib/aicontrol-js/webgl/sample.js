import { readFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { OS_ARCH_MATRIX } from "../pkgman.js";

const currentDir = import.meta.dirname ?? path.dirname(fileURLToPath(import.meta.url));
const DATA_PATH = path.join(currentDir, "..", "data-files", "webgl_data.json");

let cachedRows = null;
function loadRows() {
    if (!cachedRows) {
        cachedRows = JSON.parse(readFileSync(DATA_PATH, "utf8"));
    }
    return cachedRows;
}

function weightedRandomChoice(weights) {
    const sum = weights.reduce((acc, weight) => acc + weight, 0);
    const threshold = Math.random() * sum;
    let cumulativeSum = 0;
    for (let i = 0; i < weights.length; i++) {
        cumulativeSum += weights[i];
        if (cumulativeSum >= threshold) {
            return i;
        }
    }
    return weights.length - 1;
}

export async function sampleWebGL(os, vendor, renderer) {
    if (!OS_ARCH_MATRIX[os]) {
        throw new Error(`Invalid OS: ${os}. Must be one of: win, mac, lin`);
    }
    const allRows = loadRows();
    if (vendor && renderer) {
        const match = allRows.find((r) => r.vendor === vendor && r.renderer === renderer);
        if (!match) {
            throw new Error(`No WebGL data found for OS: ${os}`);
        }
        if (match[os] <= 0) {
            const seen = new Set();
            const pairs = [];
            for (const r of allRows) {
                if (r[os] > 0) {
                    const key = `${r.vendor}, ${r.renderer}`;
                    if (!seen.has(key)) {
                        seen.add(key);
                        pairs.push(key);
                    }
                }
            }
            throw new Error(`Vendor "${vendor}" and renderer "${renderer}" combination not valid for ${os}. Possible pairs: ${pairs.join(", ")}`);
        }
        return structuredClone(match.data);
    }
    const rows = allRows.filter((r) => r[os] > 0);
    if (rows.length === 0) {
        throw new Error(`No WebGL data found for OS: ${os}`);
    }
    const probs = rows.map((r) => r[os]);
    const total = probs.reduce((a, b) => a + b, 0);
    const probsArray = probs.map((p) => p / total);
    const idx = weightedRandomChoice(probsArray);
    return structuredClone(rows[idx].data);
}

export async function getPossiblePairs() {
    const allRows = loadRows();
    const result = {};
    for (const osType of Object.keys(OS_ARCH_MATRIX)) {
        const seen = new Set();
        const rows = allRows
            .filter((r) => r[osType] > 0)
            .sort((a, b) => b[osType] - a[osType])
            .filter((r) => {
                const key = `${r.vendor}\0${r.renderer}`;
                if (seen.has(key)) return false;
                seen.add(key);
                return true;
            })
            .map((r) => ({ vendor: r.vendor, renderer: r.renderer }));
        result[osType] = rows;
    }
    return result;
}
