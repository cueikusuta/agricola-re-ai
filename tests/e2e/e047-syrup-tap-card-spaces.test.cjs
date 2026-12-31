"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {driveUntil, finishHarvest, playMinor, playOccupation, saveReload, setupOccupation, start} =
  require("./support/verify-batch7.cjs");

// E047 樹液採取器 (Syrup Tap) — Web-route proof for the two card-hosted wood
// spaces that the merged browser evidence (PR #4513) left unproven:
// - C162 森林所有者's `forest_owner` (owner use grants 4 wood; the C162 browser
//   test does not play E047 and the E047 Rust ForestOwner test injects a
//   pre-played fixture),
// - A162 森の監督者's `forest_clay_gap` (owner-only gap between Forest and Clay
//   Pit; one use grants 3 wood + 2 clay; no test exercised the gap trigger at
//   all).
// Both spaces are in the implemented trigger list (`src/cards/per_card/e047.rs`).
// Everything here runs the real registry cards through the live engine and the
// browser UI (normal deal, real costs, real placements, canonical save/reload);
// synthetic setup occupations only supply E047's printed cost (1 wood + 1
// stone) and harvest food, plus one post-play OnPlayGain wood grant used as the
// card-inflow negative (wood granted by a card is not "gained from an action
// space", BGG thread 3448283).
const CARD = "E047";
const TRIGGER_SPACES = ["forest", "copse", "grove", "forest_clay_gap", "forest_owner"];
const owner = v => v.public.players[0];
const quietNonWood = [
  "reed_bank", "hollow", "grain_seeds", "western_quarry", "eastern_quarry",
  "vegetable_seeds",
];
const foodNonWood = ["fishing", "traveling_players", "day_laborer"];
const nonFoodNonWood = v => {
  const id = quietNonWood.find(s => v.legal.includes(s));
  if (id) return [id, "None"];
  if (v.legal.includes("meeting_place") && !(v.public.accumulations.meeting_place > 0)) {
    return ["meeting_place", "None"];
  }
  return null;
};
const fallbackNonWood = v => {
  const id = foodNonWood.find(s => v.legal.includes(s));
  return id ? [id, "None"] : null;
};
const quiet = v => nonFoodNonWood(v) ?? fallbackNonWood(v);
// Post-E047 filler fallback: an extra seat-0 action on a not-yet-used trigger
// space is legal play, but it must be counted into the round's expected E047
// food (the callers track `gains` for exactly that).
const countedTriggerFallback = (v, usedBySeat0) => {
  const id = TRIGGER_SPACES.find(s => v.legal.includes(s) && !usedBySeat0.has(s));
  return id ? [id, "None"] : null;
};
const ready = (v, space) => v.legal.includes(space) && v.public.workers_placed[0] === 0 &&
  v.public.active_player === 0 && !v.harvest && !v.decision;
const readyLessons = v => ready(v, "lessons") || ready(v, "extra_lessons");
const lessonsOf = v => v.legal.includes("lessons") ? "lessons" : "extra_lessons";

function e047Records(v, seat = 0) {
  return Object.entries(v.public.players[seat].round_space_deliveries ?? {})
    .flatMap(([round, entries]) => entries.filter(x => x.card_id === CARD)
      .map(x => ({round: Number(round), payload: x.payload})))
    .sort((a, b) => a.round - b.round);
}

function assertMarkers(v, rounds) {
  assert.deepEqual(
    e047Records(v, 0),
    rounds.map(round => ({round, payload: {good: {good: "food", amount: 1}}}))
  );
  assert.equal(v.public.players.slice(1).some(p => Object.values(p.round_space_deliveries ?? {})
    .flat().some(x => x.card_id === CARD)), false, "only seat 0 holds E047 markers");
}

async function replay(ctx, view, expected) {
  const raw = (await ctx.api("/api/save", {})).save_text;
  const before = JSON.parse(raw);
  assert.ok(before.game.log.integrity_hash);
  const restored = await saveReload(ctx, loaded => {
    assert.deepEqual(loaded.public, view.public);
    assertMarkers(loaded, expected);
  });
  const after = JSON.parse((await ctx.api("/api/save", {})).save_text);
  assert.equal(after.game.log.integrity_hash, before.game.log.integrity_hash);
  return restored;
}

async function useSpaceUi(ctx, space) {
  await ctx.reload();
  await ctx.openSpace(space);
  const res = await ctx.uiPost("/api/play", () => ctx.page.locator("#confirm").click());
  assert.equal(res.ok, true, res.text);
  return res.view;
}

// Seat-0 supply view that stays correct when the action staged the harvest.
const supplyOf = view => (view.harvest ? view.harvest.preview.players[0] : owner(view)).supply;

async function finishCurrentRound(ctx, view, beforeFood, nativeFood, expectedFoodGain) {
  const startRound = view.public.round;
  const feeding = view.harvest ? view.harvest.preview.players[0].family * 2 : 0;
  assert.ok(startRound < 14, "the collection target round must exist");
  for (let i = 0; i < 40 && view.public.round === startRound; i++) {
    assert.equal(view.decision, null);
    if (view.harvest) {
      const preview = view.harvest.preview.players[0];
      assert.equal(preview.supply.food, beforeFood + nativeFood, "pre-feeding stock with actual action food");
      assert.ok(preview.supply.food >= feeding, "stored food covers ordinary feeding");
      view = await finishHarvest(ctx.api, view);
    } else {
      throw Error("expected staged harvest at final work, not an additional unaccounted placement");
    }
  }
  assert.equal(view.public.round, startRound + 1);
  assert.equal(owner(view).supply.food, beforeFood + nativeFood - feeding + expectedFoodGain,
    `round ${startRound + 1} collects exactly ${expectedFoodGain} E047 food net ordinary feeding`);
  assertMarkers(view, []);
  return view;
}

test("E047: C162 forest_owner owner use schedules exactly 1 food for the next round (web route)", {
  timeout: 360000,
}, async t => {
  const setup = "E2E_SETUP_E047_FO";
  const woodGrant = "E2E_SETUP_E047_FO_W3";
  const definitions = {
    [setup]: setupOccupation(setup, {wood: 1, stone: 1, food: 30}),
    [woodGrant]: setupOccupation(woodGrant, {wood: 3}),
  };
  const ctx = await start(t, {players: 4, cardIds: [CARD, "C162", setup, woodGrant], definitions});
  let view = await driveUntil(ctx.api, ctx.view, readyLessons, quiet);
  view = await playOccupation(ctx, setup, lessonsOf(view));
  view = await driveUntil(ctx.api, view, v => ready(v, "meeting_place") && v.public.round <= 11, quiet);
  view = await playMinor(ctx, CARD);
  assert.ok(owner(view).played_cards.includes(CARD));
  assertMarkers(view, []);

  // Card-inflow negative: an occupation played after E047 grants 3 wood through
  // its OnPlayGain effect. That wood comes from the card, not an action space,
  // so no E047 marker may appear.
  view = await driveUntil(ctx.api, view, readyLessons, quiet);
  const woodBeforeGrant = owner(view).supply.wood;
  view = await playOccupation(ctx, woodGrant, lessonsOf(view));
  assert.equal(owner(view).supply.wood, woodBeforeGrant + 3, "OnPlayGain wood lands");
  assertMarkers(view, []);

  view = await driveUntil(ctx.api, view, readyLessons, quiet);
  view = await playOccupation(ctx, "C162", lessonsOf(view));
  assert.ok(owner(view).played_cards.includes("C162"));
  assertMarkers(view, []);

  // The owner uses forest_owner through the real browser form: +4 wood in one
  // action must schedule exactly 1 food on the next round space.
  let sawOwnerUse = false;
  let sawOpponentVisit = false;
  for (let guard = 0; guard < 10 && !sawOwnerUse && view.public.round <= 12; guard++) {
    if (view.harvest) view = await finishHarvest(ctx.api, view);
    if (view.public.finished) break;
    assert.equal(view.decision, null);
    if (!ready(view, "forest_owner")) {
      const occupant = (view.public.space_occupants ?? {}).forest_owner ?? 0;
      if (occupant > 0) {
        assertMarkers(view, []);
        sawOpponentVisit = true;
      }
      const action = quiet(view);
      assert.ok(action, `quiet filler in round ${view.public.round}`);
      view = await ctx.api("/api/play", {space: action[0], detail: action[1] ?? "None"});
      continue;
    }
    const round = view.public.round;
    const roundFood = owner(view).supply.food;
    const woodBefore = owner(view).supply.wood;
    view = await useSpaceUi(ctx, "forest_owner");
    assert.equal(supplyOf(view).wood, woodBefore + 4, "the C162 owner gains 4 wood");
    // ready() guarantees this is seat 0's first placement of the round, so the
    // use cannot stage the harvest by itself.
    assert.equal(view.harvest, null);
    assertMarkers(view, [round + 1]);
    view = await replay(ctx, view, [round + 1]);
    let nativeFood = 0;
    let gains = 1;
    const usedBySeat0 = new Set(["forest_owner"]);
    while (view.public.round === round && !view.harvest && !view.public.finished) {
      const action = quiet(view) ?? countedTriggerFallback(view, usedBySeat0);
      if (!action) break;
      if (TRIGGER_SPACES.includes(action[0])) {
        usedBySeat0.add(action[0]);
        view = await useSpaceUi(ctx, action[0]);
        gains += 1;
        assertMarkers(view.harvest ? {public: view.harvest.preview} : view, Array(gains).fill(round + 1));
      } else {
        if (action[0] === "day_laborer") nativeFood += 2;
        else if (foodNonWood.includes(action[0])) nativeFood += view.public.accumulations[action[0]] ?? 0;
        view = await ctx.api("/api/play", {space: action[0], detail: action[1] ?? "None"});
      }
    }
    if (view.public.round === round) {
      view = await finishCurrentRound(ctx, view, roundFood, nativeFood, gains);
    } else {
      assert.equal(view.public.round, round + 1);
      assert.equal(owner(view).supply.food, roundFood + nativeFood + gains,
        "non-harvest round boundary grants exactly the counted E047 food");
      assertMarkers(view, []);
    }
    sawOwnerUse = true;
    view = await replay(ctx, view, []);
  }
  assert.equal(sawOwnerUse, true, "seat 0 used forest_owner through the web route");
  assert.deepEqual(ctx.errors, []);
});

test("E047: A162 forest_clay_gap grants 3 wood but schedules exactly 1 food per use (web route)", {
  timeout: 360000,
}, async t => {
  const setup = "E2E_SETUP_E047_GAP";
  const definitions = {[setup]: setupOccupation(setup, {wood: 1, stone: 1, food: 30})};
  const ctx = await start(t, {players: 4, cardIds: [CARD, "A162", setup], definitions});
  let view = await driveUntil(ctx.api, ctx.view, readyLessons, quiet);
  view = await playOccupation(ctx, setup, lessonsOf(view));
  view = await driveUntil(ctx.api, view, v => ready(v, "meeting_place") && v.public.round <= 11, quiet);
  view = await playMinor(ctx, CARD);
  assert.ok(owner(view).played_cards.includes(CARD));
  assertMarkers(view, []);
  view = await driveUntil(ctx.api, view, readyLessons, quiet);
  view = await playOccupation(ctx, "A162", lessonsOf(view));
  assert.ok(owner(view).played_cards.includes("A162"));

  // The gap is legal only for the A162 owner once Forest and Clay Pit are both
  // occupied this round, so seat 0 may need to open it itself. Every seat-0
  // action on a trigger space is counted, so the round-boundary food receipt is
  // exact regardless of how the AI interleaves.
  let sawGapUse = false;
  for (let guard = 0; guard < 11 && !sawGapUse && view.public.round <= 12; guard++) {
    if (view.harvest) view = await finishHarvest(ctx.api, view);
    if (view.public.finished) break;
    assert.equal(view.decision, null);
    const round = view.public.round;
    const roundFood = owner(view).supply.food;
    let nativeFood = 0;
    let gains = 0;
    const usedBySeat0 = new Set();
    const expectedMarkers = () => Array(gains).fill(round + 1);

    while (view.public.round === round && !view.harvest && !view.public.finished) {
      // Opponent-only occupation of a trigger space never adds seat-0 markers.
      const occ = view.public.space_occupants ?? {};
      if (TRIGGER_SPACES.some(s => (occ[s] ?? 0) > 0 && !usedBySeat0.has(s))) {
        assertMarkers(view.harvest ? {public: view.harvest.preview} : view, expectedMarkers());
      }
      if (view.legal.includes("forest_clay_gap") && !usedBySeat0.has("forest_clay_gap")) {
        const beforeWood = supplyOf(view).wood;
        const beforeClay = supplyOf(view).clay;
        usedBySeat0.add("forest_clay_gap");
        view = await useSpaceUi(ctx, "forest_clay_gap");
        assert.equal(supplyOf(view).wood, beforeWood + 3, "the gap grants 3 wood");
        assert.equal(supplyOf(view).clay, beforeClay + 2, "the gap grants 2 clay");
        gains += 1;
        sawGapUse = true;
        assertMarkers(view.harvest ? {public: view.harvest.preview} : view, expectedMarkers());
        if (!view.harvest) view = await replay(ctx, view, expectedMarkers());
        continue;
      }
      const opener = ["forest", "clay_pit"].find(s =>
        view.legal.includes(s) && !usedBySeat0.has(s) && (view.public.accumulations[s] ?? 0) >= 1);
      if (opener && !usedBySeat0.has("forest_clay_gap")) {
        const beforeWood = supplyOf(view).wood;
        const beforeClay = supplyOf(view).clay;
        const pile = view.public.accumulations[opener] ?? 0;
        usedBySeat0.add(opener);
        view = await useSpaceUi(ctx, opener);
        if (opener === "forest") {
          assert.equal(supplyOf(view).wood, beforeWood + pile, "forest grants the accumulated wood");
          gains += 1;
          assertMarkers(view.harvest ? {public: view.harvest.preview} : view, expectedMarkers());
        } else {
          assert.equal(supplyOf(view).clay, beforeClay + pile, "clay pit grants the accumulated clay");
        }
        continue;
      }
      const action = quiet(view) ?? countedTriggerFallback(view, usedBySeat0);
      if (!action) break;
      if (TRIGGER_SPACES.includes(action[0])) {
        usedBySeat0.add(action[0]);
        view = await useSpaceUi(ctx, action[0]);
        gains += 1;
        assertMarkers(view.harvest ? {public: view.harvest.preview} : view, expectedMarkers());
      } else {
        if (action[0] === "day_laborer") nativeFood += 2;
        else if (foodNonWood.includes(action[0])) nativeFood += view.public.accumulations[action[0]] ?? 0;
        view = await ctx.api("/api/play", {space: action[0], detail: action[1] ?? "None"});
      }
    }

    if (view.public.round === round) {
      view = await finishCurrentRound(ctx, view, roundFood, nativeFood, gains);
    } else {
      assert.equal(view.public.round, round + 1);
      assert.equal(owner(view).supply.food, roundFood + nativeFood + gains,
        "non-harvest round boundary grants exactly the counted E047 food");
      assertMarkers(view, []);
    }
    if (gains > 0) view = await replay(ctx, view, []);
  }
  assert.equal(sawGapUse, true, "seat 0 used forest_clay_gap through the web route");
  assert.deepEqual(ctx.errors, []);
});
