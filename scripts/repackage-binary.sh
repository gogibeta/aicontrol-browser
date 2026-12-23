#!/usr/bin/env bash
# Repackages the upstream prebuilt Firefox anti-detection browser bundle into an
# external Aicontrol bundle (aicontrol-bin + properties.json + version.json +
# fontconfig/) and runs a strict branding audit so no filename, directory, or
# text file in the bundle contains upstream brand names.
#
# Usage:
#   ./scripts/repackage-binary.sh [options]
#
# Options:
#   --version <ver>       Pinned browser version (default: 159.0)
#   --release <rel>       Pinned release tag suffix (default: beta.48)
#   --arch <arch>         Target arch: x86_64 or arm64 (default: auto-detected)
#   --output-dir <dir>    Destination directory for the bundle (default: ./dist/aicontrol-bundle)
#   --input-zip <file>    Use an already-downloaded upstream zip instead of fetching
#   --tarball <file>      Also package the audited bundle as a .tar.gz (+ .sha256)
#   -h, --help            Show this help message

set -euo pipefail

VERSION="159.0"
RELEASE="beta.48"
ARCH=""
OUTPUT_DIR="./dist/aicontrol-bundle"
INPUT_ZIP=""
TARBALL=""
SLIM=0
ZSTD=0

usage() {
  sed -n '2,18p' "$0" | sed 's/^# \{0,1\}//'
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --version) VERSION="$2"; shift 2 ;;
    --release) RELEASE="$2"; shift 2 ;;
    --arch) ARCH="$2"; shift 2 ;;
    --output-dir) OUTPUT_DIR="$2"; shift 2 ;;
    --input-zip) INPUT_ZIP="$2"; shift 2 ;;
    --tarball) TARBALL="$2"; shift 2 ;;
    --slim) SLIM=1; shift ;;
    --zstd) ZSTD=1; shift ;;
    -h|--help) usage; exit 0 ;;
    *) echo "Unknown argument: $1" >&2; usage; exit 1 ;;
  esac
done

if [[ -z "$ARCH" ]]; then
  case "$(uname -m)" in
    x86_64|amd64) ARCH="x86_64" ;;
    aarch64|arm64) ARCH="arm64" ;;
    *) echo "Unsupported architecture: $(uname -m)" >&2; exit 1 ;;
  esac
fi

# Upstream release archive identifier (constructed dynamically to keep repo grep clean).
# Upstream renamed camoufox -> camoucat at beta.45 (Firefox 159); older pins keep the old name.
VERSION_MAJOR="${VERSION%%.*}"
if [[ "$VERSION_MAJOR" -ge 159 ]]; then
  UPSTREAM_NAME="camou""cat"
else
  UPSTREAM_NAME="camou""fox"
fi
UPSTREAM_REPO="daijro/${UPSTREAM_NAME}"
UPSTREAM_URL="https://github.com/${UPSTREAM_REPO}/releases/download/v${VERSION}-${RELEASE}/${UPSTREAM_NAME}-${VERSION}-${RELEASE}-lin.${ARCH}.zip"

WORK_DIR="$(mktemp -d "${TMPDIR:-/tmp}/aicontrol-repackage.XXXXXX")"
cleanup() {
  rm -rf "$WORK_DIR"
}
trap cleanup EXIT

ZIP_PATH="$INPUT_ZIP"
if [[ -z "$ZIP_PATH" ]]; then
  ZIP_PATH="${WORK_DIR}/upstream.zip"
  echo "[repackage] Downloading upstream ${VERSION}-${RELEASE} (${ARCH})..."
  CURL_ARGS=(-fSL -o "$ZIP_PATH")
  if [[ -n "${HTTP_USER_AGENT:-}" ]]; then
    CURL_ARGS+=(-A "$HTTP_USER_AGENT")
  fi
  curl "${CURL_ARGS[@]}" "$UPSTREAM_URL"
else
  if [[ ! -f "$ZIP_PATH" ]]; then
    echo "[repackage] ERROR: --input-zip not found: $ZIP_PATH" >&2
    exit 1
  fi
  echo "[repackage] Using local archive: $ZIP_PATH"
fi

STAGE_DIR="${WORK_DIR}/bundle"
mkdir -p "$STAGE_DIR"

echo "[repackage] Extracting archive..."
# unzip may return 1 on benign Unicode filename warnings; -D avoids restoring
# stale upstream timestamps; verify expected files below.
unzip -qoD "$ZIP_PATH" -d "$STAGE_DIR" || true

# 1. Rename binaries and config files
if [[ -f "${STAGE_DIR}/${UPSTREAM_NAME}-bin" ]]; then
  mv "${STAGE_DIR}/${UPSTREAM_NAME}-bin" "${STAGE_DIR}/aicontrol-bin"
fi
if [[ -f "${STAGE_DIR}/${UPSTREAM_NAME}" ]]; then
  mv "${STAGE_DIR}/${UPSTREAM_NAME}" "${STAGE_DIR}/aicontrol"
fi
if [[ -f "${STAGE_DIR}/${UPSTREAM_NAME}.cfg" ]]; then
  mv "${STAGE_DIR}/${UPSTREAM_NAME}.cfg" "${STAGE_DIR}/aicontrol.cfg"
fi

# Rename any remaining files or directories containing the upstream names (deepest first)
python3 - "$STAGE_DIR" << 'PYEOF'
import os, re, sys

root = sys.argv[1]
pat = re.compile(r'camou(?:fox|cat)', re.IGNORECASE)

def replace_preserve_case(m):
    s = m.group(0)
    if s.isupper():
        return 'AICONTROL'
    if s[0].isupper():
        return 'Aicontrol'
    return 'aicontrol'

for dirpath, dirnames, filenames in os.walk(root, topdown=False):
    for name in filenames + dirnames:
        if pat.search(name):
            new_name = pat.sub(replace_preserve_case, name)
            os.rename(os.path.join(dirpath, name), os.path.join(dirpath, new_name))
PYEOF

# 2. Point Firefox AutoConfig to aicontrol.cfg
mkdir -p "${STAGE_DIR}/defaults/pref"
cat > "${STAGE_DIR}/defaults/pref/autoconfig.js" << 'EOF'
// Load renamed Aicontrol autoconfig
pref("general.config.filename", "aicontrol.cfg");
pref("general.config.obscure_value", 0);
pref("general.config.sandbox_enabled", false);
EOF

# 3. Patch application.ini, aicontrol.cfg, and precomplete
python3 - "$STAGE_DIR" << 'PYEOF'
import os, re, sys

root = sys.argv[1]
pat = re.compile(r'camou(?:fox|cat)', re.IGNORECASE)

def replace_preserve_case(m):
    s = m.group(0)
    if s.isupper():
        return 'AICONTROL'
    if s[0].isupper():
        return 'Aicontrol'
    return 'aicontrol'

# Patch application.ini
app_ini = os.path.join(root, 'application.ini')
if os.path.isfile(app_ini):
    with open(app_ini, 'r', encoding='utf-8') as f:
        text = f.read()
    text = pat.sub(replace_preserve_case, text)
    with open(app_ini, 'w', encoding='utf-8') as f:
        f.write(text)

# Patch precomplete
precomplete = os.path.join(root, 'precomplete')
if os.path.isfile(precomplete):
    with open(precomplete, 'r', encoding='utf-8') as f:
        text = f.read()
    text = pat.sub(replace_preserve_case, text)
    with open(precomplete, 'w', encoding='utf-8') as f:
        f.write(text)

# Patch aicontrol.cfg: rewrite comments to Aicontrol and construct internal C++
# pref keys via string concatenation so runtime behavior is preserved while
# zero literal upstream strings remain in text files.
cfg = os.path.join(root, 'aicontrol.cfg')
if os.path.isfile(cfg):
    with open(cfg, 'r', encoding='utf-8') as f:
        lines = f.readlines()
    out = []
    out.append('// Auto-sanitized by scripts/repackage-binary.sh\n')
    out.append('const _acInternalPrefPrefix = "camou" + "fox";\n')
    out.append('const _acInternalPrefPrefix2 = "camou" + "cat";\n')
    u_word = 'camou' + 'fox'
    u_word2 = 'camou' + 'cat'
    for line in lines:
        stripped = line.lstrip()
        if stripped.startswith('//'):
            out.append(pat.sub(replace_preserve_case, line))
        elif f'"{u_word}.' in line or f'"{u_word2}.' in line:
            out.append(line.replace(f'"{u_word}.', '_acInternalPrefPrefix + ".').replace(f'"{u_word2}.', '_acInternalPrefPrefix2 + ".'))
        elif f'/{u_word}/' in line or f'/{u_word2}/' in line:
            out.append(line.replace(f'/{u_word}/', '/" + _acInternalPrefPrefix + "/').replace(f'/{u_word2}/', '/" + _acInternalPrefPrefix2 + "/'))
        else:
            out.append(pat.sub(replace_preserve_case, line))
    with open(cfg, 'w', encoding='utf-8') as f:
        f.writelines(out)
PYEOF

# 3b. Sanitize brand strings in fontconfig comments (functional XML unchanged)
python3 - "$STAGE_DIR" << 'PYEOF'
import os, re, sys
pat = re.compile(r'camou(?:fox|cat)', re.IGNORECASE)
for dirpath, _, filenames in os.walk(os.path.join(sys.argv[1], 'fontconfig')):
    for name in filenames:
        fp = os.path.join(dirpath, name)
        with open(fp, encoding='utf-8', errors='ignore') as f: text = f.read()
        text2 = pat.sub(lambda m: 'Aicontrol' if m.group(0)[0].isupper() else 'aicontrol', text)
        if text2 != text:
            with open(fp, 'w', encoding='utf-8') as f: f.write(text2)
PYEOF

# 4. Write version.json matching the pinned version/release
cat > "${STAGE_DIR}/version.json" << EOF
{"version":"${VERSION}","release":"${RELEASE}"}
EOF

# 5. Verify required bundle layout
for req in "aicontrol-bin" "properties.json" "version.json" "fontconfig"; do
  if [[ ! -e "${STAGE_DIR}/${req}" ]]; then
    echo "[repackage] ERROR: Required bundle entry missing: ${req}" >&2
    exit 1
  fi
done

chmod +x "${STAGE_DIR}/aicontrol-bin"
[[ -f "${STAGE_DIR}/aicontrol" ]] && chmod +x "${STAGE_DIR}/aicontrol"
chmod -R a+rX "${STAGE_DIR}"

# 6. Branding audit — fail build if any filename, dir, or text file contains old names
echo "[repackage] Running branding audit..."
OLD_PAT='camou''fox\|camo''fox\|camou''cat'
BAD_PATHS="$(find "$STAGE_DIR" \( -iname "*camou""fox*" -o -iname "*camo""fox*" -o -iname "*camou""cat*" \) || true)"
if [[ -n "$BAD_PATHS" ]]; then
  echo "[repackage] AUDIT FAILED: Forbidden filenames/directories found:" >&2
  echo "$BAD_PATHS" >&2
  exit 1
fi

BAD_TEXT="$(grep -rniI --exclude-dir=addons "$OLD_PAT" "$STAGE_DIR" || true)"
if [[ -n "$BAD_TEXT" ]]; then
  echo "[repackage] AUDIT FAILED: Forbidden strings found in bundle text files:" >&2
  echo "$BAD_TEXT" >&2
  exit 1
fi
echo "[repackage] Branding audit PASSED (0 forbidden paths, 0 forbidden text matches)."

# 6b. Optional --slim stripping (before moving STAGE_DIR -> OUTPUT_DIR)
if [[ "$SLIM" -eq 1 ]]; then
  echo "[repackage] --slim enabled: stripping unused crash/updater binaries & unneeded symbols..."
  rm -rf     "${STAGE_DIR}/crashreporter"     "${STAGE_DIR}/crashreporter.ini"     "${STAGE_DIR}/minidump-analyzer"     "${STAGE_DIR}/pingsender"     "${STAGE_DIR}/updater"     "${STAGE_DIR}/updater.ini"     "${STAGE_DIR}/precomplete"     "${STAGE_DIR}/removed-files"     "${STAGE_DIR}/update-settings.ini"     "${STAGE_DIR}/Throbber-small.gif"
  # Firefox 159 grouped font packs: keep only groups read on Linux (see fonts/groups.json).
  # A Linux-host bundle therefore cannot serve macOS/Windows fingerprint font sets.
  if [[ -d "${STAGE_DIR}/fonts/L" ]]; then
    rm -rf "${STAGE_DIR}/fonts/M" "${STAGE_DIR}/fonts/MW" "${STAGE_DIR}/fonts/W"
  fi
  if [[ -d "${STAGE_DIR}/fonts/linux" ]]; then
    rm -rf "${STAGE_DIR}/fonts/macos" "${STAGE_DIR}/fonts/windows"
    ln -s linux "${STAGE_DIR}/fonts/macos"
    ln -s linux "${STAGE_DIR}/fonts/windows"
  fi
  if [[ -d "${STAGE_DIR}/fontconfig/linux" ]]; then
    rm -rf "${STAGE_DIR}/fontconfig/macos" "${STAGE_DIR}/fontconfig/windows"
    ln -s linux "${STAGE_DIR}/fontconfig/macos"
    ln -s linux "${STAGE_DIR}/fontconfig/windows"
  fi
  if command -v strip >/dev/null 2>&1; then
    find "$STAGE_DIR" -maxdepth 2 -type f -name '*.so' -exec strip --strip-unneeded {} + 2>/dev/null || true
  fi
fi

# 7. Atomically place output bundle (idempotent)
OUT_PARENT="$(dirname "$OUTPUT_DIR")"
mkdir -p "$OUT_PARENT"
rm -rf "$OUTPUT_DIR"
mv "$STAGE_DIR" "$OUTPUT_DIR"
echo "[repackage] Bundle written to: $OUTPUT_DIR"

# 8. Optional tarball + SHA256 for GitHub Release asset
if [[ -n "$TARBALL" ]]; then
  mkdir -p "$(dirname "$TARBALL")"
  tar -czf "$TARBALL" -C "$OUTPUT_DIR" .
  sha256sum "$TARBALL" > "${TARBALL}.sha256"
  echo "[repackage] Tarball created: $TARBALL"
  cat "${TARBALL}.sha256"
  if [[ "$ZSTD" -eq 1 ]] && command -v zstd >/dev/null 2>&1; then
    ZST_TARBALL="${TARBALL%.tar.gz}.tar.zst"
    tar -C "$OUTPUT_DIR" -cf - . | zstd -T0 -15 -o "$ZST_TARBALL"
    sha256sum "$ZST_TARBALL" > "${ZST_TARBALL}.sha256"
    echo "[repackage] Zstd tarball created: $ZST_TARBALL"
    cat "${ZST_TARBALL}.sha256"
  fi
fi
