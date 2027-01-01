"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {BASE, driveUntil, finishHarvest, playMinor, playOccupation, saveReload, setupOccupation, start} =
  require("./support/verify-batch7.cjs");

// Real registry E047 樹液採取器 (Syrup Tap), normally dealt in an isolated hand.
// Setup occupations supply only the play cost (1 wood + 1 stone) and harvest
// food; all wood-space actions, negatives, stacking, collection, and replay run
// through the live engine and browser UI.
const CARD = "E047";
const WOOD_SPACES = ["forest", "grove", "copse"];
const owner = v => v.public.players[0];
const quietNonWood = [
  "reed_bank", "clay_pit", "hollow", "grain_seeds", "western_quarry", "eastern_quarry",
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
const quiet = v => {
  const action = nonFoodNonWood(v) ?? fallbackNonWood(v);
  if (action) return action;
  const fallback = ["copse", "grove", "forest"].find(s => v.legal.includes(s));
  return fallback ? [fallback, "None"] : null;
};
const ready = (v, space) => v.legal.includes(space) && v.public.workers_placed[0] === 0 &&
  v.public.active_player === 0 && !v.harvest && !v.decision;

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

async function finishCurrentRound(ctx, view, targetRound, beforeFood, nativeFood, expectedFoodGain) {
  const startRound = view.public.round;
  const feeding = view.harvest ? view.harvest.preview.players[0].family * 2 : 0;
  assert.equal(targetRound, startRound + 1);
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
  assert.equal(view.public.round, targetRound);
  assert.equal(owner(view).supply.food, beforeFood + nativeFood - feeding + expectedFoodGain,
    `round ${targetRound} collects exactly ${expectedFoodGain} E047 food net ordinary feeding`);
  return view;
}

test("E047: 4p cost rejection, Forest/Grove/Copse trigger, Day Laborer negative, stacking, receipt & replay", {
  timeout: 360000,
}, async t => {
  const setup = "E2E_SETUP_E047_4P";
  const definitions = {[setup]: setupOccupation(setup, {wood: 1, stone: 1, food: 30})};
  const ctx = await start(t, {players: 4, cardIds: [CARD, setup], definitions});
  let view = await driveUntil(ctx.api, ctx.view, v => ready(v, "meeting_place"), quiet);

  // Without 1 wood + 1 stone, playing E047 must be atomically rejected.
  assert.equal(owner(view).supply.wood, 0);
  assert.equal(owner(view).supply.stone, 0);
  const rejectedSnapshot = view.public;
  const denied = await ctx.page.request.post(new URL("/api/play", BASE).href, {
    data: {space: "meeting_place", detail: {PlayMinor: {card_id: CARD}}},
  });
  assert.equal(denied.ok(), false, "empty supply cannot pay E047 cost");
  await ctx.reload();
  view = await ctx.page.evaluate(() => state);
  assert.deepEqual(view.public, rejectedSnapshot, "cost rejection is atomic");

  // Play setup occupation, then play E047 through the real browser Meeting Place form.
  view = await driveUntil(ctx.api, view, v => ready(v, "lessons"), quiet);
  view = await playOccupation(ctx, setup);
  view = await driveUntil(ctx.api, view, v => ready(v, "meeting_place") && v.public.round <= 11, quiet);
  const woodBeforePlay = owner(view).supply.wood;
  const stoneBeforePlay = owner(view).supply.stone;
  const foodBeforePlay = owner(view).supply.food;
  const meetingFood = view.public.accumulations.meeting_place ?? 0;
  view = await playMinor(ctx, CARD);
  assert.ok(owner(view).played_cards.includes(CARD));
  assert.equal(owner(view).supply.wood, woodBeforePlay - 1, "E047 costs 1 wood");
  assert.equal(owner(view).supply.stone, stoneBeforePlay - 1, "E047 costs 1 stone");
  assert.equal(owner(view).supply.food, foodBeforePlay + meetingFood, "no immediate E047 food");
  assertMarkers(view, []);

  // Verify across rounds <= 13:
  // - Day Laborer does not trigger E047.
  // - All three 4p board wood spaces (forest, grove, copse) trigger E047.
  // - Two seat-0 wood actions in the same round stack two markers on r+1 and
  //   collect +2 food at round r+1 start, surviving canonical save/load replay.
  // - Opponent wood actions do not add E047 markers to seat 0.
  const seen = new Set();
  let sawStack = false;
  let sawExactStackReceipt = false;
  let sawDayLaborer = false;
  let sawOpponentWoodNoTrigger = false;

  for (let guard = 0; guard < 12 && (!sawExactStackReceipt || seen.size < 3 || !sawDayLaborer || !sawOpponentWoodNoTrigger); guard++) {
    if (view.harvest) view = await finishHarvest(ctx.api, view);
    const round = view.public.round;
    if (round >= 14) break;
    assert.equal(view.decision, null);

    let gainedThisRound = 0;
    const roundFood = owner(view).supply.food;
    let nativeFood = 0;
    const usedWoodBySeat0 = new Set();
    const expectedMarkers = () => Array(gainedThisRound).fill(round + 1);
    const targetOrder = () => [
      ...WOOD_SPACES.filter(s => !seen.has(s)),
      ...WOOD_SPACES.filter(s => seen.has(s)),
    ];

    // Take up to two actions in this round through the browser UI where relevant.
    while (view.public.round === round && !view.harvest && !view.public.finished) {
      // Check opponent wood-space occupancy never adds E047 markers for seat 0.
      if (!sawOpponentWoodNoTrigger) {
        const occ = view.public.space_occupants ?? {};
        if (WOOD_SPACES.some(s => (occ[s] ?? 0) > 0 && !usedWoodBySeat0.has(s))) {
          assertMarkers(view, expectedMarkers());
          sawOpponentWoodNoTrigger = true;
        }
      }

      if (!sawDayLaborer && view.legal.includes("day_laborer")) {
        const beforeFood = owner(view).supply.food;
        view = await useSpaceUi(ctx, "day_laborer");
        nativeFood += 2;
        if (view.public.round === round) {
          assert.equal((view.harvest ? view.harvest.preview.players[0] : owner(view)).supply.food, beforeFood + 2);
          assertMarkers(view.harvest ? {public: view.harvest.preview} : view, expectedMarkers());
          sawDayLaborer = true;
        }
        continue;
      }

      const wantWood = (!sawExactStackReceipt || seen.size < 3) &&
        targetOrder().find(s => view.legal.includes(s) && (view.public.accumulations[s] ?? 0) >= 1);
      if (wantWood && (!sawExactStackReceipt || !seen.has(wantWood))) {
        const beforeWood = owner(view).supply.wood;
        const pile = view.public.accumulations[wantWood] ?? 0;
        usedWoodBySeat0.add(wantWood);
        view = await useSpaceUi(ctx, wantWood);
        gainedThisRound += 1;
        seen.add(wantWood);
        assert.equal((view.harvest ? view.harvest.preview.players[0] : owner(view)).supply.wood,
          beforeWood + pile, `${wantWood} grants wood`);
        if (view.public.round === round) {
          assertMarkers(view.harvest ? {public: view.harvest.preview} : view, expectedMarkers());
          if (gainedThisRound === 2) sawStack = true;
          if (!view.harvest) view = await replay(ctx, view, expectedMarkers());
        }
        continue;
      }

      // Prefer meeting_place when safe so seat 0 acts first next round.
      let action = (view.legal.includes("meeting_place") && !(view.public.accumulations.meeting_place > 0))
        ? ["meeting_place", "None"]
        : nonFoodNonWood(view);
      if (!action) {
        action = fallbackNonWood(view);
        if (action) nativeFood += action[0] === "day_laborer" ? 2 : (view.public.accumulations[action[0]] ?? 0);
      }
      assert.ok(action, `non-wood action in round ${round}`);
      view = await ctx.api("/api/play", {space: action[0], detail: action[1]});
    }

    if (view.public.round === round) {
      view = await finishCurrentRound(ctx, view, round + 1, roundFood, nativeFood, gainedThisRound);
    } else {
      assert.equal(view.public.round, round + 1);
      assert.equal(owner(view).supply.food, roundFood + nativeFood + gainedThisRound,
        "non-harvest round boundary grants exact accumulated E047 food");
    }
    if (gainedThisRound === 2) {
      sawStack = true;
      sawExactStackReceipt = true;
    }
    assertMarkers(view, []);
    if (gainedThisRound > 0) view = await replay(ctx, view, []);
  }

  assert.deepEqual([...seen].sort(), [...WOOD_SPACES].sort(), "all three 4p wood spaces verified");
  assert.equal(sawStack, true, "two wood gains in one round stacked 2 food markers");
  assert.equal(sawExactStackReceipt, true, "stacked 2-food receipt verified net ordinary feeding");
  assert.equal(sawDayLaborer, true, "Day Laborer negative verified");
  assert.equal(sawOpponentWoodNoTrigger, true, "opponent wood action did not trigger owner E047");
  assert.deepEqual(ctx.errors, []);
});

test("E047: round 14 wood gain drops overflow (no round 15 marker), canonical replay", {
  timeout: 360000,
}, async t => {
  const setup = "E2E_SETUP_E047_R14";
  const definitions = {[setup]: setupOccupation(setup, {wood: 1, stone: 1, food: 30})};
  const ctx = await start(t, {players: 2, cardIds: [CARD, setup], definitions});
  let view = await driveUntil(ctx.api, ctx.view, v => ready(v, "lessons"), quiet);
  view = await playOccupation(ctx, setup);
  view = await driveUntil(ctx.api, view, v => ready(v, "meeting_place"), quiet);
  view = await playMinor(ctx, CARD);
  assert.ok(owner(view).played_cards.includes(CARD));

  // Grab Meeting Place in R12-R13 so seat 0 acts first in R14 and Forest is open.
  view = await driveUntil(ctx.api, view, v =>
    v.public.round === 14 && v.public.active_player === 0 && !v.harvest && !v.decision &&
    v.legal.includes("forest"),
  v => (v.public.round === 12 || v.public.round === 13) && v.legal.includes("meeting_place")
    ? ["meeting_place", "None"]
    : nonFoodNonWood(v) ?? quiet(v));

  const woodBefore = owner(view).supply.wood;
  const pile = view.public.accumulations.forest ?? 0;
  assert.ok(pile >= 1, "Forest holds accumulated wood in round 14");
  view = await useSpaceUi(ctx, "forest");
  assert.equal((view.harvest ? view.harvest.preview.players[0] : owner(view)).supply.wood,
    woodBefore + pile);
  assertMarkers(view.harvest ? {public: view.harvest.preview} : view, []);
  if (view.harvest) view = await finishHarvest(ctx.api, view);
  assert.equal(owner(view).supply.wood, woodBefore + pile);
  assertMarkers(view, []);
  await replay(ctx, view, []);
  assert.deepEqual(ctx.errors, []);
});
