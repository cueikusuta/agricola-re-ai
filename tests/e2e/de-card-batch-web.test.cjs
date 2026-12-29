"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {chromium} = require("playwright-core");
const h = require("./support/card-batch1.cjs");

const chrome = process.env.AGRICOLA_CHROME_BIN;

function deliveriesOf(view, cardId) {
  const map = h.owner(view).round_space_deliveries || {};
  const out = {};
  for (const [round, entries] of Object.entries(map)) {
    for (const entry of entries) {
      if (entry.card_id === cardId) out[Number(round)] = entry.payload;
    }
  }
  return out;
}

test("D-deck card batch web acceptance", {timeout: 600000}, async t => {
  const browser = await chromium.launch({
    ...(chrome ? {executablePath: chrome} : {channel: "chrome"}),
    headless: true,
  });
  t.after(() => browser.close());

  async function newPage() {
    const page = await browser.newPage({locale: "ja-JP", viewport: {width: 1280, height: 850}});
    const errors = [];
    page.on("pageerror", error => errors.push(error.message));
    await page.goto(h.BASE);
    await page.waitForFunction(() => typeof state !== "undefined" && state !== null && !busy);
    return {page, errors, api: h.apiFor(page)};
  }

  const settleTo = (api, view, predicate) =>
    h.advanceUntil(api, view, predicate, current => h.idleAction(current));

  async function playSetupOccupation(api, setupId, view) {
    return api("/api/play", {space: "lessons", detail: {PlayOccupation: {card_id: setupId}}});
  }

  async function testOccupationGain(id, good) {
    const {page, errors, api} = await newPage();
    try {
      let view = (await h.dealWithCards(api, {players: 2, cardIds: [id]})).view;
      view = await settleTo(api, view, current => current.legal.includes("lessons"));
      await h.reload(page);
      const before = h.owner(view);
      const played = await h.playOccupationWithUi(page, id);
      assert.deepEqual(played.payload.detail, {PlayOccupation: {card_id: id}});
      assert.ok(h.owner(played.view).played_cards.includes(id));
      const {amount} = id === "D096" || id === "D117" || id === "D109" ? {amount: id === "D109" ? 1 : 2} : {amount: 2};
      assert.equal(h.owner(played.view).supply[good], before.supply[good] + amount);
      assert.deepEqual(errors, []);
    } finally {
      await page.close();
    }
  }

  await t.test("D096: gain 2 wood on play at Lessons", async () => {
    await testOccupationGain("D096", "wood");
  });

  await t.test("D117: gain 2 wood on play at Lessons", async () => {
    await testOccupationGain("D117", "wood");
  });

  await t.test("D122: gain 2 clay on play at Lessons", async () => {
    await testOccupationGain("D122", "clay");
  });

  await t.test("D050: gain 6 food on play at Meeting Place", async () => {
    const {page, errors, api} = await newPage();
    try {
      let view = (await h.dealWithCards(api, {players: 2, cardIds: ["D050"]})).view;
      view = await settleTo(api, view, current => current.legal.includes("meeting_place"));
      await h.reload(page);
      const before = h.owner(view);
      const played = await h.playMinorWithUi(page, "D050");
      assert.deepEqual(played.payload.detail, {PlayMinor: {card_id: "D050"}});
      assert.ok(h.owner(played.view).played_cards.includes("D050"));
      assert.equal(h.owner(played.view).supply.food, before.supply.food + 6);
      assert.deepEqual(errors, []);
    } finally {
      await page.close();
    }
  });

  await t.test("D043: place 0/1/2/3 food on the next four round spaces", async () => {
    const {page, errors, api} = await newPage();
    try {
      const setup = h.setupOccupation("E2E_SETUP", {wood: 1, reed: 1});
      let view = (await h.dealWithCards(api, {
        players: 2, cardIds: ["D043", "E2E_SETUP"], overrides: {E2E_SETUP: setup},
      })).view;
      view = await settleTo(api, view, current => current.legal.includes("lessons"));
      view = await playSetupOccupation(api, "E2E_SETUP", view);
      view = await settleTo(api, view, current => current.legal.includes("meeting_place"));
      await h.reload(page);
      const before = h.owner(view);
      const playRound = view.public.round;
      const played = await h.playMinorWithUi(page, "D043");
      const after = h.owner(played.view);
      assert.ok(after.played_cards.includes("D043"));
      assert.equal(after.supply.wood, before.supply.wood - 1);
      assert.equal(after.supply.reed, before.supply.reed - 1);
      const deliveries = deliveriesOf(played.view, "D043");
      assert.deepEqual(
        Object.keys(deliveries).map(Number).sort((a, b) => a - b),
        [playRound + 2, playRound + 3, playRound + 4],
      );
      assert.deepEqual(
        [playRound + 2, playRound + 3, playRound + 4].map(round => deliveries[round]?.good?.amount),
        [1, 2, 3],
      );
      assert.deepEqual(errors, []);
    } finally {
      await page.close();
    }
  });

  await t.test("D057: place 1 food on every remaining round space", async () => {
    const {page, errors, api} = await newPage();
    try {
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
      const r = played.view.public.round;
      const deliveries = deliveriesOf(played.view, "D057");
      const expected = [];
      for (let round = r + 1; round <= 14; round++) expected.push(round);
      assert.deepEqual(Object.keys(deliveries).map(Number).sort((a, b) => a - b), expected);
      for (const round of expected) {
        assert.equal(deliveries[round].good.good, "food");
        assert.equal(deliveries[round].good.amount, 1);
      }
      assert.deepEqual(errors, []);
    } finally {
      await page.close();
    }
  });

  await t.test("D067: place grain on the next three listed rounds", async () => {
    const {page, errors, api} = await newPage();
    try {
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
      assert.ok(h.owner(played.view).played_cards.includes("D067"));
      assert.equal(h.owner(played.view).supply.wood, before.supply.wood - 1);
      const r = played.view.public.round;
      const targets = [4, 7, 9, 11, 13, 14].filter(round => round > r).slice(0, 3);
      const deliveries = deliveriesOf(played.view, "D067");
      assert.deepEqual(Object.keys(deliveries).map(Number).sort((a, b) => a - b), targets);
      for (const round of targets) {
        assert.equal(deliveries[round].good.good, "grain");
        assert.equal(deliveries[round].good.amount, 1);
      }
      assert.deepEqual(errors, []);
    } finally {
      await page.close();
    }
  });

  await t.test("D120: place 1 clay on rounds 6 through 14", async () => {
    const {page, errors, api} = await newPage();
    try {
      let view = (await h.dealWithCards(api, {players: 2, cardIds: ["D120"]})).view;
      view = await settleTo(api, view, current => current.legal.includes("lessons"));
      await h.reload(page);
      const played = await h.playOccupationWithUi(page, "D120");
      assert.ok(h.owner(played.view).played_cards.includes("D120"));
      const r = played.view.public.round;
      const expected = [6, 7, 8, 9, 10, 11, 12, 13, 14].filter(round => round > r);
      const deliveries = deliveriesOf(played.view, "D120");
      assert.deepEqual(Object.keys(deliveries).map(Number).sort((a, b) => a - b), expected);
      for (const round of expected) {
        assert.equal(deliveries[round].good.good, "clay");
        assert.equal(deliveries[round].good.amount, 1);
      }
      assert.deepEqual(errors, []);
    } finally {
      await page.close();
    }
  });

  await t.test("D126: load the seven-good stack on play", async () => {
    const {page, errors, api} = await newPage();
    try {
      let view = (await h.dealWithCards(api, {players: 2, cardIds: ["D126"]})).view;
      view = await settleTo(api, view, current => current.legal.includes("lessons"));
      await h.reload(page);
      const played = await h.playOccupationWithUi(page, "D126");
      assert.ok(h.owner(played.view).played_cards.includes("D126"));
      const stack = played.view.public.card_stacks?.["0:D126"];
      assert.ok(stack, "D126 occupies its own ordered stack");
      assert.deepEqual(stack.items, [
        {good: "wood"}, {good: "clay"}, {good: "reed"}, {good: "stone"},
        {good: "reed"}, {good: "clay"}, {good: "wood"},
      ]);
      assert.deepEqual(errors, []);
    } finally {
      await page.close();
    }
  });

  await t.test("D104: gain 1 wood and 1 food when plowing a new field", async () => {
    const {page, errors, api} = await newPage();
    try {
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
      assert.deepEqual(errors, []);
    } finally {
      await page.close();
    }
  });

  await t.test("D105: gain 1 food on the clay pit and 1 grain on a stone quarry", async () => {
    const {page, errors, api} = await newPage();
    try {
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
      assert.deepEqual(errors, []);
    } finally {
      await page.close();
    }
  });

  await t.test("D109: gain 1 wood on play and 2 food on Grain Utilization", async () => {
    const {page, errors, api} = await newPage();
    try {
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
      assert.deepEqual(errors, []);
    } finally {
      await page.close();
    }
  });

  await t.test("D118: place 6 wood and take 1 on each card played", async () => {
    const {page, errors, api} = await newPage();
    try {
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
      assert.deepEqual(errors, []);
    } finally {
      await page.close();
    }
  });
});
