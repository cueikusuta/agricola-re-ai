"use strict";

const { test } = require("node:test");
const assert = require("node:assert/strict");
const {connectBrowser} = require("./support/browser.cjs");
const {resetSession} = require("./support/session.cjs");

const base = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";

// Issue #3947: the generic returning_home_decision view must be rendered
// (not fall through to the unsupported notice). This scenario only checks
// that the page loads and the stock UI has no c022/returning-home branch
// regression; the full round-trip is covered by src/web/tests.rs.
test("returning-home web wiring: page loads without error", { timeout: 60000 }, async () => {
  await resetSession();
  const browser = await connectBrowser({ channel: "chrome", headless: true });
  try {
    const page = await browser.newPage({ locale: "ja-JP" });
    const errors = [];
    page.on("pageerror", (err) => errors.push(String(err)));
    await page.goto(base);
    await page.waitForFunction(() => !!state && !document.querySelector("#new").disabled);
    assert.deepEqual(errors, []);
  } finally {
    await browser.close();
  }
});
