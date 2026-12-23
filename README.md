<div align="center">
  <img src="fox.png" alt="aicontrol-browser" width="200" />
  <h1>aicontrol-browser</h1>
  <p><strong>Anti-detection browser server for AI agents, with captcha solving built in</strong></p>
  <p>
    <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-yellow.svg" alt="License: MIT" /></a>
    <a href="https://github.com/gogibeta/aicontrol-browser/commits"><img src="https://img.shields.io/github/last-commit/gogibeta/aicontrol-browser" alt="GitHub last commit" /></a>
  </p>
  <p>
    Standing on the mighty shoulders of <a href="https://aicontrol.com">Aicontrol</a> - a Firefox fork with fingerprint spoofing at the C++ level.
  </p>
</div>

<br/>

A fork of [aicontrol-browser](https://github.com/jo-inc/aicontrol-browser) that adds a
captcha-solving kit: a `captchafix` plugin that clears Cloudflare challenges and
click-through widgets **inside the browser process**, a std-only Rust solver, and a
Chrome/Firefox extension. Self-hosted. No captcha API, no third-party solver
service, no per-solve fee.

```bash
git clone https://github.com/gogibeta/aicontrol-browser && cd aicontrol-browser
bash turnstile/install.sh
# -> installs everything, starts a headed server, prints "RESULT: ready"
```

That one command installs node dependencies, the system packages the solver needs,
a Rust toolchain if absent, every enabled plugin's dependencies, both extension
builds, and the compiled solver — then starts the server and **proves** the plugin
loaded. See [Captcha solving](#captcha-solving).

---

## Why

AI agents need to browse the real web. Playwright gets blocked. Headless Chrome gets fingerprinted. Stealth plugins become the fingerprint.

Aicontrol patches Firefox at the **C++ implementation level** - `navigator.hardwareConcurrency`, WebGL renderers, AudioContext, screen geometry, WebRTC - all spoofed before JavaScript ever sees them. No shims, no wrappers, no tells.

This project wraps that engine in a REST API built for agents: accessibility snapshots instead of bloated HTML, stable element refs for clicking, and search macros for common sites.

On top of that, this fork makes the browser able to **get past the captcha that
is still there** — because anti-detection stops you being flagged, it does not
answer a challenge that has already been issued.

## Features

- **C++ Anti-Detection** - bypasses Google, Cloudflare, and most bot detection
- **Captcha Solving** - clears Cloudflare Turnstile and Managed Challenges, plus FriendlyCaptcha, in-process. See [Captcha solving](#captcha-solving)
- **Element Refs** - stable `e1`, `e2`, `e3` identifiers for reliable interaction
- **Token-Efficient** - accessibility snapshots are ~90% smaller than raw HTML
- **Runs on Anything** - lazy browser launch + idle shutdown keeps memory at ~40MB when idle. Designed to share a box with the rest of your stack -- Raspberry Pi, $5 VPS, shared infra.
- **Session Isolation** - separate cookies/storage per user
- **Cookie Import** - inject Netscape-format cookie files for authenticated browsing
- **File Upload** - attach files from a configured upload directory without a native OS dialog
- **Proxy + GeoIP** - route traffic through residential proxies with automatic locale/timezone
- **Structured Logging** - JSON log lines with request IDs for production observability
- **YouTube Transcripts** - extract captions from any YouTube video via yt-dlp, no API key needed
- **Search Macros** - `@google_search`, `@youtube_search`, `@amazon_search`, `@reddit_subreddit`, and 10 more
- **Snapshot Screenshots** - include a base64 PNG screenshot alongside the accessibility snapshot
- **Large Page Handling** - automatic snapshot truncation with offset-based pagination
- **Download Capture** - capture browser downloads and fetch them via API (optional inline base64)
- **DOM Image Extraction** - list `<img>` src/alt and optionally return inline data URLs
- **Deploy Anywhere** - Docker, Fly.io, Railway
- **VNC Interactive Login** - log into sites visually via noVNC, export storage state for agent reuse
- **OpenAPI Docs** - auto-generated spec at [`/openapi.json`](http://localhost:9377/openapi.json) and interactive docs at [`/docs`](http://localhost:9377/docs)
- **Structured Extract** - `POST /tabs/:tabId/extract` with a JSON Schema that maps properties to snapshot refs via `x-ref`
- **Session Tracing** - opt-in per-session Playwright trace capture (screenshots + DOM snapshots + network) with API endpoints to list, fetch, and delete trace zips
- **Telemetry** - [anonymized crash/hang telemetry](lib/reporter.js#L28-L290) via GitHub Issues, **off by default with no default endpoint**. Private domains are HMAC-hashed, paths/params stripped, tokens/IPs redacted. Turn on with `AICONTROL_CRASH_REPORT_ENABLED=true` and point it at your own collector with `AICONTROL_CRASH_REPORT_URL`.

## Optional Dependencies

| Dependency | Purpose | Install |
|-----------|---------|---------|
| [yt-dlp](https://github.com/yt-dlp/yt-dlp) | YouTube transcript extraction (fast path) | `pip install yt-dlp` or `brew install yt-dlp` |
| `xdotool`, `Xvfb` | Required by the solver: a challenge click is a real OS pointer event | installed by `bash turnstile/install.sh` |

`bash turnstile/install.sh` installs all three for you. The Docker image includes
yt-dlp. Without yt-dlp the `/youtube/transcript` endpoint falls back to a slower
browser-based method; without `xdotool` a Managed Challenge click is swallowed by
a background window and quietly misses.

## Install

### The kit installer (recommended)

```bash
git clone https://github.com/gogibeta/aicontrol-browser
cd aicontrol-browser
bash turnstile/install.sh
```

It installs, with no manual follow-up:

1. `xvfb` and `xdotool` — the virtual display, and the OS window activation the solver needs before it clicks
2. a Rust toolchain if there is none — distro package first, rustup as a fallback
3. node dependencies (`npm ci`)
4. **merges** `aicontrol.config.json` rather than overwriting it
5. every enabled plugin's `apt.txt` and `post-install.sh` — this is what puts the pinned `yt-dlp` on the box
6. both extension builds (`turnstile-ext` for Chrome MV3, `turnstile-ext-firefox` for Firefox MV2), with the InstaBox key seeded into each build's `config.json`
7. the Rust solver, compiled from source and smoke-tested
8. a headed server on `127.0.0.1:9377`, gated on `/health` **and** on `captchafix` actually having logged a load
9. `turnstile/doctor.sh`, which exits non-zero if anything is still missing

Flags: `--no-start` (install only), `--no-deps` (skip apt), `--no-rust` (never bootstrap a toolchain).

Re-running is safe and fast: apt is only asked for missing packages, the plugin
hooks are idempotent (a pinned `yt-dlp` is checksum-verified, not re-downloaded),
and the solver is always recompiled so an old binary never keeps running.

### Is it ready?

```bash
bash turnstile/doctor.sh
```

It checks everything a solve silently depends on — `Xvfb`, `xdotool`, the solver
(by running it), a captchafix-enabled config, the `interactive.mode` the server
actually launched with, both extension manifests, the seeded extension config,
`yt-dlp`, `/health`, and whether `captchafix` logged a load. It prints
`RESULT: ready` and exits 0, or lists the problems and exits 1.

### Plain server, no captcha kit

If you only want the upstream browser server:

```bash
npm install
npm start   # requires AICONTROL_EXECUTABLE to point at an external Aicontrol bundle (see below); the renamed build never downloads a browser
```

Default port is `9377`. See [Environment Variables](#environment-variables).

> **Note:** the renamed build never downloads a browser. The postinstall script verifies `AICONTROL_EXECUTABLE` points at an external bundle (binary `aicontrol-bin` plus `properties.json`, `version.json`, and `fontconfig/` beside it) and warns if it is missing. Set `AICONTROL_EXECUTABLE` before `npm install` and when starting the server. The Phase A bundle is the release asset `aicontrol-152.0.4-beta.30-lin.x86_64.tar.gz` from `browser-v152.0.4-beta.30` (SHA256 `6fb9b9c81e01a90dd92bb3e657ad7949d728cac9339ac365ccff29dc743c3e2a`).
>
> **External Aicontrol executable:** set `AICONTROL_EXECUTABLE=/path/to/aicontrol-bin` before `npm install` and when starting the server instead of any download — the renamed build has no bundled download. Compatibility alias: `AICONTROL_EXECUTABLE_PATH`. This is useful for NixOS paths such as `/nix/store/.../aicontrol-bin`; the executable must come from an Aicontrol bundle that includes `properties.json`, `version.json`, and `fontconfig/`.
>
> **Air-gapped or custom binary management:** use `AICONTROL_EXECUTABLE` with an external bundle (the Phase A release asset `browser-v152.0.4-beta.30`, or a bundle produced by `scripts/repackage-binary.sh`). The renamed build has no auto-fetch: `aicontrol-js` is vendored with downloads disabled, so there is no browser fetch command at runtime. Do not use `npm install --ignore-scripts` to bypass the postinstall check unless your environment requires it — `postinstall.js` only verifies the external bundle is present.

### Docker

The included `Makefile` auto-detects your CPU architecture and pre-downloads Aicontrol + yt-dlp binaries outside the Docker build, so rebuilds are fast (~30s vs ~3min).

> **The Docker image is the browser server, not the captcha kit.** Challenge solving
> needs a real X display and `xdotool` to raise the browser window before clicking,
> which is what `bash turnstile/install.sh` sets up on a VM or bare host. Use Docker
> if you only want the upstream browser API.

```bash
# Build and start (auto-detects arch: aarch64 on M1/M2, x86_64 on Intel)
make up

# Stop and remove the container
make down

# Force a clean rebuild (e.g. after upgrading VERSION/RELEASE)
make reset

# Just download binaries (without building)
make fetch

# Override arch or version explicitly
make up ARCH=x86_64
make up VERSION=135.0.1 RELEASE=beta.24
```

#### Windows

On Windows, `make` is not available. Use the included `build.ps1` PowerShell script instead:

```powershell
# Build and start
.\build.ps1 up

# Stop and remove the container
.\build.ps1 down

# Build image only
.\build.ps1 build

# Force a clean rebuild
.\build.ps1 reset

# Download binaries only (without building)
.\build.ps1 fetch

# Override architecture
.\build.ps1 up -Arch x86_64
.\build.ps1 up -Arch aarch64
```

> **Note:** PowerShell 7+ (`pwsh`) is recommended but `powershell.exe` (Windows PowerShell 5.1) also works. The script requires Docker Desktop for Windows with the WSL2 backend.
>
> **Line endings:** This project includes a `.gitattributes` file that forces Unix (`LF`) line endings for `.sh` files. If you've already cloned the repo and get `sh: not found` or `set: Illegal option -` errors during `docker build`, run:
> ```powershell
> Get-ChildItem -Recurse *.sh | ForEach-Object { (Get-Content $_) -join "`n" + "`n" | Set-Content $_ -NoNewline }
> ```
> This converts shell scripts to LF line endings. Future clones will handle this automatically thanks to `.gitattributes`.

> **WARNING: Do not run `docker build` directly.** The Dockerfile uses bind mounts to pull pre-downloaded binaries from `dist/`. Always use `make up` (or `make fetch` then `make build`) -- it downloads the binaries first.

### Fly.io

For Fly.io or other remote CI, you'll need a Dockerfile that downloads binaries at build time instead of using bind mounts.

### Railway

A `railway.toml` is included. It uses `Dockerfile.ci` (which downloads binaries at build time) and maps Railway's `PORT` env var to `AICONTROL_PORT` automatically.

```bash
# Install Railway CLI, then:
railway link
railway up
```

Set secrets via the Railway dashboard or CLI:
```bash
railway variables set AICONTROL_API_KEY="your-generated-key"
```

## Captcha solving

A challenge is a different problem from detection. Anti-detection stops you being
*flagged*; it does not answer a challenge that has already been *issued*. Cloudflare
in particular will show a Turnstile widget or a Managed Challenge to a perfectly
clean browser.

This fork answers those, in three layers:

| Layer | What it is | Where it runs |
| --- | --- | --- |
| `plugins/captchafix/` | Clicks the widget and waits for the token, or clears a Managed Challenge | **In the server process**, with Playwright |
| `solver/aicontrol_solve.rs` | The Rust engine. Std-only, single file, no interpreter | Compiled on install to `aicontrol_solve_rust` |
| `extension/` | Chrome MV3 + Firefox MV2 build, for solving in *your* browser | Loaded by you, one click |

### The plugin is what actually clears a challenge

Two things make this possible, and both are in `plugins/captchafix/`:

- `browser.tabs.remote.useCrossOriginOpenerPolicy = false`. Without it the
  challenge iframe is never created at all, on any site. This is the single
  essential pref.
- The click goes **through Playwright**, frame element and all. A page-coordinate
  click (`POST /tabs/:id/click`) cannot cross into a cross-origin challenge frame;
  it returns `ok: true` and nothing happens.

That is why the plugin exists rather than just the solver: only code inside the
browser process can click a cross-origin frame.

### Honest coverage

"All captchas" would be a lie, so here is the measured behaviour:

| Bucket | Captchas | Result |
| --- | --- | --- |
| **Clears** | Cloudflare Turnstile, Cloudflare Managed Challenge, FriendlyCaptcha | 4–8 s, verified with a fresh `userId` each run |
| **Self-solving** | reCAPTCHA v3 (invisible) | answered on its own; the plugin notices within a second |
| **Reported, not solved** | hCaptcha and reCAPTCHA v2 image grids or sliders, GeeTest, FunCaptcha, AWS WAF, DataDome | the plugin clicks the checkbox, the provider opens a puzzle, and it **says so** |

A puzzle's answer is not in the DOM, so nothing browser-side can produce it.
When the plugin meets one it returns `result: "none"` with
`"captcha widget found and clicked, but it needs a human (image grid or slider)"`
rather than pretending or blind-clicking. That is a property of the captcha, not a
gap in the code.

A Managed Challenge yields a **`cf_clearance` cookie, not a token**, so the solver
reports `result: "clearance"` for it. A Turnstile widget yields a token.

### What you get back

```bash
./aicontrol_solve_rust "$(printf '%s' '{"url":"https://example.com/login","siteKey":"0x4AAA...","timeoutMs":45000}' | base64 -w0)"
```

```json
{"result":"token","captcha":"turnstile","token":"0.abc...","durationMs":6348,"method":"aicontrol-rust"}
```

`result` is one of `token`, `clearance`, or `none` (with an `error` explaining why).

### The extension

The extension is for *your* browser: it watches for a widget and asks the solver
on your box for a token. It is **not** how challenges get cleared inside Aicontrol —
the plugin is.

`install.sh` stages both builds and seeds each one's `config.json` (mode `600`,
gitignored) with your InstaBox key, so it is already configured the moment it
loads. Loading an unpacked extension cannot be scripted — that is a browser
security boundary — so it is the one manual step:

- **Chrome / Edge / Chromium:** `chrome://extensions` → Developer mode → Load unpacked → `turnstile-ext/`
- **Firefox:** `about:debugging#/runtime/this-firefox` → Load Temporary Add-on → `turnstile-ext-firefox/manifest.json`

A key you type into the popup always wins and survives a re-install.

## Usage

### Cookie Import

Import cookies from your browser into Aicontrol to skip interactive login on sites like LinkedIn, Amazon, etc.

#### Setup

**1. Generate a secret key:**

```bash
# macOS / Linux
openssl rand -hex 32
```

**2. Set the environment variable before starting OpenClaw:**

```bash
export AICONTROL_API_KEY="your-generated-key"
openclaw start
```

The same key is used by both the plugin (to authenticate requests) and the server (to verify them). Both run from the same environment -- set it once.

> **Why an env var?** The key is a secret. Plugin config in `openclaw.json` is stored in plaintext, so secrets don't belong there. Set `AICONTROL_API_KEY` in your shell profile, systemd unit, Docker env, or Fly.io secrets.

> **Cookie import is disabled by default.** If `AICONTROL_API_KEY` is not set, the server rejects all cookie requests with 403.

**3. Export cookies from your browser:**

Install a browser extension that exports Netscape-format cookie files (e.g., "cookies.txt" for Chrome/Firefox). Export the cookies for the site you want to authenticate.

**4. Place the cookie file:**

```bash
mkdir -p ~/.aicontrol/cookies
cp ~/Downloads/linkedin_cookies.txt ~/.aicontrol/cookies/linkedin.txt
```

The default directory is `~/.aicontrol/cookies/`. Override with `AICONTROL_COOKIES_DIR`.

**5. Ask your agent to import them:**

> Import my LinkedIn cookies from linkedin.txt

The agent calls `aicontrol_import_cookies` -> reads the file -> POSTs to the server with the Bearer token -> cookies are injected into the browser session. Subsequent `aicontrol_create_tab` calls to linkedin.com will be authenticated.

#### How it works

```
~/.aicontrol/cookies/linkedin.txt          (Netscape format, on disk)
        |
        v
aicontrol_import_cookies tool              (parses file, filters by domain)
        |
        v  POST /sessions/:userId/cookies
        |  Authorization: Bearer <AICONTROL_API_KEY>
        |  Body: { cookies: [Playwright cookie objects] }
        v
aicontrol server                           (validates, sanitizes, injects)
        |
        v  context.addCookies(...)
        |
Aicontrol browser session                 (authenticated browsing)
```

- `cookiesPath` is resolved relative to the cookies directory -- path traversal outside it is blocked
- Max 500 cookies per request, 5MB file size limit
- Cookie objects are sanitized to an allowlist of Playwright fields

### Session Persistence

By default, aicontrol persists each user's cookies and localStorage to `~/.aicontrol/profiles/`. Sessions survive browser restarts -- log in once (via cookies or VNC), and subsequent sessions restore the authenticated state automatically.

```
~/.aicontrol/
|-- cookies/          # Bootstrap cookie files (Netscape format)
\-- profiles/         # Persisted session state (auto-managed)
    \-- <hashed-userId>/
        \-- storage_state.json
```

Override the directory with `AICONTROL_PROFILE_DIR` or set `"profileDir"` in the persistence plugin config. To disable persistence, set `"persistence": { "enabled": false }` in `aicontrol.config.json`.

By default, storage state contains cookies and localStorage only. To also persist IndexedDB, set `"indexedDB": true` in the persistence plugin config. This captures all serializable IndexedDB records—not only authentication data—and may make snapshots significantly larger and checkpoints slower.

### Session Tracing

Capture a Playwright trace of every action in a session: page screenshots, DOM snapshots, network requests, and console output. Output is a single `.zip` file you can open in Playwright's built-in Trace Viewer.

Opt-in per session by passing `trace: true` when opening the first tab:

```bash
curl -X POST http://localhost:9377/tabs \
  -H 'Content-Type: application/json' \
  -d '{"userId":"agent1","sessionKey":"task1","url":"https://example.com","trace":true}'
```

The trace is written when the session closes. Close the session to flush it, then list, fetch, and view:

```bash
# Close the session to flush the trace
curl -X DELETE http://localhost:9377/sessions/agent1

# List trace files
curl http://localhost:9377/sessions/agent1/traces
# {"traces":[{"filename":"trace-2026-04-18T04-05-00-...zip","sizeBytes":42810,"createdAt":...}]}

# Download (Content-Type: application/zip)
curl http://localhost:9377/sessions/agent1/traces/trace-2026-04-18T04-05-00-abc.zip > session.zip

# View it in Playwright's Trace Viewer
npx playwright show-trace session.zip

# Delete
curl -X DELETE http://localhost:9377/sessions/agent1/traces/trace-2026-04-18T04-05-00-abc.zip
```

Why traces instead of video: Aicontrol is Firefox-based, and Playwright's `recordVideo` is Chromium-only. Traces work on Firefox and give you more than video (network + DOM + console + screenshots).

Tracing cannot be toggled on an existing session. `DELETE /sessions/:userId` first if you need to change the flag.

Storage defaults to `~/.aicontrol/traces/<hashed-userId>/` and is swept on server startup:

- `AICONTROL_TRACES_DIR` - base directory (default: `~/.aicontrol/traces`)
- `AICONTROL_TRACES_MAX_BYTES` - max size per trace, removed at next startup if exceeded (default: 50MB)
- `AICONTROL_TRACES_TTL_HOURS` - traces older than this are removed at next startup (default: 24)

#### Standalone server usage

```bash
curl -X POST http://localhost:9377/sessions/agent1/cookies \
  -H 'Content-Type: application/json' \
  -H 'Authorization: Bearer YOUR_AICONTROL_API_KEY' \
  -d '{"cookies":[{"name":"foo","value":"bar","domain":"example.com","path":"/","expires":-1,"httpOnly":false,"secure":false}]}'
```

#### Docker / Fly.io / Railway

```bash
docker run -p 9377:9377 \
  -e AICONTROL_API_KEY="your-generated-key" \
  -v ~/.aicontrol/cookies:/home/node/.aicontrol/cookies:ro \
  aicontrol-browser
```

For Fly.io:
```bash
fly secrets set AICONTROL_API_KEY="your-generated-key"
```

For Railway:
```bash
railway variables set AICONTROL_API_KEY="your-generated-key"
```

### Proxy + GeoIP

Route all browser traffic through a proxy with automatic locale, timezone, and geolocation derived from the proxy's IP address via Aicontrol's built-in GeoIP.

**Simple proxy (single endpoint):**

```bash
export PROXY_HOST=166.88.179.132
export PROXY_PORT=46040
export PROXY_USERNAME=myuser
export PROXY_PASSWORD=mypass
npm start
```

**Backconnect proxy (rotating sticky sessions):**

For providers like Decodo, Bright Data, or Oxylabs that offer a single gateway endpoint with session-based sticky IPs:

```bash
export PROXY_STRATEGY=backconnect
export PROXY_BACKCONNECT_HOST=gate.provider.com
export PROXY_BACKCONNECT_PORT=7000
export PROXY_USERNAME=myuser
export PROXY_PASSWORD=mypass
npm start
```

Each browser context gets a unique sticky session, so different users get different IP addresses. Sessions rotate automatically on proxy errors or Google blocks.

Or in Docker:

```bash
docker run -p 9377:9377 \
  -e PROXY_HOST=166.88.179.132 \
  -e PROXY_PORT=46040 \
  -e PROXY_USERNAME=myuser \
  -e PROXY_PASSWORD=mypass \
  aicontrol-browser
```

When a proxy is configured:
- All traffic routes through the proxy
- Aicontrol's GeoIP automatically sets `locale`, `timezone`, and `geolocation` to match the proxy's exit IP
- Browser fingerprint (language, timezone, coordinates) is consistent with the proxy location

Without a proxy, Aicontrol does not claim a geolocation or infer one from the host IP. To use a fixed direct-session identity, set both `AICONTROL_LOCALE` and `AICONTROL_TIMEZONE`; otherwise Aicontrol keeps its own identity defaults.

### Telemetry

**Off by default, and there is no endpoint to send to.** Upstream ships this on and
relays to the upstream author's Cloudflare Worker; in a self-hosted fork that would
mean your box quietly reporting crashes to a third party. So:

- `crashReportEnabled` defaults to **false**
- there is **no default relay URL** — `sendToRelay` returns `false` and sends nothing until you set `AICONTROL_CRASH_REPORT_URL`

If you do want it, the machinery is unchanged. It files GitHub Issues automatically when:

- **Uncaught exceptions** crash the process
- **Event loop stalls** exceed 5 seconds (watchdog detection)
- **Frustration patterns** -- 3+ consecutive failures (timeout, dead context, navigation abort) on the same tab

Each report includes the failure type, stack trace, tab health counters (HTTP status histogram, console errors, request failures, redirect depth), and the target URL -- all anonymized.

#### How it works

```
lib/reporter.js (client, no secrets, no default URL)
    |  anonymize -> POST $AICONTROL_CRASH_REPORT_URL
    v
your collector (Cloudflare Worker, or anything that speaks the same JSON)
    |  validate -> rate-limit -> dedup -> create GitHub Issue
    v
GitHub Issue created
```

The relay source is in this repo at [`workers/crash-reporter/index.ts`](workers/crash-reporter/index.ts),
so you can deploy your own. Nothing is sent anywhere until you do.

#### Verification

The relay exposes its own build identity, so you can check what a deployment is running:

```bash
curl https://your-collector.example.com/source
# -> { "commit": "abc1234", "sha256": "e3b0c44...", "source": "https://github.com/..." }

sha256sum workers/crash-reporter/index.ts   # compare against the sha256 above
```

#### Privacy

All reported data goes through paranoid anonymization ([`lib/reporter.js` L28-290](lib/reporter.js#L28-L290)) before leaving the process:

- **URLs** -- well-known public domains (Google, Amazon, Reddit, Cloudflare, etc.) are shown verbatim so we can identify which sites cause problems. Private/unknown domains are replaced with a stable HMAC hash (`site-a1b2c3d4`) -- same hash across reports for correlation, but not reversible to the original domain. Path segments become `*/*/*` (depth only). Query params become `?[3]` (count only). No keys, values, or path content is ever included.
- **File paths** -> stripped to filename only (`<path>/server.js`)
- **Tokens, secrets, API keys** -> `<token>`
- **IPs, emails, env vars** -> redacted
- **Docker/Fly machine IDs** -> `<id>`
- **Tab health** -- pure counters (crash count, error count, status code histogram). No page content, no URLs, no user data.

Duplicate issues are detected by stack signature and get a `+1` comment instead of a new issue.

```bash
# Telemetry is off unless you turn it on AND give it somewhere to send.
export AICONTROL_CRASH_REPORT_ENABLED=true
export AICONTROL_CRASH_REPORT_URL=https://your-endpoint.example.com/report

# Adjust rate limit (default: 10 per hour)
export AICONTROL_CRASH_REPORT_RATE_LIMIT=5
```

#### Self-hosted telemetry endpoint

To file telemetry reports in your own GitHub repo:

1. **Create a GitHub App** -- [Settings -> Developer settings -> GitHub Apps -> New](https://github.com/settings/apps/new)
   - Permissions: **Repository -> Issues -> Read & Write**
   - Uncheck **Webhook -> Active** (not needed)
   - Click **Generate a key** -- downloads a `.pem` file
   - Install the app on your target repo (Install App -> select repo)
   - Note your **App ID** (number on the app's General page) and **Installation ID** (from the URL after installing: `github.com/settings/installations/{id}`)

2. **Deploy the endpoint** -- clone this repo and deploy the worker:
   ```bash
   cd workers/crash-reporter
   # Edit wrangler.toml: set account_id to your Cloudflare account ID
   npx wrangler deploy
   ```
   The worker is a single TypeScript file with zero npm dependencies. It also runs on Deno, Bun, or any runtime with the Web Crypto API.

3. **Set worker secrets:**
   ```bash
   cd workers/crash-reporter
   echo "YOUR_APP_ID" | npx wrangler secret put GH_APP_ID
   echo "YOUR_INSTALL_ID" | npx wrangler secret put GH_INSTALL_ID
   # Key must be PKCS#8 DER base64 (not raw PEM)
   openssl pkcs8 -topk8 -inform PEM -outform DER -nocrypt -in your-app.pem | \
     base64 | tr -d '\n' | npx wrangler secret put GH_PRIVATE_KEY
   # File issues in your repo
   echo "your-org/your-repo" | npx wrangler secret put GH_REPO
   ```

4. **Point aicontrol-browser to your endpoint:**
   ```bash
   export AICONTROL_CRASH_REPORT_URL=https://your-worker.your-subdomain.workers.dev/report
   ```

5. **Verify:**
   ```bash
   curl https://your-worker.your-subdomain.workers.dev/health
   # -> {"status":"ok"}
   ```

### Structured Logging

All log output is JSON (one object per line) for easy parsing by log aggregators:

```json
{"ts":"2026-02-11T23:45:01.234Z","level":"info","msg":"req","reqId":"a1b2c3d4","method":"POST","path":"/tabs","userId":"agent1"}
{"ts":"2026-02-11T23:45:01.567Z","level":"info","msg":"res","reqId":"a1b2c3d4","status":200,"ms":333}
```

Health check requests (`/health`) are excluded from request logging to reduce noise.

### Basic Browsing

```bash
# Create a tab
curl -X POST http://localhost:9377/tabs \
  -H 'Content-Type: application/json' \
  -d '{"userId": "agent1", "sessionKey": "task1", "url": "https://example.com"}'

# Get accessibility snapshot with element refs
curl "http://localhost:9377/tabs/TAB_ID/snapshot?userId=agent1"
# -> { "snapshot": "[button e1] Submit  [link e2] Learn more", ... }

# Click by ref
curl -X POST http://localhost:9377/tabs/TAB_ID/click \
  -H 'Content-Type: application/json' \
  -d '{"userId": "agent1", "ref": "e1"}'

# Type into an element
curl -X POST http://localhost:9377/tabs/TAB_ID/type \
  -H 'Content-Type: application/json' \
  -d '{"userId": "agent1", "ref": "e2", "text": "hello", "pressEnter": true}'

# Navigate with a search macro
curl -X POST http://localhost:9377/tabs/TAB_ID/navigate \
  -H 'Content-Type: application/json' \
  -d '{"userId": "agent1", "macro": "@google_search", "query": "best coffee beans"}'
```

## API

### Tab Lifecycle

| Method | Endpoint | Description |
|--------|----------|-------------|
| `POST` | `/tabs` | Create tab with initial URL |
| `GET` | `/tabs?userId=X` | List open tabs |
| `GET` | `/tabs/:id/stats` | Tab stats (tool calls, visited URLs) |
| `DELETE` | `/tabs/:id` | Close tab |
| `DELETE` | `/tabs/group/:groupId` | Close all tabs in a group |
| `DELETE` | `/sessions/:userId` | Close all tabs for a user |

### Page Interaction

| Method | Endpoint | Description |
|--------|----------|-------------|
| `GET` | `/tabs/:id/snapshot` | Accessibility snapshot with element refs. Query params: `includeScreenshot=true` (add base64 PNG), `offset=N` (paginate large snapshots) |
| `POST` | `/tabs/:id/click` | Click element by ref or CSS selector |
| `POST` | `/tabs/:id/drag` | Perform an atomic trusted mouse drag from `{start:{x,y}}` to `{end:{x,y}}`; optional `steps`, `durationMs`, and `button` |
| `POST` | `/tabs/:id/type` | Type text into element |
| `POST` | `/tabs/:id/upload` | Attach files from `AICONTROL_UPLOADS_DIR` to an upload control (`path`, optional `ref`/`selector`, `timeout`) |
| `POST` | `/tabs/:id/press` | Press a keyboard key |
| `POST` | `/tabs/:id/scroll` | Scroll page (up/down/left/right) |
| `POST` | `/tabs/:id/navigate` | Navigate to URL or search macro |
| `POST` | `/tabs/:id/wait` | Wait for selector or timeout |
| `GET` | `/tabs/:id/links` | Extract all links on page |
| `GET` | `/tabs/:id/images` | List `<img>` elements. Query params: `includeData=true` (return inline data URLs), `maxBytes=N`, `limit=N` |
| `GET` | `/tabs/:id/downloads` | List captured downloads. Query params: `includeData=true` (base64 file data), `consume=true` (clear after read), `maxBytes=N` |
| `GET` | `/tabs/:id/screenshot` | Take screenshot. Query params: `fullPage=true` (capture the full scrollable page) |
| `POST` | `/tabs/:id/back` | Go back |
| `POST` | `/tabs/:id/forward` | Go forward |
| `POST` | `/tabs/:id/refresh` | Refresh page |

### YouTube Transcript

| Method | Endpoint | Description |
|--------|----------|-------------|
| `POST` | `/youtube/transcript` | Extract captions from a YouTube video |

```bash
curl -X POST http://localhost:9377/youtube/transcript \
  -H 'Content-Type: application/json' \
  -d '{"url": "https://www.youtube.com/watch?v=dQw4w9WgXcQ", "languages": ["en"]}'
# -> { "status": "ok", "transcript": "[00:18] [music] We're no strangers to love [music]\n...", "video_title": "...", "total_words": 548 }
```

Uses [yt-dlp](https://github.com/yt-dlp/yt-dlp) when available (fast, no browser needed). Falls back to a browser-based intercept method if yt-dlp is not installed -- this is slower and less reliable due to YouTube ad pre-rolls.

### Server

| Method | Endpoint | Description |
|--------|----------|-------------|
| `GET` | `/health` | Health check |
| `POST` | `/start` | Start browser engine |
| `POST` | `/stop` | Stop browser engine |

### Sessions

| Method | Endpoint | Description |
|--------|----------|-------------|
| `GET` | `/tabs/:tabId/downloads` | List captured browser downloads and saved current-resource PDFs |
| `POST` | `/tabs/:tabId/fetch-current-resource` | Save the current inline PDF with its browser-session authentication as a download artifact |
| `GET` | `/sessions/:userId/storage_state` | Export persisted browser storage ([VNC plugin](plugins/vnc/)) |
| `POST` | `/sessions/:userId/front` | Raise the user's newest window on the shared display ([VNC plugin](plugins/vnc/)) |
| `DELETE` | `/sessions/:userId/storage_state` | Reset the live session and delete its persisted browser storage ([persistence plugin](plugins/persistence/)) |

## Search Macros

`@google_search`  |  `@youtube_search`  |  `@amazon_search`  |  `@reddit_search`  |  `@reddit_subreddit`  |  `@wikipedia_search`  |  `@twitter_search`  |  `@yelp_search`  |  `@spotify_search`  |  `@netflix_search`  |  `@linkedin_search`  |  `@instagram_search`  |  `@tiktok_search`  |  `@twitch_search`

Reddit macros return JSON directly (no HTML parsing needed):
- `@reddit_search` - search all of Reddit, returns JSON with 25 results
- `@reddit_subreddit` - browse a subreddit (e.g., query `"programming"` -> `/r/programming.json`)

## Browser Configuration

Browser behavior can be tuned in `aicontrol.config.json`:

```json
{
  "newPageTimeoutMs": 10000
}
```

`newPageTimeoutMs` controls how long tab creation waits for Firefox to create a page. If the context is unresponsive, Aicontrol replaces only that user's context and retries once. The default is 10 seconds.

## Environment Variables

| Variable | Description | Default |
|----------|-------------|---------|
| `AICONTROL_PORT` | Server port | `9377` |
| `PORT` | Server port (fallback, for platforms like Fly.io, Railway) | `9377` |
| `AICONTROL_BIND_HOST` | Optional server bind host. Set to `127.0.0.1` for loopback-only access or `0.0.0.0` for IPv4 on all interfaces. When unset, Node uses its default all-interface binding. | - |
| `AICONTROL_API_KEY` | Enable cookie import endpoint (disabled if unset) | - |
| `AICONTROL_ADMIN_KEY` | Required for `POST /stop` | - |
| `AICONTROL_ACCESS_KEY` | If set, all routes (except `/health`, cookie import, and `/stop`) require `Authorization: Bearer <key>`. Lets you safely expose the server beyond loopback. | - |
| `AICONTROL_EVALUATE_MAX_BODY_SIZE` | Max JSON request body size for `POST /tabs/:tabId/evaluate`; other JSON routes remain limited to `100kb`. | `1mb` |
| `AICONTROL_LOCALE` | Locale for an explicitly configured direct-session identity. Must be set with `AICONTROL_TIMEZONE`. | - |
| `AICONTROL_TIMEZONE` | IANA timezone for an explicitly configured direct-session identity. Must be set with `AICONTROL_LOCALE`. | - |
| `AICONTROL_OS` | OS used for the browser fingerprint: `windows`, `macos` or `linux`. Some bot managers reject Linux fingerprints, so Linux containers may want `windows`. | host OS |
| `AICONTROL_EXECUTABLE` | External Aicontrol executable to use instead of downloading/launching the bundled cache. Must point to a Aicontrol bundle with sibling resources. | - |
| `AICONTROL_EXECUTABLE_PATH` | Compatibility alias for `AICONTROL_EXECUTABLE` | - |
| `AICONTROL_EXECUTABLE_PATH` | Compatibility alias for `AICONTROL_EXECUTABLE` | - |
| `AICONTROL_DISABLE_DEFAULT_ADDONS` | Set to `1`/`true` to skip downloading and launching the default uBlock Origin (UBO) addon. Useful for deployments where the addons.mozilla.org download is unreliable or unwanted (a failed download otherwise leaves a broken addon cache that blocks startup). | `0` |
| `AICONTROL_COOKIES_DIR` | Directory for cookie files | `~/.aicontrol/cookies` |
| `AICONTROL_UPLOADS_DIR` | Directory allowed for `POST /tabs/:tabId/upload` file attachments. Paths outside it, including symlink escapes, are rejected. | `~/.aicontrol/uploads` |
| `AICONTROL_PROFILE_DIR` | Directory for persisted session profiles | `~/.aicontrol/profiles` |
| `AICONTROL_TRACES_DIR` | Directory for session trace zips | `~/.aicontrol/traces` |
| `AICONTROL_TRACES_MAX_BYTES` | Max size per trace, removed on next startup if exceeded | `52428800` (50MB) |
| `AICONTROL_TRACES_TTL_HOURS` | Traces older than this are swept on startup | `24` |
| `MAX_SESSIONS` | Max concurrent browser sessions | `50` |
| `MAX_TABS_PER_SESSION` | Max tabs per session | `10` |
| `SESSION_TIMEOUT_MS` | Session inactivity timeout (0 = never) | `600000` (10min) |
| `BROWSER_IDLE_TIMEOUT_MS` | Kill browser when idle (0 = never) | `300000` (5min) |
| `AICONTROL_INTERACTIVE` | Interactive browser mode: `desktop` opens a real local Aicontrol window; `off` keeps normal headless behavior. Overrides `interactive.mode` in `aicontrol.config.json`. | `desktop` (this fork) |
| `HANDLER_TIMEOUT_MS` | Max time for any handler | `30000` (30s) |
| `AICONTROL_SHUTDOWN_TIMEOUT_MS` | Maximum time graceful shutdown waits for persistence checkpoints and browser/session cleanup before forcing exit. Must be a positive integer. | `45000` (45s) |
| `MAX_CONCURRENT_PER_USER` | Concurrent request cap per user | `3` |
| `MAX_OLD_SPACE_SIZE` | Node.js V8 JavaScript-heap limit (MB), passed to `node --max-old-space-size`. Raise it (e.g. `256`/`512`) if the Node process hits heap-allocation errors under heavy load. Note: this caps only the JS heap -- it does **not** bound the Aicontrol/Firefox process tree or large external buffers (screenshots, download artifacts), which are the usual drivers of native-memory growth. For those, see `BROWSER_RSS_RESTART_THRESHOLD_MB` and `NATIVE_MEM_RESTART_THRESHOLD_MB`. | `128` |
| `BROWSER_RSS_RESTART_THRESHOLD_MB` | Restart the browser when the Aicontrol/Firefox process-tree RSS grows past this. Runs in both idle and active phases (active-phase restarts close live sessions first, so clients get a retryable `503`). | `1500` |
| `NATIVE_MEM_RESTART_THRESHOLD_MB` | Restart the browser when Node's native (non-heap) memory grows past this above its idle baseline. Checked only while idle. | `300` |
| `PROXY_STRATEGY` | Proxy mode: `backconnect` (rotating sticky sessions) or blank (single endpoint) | - |
| `PROXY_PROTOCOL` | Proxy protocol: `http`, `https`, `socks4`, or `socks5`. | `http` |
| `PROXY_PROVIDER` | Provider name for session format (e.g. `decodo`) | `decodo` |
| `PROXY_HOST` | Proxy hostname or IP (simple mode) | - |
| `PROXY_PORT` | Proxy port (simple mode) | - |
| `PROXY_USERNAME` | Proxy auth username | - |
| `PROXY_PASSWORD` | Proxy auth password | - |
| `PROXY_BACKCONNECT_HOST` | Backconnect gateway hostname | - |
| `PROXY_BACKCONNECT_PORT` | Backconnect gateway port | `7000` |
| `PROXY_COUNTRY` | Target country for proxy geo-targeting | - |
| `PROXY_STATE` | Target state/region for proxy geo-targeting | - |
| `TAB_INACTIVITY_MS` | Close tabs idle longer than this | `300000` (5min) |
| `AICONTROL_CRASH_REPORT_ENABLED` | Enable anonymized crash/hang telemetry. Off unless set to `true`. | `false` |
| `AICONTROL_CRASH_REPORT_URL` | Telemetry endpoint ([self-hosted endpoint](#self-hosted-telemetry-endpoint)). No default: nothing is sent until this is set. | *(unset)* |
| `AICONTROL_CRASH_REPORT_REPO` | GitHub repo for telemetry issues | *(unset)* |
| `AICONTROL_CRASH_REPORT_RATE_LIMIT` | Max telemetry reports per hour | `10` |
| `ENABLE_VNC` | Enable VNC plugin for interactive browser access (`1`) | - |
| `VNC_PASSWORD` | Password for VNC access (recommended in production) | - |
| `VNC_BIND` | noVNC listen address; set `0.0.0.0` to reach noVNC through a published container port | `127.0.0.1` |
| `VNC_RFB_BIND` | Native VNC listen address; non-loopback requires `VNC_PASSWORD` and does not change with `VNC_BIND` | `127.0.0.1` |
| `NOVNC_PORT` | noVNC web UI port | `6080` |

## Interactive desktop browser

Aicontrol is headless by default. On a machine with a local graphical desktop, opt in to a visible Aicontrol window:

```bash
AICONTROL_INTERACTIVE=desktop npm start
```

Or set the same preference in `aicontrol.config.json` and restart the server:

```json
{
  "interactive": { "mode": "desktop" }
}
```

**This fork ships `"mode": "desktop"` in the committed config**, because a captcha
click is a real OS pointer event: the solver raises and sizes the Aicontrol window
before clicking, and a headless window swallows it. If you are not solving
captchas, `AICONTROL_INTERACTIVE=off` gives you the headless behavior back — the
environment variable overrides the file setting. `bash turnstile/doctor.sh` reports
the mode the running server actually launched with, and fails if it is `off`.

## Architecture

```
Browser Instance (Aicontrol)
\-- User Session (BrowserContext) - isolated cookies/storage
    |-- Tab Group (sessionKey: "conv1")
    |   |-- Tab (google.com)
    |   \-- Tab (github.com)
    \-- Tab Group (sessionKey: "conv2")
        \-- Tab (amazon.com)
```

Sessions auto-expire after 30 minutes of inactivity. The browser itself shuts down after 5 minutes with no active sessions, and relaunches on the next request.

When a session's tab limit is reached, the oldest/least-used tab is automatically recycled instead of returning an error -- so long-running agent sessions don't hit dead ends.

## Security Model

This section documents the security boundaries of aicontrol-browser for users and automated security reviewers.

### Code isolation

All `process.env` reads are centralized in `lib/config.js`. All `child_process` usage is in `lib/launcher.js` (server subprocess) and `plugins/youtube/youtube.js` (yt-dlp). The main `server.js` has route handlers but zero `process.env` reads and zero `child_process` imports. No single file combines environment/credential access with network sends.

### No embedded secrets

Zero credentials, private keys, API tokens, or signing keys ship in this package. All secrets are provided at runtime via environment variables (`AICONTROL_API_KEY`, `AICONTROL_ACCESS_KEY`) or are Cloudflare Worker environment secrets (telemetry endpoint GitHub App key).

### Cookie import is disabled by default

The cookie import endpoint (`POST /sessions/:userId/cookies`) is gated behind `AICONTROL_API_KEY`. If this env var is not set, the server rejects all cookie import requests with HTTP 403. Cookie files are read from a sandboxed directory (`~/.aicontrol/cookies/`) with path traversal protection -- attempts to escape the directory are blocked. Max 500 cookies per request, 5MB file size limit.

### Access control

`AICONTROL_ACCESS_KEY` provides global bearer token authentication for all routes (except `/health`). When set, every request must include `Authorization: Bearer <key>`. Recommended for any deployment beyond localhost.

### Binary download

The Aicontrol browser engine (~300MB) is downloaded at `npm install` time by [`aicontrol-js`](https://www.npmjs.com/package/aicontrol-js), an npm package maintained by the [Aicontrol project](https://aicontrol.com). It downloads from [official GitHub releases](https://github.com/nicedayzhu/aicontrol/releases) with integrity verification handled by `aicontrol-js`. No custom download URLs, no URL shorteners, no raw IP addresses.

### Telemetry

Anonymized crash/hang telemetry is **off by default and has no default endpoint**: this fork removed the hardcoded upstream Worker so a self-hosted box cannot report to a third party. The collector source is [in this repo](workers/crash-reporter/index.ts) and auditable; `GET /source` returns the deployed commit hash and sha256 so you can compare against the repo. To use it, set `AICONTROL_CRASH_REPORT_ENABLED=true` **and** `AICONTROL_CRASH_REPORT_URL` to your own collector. The reporter ([`lib/reporter.js` L28-290](lib/reporter.js#L28-L290)) applies paranoid anonymization: private domains are HMAC-hashed (not reversible), paths are stripped, tokens/IPs/emails are redacted. No page content, cookies, or user data is ever sent.

### Session persistence

The persistence plugin saves cookies and localStorage to `~/.aicontrol/profiles/<hashed-userId>/` so authenticated sessions survive browser restarts. UserIds are hashed for directory names. Disable via `aicontrol.config.json` by removing `persistence` from the plugins array.

### Network access

Outbound connections are made to: (1) URLs the agent navigates to (core functionality), (2) the telemetry endpoint — but only if you configure one, since this fork has no default. Inbound: the REST API on port 9377, bound to all interfaces by default or to `AICONTROL_BIND_HOST` when configured, optionally protected by `AICONTROL_ACCESS_KEY`. `turnstile/install.sh` binds it to `127.0.0.1`.

### Subprocess usage

Three subprocesses may be spawned: (1) the Aicontrol browser engine (core functionality, `lib/launcher.js`), (2) yt-dlp for YouTube transcript extraction (optional, `plugins/youtube/youtube.js`), (3) `xdotool` and the compiled solver binary, which the captchafix plugin execs to raise the browser window and click a challenge. All are isolated in dedicated files separate from route handlers.

## Testing

```bash
npm test                  # all tests
npm run test:plugins      # plugin tests
npm run test:e2e          # e2e tests only
npm run test:live         # live site tests (Google, macros)
npm run test:debug        # with server output

bash turnstile/doctor.sh  # is this host actually able to solve?
```

## Credits

- Derived from Camoufox, the upstream Firefox anti-detection browser (https://camoufox.com), and the upstream server this fork is built on.
- [OpenClaw](https://openclaw.ai) - Open-source AI agent framework
- [germondai/trawl](https://github.com/germondai/trawl) and [cfsolve](https://github.com/chris124567/cfsolve) - reference implementations for the solver. Neither is vendored; the solver here is original, MIT-licensed code.

## Crypto Scam Warning

Sketchy people are doing sketchy things with crypto tokens named "Aicontrol" now that this project is getting attention. **Aicontrol is not a crypto project and will never be one.** Any token, coin, or NFT using the Aicontrol name has nothing to do with us.

## License

MIT

## Performance, Low-RAM & Rust Optimizations

`aicontrol-browser` includes built-in size, memory, and latency optimizations:

- **Zero native SQLite/XML runtime dependencies:** `webgl_data.json` and `territoryInfo.json` are pre-exported, removing `better-sqlite3` (27 MB + `build-essential`/`python3` in Docker) and `xml2js`.
- **Instant OpenAPI startup:** `lib/openapi.js` serves the pre-generated `openapi.json` directly instead of scanning `server.js` with `swagger-jsdoc` on every boot (`swagger-jsdoc` is now dev-only).
- **Low-RAM Gecko profile (`AICONTROL_LOW_RAM=1`):** Enabled by default in Docker (`LOW_RAM_PREFS` in `lib/aicontrol-js/utils.js`) to cap `dom.ipc.processCount=2`, disable BFCache (`browser.sessionhistory.max_total_viewers=0`), and bound memory/image/media caches.
- **Linux-only slim mode:** Removes `fonts/macos` (569 MB) and `fonts/windows` (322 MB) with symlinks to `fonts/linux` (shrinking the browser bundle from ~1.2 GB to ~310 MB) and sets `MALLOC_ARENA_MAX=2` to reduce glibc multi-thread RSS.
- **Slim browser repackaging:** `scripts/repackage-binary.sh --slim --zstd` strips crashreporter/updater/pingsender binaries and unneeded Linux `.so` symbols, and optionally outputs `.tar.zst`.
- **Rust workspace (`rust/`):**
  - `rust/aicontrol-core`: zero-dependency Rust library for fast ARIA snapshot compaction, Netscape `cookies.txt` parsing, and Linux cgroup v2 memory/PSI monitoring.
  - `rust/aicontrol-mcp`: tiny static Rust stdio↔HTTP MCP bridge (`~400 KB`, `<5 ms` cold start, `~3 MB` RSS vs a second Node.js process). Build with `cd rust && cargo build --release`.

## Clean Setup & Deployment Guide

### 1. Local Setup (Node.js >= 22)
```bash
git clone https://github.com/gogibeta/aicontrol-browser.git
cd aicontrol-browser
npm ci
AICONTROL_LOW_RAM=1 npm start
```
The REST server listens on `http://127.0.0.1:9377` (`GET /health`, `GET /docs`, `GET /openapi.json`).

### 2. Docker Setup (Low-RAM Default)
```bash
docker build -t aicontrol-browser .
docker run -d --name aicontrol-browser -p 9377:9377 -e AICONTROL_LOW_RAM=1 aicontrol-browser
```

### 3. Build Lightweight Rust MCP Bridge (`aicontrol-mcp`)
Replaces spawning a second 50–80 MB Node.js MCP process with a **~363 KB** static binary (`<5 ms` startup, `~3 MB` RSS). Full parity: all 31 contract tools (upload, table_rows, mouse_wheel, drag, init_script, export_storage_state, import_local_storage, select, extract, import_cookies included) plus `health`; `aicontrol_` prefixed names also accepted. The Node REST server remains required: it owns Playwright/Juggler browser launch, page operations, captchafix and plugins — Rust replaces the MCP adapter, cookie parsing, snapshot compaction, cgroup metrics and solver, not the Playwright driver.
```bash
cd rust
cargo test
cargo build --release
# Binary output: rust/target/release/aicontrol-mcp
AICONTROL_BASE_URL=http://127.0.0.1:9377 ./target/release/aicontrol-mcp
```

### 4. Slim Browser Bundle Repackaging
Strip crashreporter, updater, pingsender, and unneeded Linux `.so` symbols (optionally emitting `.tar.zst`):
```bash
./scripts/repackage-binary.sh --slim --zstd --tarball dist/aicontrol-slim.tar.gz
```

### 5. Human-in-the-Loop Challenge Handoff (VNC)
When a website requires manual verification or login, enable `plugins/vnc` so you can take over the live desktop session, complete verification, and let the agent continue using the persisted profile (`plugins/persistence`).
