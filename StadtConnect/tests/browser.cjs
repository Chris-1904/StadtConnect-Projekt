const { accessSync, constants } = require('node:fs');
const path = require('node:path');
const { chromium } = require('playwright');

function findSystemChromium() {
  if (process.platform !== 'linux') return undefined;

  const directories = (process.env.PATH || '').split(path.delimiter).filter(Boolean);
  for (const directory of directories) {
    for (const name of ['chromium', 'chromium-browser']) {
      const executable = path.resolve(directory, name);
      try {
        accessSync(executable, constants.X_OK);
        return executable;
      } catch (error) {
        if (!['ENOENT', 'EACCES', 'ENOTDIR'].includes(error.code)) throw error;
      }
    }
  }
  return undefined;
}

async function launchBrowser(options = {}) {
  const executablePath = process.env.STADTCONNECT_CHROME || findSystemChromium();
  const browser = await chromium.launch({ executablePath, headless: true, ...options });
  console.log(`Chromium ${browser.version()} (${executablePath || 'von Playwright verwaltet'})`);
  return browser;
}

module.exports = { launchBrowser };
