# Both Repos — Detailed Changelog & Remaining Work Handoff

**Date:** 2026-11-30 (IST)  
**Repos covered:**
- [gogibeta/aicontrol-browser](https://github.com/gogibeta/aicontrol-browser) (`master`)
- [Chalupandey07/qwenpaw-deploy](https://github.com/Chalupandey07/qwenpaw-deploy) (`main`)

---

## 1. Status Overview

| Repo | Status | Details |
| :--- | :--- | :--- |
| **`gogibeta/aicontrol-browser`** | **ALL repo changes merged to `master`** | [PR #1](https://github.com/gogibeta/aicontrol-browser/pull/1), [PR #2](https://github.com/gogibeta/aicontrol-browser/pull/2), [PR #3](https://github.com/gogibeta/aicontrol-browser/pull/3), [PR #4](https://github.com/gogibeta/aicontrol-browser/pull/4), and Release [browser-v152.0.4-beta.30](https://github.com/gogibeta/aicontrol-browser/releases/tag/browser-v152.0.4-beta.30) are live on GitHub. |
| **`Chalupandey07/qwenpaw-deploy`** | **3 commits built & verified locally; push blocked by PAT scope (403)** | Changes 2, 3, and 4 are cleanly committed and passed `check-no-secrets.sh` + `run-checks.sh`. Exported as `qwenpaw-deploy-changes-2026-11-30.patch` ready for `git am`. Change 1 (`aicontrol-bridge.service`) intentionally held as draft pending live-machine confirmation. |
| **Phase B (InstaBox host)** | **OPEN (not started)** | No InstaBox machine was woken or started. Live `ps` / `/proc` check is still required before claiming InstaBox compliance. |

---

## 2. What Changed in `gogibeta/aicontrol-browser` (All Merged to `master`)

### 2.1 Earlier Phase A & Optimization PRs (Already Merged)
- **[PR #1](https://github.com/gogibeta/aicontrol-browser/pull/1)** (merge `6e49a18`): Added `scripts/repackage-binary.sh` with built-in branding audit, fixed `DISPLAY`/`XAUTHORITY` forwarding in `lib/config.js`, and fixed ambient env isolation in `tests/unit/config.test.js`.
- **Release [browser-v152.0.4-beta.30](https://github.com/gogibeta/aicontrol-browser/releases/tag/browser-v152.0.4-beta.30)**: Published audited Linux x86_64 bundle `aicontrol-152.0.4-beta.30-lin.x86_64.tar.gz` (653 MB, SHA256 `6fb9b9c81e01a90dd92bb3e657ad7949d728cac9339ac365ccff29dc743c3e2a`) + `.sha256` file.
- **[PR #2](https://github.com/gogibeta/aicontrol-browser/pull/2)** (merge `34ab57b`): Fixed 8 bugs in `solver/aicontrol_solve.rs` + 1 regex bug in `plugins/captchafix/index.js`, removed 1.19 MB of dead image assets (`x-banner.png`, `aicontrol-og.png`) + 23 lines of dead code (`lib/aicontrol-js/utils.js`), added `#![forbid(unsafe_code)]`, 5 Rust unit tests, and `"build:solver"` (12 MB -> 535 KB).

### 2.2 New — [PR #3](https://github.com/gogibeta/aicontrol-browser/pull/3) (Changes 1, 2, 4 — Merge `6a5cff2`, Feature `8c05465`)
| File | What Changed |
| :--- | :--- |
| `README.md` | Replaced stale first-run download (`~300MB`), `PLAYWRIGHT_SKIP_BROWSER_DOWNLOAD` postinstall fetch, and `npx aicontrol-js fetch` notes (lines 130, 135, 137, 139) with accurate external-only `AICONTROL_EXECUTABLE` instructions citing `152.0.4 / beta.30`, `browser-v152.0.4-beta.30`, SHA256 `6fb9b9c81e01a90dd92bb3e657ad7949d728cac9339ac365ccff29dc743c3e2a`, and `scripts/repackage-binary.sh`. |
| `Makefile` | Replaced broken 404 `daijro/aicontrol` URL with Phase A release tarball (`aicontrol-152.0.4-beta.30-lin.x86_64.tar.gz`) + `.sha256` verification + `tar -xmzf` extraction for `x86_64`, and `scripts/repackage-binary.sh` for `arm64`. Kept `VERSION ?= 152.0.4`, `RELEASE ?= beta.30`, and `yt-dlp` untouched. |
| `build.ps1` | Replaced broken 404 `daijro/aicontrol` URL with Phase A release tarball + SHA256 verification via `Get-FileHash`. Kept `152.0.4` / `beta.30` and `yt-dlp` untouched. |
| `Dockerfile` & `Dockerfile.ci` | Replaced broken 404 `daijro/aicontrol` URL with Phase A release tarball + SHA256 verification (`x86_64`) / `scripts/repackage-binary.sh` (`arm64`), removed deleted `COPY lib/aicontrol-download.js`, and set `ENV AICONTROL_EXECUTABLE`. Kept `152.0.4` / `beta.30` and `yt-dlp` untouched. |
| `docs/openapi.json` | Synced static copy from root `openapi.json` (`v1.6.0` -> `v1.19.0`). |

### 2.3 New — [PR #4](https://github.com/gogibeta/aicontrol-browser/pull/4) (Change 3 — Merge `d63b2c5`, Feature `4a5b14e`)
| File | What Changed |
| :--- | :--- |
| `.github/workflows/ci.yml` | Updated the `e2e` job to cache and SHA256-verify the Phase A external bundle (`browser-v152.0.4-beta.30`) into `~/.cache/aicontrol-bundle` and export `AICONTROL_EXECUTABLE` for both `jest.config.e2e.cjs` and all 8 browser-dependent unit test suites (added `popupSelfClose.test`). |
| `plugins/youtube/post-install.test.js` | Fixed mock `curl` stub to parse `-o <dest>` instead of hardcoded `$4` and updated assertions to match `post-install.sh`'s `--retry 3 --connect-timeout 20` and atomic `.tmp.$$` download. |

### 2.4 Verification Results (`gogibeta/aicontrol-browser`)
- **`npm run test:unit` (live `aicontrol-bin`, `DISPLAY=:1`):** **93/93 suites passed (1,130 passed, 0 failed, 2 skipped)**, including all 8 browser-dependent suites (61/61).
- **`npm run test:e2e` (`jest.config.e2e.cjs`, live `aicontrol-bin`, `DISPLAY=:1`):** **18/18 suites passed (87 passed, 0 failed).**
- **`plugins/youtube/post-install.test.js`:** **1/1 suite passed (2 passed, 0 failed).**
- **`tests/unit/aicontrolVersionConsistency.test.js`:** **PASS** (`152.0.4 / beta.30` across all 4 build files).
- **Rust solver (`rustc --test -D warnings`):** **5/5 tests passed, 0 warnings** (`#![forbid(unsafe_code)]`).
- **`make fetch` in clean `dist/`:** Downloaded release tarball, verified SHA256 (`OK`), extracted `aicontrol-bin` (`152.0.4-beta.30`), passed branding audit (**0** forbidden paths, **0** forbidden text matches).
- **Repo-wide branding grep:** **1** attribution line (`README.md:884`), **0** anywhere else.

---

## 3. What Changed in `Chalupandey07/qwenpaw-deploy` (Verified Locally, Exported as Patch)

All 3 repo-ready changes were applied on top of `b6dc514`, verified with `scripts/checks/check-no-secrets.sh` (**PASS**) and `scripts/checks/run-checks.sh` (**ALL CHECKS PASS**), and committed locally (one change per commit):

1. **Commit `2ac90d9` — `instabox/docker-compose.yml` (Change 3):** Updated `image: qwenpaw-agentx:2.3.0-takeover1` -> `image: qwenpaw-agentx:2.3.0-source12`. Kept `restart: always` and all other settings untouched.
2. **Commit `bc64547` — `features/computer/AICONTROL-INSTALL.md` (Change 2):** Replaced all stale `158.0.1-beta.41` cache paths with `/data/home/aicontrol/browser/aicontrol-bin` (`152.0.4 / beta.30`, release `browser-v152.0.4-beta.30`, SHA256 `6fb9b9c81e01a90dd92bb3e657ad7949d728cac9339ac365ccff29dc743c3e2a`), added Phase A external bundle install commands, added pre-start verification for `~/.config/systemd/user/aicontrol-browser.service` and `/data/home/.config/autostart/`, and noted the `features/computer/aicontrol-bridge.service` target. Verified **0** old-brand matches and **0** `158.0.1` matches.
3. **Commit `26f0f71` — `docs/PRE-START-CHECKLIST.md` (Change 4):** Added Can Lyu's pre-start gate covering all three autostart sources (Docker restart policy + supervisord Chromium check, browser-server + bridge autostart services, Computer feature desktop setting) plus the mandatory live `ps` / `/proc` check. Verified **0** old-brand matches.

**Why it did not push:** `git push origin main` returned HTTP `403` (`Permission to Chalupandey07/qwenpaw-deploy.git denied to gogibeta`) because the fine-grained PAT is only scoped to `gogibeta/aicontrol-browser` even though `gogibeta` is a collaborator on `Chalupandey07/qwenpaw-deploy`.  
**How to apply immediately:** Download the attached `qwenpaw-deploy-changes-2026-11-30.patch` and run:
```bash
git am qwenpaw-deploy-changes-2026-11-30.patch
# Then push with Chalupandey07 credentials or scripts/gh-push.py
```

---

## 4. What Is Still Left

### 4.1 Immediate (No Machine Needed)
1. **Apply & push `qwenpaw-deploy-changes-2026-11-30.patch`** to `Chalupandey07/qwenpaw-deploy` `main` (3 commits above; optionally also update `PLAN.md` / `TESTS.md` if desired by `AGENTS.md` §5, and run `python3 features/test-project/run-tests.py --only T79,T107,T117,T120,T121`).
2. **Revoke the GitHub PAT** pasted in chat immediately (GitHub -> Settings -> Developer settings -> Personal access tokens -> Revoke).

### 4.2 Blocked on Machine Wake / Rohan's Go-Ahead (Phase B)
Do **not** wake the test machine (cooldown lifts Nov 30 20:03 IST) or start the main machine until Rohan gives the explicit call. Once a machine is up:

1. **Confirm & commit `features/computer/aicontrol-bridge.service` in `Chalupandey07/qwenpaw-deploy` (Part A Change 1):**
   - Intentionally NOT committed yet because the unit details must be verified against the live machine first:
     - System service (`/etc/systemd/system/aicontrol-bridge.service`) vs user service (`~/.config/systemd/user/aicontrol-bridge.service`) and matching `[Install] WantedBy=`.
     - Exact `ExecStart` command and `WorkingDirectory`.
     - Exact source of `AICONTROL_BRIDGE_TOKEN` (`EnvironmentFile`, container `.env`, or token file — never hardcode any secret).
     - `After=` / `Wants=` ordering with `aicontrol-browser.service` and `network-online.target`.
2. **Stop all legacy browser processes first:** Stop any old server (9377), old bridge (8899), and old desktop browser window before starting the new stack.
3. **Deploy Phase A bundle + repo on the host:**
   - Download `aicontrol-152.0.4-beta.30-lin.x86_64.tar.gz` + `.sha256` from [browser-v152.0.4-beta.30](https://github.com/gogibeta/aicontrol-browser/releases/tag/browser-v152.0.4-beta.30), verify `sha256sum -c`, extract to `/data/home/aicontrol/browser/`.
   - Update `/data/home/aicontrol-browser` to `master`, run `npm ci` (Node >= 22, in `/data/home` not `/tmp`), set `AICONTROL_EXECUTABLE=/data/home/aicontrol/browser/aicontrol-bin`, and optionally run `npm run build:solver` for the 535 KB Rust solver (`solver/aicontrol_solve.py` remains available as fallback).
4. **Migrate bridge + desktop default:**
   - Move bridge to `/data/home/aicontrol`, install/enable `aicontrol-bridge.service`, set `AICONTROL_BRIDGE_TOKEN`, confirm `http://127.0.0.1:8899/health` returns `{"ok": true, "browser_alive": true}`.
   - Confirm `aicontrol.desktop` points to `/data/home/aicontrol/browser/aicontrol-bin`, `xdg-settings get default-web-browser` returns `aicontrol.desktop`, `/data/home/.config/autostart/` is empty, and a real window renders on `DISPLAY=:1`.
5. **Run `docs/PRE-START-CHECKLIST.md` + Live `ps` / `/proc` Proof (REQUIRED LAST STEP):**
   - Inspect `ps aux`, `ls -l /proc/*/exe`, `tr '\0' ' ' < /proc/<pid>/cmdline`, and `find /data/home/aicontrol* ~/.aicontrol`.
   - Confirm **ZERO** case-insensitive matches for legacy upstream brand names in any running process program name, path, or open file path, and record the output. Only then is the browser proven against InstaBox's check.

### 4.3 Optional / Low Priority (Not Blocking)
- Optional GeoIP DB (`GeoLite2-City.mmdb`, requires MaxMind license key) and uBlock Origin `.xpi` under clean paths (server already degrades gracefully without them).
- `shrink-anything` 53-line duplicate snippets / 6 exported helpers in `aicontrol-browser` (Part B Change 5 — deliberately left untouched unless proven safe against all external callers).
