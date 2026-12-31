"use strict";

const {chromium} = require("playwright-core");

// Reuse the worker's shared Chromium process when the E2E runner provides
// one, instead of launching a new browser for every test file. Each caller
// still gets its own browser connection and context.
async function connectBrowser(options = {}) {
  const shared = process.env.AGRICOLA_BROWSER_WS;
  if (shared) return chromium.connect(shared);
  const chromeBin = process.env.AGRICOLA_CHROME_BIN;
  return chromium.launch({
    ...(chromeBin ? {executablePath: chromeBin} : {channel: "chrome"}),
    headless: true,
    ...options,
  });
}

module.exports = {connectBrowser};
