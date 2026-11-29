import os from 'node:os';
import { join } from 'node:path';

/**
 * Load only the environment settings the standalone MCP adapter requires.
 * This module intentionally does not import the core server configuration so
 * @askjo/aicontrol-browser-mcp can run without the core package installed.
 */
export function loadMcpConfig() {
  return {
    port: parseInt(process.env.AICONTROL_PORT || process.env.PORT || '9377', 10),
    apiKey: process.env.AICONTROL_API_KEY || '',
    accessKey: (process.env.AICONTROL_ACCESS_KEY || '').trim(),
    cookiesDir: process.env.AICONTROL_COOKIES_DIR || join(os.homedir(), '.aicontrol', 'cookies'),
    allowedUserIds: (process.env.AICONTROL_MCP_USER_IDS || '').split(',').map((s) => s.trim()).filter(Boolean),
  };
}
