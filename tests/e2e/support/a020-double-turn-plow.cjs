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
  const t0 = Date.now();
  await page.waitForFunction(() => state !== null && !busy);
  const t1 = Date.now();
  const sent = waitPost(page, "/api/load");
  const bytes = isText ? Buffer.from(name) : Buffer.from(fixtures[name]);
  await page.locator("#loadGame").setInputFiles({
    name: "fixture.json", mimeType: "application/json", buffer: bytes});
  const t2 = Date.now();
  const r = await sent;
  const t3 = Date.now();
  assert.ok(r.ok(), await r.text());
  const body = await r.json();
  await page.waitForFunction(() =>
    document.querySelector("#saveStatus").textContent.startsWith("読み込みました"));
  const t4 = Date.now();
  const probe = await (await page.request.get(endpoint("/api/load_probe"))).text();
  console.log(`::notice::E2E_LOAD_PROBE wait=${t1 - t0} upload=${t2 - t1} post=${t3 - t2} render=${t4 - t3} bytes=${bytes.length} srv=${probe}`);
  return body;
}

async function openCard(page, id = "A020", space = "meeting_place") {
  const opened = await page.evaluate(({cardId, targetSpace}) => {
    const visible = element => {
      const rect = element.getBoundingClientRect();
      return rect.width > 0 && rect.height > 0 && getComputedStyle(element).visibility !== "hidden";
    };
    let tile = null;
    for (let step = 0; step < 8; step++) {
      const candidate = document.querySelector(`#actions button[data-space="${targetSpace}"]`);
      if (candidate && visible(candidate)) { tile = candidate; break; }
      const next = [...document.querySelectorAll("#actionNav button")]
        .find(button => button.textContent.trim() === "次へ");
      if (!next || next.disabled) break;
      next.click();
    }
    if (!tile) return false;
    tile.click();
    if (targetSpace === "major_improvement") {
      const kind = document.querySelector("#buyKind");
      if (kind) {
        kind.value = "minor";
        kind.dispatchEvent(new Event("input", {bubbles: true}));
        kind.dispatchEvent(new Event("change", {bubbles: true}));
      }
    }
    const minor = document.querySelector("#minor");
    if (!minor) return false;
    minor.value = cardId;
    minor.dispatchEvent(new Event("input", {bubbles: true}));
    minor.dispatchEvent(new Event("change", {bubbles: true}));
    return minor.value === cardId;
  }, {cardId: id, targetSpace: space});
  assert.ok(opened, `${id} should be offered`);
}

async function submit(page, endpointName, ok) {
  const sent = waitPost(page, endpointName);
  const closed = await page.evaluate(waitClosed => {
    const editor = document.querySelector("#editor");
    document.querySelector("#confirm").click();
    if (!waitClosed) return true;
    return new Promise(resolve => {
      const started = performance.now();
      const tick = () => {
        if (!editor.open) return resolve(true);
        if (performance.now() - started > 12000) return resolve(false);
        setTimeout(tick, 5);
      };
      tick();
    });
  }, ok);
  const r = await sent;
  assert.equal(r.ok(), ok, await r.text());
  if (ok) assert.equal(closed, true, "the editor should close after a confirmed action");
  return r.json();
}

async function preview(page, legal) {
  const sent = waitPost(page, "/api/preview");
  const clicked = await page.evaluate(() => {
    const button = document.querySelector("#actionPreview");
    if (!button || button.hidden || button.disabled) return false;
    button.click();
    return true;
  });
  assert.ok(clicked, "the action preview should be offered");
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
  const picked = await page.evaluate(count => {
    if (!count) {
      const decline = document.querySelector("#a020Decline");
      if (!decline) return null;
      decline.click();
      return {thirdDisabled: null};
    }
    const first = document.querySelector('#farmPicker [data-cell="14"]');
    if (!first) return null;
    first.click();
    if (count === 2) {
      const second = document.querySelector('#farmPicker [data-cell="13"]');
      if (!second) return null;
      second.click();
    }
    const third = document.querySelector('#farmPicker [data-cell="12"]');
    return {thirdDisabled: third ? third.disabled : null};
  }, n);
  assert.ok(picked, "the A020 plow choices should be offered");
  if (n === 2) assert.equal(picked.thirdDisabled, true);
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

module.exports = {
  choose,
  endpoint,
  exportSave,
  fields,
  fixtures,
  load,
  old,
  openCard,
  preview,
  read,
  startSession,
  submit,
  unchanged,
  waitPost,
};
