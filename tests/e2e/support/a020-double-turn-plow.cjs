"use strict";

// Shared browser helpers for the A020 acceptance files. Each test file runs
// one slice of the card's cases so a single E2E worker does not hold them all.
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const {gunzipSync} = require("node:zlib");
const {connectBrowser} = require("./browser.cjs");

const url = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";
const old = JSON.parse(gunzipSync(fs.readFileSync(
  path.join(__dirname, "..", "fixtures", "a139-web-saves.json.gz"))));
const fixtures = JSON.parse(gunzipSync(fs.readFileSync(
  path.join(__dirname, "..", "fixtures", "a020-web-saves.json.gz"))));
const endpoint = (p) => new URL(p, url).href;
const waitPost = (page, p) => page.waitForResponse(r =>
  r.url() === endpoint(p) && r.request().method() === "POST");
const read = async page => (await page.request.get(endpoint("/api/state"))).json();

async function exportSave(page) {
  const r = await page.request.post(endpoint("/api/save"), {data: {}});
  assert.equal(r.ok(), true, await r.text());
  return (await r.json()).save_text;
}

async function load(page, name, isText = false) {
  await page.waitForFunction(() => state !== null && !busy);
  const sent = waitPost(page, "/api/load");
  const bytes = isText ? Buffer.from(name) : Buffer.from(fixtures[name]);
  await page.locator("#loadGame").setInputFiles({
    name: "fixture.json", mimeType: "application/json", buffer: bytes});
  const r = await sent;
  assert.ok(r.ok(), await r.text());
  await page.waitForFunction(() =>
    document.querySelector("#saveStatus").textContent.startsWith("読み込みました"));
  return r.json();
}

async function openCard(page, id = "A020", space = "meeting_place") {
  const tile = page.locator(`#actions button[data-space="${space}"]`);
  for (let count = 0; count < 8 && !await tile.isVisible(); ++count) {
    const next = page.locator("#actionNav").getByRole("button", {name: "次へ", exact: true});
    assert.ok(await next.isEnabled());
    await next.click();
  }
  await tile.click();
  if (space === "major_improvement") await page.locator("#buyKind").selectOption("minor");
  await page.locator("#minor").selectOption(id);
}

async function submit(page, endpointName, ok) {
  const sent = waitPost(page, endpointName);
  await page.locator("#confirm").click();
  const r = await sent;
  assert.equal(r.ok(), ok, await r.text());
  if (ok) await page.locator("#editor").waitFor({state: "hidden"});
  return r.json();
}

async function preview(page, legal) {
  const sent = waitPost(page, "/api/preview");
  await page.locator("#actionPreview").click();
  const r = await sent;
  assert.deepEqual(await r.json(), {legal});
}

function fields(p) {
  return p.farm.map((c, i) => [c.tile, i])
    .filter(([x]) => x && typeof x === "object" && Object.hasOwn(x, "Field"))
    .map(([, i]) => i);
}

function unchanged(a, b) {
  assert.deepEqual({p: a.public, h: a.hand, l: a.last_actions},
    {p: b.public, h: b.hand, l: b.last_actions});
}

async function choose(page, n) {
  if (!n) {
    await page.locator("#a020Decline").click();
    return;
  }
  await page.locator('#farmPicker [data-cell="14"]').click();
  if (n === 2) await page.locator('#farmPicker [data-cell="13"]').click();
  if (n === 2) assert.ok(await page.locator('#farmPicker [data-cell="12"]').isDisabled());
}

async function startSession() {
  const browser = await connectBrowser();
  const p = await browser.newPage();
  let booted = false;
  return {
    p,
    boot: async () => {
      if (!booted) {
        await p.goto(url);
        booted = true;
      }
    },
    close: async () => {
      await p.close();
      await browser.close();
    },
  };
}

const {track} = require("./e2e-helper-probe.cjs");

module.exports = {
  choose: track("a020.choose", choose),
  endpoint,
  exportSave,
  fields,
  fixtures,
  load: track("a020.load", load),
  old,
  openCard: track("a020.openCard", openCard),
  preview: track("a020.preview", preview),
  read,
  startSession,
  submit: track("a020.submit", submit),
  unchanged,
  waitPost,
};
