"use strict";

// Shared browser helpers for the B145 acceptance files. Each test file owns a
// slice of the card's cases so a single E2E worker does not have to run them
// all back to back.
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const {gunzipSync} = require("node:zlib");
const {connectBrowser} = require("./browser.cjs");

const baseUrl = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";

function posted(page, endpoint) {
  return page.waitForResponse(r =>
    new URL(r.url()).pathname === endpoint && r.request().method() === "POST");
}

async function confirm(page, endpoint) {
  const sent = posted(page, endpoint);
  await page.locator("#confirm").click();
  const response = await sent;
  assert.equal(response.ok(), true, await response.text());
  await page.locator("#editor").waitFor({state: "hidden"});
  return response.json();
}

async function load(page, save) {
  await page.waitForFunction(() => state !== null && !busy);
  const sent = posted(page, "/api/load");
  await page.locator("#loadGame").setInputFiles({
    name: "b145-test-save.json",
    mimeType: "application/json",
    buffer: Buffer.from(save),
  });
  const response = await sent;
  assert.equal(response.ok(), true, await response.text());
  await page.waitForFunction(() =>
    document.querySelector("#saveStatus").textContent.startsWith("読み込みました"));
  return response.json();
}

async function view(page) {
  const response = await page.request.get(new URL("/api/state", baseUrl).href);
  assert.equal(response.ok(), true);
  return response.json();
}

function post(page, pathname, data) {
  return page.request.post(new URL(pathname, baseUrl).href, {data});
}

async function save(page) {
  const response = await post(page, "/api/save", {});
  assert.equal(response.ok(), true, await response.text());
  return (await response.json()).save_text;
}

function committed(v) {
  return {board: v.public, hand: v.hand, history: v.last_actions};
}

async function openWork(page, space) {
  const tile = page.locator('#actions button[data-space="' + space + '"]');
  for (let i = 0; i < 8 && !await tile.isVisible(); ++i) {
    const next = page.locator("#actionNav").getByRole("button", {name: "次へ", exact: true});
    assert.equal(await next.isEnabled(), true, space + " is available");
    await next.click();
  }
  await tile.click();
}

async function openDwellingPlanPlay(page) {
  await openWork(page, "meeting_place");
  await page.locator("#minor").selectOption(CARD);
}

async function preview(page, before) {
  const sent = posted(page, "/api/preview");
  await page.locator("#actionPreview").click();
  assert.deepEqual(await (await sent).json(), {legal: true});
  assert.deepEqual(await view(page), before);
}

const CARD = "D002";
// Nine R3/R4/R5/R6/R14 saves from legal 4p seed 2 deals using the real
// experimental B145. See the test setup in b145_brushwood_collector.rs.
// The catalog occurs twice per save. Keep it and the remaining JSON as
// strings so JavaScript never rounds the Rust RNG or log's 64-bit values.
const {catalog, games} = JSON.parse(gunzipSync(fs.readFileSync(
  path.join(__dirname, "..", "fixtures", "b145-web-saves.json.gz"),
)));
const fixture = name => games[name].replaceAll('"@catalog@"', () => catalog);
const tender = player => [player.supply.wood, player.supply.reed];

async function resolve(page, endpoint = "/api/play") {
  const result = await confirm(page, endpoint);
  await page.waitForFunction(() => !busy);
  return result;
}

async function reloadGame(page, expected) {
  const saved = await save(page);
  assert.deepEqual(committed(await load(page, saved)), committed(expected));
  assert.equal(await save(page), saved);
}

async function harvestStep(page) {
  await page.getByRole("button", {name: "収穫の詳細を指定", exact: true}).click();
  return resolve(page, "/api/harvest");
}

async function checkPrice(select, material, reed, ordinary) {
  const options = await select.locator("option").allTextContents();
  assert.ok(options.includes("木で代用：" + material + "＋木1"));
  assert.equal(options.includes("通常：" + material + "＋葦" + reed), ordinary);
}

// The A149 traveling artist and the D002 dwelling plan both pause the play with
// a payment decision; the same steps cover both cards.
async function planCase(page, v, save0, {artist, last, pick}) {
  const before = v.public.players[0];
  async function stage() {
    if (artist) await openWork(page, "traveling_players");
    else await openDwellingPlanPlay(page);
    await preview(page, v);
    const paused = await resolve(page);
    assert.deepEqual(committed(paused), committed(v));
    assert.ok(paused.decision.decision_id > 0);
    assert.equal(paused.decision.payment.wood, 1);
    assert.equal(paused.decision.payment.reed, 1);
    assert.equal(await page.locator("#saveGame").isDisabled(), true);
    assert.equal((await post(page, "/api/save", {})).ok(), false);
    return paused;
  }

  async function cancel() {
    const req = posted(page, "/api/decision");
    await page.locator("#cancelDwellingPlan").click();
    assert.equal((await req).ok(), true);
    await page.waitForFunction(() => state?.decision === null && !busy);
    assert.deepEqual(await view(page), v);
    assert.equal(await save(page), save0);
  }

  const oldId = (await stage()).decision.decision_id;
  await cancel();
  const chosen = await stage();
  const id = chosen.decision.decision_id;
  const ordinary = chosen.decision.payment.ordinary;
  assert.notEqual(id, oldId);
  async function invalid(decisionId, input) {
    const res = await post(page, "/api/decision", {decision_id: decisionId, ...input});
    assert.equal(res.ok(), false);
    assert.deepEqual(await view(page), chosen);
  }
  await invalid(oldId, {cancel: true});
  await invalid(oldId, artist ? {sites: []} : {confirmed: false});
  await invalid(id, artist ? {sites: [1], wood_sites: [1, 1]} : {confirmed: false, with_wood: true});
  await invalid(id, artist ? {sites: [1], wood_sites: [6]} : {confirmed: null});
  if (!ordinary) await invalid(id, artist ? {sites: [1]} : {confirmed: true});

  async function select() {
    if (artist) {
      await page.getByRole("button", {name: "塗装美術家：部屋を建てる", exact: true}).click();
      const field = page.locator("#artistTender");
      await checkPrice(field, "木5", 1, ordinary);
      if (pick !== "decline") {
        await field.selectOption("wood");
        await page.locator('[data-site="1"]').click();
        if (pick === "mixed") {
          await field.selectOption("reed");
          await page.locator('[data-site="6"]').click();
        }
      }
    } else {
      await page.locator("#dwellingPlanDecision").click();
      const field = page.locator("#dwellingPlanChoice");
      await checkPrice(field, "粘土2", 1, ordinary);
      if (!ordinary) assert.equal(await field.locator('option[value="renovate"]').count(), 0);
      await field.selectOption(pick);
    }
    return resolve(page, "/api/decision");
  }

  function check(actor) {
    if (artist) {
      assert.equal(actor.farm[1].tile, pick === "decline" ? "Empty" : "Room");
      assert.deepEqual(tender(actor), pick === "decline" ? tender(before) : pick === "mixed" ? [1, 2] : [0, 0]);
      if (pick === "mixed") assert.equal(actor.farm[6].tile, "Room");
    } else {
      assert.equal(actor.house, pick === "decline" ? "wood" : "clay");
      assert.deepEqual(tender(actor), [
        before.supply.wood - Number(pick === "wood"),
        before.supply.reed - Number(pick === "renovate"),
      ]);
      assert.equal(actor.supply.clay, before.supply.clay - (pick === "decline" ? 0 : 2));
    }
  }

  let next = await select();
  if (last) {
    assert.equal(next.harvest.phase, "feeding");
    check(next.harvest.preview.players[0]);
    assert.deepEqual(committed(next), committed(v));
    // Cancel once during feeding or breeding, then complete the same turn.
    if (pick === "decline") await harvestStep(page);
    await cancel();
    await stage();
    await select();
    next = await harvestStep(page);
    assert.equal(next.harvest.phase, "breeding");
    assert.deepEqual(committed(next), committed(v));
    check(next.harvest.preview.players[0]);
    next = await harvestStep(page);
    assert.equal(next.public.round, 5);
  }
  check(next.public.players[0]);
  assert.equal(next.decision, null);
  assert.equal(next.harvest, null);
  await reloadGame(page, next);
}

async function startSession(t) {
  const browser = await connectBrowser();
  t.after(() => browser.close());
  const page = await browser.newPage({locale: "ja-JP", viewport: {width: 440, height: 780}});
  t.after(() => page.close());
  page.setDefaultTimeout(8000);
  const errors = [];
  page.on("pageerror", e => errors.push(String(e)));
  let booted = false;
  return (name, id, fn) => t.test(name, async () => {
    errors.length = 0;
    if (!booted) {
      await page.goto(baseUrl);
      booted = true;
    }
    const state = await load(page, fixture(id));
    assert.ok(state.public.players[0].played_cards.includes("B145"));
    await fn(page, state, await save(page));
    assert.deepEqual(errors, []);
  });
}

module.exports = {
  CARD,
  checkPrice,
  committed,
  fixture,
  harvestStep,
  load,
  openDwellingPlanPlay,
  openWork,
  planCase,
  post,
  posted,
  preview,
  reloadGame,
  resolve,
  save,
  startSession,
  tender,
  view,
};
