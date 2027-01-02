"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const {test} = require("node:test");
const {gunzipSync} = require("node:zlib");
const {connectBrowser} = require("./support/browser.cjs");

const baseUrl = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";
function posted(page, endpoint) {
  return page.waitForResponse(r =>
    new URL(r.url()).pathname === endpoint && r.request().method() === "POST");
}

async function confirm(page, endpoint) {
  const sent = posted(page, endpoint);
  await page.waitForFunction(() => {
    const button = document.querySelector("#confirm");
    if (!document.querySelector("#editor").open || !button || button.disabled) return false;
    button.click();
    return true;
  });
  const response = await sent;
  assert.equal(response.ok(), true, await response.text());
  await page.waitForFunction(() => !document.querySelector("#editor").open);
  return response.json();
}

async function clickInPage(page, selector) {
  await page.waitForFunction(selector => {
    const element = document.querySelector(selector);
    if (!element || element.disabled) return false;
    element.click();
    return true;
  }, selector);
}

async function clickButton(page, label) {
  await page.waitForFunction(label => {
    const button = [...document.querySelectorAll("#actions button")]
      .find(button => button.textContent.trim() === label);
    if (!button || button.disabled) return false;
    button.click();
    return true;
  }, label);
}

async function inputValue(page, selector) {
  const handle = await page.waitForFunction(selector => {
    const element = document.querySelector(selector);
    return element ? [element.value] : null;
  }, selector);
  return (await handle.jsonValue())[0];
}

async function disabled(page, selector) {
  const handle = await page.waitForFunction(selector => {
    const element = document.querySelector(selector);
    return element ? [element.disabled] : null;
  }, selector);
  return (await handle.jsonValue())[0];
}

function checkPrice(options, material, reed, ordinary) {
  assert.ok(options.includes("木で代用：" + material + "＋木1"));
  assert.equal(options.includes("通常：" + material + "＋葦" + reed), ordinary);
}

async function chooseTender(page, selector, mode) {
  const handle = await page.waitForFunction(({selector, mode}) => {
    const select = document.querySelector(selector);
    if (!select || !select.options.length) return null;
    if (mode !== null && ![...select.options].some(option => option.value === mode)) return null;
    const options = [...select.options].map(option => option.textContent);
    const values = [...select.options].map(option => option.value);
    if (mode !== null) {
      select.value = mode;
      select.dispatchEvent(new Event("change", {bubbles: true}));
    }
    return {options, values};
  }, {selector, mode});
  return handle.jsonValue();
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
  await page.waitForFunction(space => {
    const tile = document.querySelector('#actions button[data-space="' + space + '"]');
    if (tile) {
      tile.click();
      return true;
    }
    const next = [...document.querySelectorAll("#actionNav button")]
      .find(button => button.textContent.trim() === "次へ");
    if (!next || next.disabled) throw new Error(space + " is available");
    next.click();
    return false;
  }, space);
}

async function openDwellingPlanPlay(page) {
  await openWork(page, "meeting_place");
  await page.waitForFunction(card => {
    const select = document.querySelector("#minor");
    if (!select || ![...select.options].some(option => option.value === card)) return false;
    select.value = card;
    select.dispatchEvent(new Event("change", {bubbles: true}));
    return true;
  }, CARD);
}

async function preview(page, before) {
  const sent = posted(page, "/api/preview");
  await clickInPage(page, "#actionPreview");
  assert.deepEqual(await (await sent).json(), {legal: true});
  assert.deepEqual(await view(page), before);
}

const CARD = "D002";
// Nine R3/R4/R5/R6/R14 saves from legal 4p seed 2 deals using the real
// experimental B145. See the test setup in b145_brushwood_collector.rs.
// The catalog occurs twice per save. Keep it and the remaining JSON as
// strings so JavaScript never rounds the Rust RNG or log's 64-bit values.
const {catalog, games} = JSON.parse(gunzipSync(fs.readFileSync(
  path.join(__dirname, "fixtures", "b145-web-saves.json.gz"),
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
  await clickButton(page, "収穫の詳細を指定");
  return resolve(page, "/api/harvest");
}

test("B145: choose how to pay for each room or renovation", async t => {
  const browser = await connectBrowser();
  t.after(() => browser.close());
  const page = await browser.newPage({locale: "ja-JP", viewport: {width: 440, height: 780}});
  t.after(() => page.close());
  page.setDefaultTimeout(8000);
  const errors = [];
  page.on("pageerror", e => errors.push(String(e)));
  let booted = false;
  const run = async (name, id, fn) => t.test(name, async () => {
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

  for (const [saveId, sites, mode, expected] of [
    ["one", [1], ["wood"], [0, 1]],
    ["two", [1, 6], ["reed", "reed"], [2, 0]],
    ["two", [1, 6], ["reed", "wood"], [1, 2]],
    ["two", [1, 6], ["wood", "reed"], [1, 2]],
    ["two", [1, 6], ["wood", "wood"], [0, 4]],
  ]) {
    await run("増築 " + mode.join("/"), saveId, async (page, v, save0) => {
      const quote = v.detail_hints.farm_expansion.payment;
      assert.equal(quote.reed, 2);
      await openWork(page, "farm_expansion");
      if (saveId === "one") {
        await clickInPage(page, '#farmPicker [data-cell="1"]');
        assert.equal(await inputValue(page, "#roomTender1"), "");
        // Six wood and one reed are enough only with explicit substitution.
        const detail = {Build: {rooms: sites, stables: []}};
        assert.equal((await post(page, "/api/play", {space: "farm_expansion", detail})).ok(), false);
        assert.equal(await save(page), save0);
      } else {
        await page.waitForFunction(rooms => {
          const input = document.querySelector("#rooms");
          if (!input) return false;
          input.value = rooms;
          input.dispatchEvent(new Event("input", {bubbles: true}));
          input.dispatchEvent(new Event("change", {bubbles: true}));
          return true;
        }, sites.join(","));
      }
      for (const [k, id] of sites.entries()) {
        const choice = await chooseTender(page, "#roomTender" + id, mode[k]);
        checkPrice(choice.options, "木5", 2, quote.ordinary);
      }
      await preview(page, v);
      const next = await resolve(page);
      const actor = next.public.players[0];
      assert.deepEqual(tender(actor), expected);
      for (const id of sites) assert.equal(actor.farm[id].tile, "Room");
      await reloadGame(page, next);
    });
  }

  for (const [id, space] of [["house", "house_redevelopment"], ["farm", "farm_redevelopment"]]) {
    for (const mode of ["reed", "wood"]) {
      await run(space + " " + mode, id, async (page, v) => {
        const before = v.public.players[0];
        const quote = v.detail_hints[space].payment;
        assert.deepEqual([quote.material, quote.amount, quote.reed, quote.wood], ["clay", 2, 1, 1]);
        await openWork(page, space);
        assert.equal(await inputValue(page, "#renovationTender"), "reed");
        const choice = await chooseTender(page, "#renovationTender", mode);
        checkPrice(choice.options, "粘土2", 1, true);
        await preview(page, v);
        let next = await resolve(page);
        if (next.harvest) {
          await harvestStep(page);
          next = await harvestStep(page);
        }
        const actor = next.public.players[0];
        assert.equal(actor.house, "clay");
        assert.equal(actor.supply.clay, before.supply.clay - 2);
        assert.deepEqual(tender(actor), [
          before.supply.wood - Number(mode === "wood"),
          before.supply.reed - Number(mode === "reed"),
        ]);
        await reloadGame(page, next);
      });
    }
  }

  for (const [name, artist, last, pick] of [
    ["a149", true, false, "wood"],
    ["a149last", true, true, "mixed"],
    ["a149last", true, true, "decline"],
    ["d002", false, false, "wood"],
    ["d002last", false, true, "wood"],
    ["d002both", false, true, "wood"],
    ["d002both", false, true, "renovate"],
    ["d002both", false, true, "decline"],
  ]) {
    await run(name + " " + pick, name, async (page, v, save0) => {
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
        assert.equal(await disabled(page, "#saveGame"), true);
        assert.equal((await post(page, "/api/save", {})).ok(), false);
        return paused;
      }

      async function cancel() {
        const req = posted(page, "/api/decision");
        await clickInPage(page, "#cancelDwellingPlan");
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
          await clickButton(page, "塗装美術家：部屋を建てる");
          const choice = await chooseTender(page, "#artistTender", pick === "decline" ? null : "wood");
          checkPrice(choice.options, "木5", 1, ordinary);
          if (pick !== "decline") {
            await clickInPage(page, '[data-site="1"]');
            if (pick === "mixed") {
              await chooseTender(page, "#artistTender", "reed");
              await clickInPage(page, '[data-site="6"]');
            }
          }
        } else {
          await clickInPage(page, "#dwellingPlanDecision");
          const choice = await chooseTender(page, "#dwellingPlanChoice", pick);
          checkPrice(choice.options, "粘土2", 1, ordinary);
          if (!ordinary) assert.equal(choice.values.includes("renovate"), false);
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
    });
  }
});
