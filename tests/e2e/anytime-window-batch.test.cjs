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

let lastDeal = null;

async function deal(page, definitions, needed) {
  const startedAt = Date.now();
  for (let seed = 1; seed <= 20; seed++) {
    const view = await api(page, "/api/new", {players: 2, seed, budget: 1, card_set: cardSet(definitions)});
    if (needed.every(id => view.hand.includes(id))) {
      lastDeal = `${needed.join("+")}: seed=${seed} tried=${seed} elapsedMs=${Date.now() - startedAt}`;
      return {view, seed};
    }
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

const setupCard = (effects) => ({id: "SETUP_RES", kind: "occupation", cost: [], points: 0, effects});

async function playUntilCardPlayed(page, targetId, kind, setupEffects) {
  const defs = await implementedDefinitions(page);
  const card = simplified(defs.get(targetId));
  const setup = setupCard(setupEffects);
  let {view} = await deal(page, [card, setup], [targetId, "SETUP_RES"]);
  for (let guard = 0; guard < 40; guard++) {
    view = await finishHarvest(page, view);
    assert.equal(view.decision, null, "unexpected decision while setting up " + targetId);
    const player = view.public.players[0];
    if (player.played_cards.includes(targetId)) return view;
    const has = space => view.legal.includes(space);
    const setupPlayed = player.played_cards.includes("SETUP_RES");
    let space = null;
    let detail = "None";
    if (!setupPlayed && view.hand.includes("SETUP_RES") && has("lessons")) {
      space = "lessons"; detail = {PlayOccupation: {card_id: "SETUP_RES"}};
    } else if (setupPlayed && kind === "occupation" && view.hand.includes(targetId) && has("lessons")) {
      space = "lessons"; detail = {PlayOccupation: {card_id: targetId}};
    } else if (setupPlayed && kind === "minor_improvement" && view.hand.includes(targetId) && has("meeting_place")) {
      space = "meeting_place"; detail = {PlayMinor: {card_id: targetId}};
    } else {
      space = ["day_laborer", "fishing", "grain_seeds", "clay_pit", "reed_bank", "forest", "sheep_market"]
        .find(has) || view.legal[0];
    }
    assert.ok(space, "no legal space while setting up " + targetId);
    view = await api(page, "/api/play", {space, detail});
  }
  throw new Error("setup did not play " + targetId);
}

async function freeOptions(page) {
  await loadUi(page);
  const free = page.locator("#free");
  assert.equal(await free.isDisabled(), false, "the human must be able to open free actions on their turn");
  await free.click();
  await page.waitForSelector("#freeKind");
  return page.locator("#freeKind option").evaluateAll(options =>
    options.map(option => option.value + ":" + option.textContent));
}

function hasFieldStack(view, crop, minStack) {
  return view.public.players[0].farm.some(cell =>
    cell.tile && cell.tile.Field && String(cell.tile.Field.crop).toLowerCase() === crop
    && cell.tile.Field.remaining >= minStack);
}

async function fieldAnytimeReady(page, targetId, crop, minStack, setupEffects) {
  const defs = await implementedDefinitions(page);
  const card = simplified(defs.get(targetId));
  const setup = setupCard(setupEffects);
  let {view} = await deal(page, [card, setup], [targetId, "SETUP_RES"]);
  let field = null;
  let seeded = false;
  for (let step = 0; step < 40; step++) {
    if (view.decision) throw new Error("unexpected decision while setting up " + targetId);
    if (view.public.players[0].played_cards.includes(targetId) && hasFieldStack(view, crop, minStack)) {
      return view;
    }
    if (view.harvest) {
      view = await finishHarvest(page, view);
      continue;
    }
    const player = view.public.players[0];
    const has = space => view.legal.includes(space);
    let space = null;
    let detail = "None";
    if (field === null && has("farmland")) {
      field = view.detail_hints.farmland.plow_cells[0];
      space = "farmland"; detail = {Plow: {cell: field}};
    } else if (field !== null && !seeded && has("grain_utilization")) {
      space = "grain_utilization"; detail = {SowDetailed: {plantings: [{cell: field, crop}], baking: []}};
      seeded = true;
    } else if (!player.played_cards.includes(targetId) && view.hand.includes(targetId) && has("meeting_place")) {
      space = "meeting_place"; detail = {PlayMinor: {card_id: targetId}};
    } else if (view.hand.includes("SETUP_RES") && has("lessons")) {
      space = "lessons"; detail = {PlayOccupation: {card_id: "SETUP_RES"}};
    } else {
      space = ["grain_seeds", "fishing", "day_laborer", "clay_pit", "reed_bank", "forest", "meeting_place",
        "lessons", "major_improvement", "sheep_market"].find(has) || view.legal[0];
    }
    assert.ok(space, "no legal space while setting up " + targetId);
    view = await api(page, "/api/play", {space, detail});
    if (view.public.players[0].played_cards.includes(targetId) && hasFieldStack(view, crop, minStack)) {
      return finishHarvest(page, view);
    }
  }
  throw new Error("field setup not reached for " + targetId);
}

async function assertAnytimeOffered(label, todo, pattern, setup) {
  test(label, {timeout: 120000, todo}, async t => {
    const page = await withPage(t);
    const view = await setup(page);
    t.diagnostic(`deal ${lastDeal}`);
    assert.ok(view.public.players[0].played_cards.length > 0);
    const options = await freeOptions(page);
    assert.ok(options.some(option => pattern.test(option)),
      label + " must expose its anytime card action in the Web free-action list: " + JSON.stringify(options));
  });
}

assertAnytimeOffered("C057: anytime discard-top-vegetable action is offered in the Web", 
  "C057 の FieldVegetableDiscard は無料アクション一覧の Web ビューに含まれず、畑に野菜が2個以上あっても4食料を得る操作が表示されない",
  /C057/,
  page => fieldAnytimeReady(page, "C057", "vegetable", 2, [{OnPlayGain: {good: "vegetable", amount: 5}}]));

assertAnytimeOffered("C069: anytime 3 grain to 1 vegetable field exchange is offered in the Web",
  "C069 の FieldGrainToVegetable は無料アクション一覧の Web ビューに含まれず、畑の小麦3個を野菜1個に置換する操作が表示されない",
  /C069/,
  page => fieldAnytimeReady(page, "C069", "grain", 3, [{OnPlayGain: {good: "grain", amount: 5}}]));

test("C139: anytime 1 reed for 2 food exchange is offered in the Web", {
  timeout: 120000,
  todo: "C139 の anytime 交換は Web の無料アクション一覧に表示されず、実装も HarvestFeedingOptionalExchange のみで自手番の受付がない",
}, async t => {
  const page = await withPage(t);
  const defs = await implementedDefinitions(page);
  const c139 = {
    id: "C139", kind: "occupation", cost: [], points: 0,
    effects: [
      {OnPlayGain: {good: "reed", amount: 1}},
      {OnPlayGain: {good: "food", amount: 1}},
      {HarvestFeedingOptionalExchange: {options: [{
        give: [["reed", 1]], take_field_grain: false, receive_food: 2, receive_points: 0, receive_animal: false,
      }]}},
    ],
  };
  let {view} = await deal(page, [c139], ["C139"]);
  t.diagnostic(`deal ${lastDeal}`);
  view = await api(page, "/api/play", {space: "lessons", detail: {PlayOccupation: {card_id: "C139"}}});
  assert.ok(view.public.players[0].played_cards.includes("C139"));
  const options = await freeOptions(page);
  assert.ok(options.some(option => option.includes("C139")),
    "C139 must expose its anytime reed-for-food exchange: " + JSON.stringify(options));
});

assertAnytimeOffered("D046: anytime 1 reed for four round foods is offered in the Web",
  "D046 の PlaceOnFutureRoundSpaces は無料アクション一覧の Web ビューに含まれず、受付窓も自手番前後のみ",
  /D046/,
  page => playUntilCardPlayed(page, "D046", "minor_improvement", [{OnPlayGain: {good: "reed", amount: 2}}]));

assertAnytimeOffered("D106: anytime 1 grain for four food two rounds ahead is offered in the Web",
  "D106 の PlaceOnFutureRoundSpaces は無料アクション一覧の Web ビューに含まれず、受付窓も自手番前後のみ",
  /D106/,
  page => playUntilCardPlayed(page, "D106", "occupation", [{OnPlayGain: {good: "grain", amount: 2}}]));

assertAnytimeOffered("D122: anytime 2 food for 2 clay exchange is offered in the Web",
  "D122 の単一レート Exchange は payload Quantity(1) で Web の exchange 一覧に含まれず、操作が表示されない",
  /D122/,
  page => playUntilCardPlayed(page, "D122", "occupation", [{OnPlayGain: {good: "food", amount: 2}}]));

assertAnytimeOffered("B069: anytime 3 clay and 2 food for two round vegetables is offered in the Web",
  "B069 の PlaceOnFutureRoundSpaces は無料アクション一覧の Web ビューに含まれず、操作が表示されない",
  /B069/,
  page => playUntilCardPlayed(page, "B069", "minor_improvement",
    [{OnPlayGain: {good: "clay", amount: 3}}, {OnPlayGain: {good: "food", amount: 2}}]));

test("B024: lasso anytime declaration is offered in the Web on a round start", {
  timeout: 120000,
  todo: "B024 の投げ縄 anytime 宣言は Simple payload で Web の無料アクション一覧に表示されず、2人を連続で置く選択を Web から宣言できない",
}, async t => {
  const page = await withPage(t);
  const view = await playUntilCardPlayed(page, "B024", "minor_improvement", []);
  t.diagnostic(`deal ${lastDeal}`);
  assert.ok(view.public.players[0].played_cards.includes("B024"));
  assert.equal(view.public.round, 2);
  const options = await freeOptions(page);
  assert.ok(options.some(option => /B024|投げ縄|lasso/.test(option)),
    "B024 must expose the lasso anytime declaration: " + JSON.stringify(options));
});

// Presentation regression with the actual registry definitions and the real
// free-action editor. Inject only the display snapshot, not a gameplay save.
test("C046 and D106 future-round labels describe payment, immediate score and truncated placements", {
  timeout: 120000,
}, async t => {
  const page = await withPage(t);
  const defs = await implementedDefinitions(page);
  const ids = ["C046", "D106"];
  const cards = ids.map(id => defs.get(id));
  assert.ok(cards.every(Boolean));
  await loadUi(page);
  for (const round of [12, 13, 14]) {
    const options = await page.evaluate(({cards, round}) => {
      const prior = state;
      try {
        const actions = cards.map(card => ({
          CardAnytime: {card_id: card.id, effect_index: card.effects.findIndex(e => e.Anytime), payload: "simple"},
        }));
        state = {...prior, public: {...prior.public, round},
          card_definitions: cards,
          free_action_hints: {convertible_crops: [], cookable_animals: [], future_round_placements: actions}};
        openFree();
        const picker = document.querySelector("#freeKind");
        const options = [...picker.options].filter(option => option.value.startsWith("future-round:"));
        return options.map(option => {
          picker.value = option.value;
          picker.dispatchEvent(new Event("change"));
          return {label: option.textContent,
            detail: document.querySelector("#freeExchangeDetail").textContent,
            action: freeAction()};
        });
      } finally {
        document.querySelector("#editor").close();
        state = prior;
      }
    }, {cards, round});
    assert.equal(options.length, 2);
    // Independent wire-format expectation from AnytimePayload serde and the
    // two canonical card definitions (their Anytime effect is index zero).
    assert.deepEqual(options.map(option => option.action), [
      {CardAnytime: {card_id: "C046", effect_index: 0, payload: "simple"}},
      {CardAnytime: {card_id: "D106", effect_index: 0, payload: "simple"}},
    ]);
    assert.deepEqual(options.map(option => option.detail), options.map(option => option.label));
    assert.match(options[0].label, /支払 野菜1.*即時ボーナス1点/);
    assert.match(options[1].label, /支払 麦1/);
    assert.doesNotMatch(options[1].label, /ボーナス/);
    if (round === 12) {
      assert.match(options[0].label, /ラウンド13・14に食料1/);
      assert.match(options[1].label, /ラウンド14に食料4/);
    } else if (round === 13) {
      assert.match(options[0].label, /ラウンド14に食料1/);
      assert.match(options[1].label, /予約なし/);
    } else {
      assert.match(options[0].label, /予約なし/);
      assert.match(options[1].label, /予約なし/);
    }
  }
});
