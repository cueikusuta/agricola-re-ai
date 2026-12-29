"use strict";

// Batch 1 card acceptance through the real browser UI. The deal and turn
// progression are driven through the real Web API; every card play and card
// trigger below is performed through the rendered controls.

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {chromium} = require("playwright-core");
const {
  BASE,
  BUILDING_SPACES,
  WOOD_SPACES,
  advanceUntil,
  apiFor,
  dealWithCards,
  fillPasture,
  finishHarvestApi,
  idleAction,
  openSpace,
  owner,
  placeWithUi,
  playMinorWithUi,
  playOccupationWithUi,
  reload,
  setupOccupation,
  uiPost,
} = require("./support/card-batch1.cjs");

const base = BASE;
const chrome = process.env.AGRICOLA_CHROME_BIN;

const GOOD_OF_SPACE = {
  forest: "wood",
  copse: "wood",
  grove: "wood",
  clay_pit: "clay",
  hollow: "clay",
  reed_bank: "reed",
  western_quarry: "stone",
  eastern_quarry: "stone",
};

test("card batch1 web acceptance", {timeout: 900000}, async t => {
  const browser = await chromium.launch({
    ...(chrome ? {executablePath: chrome} : {channel: "chrome"}),
    headless: true,
  });
  t.after(() => browser.close());

  async function newPage() {
    const page = await browser.newPage({locale: "ja-JP", viewport: {width: 1280, height: 850}});
    const errors = [];
    page.on("pageerror", error => errors.push(error.message));
    await page.goto(base);
    await page.waitForFunction(() => !!state && !busy);
    return {page, errors};
  }

  async function lessonsRun(api, view, cardId) {
    view = await advanceUntil(api, view, v => v.legal.includes("lessons"), v => idleAction(v));
    return api("/api/play", {space: "lessons", detail: {PlayOccupation: {card_id: cardId}}});
  }

  await t.test("B048: choose the wood cost and trigger a wood space", async () => {
    const {page, errors} = await newPage();
    try {
      const api = apiFor(page);
      const setup = setupOccupation("E2E_SETUP", {wood: 4, stone: 1});
      let view = (await dealWithCards(api, {
        players: 2, cardIds: ["B048", "E2E_SETUP"], overrides: {E2E_SETUP: setup},
      })).view;
      view = await lessonsRun(api, view, "E2E_SETUP");
      view = await advanceUntil(api, view, v => v.legal.includes("meeting_place"), v => idleAction(v));
      const before = owner(view);
      await reload(page);
      await openSpace(page, "meeting_place");
      await page.locator("#minor").selectOption("B048");
      await page.locator("#coopPayment").selectOption("0");
      const played = await uiPost(page, "/api/play", () => page.locator("#confirm").click());
      assert.deepEqual(played.payload.detail, {
        PlayMinorCostOption: {card_id: "B048", cost_option: 0},
      });
      assert.equal(owner(played.view).supply.wood, before.supply.wood - 2);
      assert.equal(played.view.public.card_accumulations["0"]["B048"].food, 2);
      view = await advanceUntil(
        api, played.view,
        v => WOOD_SPACES.some(space => v.legal.includes(space)),
        v => idleAction(v, WOOD_SPACES));
      await reload(page);
      const space = WOOD_SPACES.find(id => view.legal.includes(id));
      const pre = owner(view);
      const used = await placeWithUi(page, space);
      assert.equal(owner(used.view).supply.food, pre.supply.food + 1);
      assert.equal(used.view.public.card_accumulations["0"]["B048"].food, 1);
      assert.deepEqual(errors, []);
    } finally {
      await page.close();
    }
  });

  await t.test("B048: pay 1 stone instead of 2 wood", async () => {
    const {page, errors} = await newPage();
    try {
      const api = apiFor(page);
      const setup = setupOccupation("E2E_SETUP", {wood: 4, stone: 1});
      let view = (await dealWithCards(api, {
        players: 2, cardIds: ["B048", "E2E_SETUP"], overrides: {E2E_SETUP: setup},
      })).view;
      view = await lessonsRun(api, view, "E2E_SETUP");
      view = await advanceUntil(api, view, v => v.legal.includes("meeting_place"), v => idleAction(v));
      const before = owner(view);
      await reload(page);
      await openSpace(page, "meeting_place");
      await page.locator("#minor").selectOption("B048");
      await page.locator("#coopPayment").selectOption("1");
      const played = await uiPost(page, "/api/play", () => page.locator("#confirm").click());
      assert.deepEqual(played.payload.detail, {
        PlayMinorCostOption: {card_id: "B048", cost_option: 1},
      });
      assert.equal(owner(played.view).supply.stone, before.supply.stone - 1);
      assert.equal(owner(played.view).supply.wood, before.supply.wood);
      assert.equal(played.view.public.card_accumulations["0"]["B048"].food, 2);
      assert.deepEqual(errors, []);
    } finally {
      await page.close();
    }
  });

  await t.test("B055: place 3 food and move 1 to supply from a wood space", async () => {
    const {page, errors} = await newPage();
    try {
      const api = apiFor(page);
      const setup1 = setupOccupation("E2E_SETUP1", {food: 2});
      const setup2 = setupOccupation("E2E_SETUP2", {});
      let view = (await dealWithCards(api, {
        players: 2,
        cardIds: ["B055", "E2E_SETUP1", "E2E_SETUP2"],
        overrides: {E2E_SETUP1: setup1, E2E_SETUP2: setup2},
      })).view;
      view = await lessonsRun(api, view, "E2E_SETUP1");
      view = await lessonsRun(api, view, "E2E_SETUP2");
      view = await advanceUntil(api, view, v => v.legal.includes("meeting_place"), v => idleAction(v));
      await reload(page);
      const played = await playMinorWithUi(page, "B055");
      assert.equal(played.view.public.card_accumulations["0"]["B055"].food, 3);
      view = await advanceUntil(
        api, played.view,
        v => WOOD_SPACES.some(space => v.legal.includes(space)),
        v => idleAction(v, WOOD_SPACES));
      await reload(page);
      const space = WOOD_SPACES.find(id => view.legal.includes(id));
      const pre = owner(view);
      const used = await placeWithUi(page, space);
      assert.equal(owner(used.view).supply.food, pre.supply.food + 1);
      assert.equal(used.view.public.card_accumulations["0"]["B055"].food, 2);
      assert.deepEqual(errors, []);
    } finally {
      await page.close();
    }
  });

  await t.test("B124: gain 2 stone from a newly enclosed pasture", async () => {
    const {page, errors} = await newPage();
    try {
      const api = apiFor(page);
      const setup = setupOccupation("E2E_SETUP", {wood: 4});
      let view = (await dealWithCards(api, {
        players: 2, cardIds: ["B124", "E2E_SETUP"], overrides: {E2E_SETUP: setup},
      })).view;
      view = await lessonsRun(api, view, "E2E_SETUP");
      view = await advanceUntil(api, view, v => v.legal.includes("lessons"), v => idleAction(v));
      await reload(page);
      view = (await playOccupationWithUi(page, "B124")).view;
      assert.ok(owner(view).played_cards.includes("B124"));
      view = await advanceUntil(api, view, v => v.legal.includes("fencing"), v => idleAction(v));
      const before = owner(view);
      await reload(page);
      await openSpace(page, "fencing");
      await fillPasture(page);
      const played = await uiPost(page, "/api/play", () => page.locator("#confirm").click());
      assert.equal(owner(played.view).supply.stone, before.supply.stone + 2);
      assert.equal(owner(played.view).supply.wood, before.supply.wood - 4);
      assert.ok(owner(played.view).pastures.length >= 1);
      assert.deepEqual(errors, []);
    } finally {
      await page.close();
    }
  });

  await t.test("B130: pay 1 food to move the same worker from Grain Utilization to Fencing", async () => {
    const {page, errors} = await newPage();
    try {
      const api = apiFor(page);
      const setup = setupOccupation("E2E_SETUP", {wood: 4, clay: 4, food: 8, grain: 1});
      let view = (await dealWithCards(api, {
        players: 3, cardIds: ["B130", "E064", "E2E_SETUP"], overrides: {E2E_SETUP: setup},
      })).view;
      view = await lessonsRun(api, view, "E2E_SETUP");
      view = await advanceUntil(api, view, v => v.legal.includes("lessons"), v => idleAction(v));
      await reload(page);
      view = (await playOccupationWithUi(page, "B130")).view;
      assert.ok(owner(view).played_cards.includes("B130"));
      view = await advanceUntil(api, view, v => v.legal.includes("meeting_place"), v => idleAction(v));
      await reload(page);
      view = (await playMinorWithUi(page, "E064")).view;
      assert.ok(owner(view).played_cards.includes("E064"));
      view = await advanceUntil(api, view, v => v.legal.includes("farmland"), v => idleAction(v));
      view = await api("/api/play", {space: "farmland", detail: {Plow: {cell: 2}}});
      for (let step = 0; step < 160; step++) {
        if (view.harvest) {
          view = await finishHarvestApi(api, view);
          continue;
        }
        if (view.decision) throw new Error(`unexpected decision ${view.decision.type}`);
        const ready = view.legal.includes("grain_utilization") && view.legal.includes("fencing");
        if (ready && view.public.start_player !== 1) break;
        if (ready && view.legal.includes("meeting_place")) {
          view = await api("/api/play", {space: "meeting_place", detail: "None"});
          continue;
        }
        const action = idleAction(view, ["meeting_place"]);
        assert.ok(action, `no idle action during B130 setup at round ${view.public.round}`);
        view = await api("/api/play", {space: action[0], detail: "None"});
      }
      await reload(page);
      await openSpace(page, "grain_utilization");
      await page.locator("#typedBakingMode").selectOption("sources");
      await page.locator("#typedBake0").fill("1");
      const sown = await uiPost(page, "/api/play", () => page.locator("#confirm").click());
      assert.equal(sown.view.decision?.type, "b130_fences");
      assert.match(await page.locator("#notice").textContent(), /汎農/);
      await page.locator("#b130FencesDecision").click();
      await page.locator("#editor").waitFor({state: "visible"});
      await fillPasture(page);
      const moved = await uiPost(page, "/api/decision", () => page.locator("#confirm").click());
      const player = owner(moved.view);
      assert.equal(moved.view.decision, null);
      assert.equal(player.supply.food, owner(sown.view).supply.food - 1);
      assert.equal(player.supply.wood, owner(sown.view).supply.wood - 4);
      assert.ok(player.pastures.length >= 1);
      assert.ok(moved.view.public.used.includes("fencing"));
      assert.equal(moved.view.public.used.includes("grain_utilization"), false);
      assert.deepEqual(errors, []);
    } finally {
      await page.close();
    }
  });

  await t.test("B162: exact 2/3/4 wood takes grant the bonus wood and food", async () => {
    const {page, errors} = await newPage();
    try {
      const api = apiFor(page);
      let view = (await dealWithCards(api, {players: 4, cardIds: ["B162"]})).view;
      view = await advanceUntil(api, view, v => v.legal.includes("lessons"), v => idleAction(v));
      await reload(page);
      const played = await playOccupationWithUi(page, "B162");
      assert.ok(owner(played.view).played_cards.includes("B162"));
      const targetSpace = v => WOOD_SPACES.find(space =>
        v.legal.includes(space) && [2, 3, 4].includes(v.public.accumulations[space]));
      view = await advanceUntil(
        api, played.view, v => Boolean(targetSpace(v)), v => idleAction(v, WOOD_SPACES));
      await reload(page);
      const space = targetSpace(view);
      const pile = view.public.accumulations[space];
      const before = owner(view);
      const used = await placeWithUi(page, space);
      const after = owner(used.view);
      assert.equal(after.supply.wood, before.supply.wood + pile + 1);
      assert.equal(after.supply.food, before.supply.food + ((pile === 2 || pile === 4) ? 1 : 0));
      assert.deepEqual(errors, []);
    } finally {
      await page.close();
    }
  });

  await t.test("C061: exchange a remaining grain after baking for 2 food and 1 bonus point", async () => {
    const {page, errors} = await newPage();
    try {
      const api = apiFor(page);
      const setup = setupOccupation("E2E_SETUP", {clay: 4, grain: 2, food: 8});
      let view = (await dealWithCards(api, {
        players: 2, cardIds: ["C061", "E2E_SETUP"], overrides: {E2E_SETUP: setup},
      })).view;
      view = await lessonsRun(api, view, "E2E_SETUP");
      view = await advanceUntil(api, view, v => v.legal.includes("meeting_place"), v => idleAction(v));
      await reload(page);
      const played = await playMinorWithUi(page, "C061");
      assert.ok(owner(played.view).played_cards.includes("C061"));
      assert.equal(owner(played.view).supply.clay, 3);
      view = await advanceUntil(api, played.view, v => v.legal.includes("major_improvement"), v => idleAction(v));
      await reload(page);
      await openSpace(page, "major_improvement");
      await page.locator("#buyKind").selectOption("major");
      await page.locator("#buy").selectOption("fireplace2");
      const bought = await uiPost(page, "/api/play", () => page.locator("#confirm").click());
      assert.ok(owner(bought.view).improvements.includes("fireplace2"));
      assert.equal(owner(bought.view).supply.clay, 1);
      view = await advanceUntil(api, bought.view, v => v.legal.includes("grain_utilization"), v => idleAction(v));
      const before = owner(view);
      await reload(page);
      await openSpace(page, "grain_utilization");
      if (await page.locator("#typedBakingMode").count()) {
        await page.locator("#typedBakingMode").selectOption("legacy");
      }
      await page.locator("#baking").fill("fireplace2:1");
      const baked = await uiPost(page, "/api/play", () => page.locator("#confirm").click());
      assert.equal(baked.view.decision?.type, "after_bake_bread_optional_exchange");
      assert.equal(baked.view.decision?.source_card, "C061");
      assert.match(await page.locator("#notice").textContent(), /パンを焼いた後/);
      const accepted = await uiPost(page, "/api/decision", () =>
        page.locator("#afterBakeExchangeAccept").click());
      assert.equal(accepted.payload.confirmed, true);
      const player = owner(accepted.view);
      assert.equal(player.supply.grain, before.supply.grain - 2);
      assert.equal(player.supply.food, before.supply.food + 4);
      assert.equal(accepted.view.standings.scores[0].categories.bonus_points, 1);
      assert.deepEqual(errors, []);
    } finally {
      await page.close();
    }
  });

  await t.test("C068: gain 1 vegetable when another occupation is played", async () => {
    const {page, errors} = await newPage();
    try {
      const api = apiFor(page);
      const setup1 = setupOccupation("E2E_SETUP1", {wood: 2, food: 2});
      const setup2 = setupOccupation("E2E_SETUP2", {});
      let view = (await dealWithCards(api, {
        players: 2,
        cardIds: ["C068", "E2E_SETUP1", "E2E_SETUP2"],
        overrides: {E2E_SETUP1: setup1, E2E_SETUP2: setup2},
      })).view;
      view = await lessonsRun(api, view, "E2E_SETUP1");
      view = await advanceUntil(api, view, v => v.legal.includes("meeting_place"), v => idleAction(v));
      const beforePlay = owner(view);
      await reload(page);
      const played = await playMinorWithUi(page, "C068");
      assert.ok(owner(played.view).played_cards.includes("C068"));
      const before = owner(played.view);
      assert.equal(before.supply.wood, beforePlay.supply.wood - 2);
      view = await advanceUntil(api, played.view, v => v.legal.includes("lessons"), v => idleAction(v));
      await reload(page);
      const occupation = await playOccupationWithUi(page, "E2E_SETUP2");
      assert.equal(owner(occupation.view).supply.vegetable, before.supply.vegetable + 1);
      assert.equal(owner(occupation.view).supply.food, before.supply.food - 1);
      assert.deepEqual(errors, []);
    } finally {
      await page.close();
    }
  });

  await t.test("C120: place 8 clay and move 1 clay out when storing grain", async () => {
    const {page, errors} = await newPage();
    try {
      const api = apiFor(page);
      const setup = setupOccupation("E2E_SETUP", {food: 4});
      let view = (await dealWithCards(api, {
        players: 2, cardIds: ["C120", "E2E_SETUP"], overrides: {E2E_SETUP: setup},
      })).view;
      view = await lessonsRun(api, view, "E2E_SETUP");
      view = await advanceUntil(api, view, v => v.legal.includes("lessons"), v => idleAction(v));
      const before = owner(view);
      await reload(page);
      const played = await playOccupationWithUi(page, "C120");
      assert.equal(owner(played.view).supply.food, before.supply.food - 2);
      assert.equal(played.view.public.card_accumulations["0"]["C120"].clay, 8);
      view = await advanceUntil(api, played.view, v => v.legal.includes("grain_seeds"), v => idleAction(v));
      const beforeGrain = owner(view);
      await reload(page);
      const grain = await placeWithUi(page, "grain_seeds");
      const player = owner(grain.view);
      assert.equal(player.supply.grain, beforeGrain.supply.grain + 1);
      assert.equal(player.supply.clay, beforeGrain.supply.clay + 1);
      assert.equal(grain.view.public.card_accumulations["0"]["C120"].clay, 7);
      assert.deepEqual(errors, []);
    } finally {
      await page.close();
    }
  });

  await t.test("D100: a 4-point scoring category adds a bonus point", async () => {
    const {page, errors} = await newPage();
    try {
      const api = apiFor(page);
      const plow = {
        id: "E2E_PLOW",
        kind: "minor_improvement",
        cost: [],
        points: 0,
        effects: [{OnPlayPlowField: {fields: 5, adjacent: false, vegetable_only: false}}],
      };
      let view = (await dealWithCards(api, {
        players: 2, cardIds: ["D100", "E2E_PLOW"], overrides: {E2E_PLOW: plow},
      })).view;
      view = await advanceUntil(api, view, v => v.legal.includes("meeting_place"), v => idleAction(v));
      view = await api("/api/play", {space: "meeting_place", detail: {PlayMinor: {card_id: "E2E_PLOW"}}});
      const before = view.standings.scores[0];
      assert.equal(before.categories.fields, 4);
      assert.equal(before.categories.card_bonus, 0);
      view = await advanceUntil(api, view, v => v.legal.includes("lessons"), v => idleAction(v));
      await reload(page);
      const played = await playOccupationWithUi(page, "D100");
      assert.ok(owner(played.view).played_cards.includes("D100"));
      const after = played.view.standings.scores[0];
      assert.equal(after.categories.card_bonus, 1);
      assert.equal(after.total, before.total + 1);
      assert.deepEqual(errors, []);
    } finally {
      await page.close();
    }
  });

  await t.test("D108: convert 1 stone into 3 food during the feeding phase", async () => {
    const {page, errors} = await newPage();
    try {
      const api = apiFor(page);
      const setup = setupOccupation("E2E_SETUP", {stone: 1, food: 8});
      let view = (await dealWithCards(api, {
        players: 2, cardIds: ["D108", "E2E_SETUP"], overrides: {E2E_SETUP: setup},
      })).view;
      view = await lessonsRun(api, view, "E2E_SETUP");
      view = await advanceUntil(api, view, v => v.legal.includes("lessons"), v => idleAction(v));
      await reload(page);
      const played = await playOccupationWithUi(page, "D108");
      assert.ok(owner(played.view).played_cards.includes("D108"));
      view = await advanceUntil(
        api, played.view,
        v => v.harvest?.phase === "feeding",
        v => idleAction(v));
      const before = owner(view);
      assert.equal(before.supply.stone, 1);
      await reload(page);
      await page.locator("#actions").getByRole("button", {name: "収穫の詳細を指定", exact: true}).click();
      await page.locator("#editor").waitFor({state: "visible"});
      assert.equal(await page.locator("#d108Exchange").count(), 1);
      await page.locator("#d108Exchange").check();
      const feeding = await uiPost(page, "/api/harvest", () => page.locator("#confirm").click());
      assert.equal(feeding.payload.feeding.d108_exchange, true);
      assert.equal(feeding.view.harvest.phase, "breeding");
      await page.locator("#actions").getByRole("button", {name: "収穫の詳細を指定", exact: true}).click();
      await page.locator("#editor").waitFor({state: "visible"});
      const done = await uiPost(page, "/api/harvest", () => page.locator("#confirm").click());
      assert.equal(done.view.harvest, null);
      const player = owner(done.view);
      assert.equal(player.supply.stone, 0);
      assert.equal(player.supply.food, before.supply.food + 3 - 4);
      assert.deepEqual(errors, []);
    } finally {
      await page.close();
    }
  });

  await t.test("D146: taking 4+ of a building resource grants 1 extra and 1 food", async () => {
    const {page, errors} = await newPage();
    try {
      const api = apiFor(page);
      let view = (await dealWithCards(api, {players: 4, cardIds: ["D146"]})).view;
      view = await advanceUntil(api, view, v => v.legal.includes("lessons"), v => idleAction(v));
      await reload(page);
      const played = await playOccupationWithUi(page, "D146");
      assert.ok(owner(played.view).played_cards.includes("D146"));
      const findTarget = v => BUILDING_SPACES.find(space =>
        v.legal.includes(space) && (v.public.accumulations[space] ?? 0) >= 4);
      view = await advanceUntil(
        api, played.view, v => Boolean(findTarget(v)), v => idleAction(v, BUILDING_SPACES));
      await reload(page);
      const space = findTarget(view);
      const pile = view.public.accumulations[space];
      const before = owner(view);
      const good = GOOD_OF_SPACE[space];
      const used = await placeWithUi(page, space);
      const after = owner(used.view);
      assert.equal(after.supply[good], before.supply[good] + pile + 1);
      assert.equal(after.supply.food, before.supply.food + 1);
      assert.deepEqual(errors, []);
    } finally {
      await page.close();
    }
  });

  await t.test("D165: using the Sheep Market beside the owner's worker grants 1 boar", async () => {
    const {page, errors} = await newPage();
    try {
      const api = apiFor(page);
      const setup = setupOccupation("E2E_SETUP", {wood: 24, clay: 6, reed: 3, stone: 4, food: 24});
      let view = (await dealWithCards(api, {
        players: 4, cardIds: ["D165", "E2E_SETUP"], overrides: {E2E_SETUP: setup},
      })).view;
      view = await lessonsRun(api, view, "E2E_SETUP");
      view = await advanceUntil(api, view, v => v.legal.includes("lessons"), v => idleAction(v));
      await reload(page);
      view = (await playOccupationWithUi(page, "D165")).view;
      const neighborsOf = revealed => {
        const index = revealed.indexOf("sheep_market");
        if (index < 0) return [];
        return [revealed[index - 1], revealed[index + 1]].filter(Boolean);
      };
      const playNeighbor = async (space, current) => {
        if (space === "major_improvement") {
          const hint = current.detail_hints?.major_improvement?.improvements?.[0];
          const improvement = typeof hint === "string" ? hint : "fireplace2";
          return api("/api/play", {space, detail: {Buy: {improvement, instant_bake: 0}}});
        }
        if (space === "grain_utilization") {
          return api("/api/play", {space, detail: {Sow: {plantings: [], bake: 0}}});
        }
        if (space === "cultivation") {
          const cell = current.detail_hints?.cultivation?.plow_cells?.[0];
          return api("/api/play", {space, detail: {Cultivate: {plow: cell ?? null, plantings: []}}});
        }
        if (space === "fencing") {
          await reload(page);
          await openSpace(page, "fencing");
          await fillPasture(page);
          const res = await uiPost(page, "/api/play", () => page.locator("#confirm").click());
          return res.view;
        }
        return api("/api/play", {space, detail: "None"});
      };
      const PLAYABLE_NEIGHBORS = [
        "major_improvement", "grain_utilization", "cultivation", "fencing",
        "western_quarry", "eastern_quarry", "vegetable_seeds",
        "family_growth_with_room", "family_growth_no_room",
        "pig_market", "cattle_market",
      ];
      let neighborPlacements = 0;
      let done = false;
      for (let step = 0; step < 400 && !done; step++) {
        if (view.harvest) {
          view = await finishHarvestApi(api, view);
          continue;
        }
        if (view.decision) throw new Error(`unexpected decision ${view.decision.type}`);
        if (owner(view).pet === "boar") {
          done = true;
          break;
        }
        const revealed = view.public.revealed || [];
        const ours = view.public.used_by_player?.[0] ?? [];
        const neighbors = neighborsOf(revealed)
          .filter(space => PLAYABLE_NEIGHBORS.includes(space));
        const held = neighbors.find(space => ours.includes(space));
        if (held && view.legal.includes("sheep_market")) {
          const sheep = view.public.animal_accumulations?.sheep_market ?? 0;
          await reload(page);
          await openSpace(page, "sheep_market");
          await page.locator("#discard").fill(String(sheep || 1));
          const used = await uiPost(page, "/api/play", () => page.locator("#confirm").click());
          assert.equal(owner(used.view).pet, "boar");
          done = true;
          break;
        }
        const freeNeighbor = view.legal.includes("sheep_market") ? neighbors.find(
          space => !ours.includes(space) && view.legal.includes(space)) : undefined;
        if (freeNeighbor) {
          neighborPlacements += 1;
          view = await playNeighbor(freeNeighbor, view);
          continue;
        }
        const action = idleAction(view, ["sheep_market", ...neighbors]);
        assert.ok(action, `no idle action at round ${view.public.round}; legal=${JSON.stringify(view.legal)}; revealed=${JSON.stringify(revealed)}; neighbors=${JSON.stringify(neighbors)}; placements=${neighborPlacements}`);
        view = await api("/api/play", {space: action[0], detail: "None"});
      }
      assert.ok(done, `D165 did not trigger within the step budget (placements=${neighborPlacements}, revealed=${JSON.stringify(view.public.revealed ?? [])})`);
      assert.deepEqual(errors, []);
    } finally {
      await page.close();
    }
  });

  await t.test("E045: schedule 1 food on the remaining even round spaces", async () => {
    const {page, errors} = await newPage();
    try {
      const api = apiFor(page);
      const setup = setupOccupation("E2E_SETUP", {wood: 2});
      let view = (await dealWithCards(api, {
        players: 2, cardIds: ["E045", "E2E_SETUP"], overrides: {E2E_SETUP: setup},
      })).view;
      view = await lessonsRun(api, view, "E2E_SETUP");
      view = await advanceUntil(api, view, v => v.legal.includes("meeting_place"), v => idleAction(v));
      await reload(page);
      const played = await playMinorWithUi(page, "E045");
      const player = owner(played.view);
      assert.ok(player.played_cards.includes("E045"));
      const round = played.view.public.round;
      const expected = [];
      for (let r = round + 1; r <= 14; r++) if (r % 2 === 0) expected.push(r);
      const deliveries = player.round_space_deliveries;
      const rounds = Object.keys(deliveries).map(Number).sort((a, b) => a - b);
      assert.deepEqual(rounds, expected);
      for (const r of expected) {
        const entries = deliveries[String(r)];
        assert.equal(entries.length, 1);
        assert.match(JSON.stringify(entries[0]), /"food"/);
        assert.match(JSON.stringify(entries[0]), /"amount":1/);
      }
      assert.deepEqual(errors, []);
    } finally {
      await page.close();
    }
  });

  await t.test("E056: as last in turn order, move 1 food from the card at round start", async () => {
    const {page, errors} = await newPage();
    try {
      const api = apiFor(page);
      const deal = await dealWithCards(api, {
        players: 2,
        cardIds: ["E056"],
        accept: view => view.public.start_player === 1,
      });
      let view = deal.view;
      view = await advanceUntil(
        api, view, v => v.legal.includes("major_improvement"),
        v => idleAction(v, ["meeting_place"]));
      await reload(page);
      await openSpace(page, "major_improvement");
      await page.locator("#buyKind").selectOption("minor");
      await page.locator("#minor").selectOption("E056");
      const played = await uiPost(page, "/api/play", () => page.locator("#confirm").click());
      assert.ok(owner(played.view).played_cards.includes("E056"));
      assert.equal(played.view.public.card_accumulations["0"]["E056"].food, 4);
      view = played.view;
      const stock = v => v.public.card_accumulations?.["0"]?.["E056"]?.food ?? 0;
      let observed = false;
      for (let step = 0; step < 160 && !observed; step++) {
        if (view.harvest) {
          const previousRound = view.public.round;
          const previousStock = stock(view);
          view = await finishHarvestApi(api, view);
          if (view.public.round > previousRound) {
            assert.equal(stock(view), previousStock - 1,
              "E056 must move 1 food at the round start when the owner is last in turn order");
            observed = true;
          }
          continue;
        }
        if (view.decision) throw new Error(`unexpected decision ${view.decision.type}`);
        const action = idleAction(view, ["meeting_place"]);
        assert.ok(action, "no idle action");
        const previousRound = view.public.round;
        const previousStock = stock(view);
        view = await api("/api/play", {space: action[0], detail: "None"});
        if (view.public.round > previousRound) {
          assert.equal(stock(view), previousStock - 1,
            "E056 must move 1 food at the round start when the owner is last in turn order");
          observed = true;
        }
      }
      assert.ok(observed, "E056 never reached a round start");
      assert.deepEqual(errors, []);
    } finally {
      await page.close();
    }
  });

  await t.test("E114: building the first stable grants 1 grain", async () => {
    const {page, errors} = await newPage();
    try {
      const api = apiFor(page);
      const setup = setupOccupation("E2E_SETUP", {wood: 2});
      let view = (await dealWithCards(api, {
        players: 2, cardIds: ["E114", "E2E_SETUP"], overrides: {E2E_SETUP: setup},
      })).view;
      view = await lessonsRun(api, view, "E2E_SETUP");
      view = await advanceUntil(api, view, v => v.legal.includes("lessons"), v => idleAction(v));
      await reload(page);
      const played = await playOccupationWithUi(page, "E114");
      assert.ok(owner(played.view).played_cards.includes("E114"));
      view = await advanceUntil(api, played.view, v => v.legal.includes("farm_expansion"), v => idleAction(v));
      const cell = view.detail_hints?.farm_expansion?.stable_cells?.[0] ?? 2;
      const before = owner(view);
      await reload(page);
      await openSpace(page, "farm_expansion");
      await page.locator("#stables").fill(String(cell));
      const built = await uiPost(page, "/api/play", () => page.locator("#confirm").click());
      const player = owner(built.view);
      assert.equal(player.supply.grain, before.supply.grain + 1);
      assert.equal(player.supply.wood, before.supply.wood - 2);
      assert.equal(player.farm[cell].stable, true);
      assert.deepEqual(errors, []);
    } finally {
      await page.close();
    }
  });
});
