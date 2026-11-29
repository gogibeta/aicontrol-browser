#!/bin/bash
# Local development script for aicontrol-browser
# Usage: ./run.sh [-p port]
# Example: ./run.sh -p 3001

AICONTROL_PORT=3000
while getopts "p:" opt; do
  case $opt in
    p) AICONTROL_PORT="$OPTARG" ;;
    *) echo "Usage: $0 [-p port]"; exit 1 ;;
  esac
done
export AICONTROL_PORT

# Install deps if needed
if [ ! -d "node_modules" ]; then
    echo "Installing dependencies..."
    npm install
fi

# Check that the Aicontrol browser bundle is provided externally.
# This build never downloads a browser; set AICONTROL_EXECUTABLE to an
# Aicontrol bundle before starting the server.
if [ -z "$AICONTROL_EXECUTABLE" ] && [ -z "$AICONTROL_EXECUTABLE_PATH" ]; then
    echo "AICONTROL_EXECUTABLE is not set. Provide an Aicontrol browser bundle before starting the server."
fi

# Install nodemon globally if not available
if ! command -v nodemon &> /dev/null; then
    echo "Installing nodemon..."
    npm install -g nodemon
fi

echo "Starting aicontrol-browser on http://localhost:$AICONTROL_PORT (with auto-reload)"
echo "Logs: /tmp/aicontrol-browser.log"
nodemon --watch server.js --exec "node --max-old-space-size=128 server.js" 2>&1 | while IFS= read -r line; do
  echo "[$(date '+%Y-%m-%d %H:%M:%S')] $line"
done | tee -a /tmp/aicontrol-browser.log
