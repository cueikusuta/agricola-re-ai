"use strict";

const assert = require("node:assert/strict");
const {after, test} = require("node:test");
const {connectBrowser} = require("./support/browser.cjs");

const base = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";
const chrome = process.env.AGRICOLA_CHROME_BIN;

const feed = {
  priorities: ["stored_food", "joinery", "pottery", "basketry", "vegetables", "grain", "sheep", "boar", "cattle"],
  preserve_pairs_first: false,
};

let sharedPage = null;
async function withPage() {
  if (!sharedPage) {
    const browser = await connectBrowser({
      ...(chrome ? {executablePath: chrome} : {channel: "chrome"}), headless: true,
    });
    const page = await browser.newPage({locale: "ja-JP", viewport: {width: 1280, height: 850}});
    page.setDefaultTimeout(12000);
    sharedPage = {browser, page};
  }
  return sharedPage.page;
}

after(async () => {
  if (!sharedPage) return;
  const {browser, page} = sharedPage;
  sharedPage = null;
  cachedDefinitions = null;
  await page.close().catch(() => {});
  await browser.close().catch(() => {});
});

async function api(page, path, data) {
  const response = await page.request.post(new URL(path, base).href, {data: data ?? {}});
  const text = await response.text();
  assert.equal(response.ok(), true, path + ": " + text);
  return JSON.parse(text);
}

let cachedDefinitions = null;
async function implementedDefinitions(page) {
  if (!cachedDefinitions) {
    const view = await api(page, "/api/new", {players: 2, seed: 42, budget: 1, preset: "implemented"});
    cachedDefinitions = new Map(view.card_definitions.map(card => [card.id, card]));
  }
  return cachedDefinitions;
}

const filler = (kind, i) => ({id: "F_" + kind + "_" + i, kind, cost: [], points: 0, effects: []});

function cardSet(definitions) {
  return {definitions: [
    ...definitions,
    ...Array.from({length: 14}, (_, i) => filler("occupation", i)),
    ...Array.from({length: 14}, (_, i) => filler("minor_improvement", i)),
  ]};
}

async function deal(page, definitions, needed) {
  for (let seed = 1; seed <= 20; seed++) {
    const view = await api(page, "/api/new", {players: 2, seed, budget: 1, card_set: cardSet(definitions)});
    if (needed.every(id => view.hand.includes(id))) return {view, seed};
  }
  throw new Error("no seed dealt " + needed.join(", "));
}

async function loadUi(page) {
  await page.goto(base);
  await page.waitForFunction(() => !!state && !busy);
}

async function openSpace(page, space) {
  const tile = page.locator('#actions button[data-space="' + space + '"]');
  for (let i = 0; i < 12 && !await tile.isVisible(); i++) {
    const next = page.locator("#actionNav").getByRole("button", {name: "次へ", exact: true});
    await next.click();
  }
  assert.equal(await tile.isVisible(), true, space + " should be offered");
  await tile.click();
}

async function confirm(page, endpoint, timeout) {
  const sent = page.waitForResponse(r =>
    new URL(r.url()).pathname === endpoint && r.request().method() === "POST",
    timeout ? {timeout} : undefined);
  await page.locator("#confirm").click();
  const response = await sent;
  const text = await response.text();
  return {ok: response.ok(), status: response.status(), text, view: response.ok() ? JSON.parse(text) : null};
}

async function finishHarvest(page, view) {
  while (view.harvest) {
    view = await api(page, "/api/harvest", view.harvest.phase === "feeding"
      ? {feeding: feed} : {breeding: {births: []}});
  }
  return view;
}

async function play(page, view, space, detail) {
  view = await api(page, "/api/play", {space, detail: detail ?? "None"});
  return finishHarvest(page, view);
}

function simplified(def) {
  const card = {...def, cost: []};
  card.effects = (card.effects || []).filter(effect => !effect.Prerequisite);
  return card;
}

test("B014: round 12 stone-house reservation offers the free room from the Web", {
  timeout: 120000,
  todo: "B014 のラウンド12部屋建設は live_web_round_space_entry 未登録で、石の家でもラウンド12に無料部屋の選択が Web に表示されない（保留は既定辞退で消費される）",
}, async t => {
  const page = await withPage();
  const defs = await implementedDefinitions(page);
  const setup = {
    id: "S_ALL", kind: "occupation", cost: [], points: 0,
    effects: [
      {OnPlayGain: {good: "wood", amount: 5}},
      {OnPlayGain: {good: "clay", amount: 5}},
      {OnPlayGain: {good: "reed", amount: 5}},
      {OnPlayGain: {good: "stone", amount: 6}},
      {OnPlayGain: {good: "food", amount: 30}},
    ],
  };
  const b014 = simplified(defs.get("B014"));
  const cards = [b014, setup];
  let {view} = await deal(page, cards, ["B014"]);
  let played = false;
  for (let guard = 0; guard < 600 && view.public.round < 12; guard++) {
    view = await finishHarvest(page, view);
    assert.equal(view.decision, null, "B014 must not open a decision before round 12");
    const player = view.public.players[0];
    const has = space => view.legal.includes(space);
    const setupCard = view.hand.find(id => id === "S_ALL");
    let space = null;
    let detail = "None";
    if (!played && has("meeting_place")) {
      space = "meeting_place"; detail = {PlayMinor: {card_id: "B014"}}; played = true;
    } else if (setupCard && has("lessons")) {
      space = "lessons"; detail = {PlayOccupation: {card_id: setupCard}};
    } else if (player.house === "wood" && player.supply.clay >= 2 && player.supply.reed >= 1 && has("house_redevelopment")) {
      space = "house_redevelopment";
      detail = {RenovateDetailed: {bonus_improvement: null, instant_baking: [], purchase_mode: "Auto", pastures: [], occupancy: null}};
    } else if (player.house === "clay" && player.supply.stone >= 2 && player.supply.reed >= 1 && has("house_redevelopment")) {
      space = "house_redevelopment";
      detail = {RenovateDetailed: {bonus_improvement: null, instant_baking: [], purchase_mode: "Auto", pastures: [], occupancy: null}};
    } else {
      const pref = ["forest", "clay_pit", "reed_bank", "fishing", "grain_seeds", "farmland", "day_laborer",
        "meeting_place", "lessons", "major_improvement", "family_growth_with_room", "sheep_market",
        "western_quarry", "eastern_quarry"];
      space = pref.find(has) || view.legal[0];
    }
    view = await play(page, view, space, detail);
  }
  assert.equal(view.public.round, 12);
  assert.equal(view.public.players[0].house, "stone", "stone house is ready for the B014 trigger");
  assert.ok(view.public.players[0].played_cards.includes("B014"));
  await loadUi(page);
  const decision = await page.evaluate(() => state.decision);
  assert.ok(decision, "B014 must show the round 12 free-room choice in the Web UI");
});

test("B015: after Forest the Web offers the gained-wood pasture build", {
  timeout: 120000,
  todo: "B015 の AfterWorkerSpaceBuildPastureFromGainedWood は Web ビューがなく、森林で得た木材での1牧場建設の選択が表示されない（保留が既定辞退される）",
}, async t => {
  const page = await withPage();
  const defs = await implementedDefinitions(page);
  const b015 = simplified(defs.get("B015"));
  let {view} = await deal(page, [b015], ["B015"]);
  view = await play(page, view, "meeting_place", {PlayMinor: {card_id: "B015"}});
  view = await play(page, view, "day_laborer");
  assert.ok(view.public.players[0].played_cards.includes("B015"));
  await loadUi(page);
  await openSpace(page, "forest");
  const result = await confirm(page, "/api/play");
  assert.equal(result.ok, true, result.text);
  assert.ok(result.view.decision, "B015 must offer the gained-wood pasture decision after Forest");
});

test("B017: after Forest the Web offers pay 2 wood to plow 1 field", {
  timeout: 120000,
  todo: "B017 の AfterWorkerSpendPlowField は after_worker_optional の Web ビューがなく、木材2を払って1畑を耕す任意選択が表示されない",
}, async t => {
  const page = await withPage();
  const defs = await implementedDefinitions(page);
  const b017 = simplified(defs.get("B017"));
  let {view} = await deal(page, [b017], ["B017"]);
  view = await play(page, view, "meeting_place", {PlayMinor: {card_id: "B017"}});
  view = await play(page, view, "day_laborer");
  assert.ok(view.public.players[0].played_cards.includes("B017"));
  await loadUi(page);
  await openSpace(page, "forest");
  const result = await confirm(page, "/api/play");
  assert.equal(result.ok, true, result.text);
  assert.ok(result.view.decision, "B017 must offer the optional spend-plow decision after Forest");
});

test("B028: after Forest the Web offers returning 2 wood to play an occupation free", {
  timeout: 120000,
}, async t => {
  const page = await withPage();
  const defs = await implementedDefinitions(page);
  const b028 = simplified(defs.get("B028"));
  let {view} = await deal(page, [b028], ["B028"]);
  view = await play(page, view, "meeting_place", {PlayMinor: {card_id: "B028"}});
  view = await play(page, view, "forest");
  assert.equal(view.decision?.type, "after_worker_occupation", "server opens the B028 decision");
  const before = view.public.players[0];
  await loadUi(page);
  assert.match(await page.locator("#notice").textContent(), /B028/);
  const sent = page.waitForResponse(r =>
    new URL(r.url()).pathname === "/api/decision" && r.request().method() === "POST");
  await page.locator("#actions button").first().click();
  const response = await sent;
  assert.equal(response.ok(), true, await response.text());
  await page.waitForFunction(() => !busy);
  const after = await page.evaluate(() => state.public.players[0]);
  assert.equal(after.supply.wood, before.supply.wood - 2);
  assert.ok(after.played_cards.length > before.played_cards.length, "an occupation is played free");
});

test("B041: playing from the Web offers the alternating first-good choice", {
  timeout: 120000,
  todo: "B041 の PlayMinor は選択必須で 400 になり、Web は PlayMinorChoice を送らないため OnPlayPlaceAlternatingPayloads の選択が表示されず配置も実体化されない",
}, async t => {
  const page = await withPage();
  const defs = await implementedDefinitions(page);
  const b041 = simplified(defs.get("B041"));
  await deal(page, [b041], ["B041"]);
  await loadUi(page);
  await openSpace(page, "meeting_place");
  await page.locator("#minor").selectOption("B041");
  // The known todo failure is that the Web sends no /api/play request at all;
  // wait just long enough to notice a real response instead of the 12s default.
  const result = await confirm(page, "/api/play", 2000);
  assert.equal(result.ok, true, "B041 should let the player choose wood-first or boar-first: " + result.text);
});

test("B060: after Fishing the Web offers paying 1 grain for six round foods", {
  timeout: 120000,
  todo: "B060 の AfterWorkerPayToScheduleFood は after_worker_optional の Web ビューがなく、漁で穀物1を払って6ラウンド先まで食料を置く任意選択が表示されない",
}, async t => {
  const page = await withPage();
  const defs = await implementedDefinitions(page);
  const b060 = simplified(defs.get("B060"));
  const grainSetup = {
    id: "SETUP_GRAIN", kind: "occupation", cost: [], points: 0,
    effects: [{OnPlayGain: {good: "grain", amount: 2}}],
  };
  let {view} = await deal(page, [b060, grainSetup], ["B060", "SETUP_GRAIN"]);
  view = await play(page, view, "lessons", {PlayOccupation: {card_id: "SETUP_GRAIN"}});
  view = await play(page, view, "meeting_place", {PlayMinor: {card_id: "B060"}});
  assert.ok(view.public.players[0].played_cards.includes("B060"));
  await loadUi(page);
  await openSpace(page, "fishing");
  const result = await confirm(page, "/api/play");
  assert.equal(result.ok, true, result.text);
  assert.ok(result.view.decision, "B060 must offer the grain-for-six-round-foods decision after Fishing");
});
