"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const {gunzipSync} = require("node:zlib");
const {test} = require("node:test");
const {chromium} = require("playwright-core");

const origin = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";
const fixtures = JSON.parse(gunzipSync(fs.readFileSync(path.join(__dirname,"fixtures/e017-web-saves.json.gz"))));
const endpoint = route => new URL(route, origin).href;
const post = (page, route) => page.waitForResponse(r => r.url() === endpoint(route) && r.request().method() === "POST");
const fields = p => p.farm.flatMap((c,i) => c.tile?.Field ? [i] : []);
const frozen = v => ({public:v.public, hand:v.hand, history:v.last_actions});

async function send(page, route, data) {
  return page.request.post(endpoint(route), {data});
}

async function load(page, bytes) {
  await page.waitForFunction(() => state !== null && !busy);
  const loading = post(page, "/api/load");
  await page.locator("#loadGame").setInputFiles({name:"fixture.json",mimeType:"application/json",buffer:Buffer.from(bytes)});
  const r = await loading;
  assert.ok(r.ok(),await r.text());
  await page.waitForFunction(() => !busy);
  return r.json();
}

async function save(page) {
  const r = await send(page, "/api/save", {});
  assert.ok(r.ok(), await r.text());
  return (await r.json()).save_text;
}

async function submit(page, route) {
  const reply = post(page, route);
  await page.locator("#confirm").click();
  const r = await reply;
  assert.ok(r.ok(), await r.text());
  await page.locator("#editor").waitFor({state:"hidden"});
  return r.json();
}

async function workEditor(page, cultivation) {
  const space = cultivation ? "cultivation" : "farmland";
  const button = page.locator(`#actions button[data-space="${space}"]`);
  for (let i = 0; i < 8 && !await button.isVisible(); i++) {
    await page.locator("#actionNav").getByRole("button", {name: "次へ", exact: true}).click();
  }
  await button.click();
  await page.locator(cultivation ? "#plow" : "#cell").fill("14");
}

test("E017: choose one or two ordered fields; sow each with one fewer good", async t => {
  const chromeBin = process.env.AGRICOLA_CHROME_BIN;
  const browser = await chromium.launch({
    ...(chromeBin ? {executablePath: chromeBin} : {channel: "chrome"}), headless: true,
  });
  t.after(() => browser.close());
  for (const [kind, two] of [
    ["farmland", true], ["farmland", false], ["harvest", true], ["cultivation", true],
  ]) await t.test(`${kind} two=${two}`, async () => {
    const page = await browser.newPage();
    try {
      await page.goto(origin);
      const initial = await load(page, fixtures[kind]), bytes = await save(page);
      const cultivate = kind === "cultivation";
      await workEditor(page, cultivate);
      const extra = page.locator("#skimmerSecond");
      assert.ok(await extra.isVisible());
      assert.deepEqual(await extra.inputValue(), "");
      assert.equal(await extra.locator('option[value="14"]').count(), 0);
      assert.equal(await extra.locator('option[value="7"]').count(), 0);
      assert.equal(await extra.locator('option[value="13"]').count(), 1);
      await page.locator("#cancel").click();
      assert.equal(await save(page), bytes);
      const forbidden = await send(page, "/api/play", cultivate
        ? {space: "cultivation", detail: {CultivateTwo: {cells:[14,7], plantings:[]}}}
        : {space: "farmland", detail: {PlowTwo: {cells:[14,14]}}});
      assert.equal(forbidden.ok(), false);
      assert.equal(await save(page), bytes);
      await workEditor(page, cultivate);
      if (two) await extra.selectOption("13");
      if (cultivate) await page.locator("#plants").fill("14:小麦,13:小麦");
      let done = await submit(page, "/api/play");
      const expected = two ? [13,14] : [14];
      if (kind === "harvest") {
        for (const phase of ["feeding","breeding"]) {
          assert.equal(done.harvest.phase, phase);
          assert.deepEqual(frozen(done), frozen(initial));
          assert.deepEqual(fields(done.harvest.preview.players[0]), expected);
          await page.getByRole("button", {name: "収穫の詳細を指定", exact: true}).click();
          done = await submit(page, "/api/harvest");
        }
      }
      assert.equal(done.decision, null);
      assert.deepEqual(fields(done.public.players[0]), expected);
      if (cultivate) {
        for (const cell of [13,14]) {
          assert.deepEqual(done.public.players[0].farm[cell].tile.Field, {crop:"grain",remaining:2});
        }
      }
      const after = await save(page);
      assert.deepEqual(frozen(await load(page, after)), frozen(done));
      assert.equal(await save(page), after);
    } finally {
      await page.close();
    }
  });
  await t.test("not active while E017 is in hand", async () => {
    const page = await browser.newPage();
    try {
      await page.goto(origin);
      await load(page, fixtures.inactive);
      const saved=await save(page);
      await workEditor(page, false);
      assert.equal(await page.locator("#skimmerSecond").count(), 0);
      const illegal = await send(page, "/api/play", {space:"farmland", detail:{PlowTwo:{cells:[14,13]}}});
      assert.equal(illegal.ok(), false);
      await page.locator("#cancel").click();
      assert.equal(await save(page), saved);
    } finally {
      await page.close();
    }
  });
});
