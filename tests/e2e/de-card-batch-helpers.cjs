"use strict";

const assert = require("node:assert/strict");
const {connectBrowser} = require("./support/browser.cjs");
const h = require("./support/card-batch1.cjs");

const chrome = process.env.AGRICOLA_CHROME_BIN;
const SAFE_ACTIONS = [
  "clay_pit", "reed_bank", "forest", "western_quarry", "eastern_quarry",
  "fishing", "day_laborer", "grain_seeds", "meeting_place",
];

function deliveriesOf(view, cardId) {
  const map = h.owner(view).round_space_deliveries || {};
  const out = {};
  for (const [round, entries] of Object.entries(map)) {
    for (const entry of entries) {
      if (entry.card_id !== cardId) continue;
      const key = Number(round);
      assert.equal(out[key], undefined, `${cardId} has duplicate deliveries on round ${key}`);
      out[key] = entry.payload;
    }
  }
  return out;
}

function outstanding(view, cardId, good) {
  let total = 0;
  const map = h.owner(view).round_space_deliveries || {};
  for (const entries of Object.values(map)) {
    for (const entry of entries) {
      if (entry.card_id === cardId && entry.payload?.good?.good === good) {
        total += entry.payload.good.amount;
      }
    }
  }
  return total;
}

async function verifyDeliveryReceipt(api, playedView, cardId, good, avoid = []) {
  const rounds = Object.keys(deliveriesOf(playedView, cardId)).map(Number).sort((a, b) => a - b);
  const target = rounds.find(round => round > playedView.public.round);
  assert.ok(target !== undefined, `${cardId} has a future delivery to receive`);
  const supplyBefore = h.owner(playedView).supply[good];
  const outstandingBefore = outstanding(playedView, cardId, good);
  const received = await advanceToRound(api, playedView, target, avoid);
  const consumed = outstandingBefore - outstanding(received, cardId, good);
  assert.ok(consumed > 0, `${cardId} consumes at least one scheduled delivery`);
  assert.equal(deliveriesOf(received, cardId)[target], undefined,
    `${cardId} clears its target round ${target} marker`);
  assert.equal(h.owner(received).supply[good] - supplyBefore, consumed,
    `${cardId} moves the consumed delivery into the supply`);
  return received;
}

async function openPage(browser) {
  const page = await browser.newPage({locale: "ja-JP", viewport: {width: 1280, height: 850}});
  const errors = [];
  page.on("pageerror", error => errors.push(error.message));
  await page.goto(h.BASE);
  await page.waitForFunction(() => typeof state !== "undefined" && state !== null && !busy);
  return {page, errors, api: h.apiFor(page)};
}

const settleTo = (api, view, predicate) =>
  h.advanceUntil(api, view, predicate, current => h.idleAction(current));

const playSetupOccupation = (api, setupId, view) =>
  api("/api/play", {space: "lessons", detail: {PlayOccupation: {card_id: setupId}}});

async function advanceToRound(api, view, targetRound, avoid = [], maxSteps = 400) {
  for (let step = 0; step < maxSteps; step++) {
    if (view.public.round >= targetRound) return view;
    if (view.harvest) {
      view = await h.finishHarvestApi(api, view);
      continue;
    }
    assert.equal(view.decision, null, `unexpected decision ${view.decision?.type}`);
    const space = SAFE_ACTIONS.find(id => !avoid.includes(id) && view.legal.includes(id));
    if (!space) {
      const idle = h.idleAction(view);
      assert.ok(idle, `no setup action at round ${view.public.round}`);
      view = await api("/api/play", {space: idle[0], detail: "None"});
      continue;
    }
    view = await api("/api/play", {space, detail: "None"});
  }
  assert.fail(`did not reach round ${targetRound}`);
}

async function advanceToHarvest(api, view, avoid = [], maxSteps = 400) {
  for (let step = 0; step < maxSteps; step++) {
    if (view.harvest) return view;
    assert.equal(view.decision, null, `unexpected decision ${view.decision?.type}`);
    const space = SAFE_ACTIONS.find(id => !avoid.includes(id) && view.legal.includes(id));
    if (!space) {
      const idle = h.idleAction(view);
      assert.ok(idle, `no setup action at round ${view.public.round}`);
      view = await api("/api/play", {space: idle[0], detail: "None"});
      continue;
    }
    view = await api("/api/play", {space, detail: "None"});
  }
  assert.fail("did not reach a harvest");
}

async function verifySaveReload(page, api, view) {
  const saved = await api("/api/save", {});
  assert.ok(saved.save_text.length > 0, "save text is produced");
  const waiting = page.waitForResponse(response =>
    new URL(response.url()).pathname === "/api/load" && response.request().method() === "POST");
  await page.locator("#loadGame").setInputFiles({
    name: "de-batch-state.json",
    mimeType: "application/json",
    buffer: Buffer.from(saved.save_text),
  });
  const response = await waiting;
  assert.ok(response.ok(), await response.text());
  const loaded = await response.json();
  await page.waitForFunction(() => !busy);
  assert.deepEqual(loaded.public, view.public, "loaded save matches the live state");
  await h.reload(page);
  const live = await page.evaluate(() => state);
  assert.deepEqual(live.public, view.public, "reload after load keeps the same state");
}

async function testOccupationGain({page, errors, api}, id, good, amount) {
  let view = (await h.dealWithCards(api, {players: 2, cardIds: [id]})).view;
  view = await settleTo(api, view, current => current.legal.includes("lessons"));
  await h.reload(page);
  const before = h.owner(view);
  const played = await h.playOccupationWithUi(page, id);
  assert.deepEqual(played.payload.detail, {PlayOccupation: {card_id: id}});
  assert.ok(h.owner(played.view).played_cards.includes(id));
  assert.equal(h.owner(played.view).supply[good], before.supply[good] + amount);
  await verifySaveReload(page, api, played.view);
  assert.deepEqual(errors, []);
}

const scenarios = {
  D050: async ({page, errors, api}) => {
    const setup = h.setupOccupation("E2E_SETUP", {food: 20});
    let view = (await h.dealWithCards(api, {
      players: 2, cardIds: ["D050", "E2E_SETUP"], overrides: {E2E_SETUP: setup},
    })).view;
    view = await settleTo(api, view, current => current.legal.includes("lessons"));
    view = await playSetupOccupation(api, "E2E_SETUP", view);
    view = await settleTo(api, view, current => current.legal.includes("meeting_place"));
    await h.reload(page);
    const before = h.owner(view);
    const played = await h.playMinorWithUi(page, "D050");
    assert.deepEqual(played.payload.detail, {PlayMinor: {card_id: "D050"}});
    assert.ok(h.owner(played.view).played_cards.includes("D050"));
    assert.equal(h.owner(played.view).supply.food, before.supply.food + 6);

    let roundView = played.view;
    for (const target of [12, 13, 14]) {
      roundView = await advanceToRound(api, roundView, target);
      assert.ok(roundView.public.revealed.length >= target, `round ${target} is revealed`);
      const forbidden = roundView.public.revealed[target - 1];
      assert.ok(roundView.legal.length > 0, `the owner still has legal actions in round ${target}`);
      assert.equal(roundView.legal.includes(forbidden), false,
        `D050 forbids the round-${target} revealed space ${forbidden}`);
    }
    await verifySaveReload(page, api, roundView);
    assert.deepEqual(errors, []);
  },

  D043: async ({page, errors, api}) => {
    const setup = h.setupOccupation("E2E_SETUP", {wood: 1, reed: 1});
    let view = (await h.dealWithCards(api, {
      players: 2, cardIds: ["D043", "E2E_SETUP"], overrides: {E2E_SETUP: setup},
    })).view;
    view = await settleTo(api, view, current => current.legal.includes("lessons"));
    view = await playSetupOccupation(api, "E2E_SETUP", view);
    view = await settleTo(api, view, current => current.legal.includes("meeting_place"));
    await h.reload(page);
    const before = h.owner(view);
    const played = await h.playMinorWithUi(page, "D043");
    const after = h.owner(played.view);
    assert.ok(after.played_cards.includes("D043"));
    assert.equal(after.supply.wood, before.supply.wood - 1);
    assert.equal(after.supply.reed, before.supply.reed - 1);
    const playRound = after.card_play_rounds["D043"];
    const deliveries = deliveriesOf(played.view, "D043");
    assert.deepEqual(
      Object.keys(deliveries).map(Number).sort((a, b) => a - b),
      [playRound + 2, playRound + 3, playRound + 4],
    );
    assert.deepEqual(
      [playRound + 2, playRound + 3, playRound + 4].map(round => deliveries[round]?.good?.amount),
      [1, 2, 3],
    );
    const received = await verifyDeliveryReceipt(api, played.view, "D043", "food", ["day_laborer", "fishing"]);
    await verifySaveReload(page, api, received);
    assert.deepEqual(errors, []);
  },

  D057: async ({page, errors, api}) => {
    const setup = h.setupOccupation("E2E_SETUP", {wood: 1, vegetable: 2});
    let view = (await h.dealWithCards(api, {
      players: 2, cardIds: ["D057", "E2E_SETUP"], overrides: {E2E_SETUP: setup},
    })).view;
    view = await settleTo(api, view, current => current.legal.includes("lessons"));
    view = await playSetupOccupation(api, "E2E_SETUP", view);
    view = await settleTo(api, view, current => current.legal.includes("meeting_place"));
    await h.reload(page);
    const before = h.owner(view);
    const played = await h.playMinorWithUi(page, "D057");
    const after = h.owner(played.view);
    assert.ok(after.played_cards.includes("D057"));
    assert.equal(after.supply.wood, before.supply.wood - 1);
    assert.equal(after.supply.vegetable, before.supply.vegetable - 2);
    const deliveries = deliveriesOf(played.view, "D057");
    const expected = [];
    for (let round = played.view.public.round + 1; round <= 14; round++) expected.push(round);
    assert.deepEqual(Object.keys(deliveries).map(Number).sort((a, b) => a - b), expected);
    for (const round of expected) {
      assert.equal(deliveries[round].good.good, "food");
      assert.equal(deliveries[round].good.amount, 1);
    }
    const received = await verifyDeliveryReceipt(api, played.view, "D057", "food", ["day_laborer", "fishing"]);
    await verifySaveReload(page, api, received);
    assert.deepEqual(errors, []);
  },

  D067: async ({page, errors, api}) => {
    const setup = h.setupOccupation("E2E_SETUP", {wood: 1});
    let view = (await h.dealWithCards(api, {
      players: 2, cardIds: ["D067", "E2E_SETUP"], overrides: {E2E_SETUP: setup},
    })).view;
    view = await settleTo(api, view, current => current.legal.includes("lessons"));
    view = await playSetupOccupation(api, "E2E_SETUP", view);
    view = await settleTo(api, view, current => current.legal.includes("meeting_place"));
    await h.reload(page);
    const before = h.owner(view);
    const played = await h.playMinorWithUi(page, "D067");
    const after = h.owner(played.view);
    assert.ok(after.played_cards.includes("D067"));
    assert.equal(after.supply.wood, before.supply.wood - 1);
    const playRound = after.card_play_rounds["D067"];
    const targets = [4, 7, 9, 11, 13, 14].filter(round => round > playRound).slice(0, 3);
    const deliveries = deliveriesOf(played.view, "D067");
    assert.deepEqual(Object.keys(deliveries).map(Number).sort((a, b) => a - b), targets);
    for (const round of targets) {
      assert.equal(deliveries[round].good.good, "grain");
      assert.equal(deliveries[round].good.amount, 1);
    }
    const received = await verifyDeliveryReceipt(api, played.view, "D067", "grain", ["grain_seeds"]);
    await verifySaveReload(page, api, received);
    assert.deepEqual(errors, []);
  },

  D120: async ({page, errors, api}) => {
    const setup = h.setupOccupation("E2E_SETUP", {food: 16});
    let view = (await h.dealWithCards(api, {
      players: 2, cardIds: ["D120", "E2E_SETUP"], overrides: {E2E_SETUP: setup},
    })).view;
    view = await settleTo(api, view, current => current.legal.includes("lessons"));
    view = await playSetupOccupation(api, "E2E_SETUP", view);
    view = await settleTo(api, view, current => current.legal.includes("lessons"));
    await h.reload(page);
    const played = await h.playOccupationWithUi(page, "D120");
    const after = h.owner(played.view);
    assert.ok(after.played_cards.includes("D120"));
    const playRound = after.card_play_rounds["D120"];
    const expected = [6, 7, 8, 9, 10, 11, 12, 13, 14].filter(round => round > playRound);
    const deliveries = deliveriesOf(played.view, "D120");
    assert.deepEqual(Object.keys(deliveries).map(Number).sort((a, b) => a - b), expected);
    for (const round of expected) {
      assert.equal(deliveries[round].good.good, "clay");
      assert.equal(deliveries[round].good.amount, 1);
    }
    const received = await verifyDeliveryReceipt(api, played.view, "D120", "clay", ["clay_pit"]);
    await verifySaveReload(page, api, received);
    assert.deepEqual(errors, []);
  },

  D126: async ({page, errors, api}) => {
    const setup = h.setupOccupation("E2E_SETUP", {grain: 2, food: 12});
    let view = (await h.dealWithCards(api, {
      players: 2, cardIds: ["D126", "E2E_SETUP"], overrides: {E2E_SETUP: setup},
    })).view;
    view = await settleTo(api, view, current => current.legal.includes("lessons"));
    view = await playSetupOccupation(api, "E2E_SETUP", view);
    assert.ok(view.legal.includes("farmland"));
    const cell = view.detail_hints?.farmland?.plow_cells?.[0] ??
      view.public.players[0].farm.findIndex(entry => entry.tile === "Empty");
    view = await api("/api/play", {space: "farmland", detail: {Plow: {cell}}});
    view = await settleTo(api, view, current =>
      current.legal.includes("grain_utilization") && current.legal.includes("lessons"));
    view = await api("/api/play", {
      space: "grain_utilization",
      detail: {SowDetailed: {plantings: [{cell, crop: "grain"}], baking: []}},
    });
    await h.reload(page);
    const played = await h.playOccupationWithUi(page, "D126");
    assert.ok(h.owner(played.view).played_cards.includes("D126"));
    const stack = played.view.public.card_stacks?.["0:D126"];
    assert.ok(stack, "D126 occupies its own ordered stack");
    assert.deepEqual(stack.items, [
      {good: "wood"}, {good: "clay"}, {good: "reed"}, {good: "stone"},
      {good: "reed"}, {good: "clay"}, {good: "wood"},
    ]);
    const woodBeforeHarvest = h.owner(played.view).supply.wood;
    const harvest = await advanceToHarvest(api, played.view, ["forest", "copse", "grove"]);
    const harvested = await h.finishHarvestApi(api, harvest);
    const afterStack = harvested.public.card_stacks["0:D126"];
    assert.equal(afterStack.items.length, 6, "harvesting a field pops the top good");
    assert.deepEqual(afterStack.items.at(-1), {good: "clay"}, "the next top good is clay");
    assert.equal(h.owner(harvested).supply.wood, woodBeforeHarvest + 1,
      "the popped top wood enters the owner's supply");
    await verifySaveReload(page, api, harvested);
    assert.deepEqual(errors, []);
  },

  D104: async ({page, errors, api}) => {
    let view = (await h.dealWithCards(api, {players: 2, cardIds: ["D104"]})).view;
    view = await settleTo(api, view, current => current.legal.includes("lessons"));
    await h.reload(page);
    const played = await h.playOccupationWithUi(page, "D104");
    const afterPlay = h.owner(played.view);
    assert.ok(played.view.legal.includes("farmland"), "second worker can plow this round");
    const cell = played.view.detail_hints?.farmland?.plow_cells?.[0] ??
      afterPlay.farm.findIndex(entry => entry.tile === "Empty");
    await h.reload(page);
    await h.openSpace(page, "farmland");
    await page.locator("#cell").fill(String(cell));
    const plowed = await h.uiPost(page, "/api/play", () => page.locator("#confirm").click());
    assert.equal(h.owner(plowed.view).supply.wood, afterPlay.supply.wood + 1);
    assert.equal(h.owner(plowed.view).supply.food, afterPlay.supply.food + 1);
    await verifySaveReload(page, api, plowed.view);
    assert.deepEqual(errors, []);
  },

  D105: async ({page, errors, api}) => {
    let view = (await h.dealWithCards(api, {players: 2, cardIds: ["D105"]})).view;
    view = await settleTo(api, view, current => current.legal.includes("lessons"));
    await h.reload(page);
    const played = await h.playOccupationWithUi(page, "D105");
    assert.ok(h.owner(played.view).played_cards.includes("D105"));
    const before = h.owner(played.view);
    assert.ok(played.view.legal.includes("clay_pit"));
    await h.reload(page);
    const used = await h.placeWithUi(page, "clay_pit");
    assert.equal(h.owner(used.view).supply.food, before.supply.food + 1);
    assert.equal(h.owner(used.view).supply.clay, before.supply.clay + 1);
    let next = used.view;
    for (let step = 0; step < 40 && !(next.legal.includes("western_quarry") && !next.harvest); step++) {
      if (next.harvest) {
        next = await h.finishHarvestApi(api, next);
        continue;
      }
      const idle = h.idleAction(next, ["western_quarry"]);
      assert.ok(idle, `no setup action before western quarry at round ${next.public.round}`);
      next = await api("/api/play", {space: idle[0], detail: "None"});
    }
    assert.ok(next.legal.includes("western_quarry"));
    const beforeQuarry = h.owner(next);
    await h.reload(page);
    const quarry = await h.placeWithUi(page, "western_quarry");
    assert.equal(h.owner(quarry.view).supply.grain, beforeQuarry.supply.grain + 1);
    assert.equal(h.owner(quarry.view).supply.stone, beforeQuarry.supply.stone + 1);
    await verifySaveReload(page, api, quarry.view);
    assert.deepEqual(errors, []);
  },

  D109: async ({page, errors, api}) => {
    const setup = h.setupOccupation("E2E_SETUP", {grain: 2});
    let view = (await h.dealWithCards(api, {
      players: 2, cardIds: ["D109", "E2E_SETUP"], overrides: {E2E_SETUP: setup},
    })).view;
    view = await settleTo(api, view, current => current.legal.includes("lessons"));
    view = await playSetupOccupation(api, "E2E_SETUP", view);
    assert.ok(view.legal.includes("farmland"));
    const cell = view.detail_hints?.farmland?.plow_cells?.[0] ??
      view.public.players[0].farm.findIndex(entry => entry.tile === "Empty");
    view = await api("/api/play", {space: "farmland", detail: {Plow: {cell}}});
    view = await settleTo(api, view, current =>
      current.legal.includes("lessons") && current.legal.includes("grain_utilization"));
    await h.reload(page);
    const before = h.owner(view);
    const played = await h.playOccupationWithUi(page, "D109");
    assert.ok(h.owner(played.view).played_cards.includes("D109"));
    assert.equal(h.owner(played.view).supply.wood, before.supply.wood + 1);
    assert.ok(played.view.legal.includes("grain_utilization"));
    const afterPlay = h.owner(played.view);
    await h.reload(page);
    await h.openSpace(page, "grain_utilization");
    await page.locator("#plants").fill(`${cell}:小麦`);
    const sown = await h.uiPost(page, "/api/play", () => page.locator("#confirm").click());
    assert.equal(h.owner(sown.view).supply.food, afterPlay.supply.food + 2);
    const settled = sown.view.harvest ? await h.finishHarvestApi(api, sown.view) : sown.view;
    await verifySaveReload(page, api, settled);
    assert.deepEqual(errors, []);
  },

  D118: async ({page, errors, api}) => {
    let view = (await h.dealWithCards(api, {players: 2, cardIds: ["D118", "D050"]})).view;
    view = await settleTo(api, view, current => current.legal.includes("lessons"));
    await h.reload(page);
    const before = h.owner(view);
    const played = await h.playOccupationWithUi(page, "D118");
    assert.equal(h.owner(played.view).supply.wood, before.supply.wood + 1);
    assert.equal(played.view.public.card_accumulations["0"]["D118"].wood, 5);
    assert.ok(played.view.legal.includes("meeting_place"));
    const afterPlay = h.owner(played.view);
    await h.reload(page);
    const minor = await h.playMinorWithUi(page, "D050");
    assert.equal(h.owner(minor.view).supply.food, afterPlay.supply.food + 6);
    assert.equal(h.owner(minor.view).supply.wood, afterPlay.supply.wood + 1);
    assert.equal(minor.view.public.card_accumulations["0"]["D118"].wood, 4);
    await verifySaveReload(page, api, minor.view);
    assert.deepEqual(errors, []);
  },
};

async function runCase(id) {
  const scenario = scenarios[id];
  assert.ok(scenario, `unknown batch card ${id}`);
  const browser = await connectBrowser({
    ...(chrome ? {executablePath: chrome} : {channel: "chrome"}),
    headless: true,
  });
  try {
    const context = await openPage(browser);
    try {
      await scenario(context);
    } finally {
      await context.page.close();
    }
  } finally {
    await browser.close();
  }
}

module.exports = {runCase};
