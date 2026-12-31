"use strict";
const assert = require("node:assert/strict");
const {test} = require("node:test");
const {connectBrowser} = require("./support/browser.cjs");
const {
  BASE, advanceUntil, apiFor, dealWithCards, finishHarvestApi, idleAction,
  openSpace, owner, playOccupationWithUi, reload, setupOccupation, state, uiPost,
} = require("./support/card-batch1.cjs");
const id = "D145";
const setup = "E2E_SETUP_D145";
const allowedMajors = ["joinery","pottery","basketry","well","clay_oven","stone_oven",
  "fireplace2","fireplace3","hearth4","hearth5"];
const url = route => new URL(route, BASE).href;
const actor = view => (view.harvest?.preview ?? view.public).players[0];

test("D145 Roof Examiner: real major improvement counts 0–4 and canonical replay", {
  timeout: 360000,
}, async t => {
  const chrome = process.env.AGRICOLA_CHROME_BIN;
  const browser = await connectBrowser({
    ...(chrome ? {executablePath: chrome} : {channel: "chrome"}), headless: true,
  });
  t.after(() => browser.close());
  const page = await browser.newPage({locale: "ja-JP", viewport: {width: 1280, height: 850}});
  const errors = [];
  page.on("pageerror", error => errors.push(error.message));
  await page.goto(BASE);
  await page.waitForFunction(() => !!state && !busy);
  const api = apiFor(page);
  // A dealt setup occupation supplies construction resources legally on play.
  // D145 itself is unchanged real registry data; no state mutation.
  const support = setupOccupation(setup, {wood: 20, clay: 20, stone: 20, reed: 20, food: 30});
  let view = (await dealWithCards(api, {
    players: 3, cardIds: [id, setup], overrides: {[setup]: support},
  })).view;

  async function reach(space) {
    view = await advanceUntil(api, view, v => !v.harvest && !v.decision &&
      v.legal.includes(space), v => idleAction(v));
  }

  async function load(raw) {
    const response = await page.request.post(url("/api/load"), {
      headers: {"content-type": "application/json"}, data: raw,
    });
    assert.ok(response.ok(), await response.text());
    view = await response.json();
    await reload(page);
    assert.deepEqual((await state(page)).public, view.public);
  }

  await reach("lessons");
  await reload(page);
  view = (await playOccupationWithUi(page, setup)).view;
  view = await finishHarvestApi(api, view);
  for (let count = 0; count <= 4; count++) {
    await reach("lessons");
    assert.equal(owner(view).improvements.length, count,
      "major count reached exclusively by committed legal purchases");
    assert.ok(!owner(view).played_cards.includes(id));
    const baseline = (await api("/api/save", {})).save_text;
    const prior = {...owner(view).supply};
    await reload(page);
    view = (await playOccupationWithUi(page, id)).view;
    assert.ok(actor(view).played_cards.includes(id));
    assert.equal(actor(view).supply.reed, prior.reed + (count === 0 ? 0 : count + 1));
    view = await finishHarvestApi(api, view);
    const raw = (await api("/api/save", {})).save_text;
    const saved = JSON.parse(raw);
    const settled = view.public;
    await load(raw);
    assert.deepEqual(view.public, settled);
    const again = JSON.parse((await api("/api/save", {})).save_text);
    assert.deepEqual(again.game.public, saved.game.public);
    assert.equal(again.game.log.integrity_hash, saved.game.log.integrity_hash);
    if (count === 4) break;

    // Fork the canonical history before playing D145. A genuinely additional
    // major is bought via browser, and pay (not upgrade) keeps the count exact.
    await load(baseline);
    assert.ok(view.hand.includes(id));
    await reach("major_improvement");
    let choice;
    for (const improvement of allowedMajors) {
      const response = await page.request.post(url("/api/preview"), {data: {
        kind: "work", space: "major_improvement",
        detail: {BuyWithMode: {improvement, instant_baking: [], mode: "Pay"}},
      }});
      if (response.ok() && (await response.json()).legal === true) {
        choice = improvement;
        break;
      }
    }
    assert.ok(choice, "a lawful paid major improvement is available");
    await reload(page);
    await openSpace(page, "major_improvement");
    await page.locator("#buyKind").selectOption("major");
    await page.locator("#buy").selectOption(choice);
    await page.locator("#mode").selectOption("Pay");
    const result = await uiPost(page, "/api/play", () => page.locator("#confirm").click());
    assert.equal(result.payload.space, "major_improvement");
    assert.equal(actor(result.view).improvements.length, count + 1);
    view = await finishHarvestApi(api, result.view);
  }
  assert.deepEqual(errors, []);
});
