"use strict";
const fs = require("node:fs");

// CI uploads no artifacts (tests/test_pre_pr_gate.py), so reference screenshots
// written on the success path never leave the runner. Keep them for local runs
// and for an explicit E2E_SCREENSHOTS=1 request; failure captures stay direct.
const referenceScreenshotsEnabled = process.env.E2E_SCREENSHOTS === "1" || !process.env.CI;

async function captureReferenceScreenshot(page, name, options = {}) {
  if (!referenceScreenshotsEnabled) return;
  fs.mkdirSync("artifacts", { recursive: true });
  await page.screenshot({ path: "artifacts/" + name, ...options });
}

module.exports = { captureReferenceScreenshot, referenceScreenshotsEnabled };
