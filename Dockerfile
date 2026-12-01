# linked against GLIBC_2.38, so on bookworm it loads and then dies at runtime with
# "version `GLIBC_2.38' not found" the first time a tab is opened. amd64 is
# unaffected because that prebuild targets an older glibc.
FROM node:22-trixie-slim AS aicontrol-browser

# Pinned Aicontrol version for reproducible builds
# Update these when upgrading Aicontrol
ARG AICONTROL_VERSION=152.0.4
ARG AICONTROL_RELEASE=beta.30
ARG TARGETARCH
ARG YT_DLP_VERSION=2026.08.19
ARG YT_DLP_SHA256=1fa6733c37ea6fb51c99ad8fe785e7b7e5f3246c9b980230329d4fb72ed8d4d6

# Install dependencies for Aicontrol (Firefox-based)
RUN apt-get update && apt-get install -y --no-install-recommends \
    # Firefox dependencies
    libgtk-3-0 \
    libdbus-glib-1-2 \
    libxt6 \
    libasound2 \
    libx11-xcb1 \
    libxcomposite1 \
    libxcursor1 \
    libxdamage1 \
    libxfixes3 \
    libxi6 \
    libxrandr2 \
    libxrender1 \
    libxss1 \
    libxtst6 \
    # Mesa OpenGL/EGL for WebGL support (software rendering via llvmpipe)
    # Without these, Firefox cannot create WebGL contexts -- a major bot detection signal
    # libegl1 -- named libegl1-mesa on bookworm, dropped in trixie
    libegl1 \
    libgl1-mesa-dri \
    libgbm1 \
    # Xvfb virtual display -- runs Aicontrol as if on a real desktop (better anti-detection)
    xvfb \
    # Fonts
    fonts-liberation \
    fonts-noto-color-emoji \
    fontconfig \
    # Utils
    ca-certificates \
    curl \
    unzip \
    # yt-dlp runtime dependency
    python3-minimal \
    && rm -rf /var/lib/apt/lists/*

# Pre-bake Aicontrol browser binary into image (downloaded at build time).
#
# The browser is baked to a FIXED, non-home cache path. Two independent
# resolvers must agree on that path, so both env vars below are set:
#
#  1. XDG_CACHE_HOME -- used by our own code: lib/config.js aicontrolCacheDir()
#     and postinstall.js resolve `(XDG_CACHE_HOME || $HOME/.cache) + '/aicontrol'`,
#     so the build-time download/verify and the external-executable path land on
#     ${XDG_CACHE_HOME}/aicontrol.
#
#  2. AICONTROL_INSTALL_DIR -- used by the aicontrol-js library that actually
#     LAUNCHES the browser at runtime. That library IGNORES XDG_CACHE_HOME; left
#     to itself it resolves os.homedir()+'/.cache/aicontrol', which is exactly the
#     bug: under a non-root / arbitrary UID os.homedir() is no longer /root, the
#     baked binary isn't found, and it re-downloads 1.3 GB at runtime and fails.
#     aicontrol-js honors AICONTROL_INSTALL_DIR as an explicit override (intended
#     for baking into an image layer), so pinning it to the baked path makes the
#     browser discoverable regardless of home directory or UID.
ENV XDG_CACHE_HOME=/opt/aicontrol-cache
ENV AICONTROL_INSTALL_DIR=/opt/aicontrol-cache/aicontrol
ENV AICONTROL_EXECUTABLE=/opt/aicontrol-cache/aicontrol/aicontrol-bin

# Note: unzip returns exit code 1 for warnings (Unicode filenames), so we use || true and verify
# -f so a 404 fails here instead of writing "Not Found" into the .zip: without it the
# build dies three commands later on "unzip: cannot find zipfile directory", which
# points at the archive rather than at the URL that was actually wrong. Note the Linux
# BuildKit supplies TARGETARCH; map its names to Aicontrol release asset names.
COPY scripts/repackage-binary.sh /tmp/repackage-binary.sh
RUN case "${TARGETARCH}" in \
      amd64) AICONTROL_ARCH="x86_64" ;; \
      arm64) AICONTROL_ARCH="arm64" ;; \
      *) echo "Unsupported architecture: ${TARGETARCH}" >&2; exit 1 ;; \
    esac \
    && mkdir -p ${XDG_CACHE_HOME}/aicontrol \
    && if [ "${AICONTROL_ARCH}" = "x86_64" ]; then \
         curl -fSL -o /tmp/aicontrol.tar.gz "https://github.com/gogibeta/aicontrol-browser/releases/download/browser-v${AICONTROL_VERSION}-${AICONTROL_RELEASE}/aicontrol-${AICONTROL_VERSION}-${AICONTROL_RELEASE}-lin.x86_64.tar.gz" \
         && curl -fSL -o /tmp/aicontrol.tar.gz.sha256 "https://github.com/gogibeta/aicontrol-browser/releases/download/browser-v${AICONTROL_VERSION}-${AICONTROL_RELEASE}/aicontrol-${AICONTROL_VERSION}-${AICONTROL_RELEASE}-lin.x86_64.tar.gz.sha256" \
         && echo "$(awk '{print $1}' /tmp/aicontrol.tar.gz.sha256)  /tmp/aicontrol.tar.gz" | sha256sum -c - \
         && tar -xmzf /tmp/aicontrol.tar.gz -C ${XDG_CACHE_HOME}/aicontrol \
         && rm -f /tmp/aicontrol.tar.gz /tmp/aicontrol.tar.gz.sha256; \
       else \
         bash /tmp/repackage-binary.sh --version "${AICONTROL_VERSION}" --release "${AICONTROL_RELEASE}" --arch "${AICONTROL_ARCH}" --output-dir "${XDG_CACHE_HOME}/aicontrol"; \
       fi \
    && rm -f /tmp/repackage-binary.sh \
    && chmod -R a+rX ${XDG_CACHE_HOME} \
    && if [ -d ${XDG_CACHE_HOME}/aicontrol/fonts/linux ]; then \
         rm -rf ${XDG_CACHE_HOME}/aicontrol/fonts/macos ${XDG_CACHE_HOME}/aicontrol/fonts/windows \
         && ln -s linux ${XDG_CACHE_HOME}/aicontrol/fonts/macos \
         && ln -s linux ${XDG_CACHE_HOME}/aicontrol/fonts/windows; \
       fi \
    && if [ -d ${XDG_CACHE_HOME}/aicontrol/fontconfig/linux ]; then \
         rm -rf ${XDG_CACHE_HOME}/aicontrol/fontconfig/macos ${XDG_CACHE_HOME}/aicontrol/fontconfig/windows \
         && ln -s linux ${XDG_CACHE_HOME}/aicontrol/fontconfig/macos \
         && ln -s linux ${XDG_CACHE_HOME}/aicontrol/fontconfig/windows; \
       fi \
    && test -f ${XDG_CACHE_HOME}/aicontrol/aicontrol-bin && echo "Aicontrol installed successfully"

# yt-dlp is installed and verified by the enabled YouTube plugin hook below.

WORKDIR /app

COPY package.json package-lock.json postinstall.js ./
COPY scripts/ ./scripts/
RUN npm ci --omit=dev && npm cache clean --force

COPY server.js ./
COPY aicontrol.config.json ./
COPY lib/ ./lib/
# lib/cookies.js is a compatibility re-export from ../mcp/lib/cookies.mjs, so mcp/
# must ship even though the MCP server itself is not run here. Without it the
# persistence plugin dies at load with ERR_MODULE_NOT_FOUND, the server starts
# anyway, /health keeps reporting ok, and no profile is ever written -- i.e. the
# container silently loses the durable-profile feature it exists to provide.
COPY mcp/ ./mcp/
COPY plugins/ ./plugins/
COPY scripts/ ./scripts/

# Install default plugin dependencies (apt packages + post-install hooks)
RUN sh scripts/install-plugin-deps.sh

ENV NODE_ENV=production
ENV AICONTROL_PORT=9377
ENV AICONTROL_LOW_RAM=1
ENV MALLOC_ARENA_MAX=2

EXPOSE 9377

# ---- Non-root / arbitrary-UID runtime (OpenShift-compatible) ----
# By default the image runs as uid 1000 ("aicontrol") whose PRIMARY group is 0
# (root group). Every path the app reads or writes is group-0 owned and
# group-writable, so an ARBITRARY runtime UID also works as long as it runs with
# GID 0 -- which is exactly OpenShift's contract (unknown high UID, always GID 0).
#
# HOME is pinned to a real, group-0-writable directory. os.homedir() returns
# $HOME when set, so even an arbitrary UID with no /etc/passwd entry (which would
# otherwise make os.homedir() return '/') resolves to /home/aicontrol, and the
# writable runtime dirs (lib/config.js: $HOME/.aicontrol/{cookies,uploads,profiles,
# traces}) land somewhere writable. XDG_CACHE_HOME (set above) keeps the baked,
# read-only browser binary discoverable no matter the home dir.
ENV HOME=/home/aicontrol
# The node base image ships a "node" user at uid 1000; remove it so we can claim
# uid 1000 for the aicontrol runtime user (primary group 0).
RUN userdel -r node 2>/dev/null || true \
    && useradd -u 1000 -g 0 -m -d /home/aicontrol -s /usr/sbin/nologin aicontrol \
    && mkdir -p /home/aicontrol/.aicontrol/cookies \
               /home/aicontrol/.aicontrol/uploads \
               /home/aicontrol/.aicontrol/profiles \
               /home/aicontrol/.aicontrol/traces \
    && chgrp -R 0 /home/aicontrol /app \
    && chmod -R g=u /home/aicontrol /app

USER 1000

CMD ["sh", "-c", "node --max-old-space-size=${MAX_OLD_SPACE_SIZE:-128} server.js"]

# Optional: rebuild plugin deps after adding third-party plugins
# Usage: docker build --target with-plugins -t aicontrol-browser .
FROM aicontrol-browser AS with-plugins
# install-plugin-deps.sh installs apt packages and runs post-install hooks, which
# need root. The base stage ends as USER 1000, so switch back to root for the
# install, re-apply group-0 ownership/perms to any newly copied plugin files, then
# drop back to the non-root default so the final image still runs unprivileged.
USER root
COPY plugins/ ./plugins/
COPY aicontrol.config.json ./
COPY scripts/install-plugin-deps.sh /tmp/install-plugin-deps.sh
RUN /tmp/install-plugin-deps.sh && rm /tmp/install-plugin-deps.sh \
    && chgrp -R 0 /app && chmod -R g=u /app
USER 1000
