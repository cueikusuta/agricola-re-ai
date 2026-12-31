"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {connectBrowser} = require("./support/browser.cjs");

const base = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";
const chrome = process.env.AGRICOLA_CHROME_BIN;
const feed = {
  priorities: ["stored_food", "joinery", "pottery", "basketry", "vegetables", "grain", "sheep", "boar", "cattle"],
  preserve_pairs_first: false,
};

async function withPage(t) {
  const browser = await connectBrowser({
    ...(chrome ? {executablePath: chrome} : {channel: "chrome"}), headless: true,
  });
  t.after(() => browser.close());
  const page = await browser.newPage({locale: "ja-JP", viewport: {width: 1280, height: 850}});
  page.setDefaultTimeout(12000);
  return page;
}

async function api(page, path, data) {
  const response = await page.request.post(new URL(path, base).href, {data: data ?? {}});
  const text = await response.text();
  assert.equal(response.ok(), true, path + ": " + text);
  return JSON.parse(text);
}

async function implementedDefinitions(page) {
  const view = await api(page, "/api/new", {players: 2, seed: 42, budget: 1, preset: "implemented"});
  return new Map(view.card_definitions.map(card => [card.id, card]));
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

async function finishHarvest(page, view) {
  while (view.harvest) {
    view = await api(page, "/api/harvest", view.harvest.phase === "feeding"
      ? {feeding: feed} : {breeding: {births: []}});
  }
  return view;
}

function simplified(def) {
  const card = {...def, cost: []};
  card.effects = (card.effects || []).filter(effect => !effect.Prerequisite);
  return card;
}

async function openAndConfirm(page, space) {
  const tile = page.locator('#actions button[data-space="' + space + '"]');
  for (let i = 0; i < 12 && !await tile.isVisible(); i++) {
    const next = page.locator("#actionNav").getByRole("button", {name: "次へ", exact: true});
    await next.click();
  }
  assert.equal(await tile.isVisible(), true, space + " should be offered");
  await tile.click();
  const sent = page.waitForResponse(r =>
    new URL(r.url()).pathname === "/api/play" && r.request().method() === "POST");
  await page.locator("#confirm").click();
  const response = await sent;
  const text = await response.text();
  assert.equal(response.ok(), true, text);
  return JSON.parse(text);
}

async function advanceToTrigger(page, cardId, kind, trigger) {
  const defs = await implementedDefinitions(page);
  const card = simplified(defs.get(cardId));
  let {view} = await deal(page, [card], [cardId]);
  for (let guard = 0; guard < 40; guard++) {
    view = await finishHarvest(page, view);
    assert.equal(view.decision, null, "unexpected decision while setting up " + cardId);
    const player = view.public.players[0];
    const has = space => view.legal.includes(space);
    if (player.played_cards.includes(cardId) && has(trigger)) return view;
    let space = null;
    let detail = "None";
    if (!player.played_cards.includes(cardId) && view.hand.includes(cardId)) {
      if (kind === "minor_improvement" && has("meeting_place")) {
        space = "meeting_place"; detail = {PlayMinor: {card_id: cardId}};
      } else if (kind === "occupation" && has("lessons")) {
        space = "lessons"; detail = {PlayOccupation: {card_id: cardId}};
      }
    }
    if (!space) {
      space = ["day_laborer", "fishing", "grain_seeds", "clay_pit", "reed_bank", "forest", "farmland",
        "meeting_place", "lessons", "sheep_market"].find(s => has(s) && s !== trigger) || null;
    }
    assert.ok(space, "no setup space while waiting for " + trigger);
    view = await api(page, "/api/play", {space, detail});
  }
  throw new Error("setup did not reach " + trigger);
}

test("D019: after Clay Pit the Web offers paying 1 clay to plow 1 field", {
  timeout: 120000,
  todo: "D019 の AfterClaySpacePlaceClayToPlow は card_events で Resolved の no-op、テスト直呼びのみで、粘土坑使用後の粘土1を払って畑を耕す選択が表示されない",
}, async t => {
  const page = await withPage(t);
  await advanceToTrigger(page, "D019", "minor_improvement", "clay_pit");
  await loadUi(page);
  const view = await openAndConfirm(page, "clay_pit");
  assert.ok(view.decision, "D019 must offer paying 1 clay to plow a field after Clay Pit");
});

test("D068: after Reed Bank the Web offers paying 1 reed for 1 vegetable", {
  timeout: 120000,
  todo: "D068 の AfterReedBankExchangeReedForVegetable は card_events で Resolved の no-op、テスト直呼びのみで、葦原使用後の葦1を払って野菜1を得る選択が表示されない",
}, async t => {
  const page = await withPage(t);
  await advanceToTrigger(page, "D068", "minor_improvement", "reed_bank");
  await loadUi(page);
  const view = await openAndConfirm(page, "reed_bank");
  assert.ok(view.decision, "D068 must offer paying 1 reed for 1 vegetable after Reed Bank");
});

test("D101: after Grain Utilization the Web offers 1 food for 1 bonus point", {
  timeout: 120000,
  todo: "D101 の AfterGrainUtilizationPlaceFoodForBonusPoint はテスト直呼びのみで本番経路から呼ばれず、種まき・パン使用後の食料1で1点を得る選択が表示されない",
}, async t => {
  const page = await withPage(t);
  const defs = await implementedDefinitions(page);
  const d101 = simplified(defs.get("D101"));
  const foodSetup = {
    id: "SETUP_FOOD", kind: "occupation", cost: [], points: 0,
    effects: [{OnPlayGain: {good: "food", amount: 2}}],
  };
  let {view} = await deal(page, [d101, foodSetup], ["D101", "SETUP_FOOD"]);
  let field = null;
  let triggered = null;
  for (let guard = 0; guard < 80; guard++) {
    view = await finishHarvest(page, view);
    assert.equal(view.decision, null, "unexpected decision while setting up D101");
    const player = view.public.players[0];
    const has = space => view.legal.includes(space);
    if (player.played_cards.includes("D101") && has("grain_utilization")) {
      const cell = field ?? player.farm.findIndex(c => c.tile && c.tile.Field);
      const beforeFood = player.supply.food;
      const beforePoints = player.bonus_points || 0;
      view = await api(page, "/api/play", {space: "grain_utilization",
        detail: {SowDetailed: {plantings: cell >= 0 ? [{cell, crop: "grain"}] : [], baking: []}}});
      triggered = {beforeFood, beforePoints};
      break;
    }
    let space = null;
    let detail = "None";
    if (view.hand.includes("D101") && has("lessons")) {
      space = "lessons"; detail = {PlayOccupation: {card_id: "D101"}};
    } else if (view.hand.includes("SETUP_FOOD") && has("lessons")) {
      space = "lessons"; detail = {PlayOccupation: {card_id: "SETUP_FOOD"}};
    } else if (field === null && has("farmland")) {
      field = view.detail_hints.farmland.plow_cells[0];
      space = "farmland"; detail = {Plow: {cell: field}};
    } else if (player.supply.grain === 0 && has("grain_seeds")) {
      space = "grain_seeds";
    } else {
      space = ["day_laborer", "fishing", "clay_pit", "reed_bank", "forest", "meeting_place", "sheep_market"]
        .find(has) || null;
    }
    assert.ok(space, "no setup space for D101");
    view = await api(page, "/api/play", {space, detail});
  }
  assert.ok(triggered, "D101's Grain Utilization trigger was reached");
  await loadUi(page);
  const decision = await page.evaluate(() => state.decision);
  const after = view.public.players[0];
  assert.ok(decision || (after.bonus_points || 0) > triggered.beforePoints,
    "D101 must offer or grant the food-for-point option after Grain Utilization");
});

test("D014: the Web renovation gains the Hammer Crusher clay and reed bonus", {
  timeout: 120000,
}, async t => {
  const page = await withPage(t);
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
  const d014 = simplified(defs.get("D014"));
  const cards = [d014, setup];
  let {view} = await deal(page, cards, ["D014"]);
  let played = false;
  let renovation = null;
  for (let guard = 0; guard < 600; guard++) {
    view = await finishHarvest(page, view);
    assert.equal(view.decision, null, "unexpected decision while setting up D014");
    const player = view.public.players[0];
    const has = space => view.legal.includes(space);
    const setupCard = view.hand.find(id => id === "S_ALL");
    const renovate = {RenovateDetailed: {bonus_improvement: null, instant_baking: [],
      purchase_mode: "Auto", pastures: [], occupancy: null}};
    if (!played && has("meeting_place")) {
      view = await api(page, "/api/play", {space: "meeting_place", detail: {PlayMinor: {card_id: "D014"}}});
      played = true;
    } else if (setupCard && has("lessons")) {
      view = await api(page, "/api/play", {space: "lessons", detail: {PlayOccupation: {card_id: setupCard}}});
    } else if (player.house === "wood" && player.supply.clay >= 2 && player.supply.reed >= 1 && has("house_redevelopment")) {
      view = await api(page, "/api/play", {space: "house_redevelopment", detail: renovate});
    } else if (player.house === "clay" && player.supply.stone >= 2 && player.supply.reed >= 1 && has("house_redevelopment")) {
      const before = {...player.supply};
      view = await api(page, "/api/play", {space: "house_redevelopment", detail: renovate});
      renovation = {before, after: {...view.public.players[0].supply}};
      break;
    } else {
      const pref = ["forest", "clay_pit", "reed_bank", "fishing", "grain_seeds", "farmland", "day_laborer",
        "meeting_place", "lessons", "major_improvement", "family_growth_with_room", "sheep_market",
        "western_quarry", "eastern_quarry"];
      const space = pref.find(has) || view.legal[0];
      assert.ok(space, "no setup space for D014");
      view = await api(page, "/api/play", {space, detail: "None"});
    }
  }
  assert.ok(renovation, "D014 clay-to-stone renovation was reached");
  await loadUi(page);
  const gainedClay = renovation.after.clay - renovation.before.clay;
  assert.ok(gainedClay >= 2,
    "D014 must grant 2 clay before paying the stone renovation (got " + gainedClay + ")");
  assert.ok(renovation.after.reed >= renovation.before.reed,
    "D014's +1 reed must offset the renovation reed cost");
  assert.ok(view.decision, "D014 must offer the optional Build Rooms decision");
  assert.equal(view.decision.type, "build_rooms", "D014 room offer must use the build_rooms decision");
  view = await api(page, "/api/decision", {
    ...(view.decision.decision_id === undefined ? {} : {decision_id: view.decision.decision_id}),
    sites: [],
  });
  assert.equal(view.decision ?? null, null, "declining the D014 room build must finish the renovation");
  assert.equal(view.public.players[0].house, "stone", "declining keeps the Clay->Stone renovation");
});

test("E026: round 7 work-phase end offers a sow without placing a worker", {
  timeout: 120000,
}, async t => {
  const page = await withPage(t);
  const e026 = {
    id: "E026", kind: "minor_improvement", cost: [], points: 0,
    effects: [{WorkPhaseEndOfferSow: {max_plantings: 2, allow_bake: true, round_min: null,
      round_max: null, allowed_rounds: [7, 9]}}],
  };
  const setup = {
    id: "SETUP_E026", kind: "occupation", cost: [], points: 0,
    effects: [{OnPlayGain: {good: "grain", amount: 2}}, {OnPlayGain: {good: "food", amount: 20}}],
  };
  let {view} = await deal(page, [e026, setup], ["E026", "SETUP_E026"]);
  let field = null;
  let offered = null;
  for (let guard = 0; guard < 300; guard++) {
    view = await finishHarvest(page, view);
    if (view.decision) {
      if (view.decision.type === "e026_sow") { offered = view; break; }
      assert.fail("unexpected decision while advancing E026: " + JSON.stringify(view.decision));
    }
    if (view.public.round > 7) break;
    const player = view.public.players[0];
    const has = space => view.legal.includes(space);
    let space = null;
    let detail = "None";
    if (view.hand.includes("E026") && has("meeting_place")) {
      space = "meeting_place"; detail = {PlayMinor: {card_id: "E026"}};
    } else if (view.hand.includes("SETUP_E026") && has("lessons")) {
      space = "lessons"; detail = {PlayOccupation: {card_id: "SETUP_E026"}};
    } else if (field === null && has("farmland")) {
      field = view.detail_hints.farmland.plow_cells[0];
      space = "farmland"; detail = {Plow: {cell: field}};
    } else {
      space = ["day_laborer", "fishing", "clay_pit", "reed_bank", "forest", "copse", "grove", "hollow"]
        .find(has) || null;
    }
    assert.ok(space, "no space while advancing E026");
    view = await api(page, "/api/play", {space, detail});
  }
  assert.ok(offered, "E026 must offer the round 7 work-phase-end sow choice");
  assert.equal(offered.public.round, 7);
  assert.ok(offered.decision.planting_cells.includes(field),
    "the plowed empty field must be offered for the granted sow");
  await loadUi(page);
  assert.equal(await page.evaluate(() => state.decision?.type), "e026_sow");
  await page.locator("#e026SowDecision").click();
  await page.locator("#plants").fill(field + ":小麦");
  const [response] = await Promise.all([
    page.waitForResponse(r => r.request().method() === "POST" && new URL(r.url()).pathname === "/api/decision"),
    page.locator("#confirm").click(),
  ]);
  const text = await response.text();
  assert.equal(response.ok(), true, "/api/decision: " + text);
  const after = JSON.parse(text);
  assert.equal(after.public.players[0].farm[field].tile.Field.crop, "grain");
  assert.equal(after.public.players[0].farm[field].tile.Field.remaining, 3);
});
