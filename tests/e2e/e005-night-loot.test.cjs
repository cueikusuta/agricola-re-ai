"use strict";

// E005 — 夜の戦利品 / Night Loot (deck E, minor improvement)
//
// Printed text: cost 2 food, prerequisite none, 0 points.
// Immediately remove a total of 2 building resources of different types from
// accumulation spaces and add them to your supply. Do not place this card in
// front of you; put it into the left neighbor's hand.
//
// Note (P0 fixed in src/engine.rs): previously `dispatch_play_with_accumulations_and_space`
// passed `DispatchContext.accumulations = None`, making E005 a silent no-op that
// charged 2 food and took 0 resources.
// Note (P2): when 3+ distinct building resource types exist, `apply_e005_night_loot_auto`
// deterministically chooses Stone > Reed > Clay > Wood (no player-choice UI;
// `E005.json` records `decision_owner: "none"`).

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  BASE, finishHarvest, playMinor, playOccupation, readSave, saveReload, setupOccupation, start,
} = require("./support/verify-batch7.cjs");

const BUILDING_PRIORITY = ["stone", "reed", "clay", "wood"];
const SPACE_GOOD = {
  forest: "wood",
  copse: "wood",
  grove: "wood",
  clay_pit: "clay",
  hollow: "clay",
  reed_bank: "reed",
  western_quarry: "stone",
  eastern_quarry: "stone",
};
const PLAY_SPACES = ["meeting_place", "major_improvement"];
const NON_FOOD_SPACES = [
  "forest", "clay_pit", "reed_bank", "grain_seeds", "farmland", "meeting_place",
];
const QUIET_SPACES = [
  "day_laborer", "fishing", "forest", "clay_pit", "reed_bank",
  "grain_seeds", "farmland", "meeting_place",
];

function distinctBuildingTypes(accumulations) {
  const types = new Set();
  for (const [space, stock] of Object.entries(accumulations ?? {})) {
    if (stock >= 1 && SPACE_GOOD[space]) types.add(SPACE_GOOD[space]);
  }
  return types.size;
}

function expectedSelections(accumulations, count = 2) {
  const picked = [];
  for (const good of BUILDING_PRIORITY) {
    const candidates = Object.entries(accumulations ?? {})
      .filter(([space, stock]) => stock >= 1 && SPACE_GOOD[space] === good)
      .sort((a, b) => b[1] - a[1]);
    if (candidates.length > 0) {
      picked.push({space: candidates[0][0], good});
      if (picked.length === count) break;
    }
  }
  assert.equal(picked.length, count, "expected at least 2 distinct building resource types");
  return picked;
}

async function assertRejectedAtomically(ctx, view, space, reason) {
  assert.equal((view.detail_hints?.[space]?.minors ?? []).includes("E005"), false,
    `E005 must not be hinted legal (${reason})`);
  const before = (await ctx.api("/api/save", {})).save_text;
  const response = await ctx.page.request.post(new URL("/api/play", BASE).href, {
    data: {space, detail: {PlayMinor: {card_id: "E005"}}},
  });
  assert.equal(response.ok(), false, `E005 must be rejected (${reason})`);
  const after = (await ctx.api("/api/save", {})).save_text;
  assert.equal(after, before, `rejected E005 must keep state unchanged (${reason})`);
}

async function stepSpace(ctx, view, space) {
  if (space === "farmland") {
    const cell = view.detail_hints?.farmland?.plow_cells?.[0];
    if (Number.isInteger(cell)) {
      return ctx.api("/api/play", {space, detail: {Plow: {cell}}});
    }
  }
  return ctx.api("/api/play", {space, detail: "None"});
}

test("E005: Night Loot takes 2 distinct building resources from accumulations, pays 2 food, passes left", {
  timeout: 180000,
}, async t => {
  const ctx = await start(t, {players: 2, cardIds: ["E005"]});
  const {api, errors} = ctx;

  // Prefer a seed where major_improvement is not yet open in Round 1 so CPU P1
  // cannot immediately re-play E005 on the turn right after P0 occupies meeting_place.
  let view = ctx.view;
  for (let seed = ctx.seed; seed < ctx.seed + 32; seed++) {
    const trial = seed === ctx.seed ? ctx.view : await api("/api/new", {
      players: 2, seed, budget: 1, card_set: ctx.deal.card_set,
    });
    if (trial.hand.includes("E005") &&
      trial.public.workers_placed[0] === 0 &&
      trial.legal.includes("meeting_place") &&
      !trial.available.includes("major_improvement") &&
      distinctBuildingTypes(trial.public.accumulations) >= 2 &&
      trial.public.players[0].supply.food >= 2) {
      view = trial;
      break;
    }
  }
  assert.equal(view.public.round, 1, "expected Round 1 start for deterministic accumulation check");
  assert.equal(view.public.workers_placed[0], 0, "P0 must have remaining worker so Round 1 stays open");
  assert.equal(view.legal.includes("meeting_place"), true, "meeting_place must be legal in Round 1");
  assert.equal(view.available.includes("major_improvement"), false,
    "major_improvement should not be open in Round 1 for deterministic hand assertion");
  assert.equal(view.detail_hints.meeting_place.minors.includes("E005"), true,
    "E005 must be offered on meeting_place");

  const beforeSupply = {...view.public.players[0].supply};
  const beforeAcc = {...view.public.accumulations};
  const prevAction = view.last_actions[0];
  const expected = expectedSelections(beforeAcc, 2);
  const takenSpaces = new Set(expected.map(item => item.space));
  const takenGoods = new Set(expected.map(item => item.good));

  view = await playMinor(ctx, "E005", "meeting_place");
  assert.equal(view.public.round, 1, "Round 1 must stay open after P0 plays E005 on worker 1");
  const afterSupply = view.public.players[0].supply;
  const afterAcc = view.public.accumulations;

  assert.equal(afterSupply.food, beforeSupply.food - 2, "E005 costs 2 food");
  let totalBuildingDelta = 0;
  for (const good of BUILDING_PRIORITY) {
    const delta = afterSupply[good] - beforeSupply[good];
    const want = takenGoods.has(good) ? 1 : 0;
    assert.equal(delta, want, `${good} delta must be ${want}`);
    totalBuildingDelta += delta;
  }
  assert.equal(totalBuildingDelta, 2, "E005 must grant exactly 2 distinct building resources");
  assert.equal(afterSupply.grain, beforeSupply.grain, "grain unchanged");
  assert.equal(afterSupply.vegetable, beforeSupply.vegetable, "vegetable unchanged");

  // Account for any single accumulation space cleared by CPU P1 right after P0.
  const freshOpponentSpaces = new Set();
  for (const entry of view.last_actions) {
    if (prevAction && JSON.stringify(entry) === JSON.stringify(prevAction)) break;
    if (entry.kind === "work" && entry.player !== 0 && entry.space) {
      freshOpponentSpaces.add(entry.space);
    }
  }
  for (const {space} of expected) {
    if (freshOpponentSpaces.has(space)) continue;
    if (beforeAcc[space] === 1) {
      assert.equal(Object.prototype.hasOwnProperty.call(afterAcc, space), false,
        `${space} had stock 1 and must be cleared to absent after E005`);
    } else {
      assert.equal(afterAcc[space], beforeAcc[space] - 1,
        `${space} stock must decrease by 1`);
    }
  }
  for (const [space, stock] of Object.entries(beforeAcc)) {
    if (takenSpaces.has(space) || freshOpponentSpaces.has(space)) continue;
    assert.equal(afterAcc[space], stock, `${space} must be untouched by E005`);
  }

  assert.equal(view.public.players[0].played_cards.includes("E005"), false,
    "E005 is not kept in front of P0");
  assert.equal(view.hand.includes("E005"), false, "E005 leaves P0's hand");
  const save = await readSave(ctx);
  assert.equal(save.game.cards.hands[0].includes("E005"), false);
  assert.equal(save.game.cards.hands[1].includes("E005"), true,
    "E005 passes to left neighbor's hand (seat 1)");
  const savedPublic = JSON.stringify(save.game.public);

  await saveReload(ctx, loaded => {
    for (const good of ["food", ...BUILDING_PRIORITY]) {
      assert.equal(loaded.public.players[0].supply[good], afterSupply[good]);
    }
    assert.deepEqual(loaded.public.accumulations, afterAcc);
    assert.equal(loaded.public.players[0].played_cards.includes("E005"), false);
    assert.equal(loaded.hand.includes("E005"), false);
  });
  const reloadedSave = await readSave(ctx);
  assert.equal(reloadedSave.game.cards.hands[1].includes("E005"), true,
    "left neighbor retains E005 after save/reload");
  assert.equal(JSON.stringify(reloadedSave.game.public), savedPublic,
    "save/reload reproduces the same public state");
  assert.deepEqual(errors, []);
});

test("E005: rejects play with insufficient food (<2)", {
  timeout: 240000,
}, async t => {
  const ctx = await start(t, {players: 2, cardIds: ["E005"]});
  const {api, errors} = ctx;
  let view = ctx.view;
  let checked = false;

  for (let step = 0; step < 200; step++) {
    if (view.harvest) { view = await finishHarvest(api, view); continue; }
    assert.equal(view.decision, null, `unexpected decision ${view.decision?.type}`);
    assert.equal(view.public.finished, false, "game finished before insufficient-food check");
    const playSpace = PLAY_SPACES.find(s => view.legal.includes(s));
    if (view.public.players[0].supply.food < 2 &&
      distinctBuildingTypes(view.public.accumulations) >= 2 &&
      playSpace) {
      await assertRejectedAtomically(ctx, view, playSpace, "food < 2");
      checked = true;
      break;
    }
    const space = NON_FOOD_SPACES.find(id => view.legal.includes(id));
    assert.ok(space, `no non-food legal action at round ${view.public.round}`);
    view = await stepSpace(ctx, view, space);
  }
  assert.equal(checked, true, "verified insufficient-food rejection");
  assert.deepEqual(errors, []);
});

test("E005: rejects play when fewer than 2 distinct building resource types remain", {
  timeout: 240000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_E005_LOW", {food: 16, wood: 5, reed: 2});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E005", "E2E_SETUP_E005_LOW"],
    definitions: {E2E_SETUP_E005_LOW: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_E005_LOW");
  let checked = false;

  // Build 1 room and grow to 3 workers so P0 can drain non-wood building
  // resource spaces in the same round and still reach a minor-play space.
  for (let step = 0; step < 160 && view.public.players[0].family < 3; step++) {
    if (view.harvest) { view = await finishHarvest(api, view); continue; }
    assert.equal(view.decision, null, `unexpected decision ${view.decision?.type}`);
    const me = view.public.players[0];
    const rooms = me.farm.filter(c => c.tile === "Room").length;
    if (rooms < 3 && view.legal.includes("farm_expansion") &&
      (view.detail_hints?.farm_expansion?.room_cells ?? []).length > 0 &&
      me.supply.wood >= 5 && me.supply.reed >= 2) {
      view = await api("/api/play", {
        space: "farm_expansion",
        detail: {Build: {rooms: [view.detail_hints.farm_expansion.room_cells[0]], stables: []}},
      });
      continue;
    }
    if (rooms >= 3 && view.legal.includes("family_growth_with_room")) {
      view = await api("/api/play", {space: "family_growth_with_room", detail: "None"});
      continue;
    }
    const space = QUIET_SPACES.find(id => view.legal.includes(id));
    assert.ok(space, `no setup action at round ${view.public.round}`);
    view = await stepSpace(ctx, view, space);
  }
  assert.ok(view.public.players[0].family >= 3, "grew to 3 workers to drain accumulation types");

  for (let step = 0; step < 240; step++) {
    if (view.harvest) { view = await finishHarvest(api, view); continue; }
    assert.equal(view.decision, null, `unexpected decision ${view.decision?.type}`);
    assert.equal(view.public.finished, false, "game finished before low-types check");
    const playSpace = PLAY_SPACES.find(s => view.legal.includes(s));
    if (distinctBuildingTypes(view.public.accumulations) < 2 &&
      view.public.players[0].supply.food >= 2 &&
      playSpace) {
      await assertRejectedAtomically(ctx, view, playSpace, "<2 distinct building resource types");
      checked = true;
      break;
    }
    const drain = ["eastern_quarry", "western_quarry", "reed_bank", "clay_pit"]
      .find(id => view.legal.includes(id) && (view.public.accumulations[id] ?? 0) >= 1);
    const space = drain ?? QUIET_SPACES.find(id => view.legal.includes(id));
    assert.ok(space, `no drain/quiet action at round ${view.public.round}`);
    view = await stepSpace(ctx, view, space);
  }
  assert.equal(checked, true, "verified insufficient distinct building resource types rejection");
  assert.deepEqual(errors, []);
});
