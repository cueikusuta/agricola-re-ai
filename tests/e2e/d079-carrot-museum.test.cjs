"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  BASE, driveUntil, finishHarvest, playMinor, playOccupation, saveReload, setupOccupation, start,
} = require("./support/verify-batch7.cjs");

const owner = v => v.public.players[0];
const ready = v => !v.harvest && !v.decision && v.public.active_player === 0 &&
  v.public.workers_placed[0] === 0;
const minorSpace = v => ["meeting_place", "major_improvement"].find(s => v.legal.includes(s));

const fieldOf = cell => {
  const tile = cell?.tile;
  return tile && typeof tile === "object" && Object.prototype.hasOwnProperty.call(tile, "Field")
    ? tile.Field
    : null;
};
const isEmptyField = cell => {
  const field = fieldOf(cell);
  return Boolean(field && field.crop === null);
};
const isVegField = cell => {
  const field = fieldOf(cell);
  return Boolean(field && field.crop === "vegetable" && field.remaining > 0);
};
const isGrainField = cell => {
  const field = fieldOf(cell);
  return Boolean(field && field.crop === "grain" && field.remaining > 0);
};
const countVegFields = player => player.farm.filter(isVegField).length;
const countMultiVegFields = player => player.farm.filter(cell => {
  const field = fieldOf(cell);
  return Boolean(field && field.crop === "vegetable" && field.remaining >= 2);
}).length;

// Action spaces that never grant wood, stone, or vegetables.
const NEUTRAL_SPACES = [
  "day_laborer", "fishing", "reed_bank", "grain_seeds", "meeting_place",
];
// Fallback spaces whose exact printed accumulation is tracked explicitly if
// all neutral spaces are occupied.
const FALLBACK_SPACES = ["clay_pit", "forest", "western_quarry", "eastern_quarry"];

function pickNeutralOrTracked(v, preferMeetingPlace = false) {
  if (preferMeetingPlace && v.legal.includes("meeting_place")) {
    return ["meeting_place", "None"];
  }
  const neutral = NEUTRAL_SPACES.find(id => v.legal.includes(id));
  if (neutral) return [neutral, "None"];
  const fallback = FALLBACK_SPACES.find(id => v.legal.includes(id));
  return fallback ? [fallback, "None"] : null;
}

function trackActionGain(view, space) {
  const accum = view.public.accumulations?.[space] ?? 0;
  return {
    wood: space === "forest" ? accum : 0,
    stone: (space === "western_quarry" || space === "eastern_quarry") ? accum : 0,
    clay: space === "clay_pit" ? accum : 0,
  };
}

async function replay(ctx, view) {
  const before = JSON.parse((await ctx.api("/api/save", {})).save_text);
  assert.ok(before.game.log.integrity_hash, "canonical save must include integrity_hash");
  const restored = await saveReload(ctx, v => assert.deepEqual(v.public, view.public));
  const after = JSON.parse((await ctx.api("/api/save", {})).save_text);
  assert.equal(after.game.log.integrity_hash, before.game.log.integrity_hash);
  return restored;
}

async function plowWithUi(ctx, cell) {
  await ctx.reload();
  await ctx.openSpace("farmland");
  await ctx.page.locator("#cell").fill(String(cell));
  const played = await ctx.uiPost("/api/play", () => ctx.page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  return played.view;
}

async function sowWithUi(ctx, plantSpec) {
  await ctx.reload();
  await ctx.openSpace("grain_utilization");
  await ctx.page.locator("#plants").fill(plantSpec);
  const played = await ctx.uiPost("/api/play", () => ctx.page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  return played.view;
}

test("D079: normal pool (2-4p), cost reject/pay, 2 VP, R8/R10/R12 scaled stone/wood, non-triggered zero, replay", {
  timeout: 360000,
}, async t => {
  // Setup occupations grant only resources via real Lessons play:
  // - PAY gives food + 1 clay (missing 1 wood and 1 clay to prove cost reject)
  // - CROP gives exact remaining 1 wood + 1 clay plus 1 grain + 4 vegetables
  // No farm tiles, card fields, played cards, or scores are injected.
  const payOcc = setupOccupation("E2E_D079_PAY", {food: 50, clay: 1});
  const cropOcc = setupOccupation("E2E_D079_CROP", {wood: 1, clay: 1, grain: 1, vegetable: 4});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["D079", payOcc.id, cropOcc.id],
    definitions: {[payOcc.id]: payOcc, [cropOcc.id]: cropOcc},
  });

  // Verify D079 is in the real implemented pool for 2, 3, and 4 players.
  for (const players of [2, 3, 4]) {
    const baseline = await ctx.api("/api/new", {players, seed: 1, budget: 1, preset: "implemented"});
    const def = baseline.card_definitions.find(card => card.id === "D079");
    assert.ok(def, `D079 must be present in the ${players}-player normal pool`);
    assert.equal(def.kind, "minor_improvement");
    assert.deepEqual(def.cost, [["wood", 1], ["clay", 2]]);
    assert.equal(def.points, 2);
  }
  // Restart clean 2p game with D079 dealt from the real registry.
  ctx.view = await ctx.api("/api/new", {
    players: 2, seed: ctx.seed, budget: 1, card_set: ctx.deal.card_set,
  });
  await ctx.reload();

  // Play PAY occupation (wood=0, clay=1 -> insufficient for D079's 1 wood + 2 clay).
  let view = await driveUntil(
    ctx.api,
    ctx.view,
    v => !v.harvest && !v.decision && v.public.active_player === 0 && v.legal.includes("lessons"),
    v => pickNeutralOrTracked(v, false),
  );
  view = await playOccupation(ctx, payOcc.id);
  if (view.harvest) view = await finishHarvest(ctx.api, view);
  assert.equal(owner(view).supply.wood, 0);
  assert.equal(owner(view).supply.clay, 1);

  // Wait for Meeting Place or Major Improvement without taking wood/clay.
  view = await driveUntil(
    ctx.api,
    view,
    v => ready(v) && Boolean(minorSpace(v)),
    v => {
      const space = NEUTRAL_SPACES.find(id => v.legal.includes(id));
      return space ? [space, "None"] : null;
    },
  );
  const rejectSpace = minorSpace(view);
  const beforeRejectSave = (await ctx.api("/api/save", {})).save_text;
  const beforeRejectPublic = view.public;
  const rejected = await ctx.page.request.post(new URL("/api/play", BASE).href, {
    data: {space: rejectSpace, detail: {PlayMinor: {card_id: "D079"}}},
  });
  assert.equal(rejected.ok(), false, "0 wood and 1 clay cannot pay D079");
  assert.equal((await ctx.api("/api/save", {})).save_text, beforeRejectSave, "rejection must be atomic");
  await ctx.reload();
  view = await ctx.page.evaluate(() => state);
  assert.deepEqual(view.public, beforeRejectPublic);

  // Play CROP occupation (now exact wood=1, clay=2, grain=1, vegetable=4).
  view = await driveUntil(
    ctx.api,
    view,
    v => !v.harvest && !v.decision && v.public.active_player === 0 && v.legal.includes("lessons"),
    v => {
      const space = NEUTRAL_SPACES.find(id => v.legal.includes(id));
      return space ? [space, "None"] : null;
    },
  );
  view = await playOccupation(ctx, cropOcc.id);
  if (view.harvest) view = await finishHarvest(ctx.api, view);
  assert.equal(owner(view).supply.wood, 1);
  assert.equal(owner(view).supply.clay, 2);
  assert.equal(owner(view).supply.stone, 0);
  assert.equal(owner(view).supply.grain, 1);
  assert.equal(owner(view).supply.vegetable, 4);

  // Play D079 through real browser UI before round 8.
  view = await driveUntil(
    ctx.api,
    view,
    v => ready(v) && v.public.round <= 7 && Boolean(minorSpace(v)),
    v => {
      const space = NEUTRAL_SPACES.find(id => v.legal.includes(id));
      return space ? [space, "None"] : null;
    },
  );
  const playSpace = minorSpace(view);
  const beforePlaySupply = {...owner(view).supply};
  const beforePlayCardsScore = view.standings.scores[0].categories.cards;

  view = await playMinor(ctx, "D079", playSpace);
  assert.ok(owner(view).played_cards.includes("D079"));
  assert.equal(view.hand.includes("D079"), false);
  assert.equal(owner(view).supply.wood, beforePlaySupply.wood - 1, "1 wood paid once");
  assert.equal(owner(view).supply.clay, beforePlaySupply.clay - 2, "2 clay paid once");
  assert.equal(owner(view).supply.stone, beforePlaySupply.stone, "no stone on play");
  assert.equal(owner(view).supply.vegetable, beforePlaySupply.vegetable, "vegetables untouched on play");
  assert.equal(view.standings.scores[0].categories.cards, beforePlayCardsScore + 2, "D079 prints 2 VP");
  const expectedCardsScore = view.standings.scores[0].categories.cards;
  view = await replay(ctx, view);

  // Track exact expected stone/wood from D079 play onward through R14 finish.
  let expectedStone = owner(view).supply.stone;
  let expectedWood = owner(view).supply.wood;
  const plowCells = [];
  let sowedInitial = false;
  let sowedMulti = false;
  let multiSownRound = null;
  let sawMultiVeg = false;
  let sawGrainField = false;
  let sawEmptyField = false;
  let sawNonZeroVegFieldsAtTrigger = false;
  let sawZeroVegFieldsAtTrigger = false;
  const triggered = [];
  const nonTriggered = [];

  for (let step = 0; step < 300 && !view.public.finished; step++) {
    assert.equal(view.decision, null, `unexpected decision at round ${view.public.round}`);
    if (view.harvest) {
      const round = view.public.round;
      const beforeHStone = owner(view).supply.stone;
      const beforeHWood = owner(view).supply.wood;
      view = await finishHarvest(ctx.api, view);
      assert.equal(owner(view).supply.stone, beforeHStone, `round ${round} harvest must not grant stone`);
      assert.equal(owner(view).supply.wood, beforeHWood, `round ${round} harvest must not grant wood`);
      nonTriggered.push(round);
      if (view.public.finished) break;
      continue;
    }

    const roundBefore = view.public.round;
    const stoneBefore = owner(view).supply.stone;
    const woodBefore = owner(view).supply.wood;
    const vegFieldsBefore = countVegFields(owner(view));
    const vegSupplyBefore = owner(view).supply.vegetable;
    const rivalBefore = {
      stone: view.public.players[1].supply.stone,
      wood: view.public.players[1].supply.wood,
    };
    const seat0ClosesRound =
      view.public.workers_placed[1] === view.public.work_quota[1] &&
      view.public.workers_placed[0] + 1 === view.public.work_quota[0];

    let actionKind = "other";
    let expectedVegFieldsAfterOwn = vegFieldsBefore;
    let expectedVegSupplyAfterOwn = vegSupplyBefore;
    let gain = {wood: 0, stone: 0, clay: 0};

    // 1. Sow 2 vegetable fields + 1 grain field in R5-R7 (before R7 harvest
    // turns remaining 2 -> 1 on both veg fields and 3 -> 2 on the grain field).
    // Checked before plowing a 4th field so R7 never misses its sow window.
    if (
      !sowedInitial &&
      plowCells.length >= 3 &&
      roundBefore >= 5 &&
      roundBefore <= 7 &&
      view.legal.includes("grain_utilization")
    ) {
      const spec = `${plowCells[0]}:vegetable,${plowCells[1]}:vegetable,${plowCells[2]}:grain`;
      view = await sowWithUi(ctx, spec);
      assert.ok(isVegField(owner(view).farm[plowCells[0]]));
      assert.ok(isVegField(owner(view).farm[plowCells[1]]));
      assert.ok(isGrainField(owner(view).farm[plowCells[2]]));
      sowedInitial = true;
      expectedVegFieldsAfterOwn = vegFieldsBefore + 2;
      expectedVegSupplyAfterOwn = vegSupplyBefore - 2;
      actionKind = "sow_initial";
    } else if (plowCells.length < 4 && view.legal.includes("farmland") && view.detail_hints?.farmland?.plow_cells?.length) {
      // 2. Plow 4 real fields (as early as R2-R6).
      const cell = view.detail_hints.farmland.plow_cells[0];
      view = await plowWithUi(ctx, cell);
      assert.ok(isEmptyField(owner(view).farm[cell]), "plowed cell must become an empty field");
      plowCells.push(cell);
      actionKind = "plow";
    } else if (
      sowedInitial &&
      !sowedMulti &&
      (roundBefore === 8 || roundBefore === 10) &&
      plowCells.length >= 4 &&
      isEmptyField(owner(view).farm[plowCells[3]]) &&
      owner(view).supply.vegetable >= 1 &&
      view.legal.includes("grain_utilization")
    ) {
      // 3. Sow a 4th field with vegetable in R8 (or fallback R10) so it holds
      // remaining=2 at round end and must still count as exactly 1 field.
      view = await sowWithUi(ctx, `${plowCells[3]}:vegetable`);
      const field = fieldOf(owner(view).farm[plowCells[3]]);
      assert.equal(field?.crop, "vegetable");
      assert.equal(field?.remaining, 2);
      sowedMulti = true;
      multiSownRound = roundBefore;
      expectedVegFieldsAfterOwn = vegFieldsBefore + 1;
      expectedVegSupplyAfterOwn = vegSupplyBefore - 1;
      actionKind = "sow_multi";
    } else {
      // Prefer Meeting Place ahead of R8 (and R10 if multi-veg sow is still
      // pending, or ahead of R5-R7 initial sow) to secure Grain Utilization.
      const wantFirst =
        (!sowedInitial && roundBefore >= 5 && roundBefore <= 6 && !view.legal.includes("grain_utilization")) ||
        (sowedInitial && (roundBefore === 6 || roundBefore === 7)) ||
        (sowedInitial && !sowedMulti && (roundBefore === 8 || roundBefore === 9));
      const choice = pickNeutralOrTracked(view, wantFirst);
      assert.ok(choice, `no legal neutral or fallback action at round ${roundBefore}`);
      gain = trackActionGain(view, choice[0]);
      view = await ctx.api("/api/play", {space: choice[0], detail: choice[1]});
    }

    expectedStone += gain.stone;
    expectedWood += gain.wood;

    if (view.harvest) {
      // Harvest round paused before harvest completes: D079 must not have fired yet.
      assert.equal(owner(view).supply.stone, stoneBefore + gain.stone);
      assert.equal(owner(view).supply.wood, woodBefore + gain.wood);
      const hRound = view.public.round;
      const preHStone = owner(view).supply.stone;
      const preHWood = owner(view).supply.wood;
      view = await finishHarvest(ctx.api, view);
      assert.equal(owner(view).supply.stone, preHStone, `round ${hRound} harvest must not grant stone`);
      assert.equal(owner(view).supply.wood, preHWood, `round ${hRound} harvest must not grant wood`);
      nonTriggered.push(hRound);
      if (view.public.finished) break;
      continue;
    }

    if (view.public.round === roundBefore + 1) {
      const deltaStone = owner(view).supply.stone - (stoneBefore + gain.stone);
      const deltaWood = owner(view).supply.wood - (woodBefore + gain.wood);
      if ([8, 10, 12].includes(roundBefore)) {
        assert.equal(deltaStone, expectedVegFieldsAfterOwn, `round ${roundBefore} end stone delta`);
        assert.equal(deltaWood, expectedVegSupplyAfterOwn, `round ${roundBefore} end wood delta`);
        assert.equal(
          owner(view).supply.vegetable,
          expectedVegSupplyAfterOwn,
          `round ${roundBefore} end must not spend vegetables`,
        );
        assert.equal(
          countVegFields(owner(view)),
          expectedVegFieldsAfterOwn,
          `round ${roundBefore} end must not remove field vegetables`,
        );
        if (seat0ClosesRound) {
          assert.equal(view.public.players[1].supply.stone, rivalBefore.stone, "rival gains no stone");
          assert.equal(view.public.players[1].supply.wood, rivalBefore.wood, "rival gains no wood");
        }
        if (countMultiVegFields(owner(view)) >= 1) sawMultiVeg = true;
        if (owner(view).farm.some(isGrainField)) sawGrainField = true;
        if (owner(view).farm.some(isEmptyField)) sawEmptyField = true;
        if (expectedVegFieldsAfterOwn >= 1) sawNonZeroVegFieldsAtTrigger = true;
        if (expectedVegFieldsAfterOwn === 0) sawZeroVegFieldsAtTrigger = true;
        expectedStone += deltaStone;
        expectedWood += deltaWood;
        triggered.push({
          round: roundBefore,
          fields: expectedVegFieldsAfterOwn,
          veg: expectedVegSupplyAfterOwn,
          deltaStone,
          deltaWood,
        });
        view = await replay(ctx, view);
      } else {
        assert.equal(deltaStone, 0, `round ${roundBefore} (${actionKind}) must not pay stone`);
        assert.equal(deltaWood, 0, `round ${roundBefore} (${actionKind}) must not pay wood`);
        nonTriggered.push(roundBefore);
      }
    } else {
      assert.equal(owner(view).supply.stone, expectedStone, "no mid-round stone gain");
      assert.equal(owner(view).supply.wood, expectedWood, "no mid-round wood gain");
    }
  }

  assert.equal(view.public.finished, true);
  assert.deepEqual(triggered.map(entry => entry.round), [8, 10, 12]);
  assert.equal(sowedInitial, true, "initial vegetable + grain fields were sown via UI");
  assert.equal(sowedMulti, true, "remaining=2 vegetable field was sown via UI");
  assert.equal(sawMultiVeg, true, "triggered round observed a remaining>=2 vegetable field counted once");
  assert.equal(sawGrainField, true, "triggered round excluded a standing grain field");
  assert.equal(sawEmptyField, true, "triggered round excluded an empty/harvested field");
  assert.equal(sawNonZeroVegFieldsAtTrigger, true);
  if (multiSownRound === 8) {
    assert.equal(sawZeroVegFieldsAtTrigger, true, "R12 end must observe 0 veg fields after R11 harvest");
  }
  for (const r of [7, 9, 11, 13, 14]) {
    assert.ok(nonTriggered.includes(r), `expected non-triggered round ${r} to be checked`);
  }
  assert.equal(owner(view).supply.stone, expectedStone);
  assert.equal(owner(view).supply.wood, expectedWood);
  assert.equal(view.standings.scores[0].categories.cards, expectedCardsScore);
  await replay(ctx, view);
  assert.deepEqual(ctx.errors, []);
});

test("D079: round 8 boundary play accepted with cost paid once; round 9 play rejected atomically", {
  timeout: 300000,
}, async t => {
  // Part A: Round 8 is the last legal round to play D079.
  {
    const setup = setupOccupation("E2E_D079_R8", {food: 50, wood: 1, clay: 2});
    const ctx = await start(t, {players: 2, cardIds: ["D079", setup.id], definitions: {[setup.id]: setup}});
    let view = await driveUntil(
      ctx.api,
      ctx.view,
      v => !v.harvest && !v.decision && v.public.active_player === 0 && v.legal.includes("lessons"),
      v => pickNeutralOrTracked(v, false),
    );
    view = await playOccupation(ctx, setup.id);
    if (view.harvest) view = await finishHarvest(ctx.api, view);

    view = await driveUntil(
      ctx.api,
      view,
      v => ready(v) && v.public.round === 8 && Boolean(minorSpace(v)),
      v => pickNeutralOrTracked(v, v.public.round === 7),
    );
    assert.equal(view.public.round, 8);
    const space = minorSpace(view);
    const before = {...owner(view).supply};
    view = await playMinor(ctx, "D079", space);
    assert.ok(owner(view).played_cards.includes("D079"));
    assert.equal(owner(view).supply.wood, before.wood - 1);
    assert.equal(owner(view).supply.clay, before.clay - 2);
    assert.equal(owner(view).supply.stone, before.stone);
    await replay(ctx, view);
    assert.deepEqual(ctx.errors, []);
  }

  // Part B: Round 9 rejects D079 atomically.
  {
    const setup = setupOccupation("E2E_D079_R9", {food: 50, wood: 1, clay: 2});
    const ctx = await start(t, {players: 2, cardIds: ["D079", setup.id], definitions: {[setup.id]: setup}});
    let view = await driveUntil(
      ctx.api,
      ctx.view,
      v => !v.harvest && !v.decision && v.public.active_player === 0 && v.legal.includes("lessons"),
      v => pickNeutralOrTracked(v, false),
    );
    view = await playOccupation(ctx, setup.id);
    if (view.harvest) view = await finishHarvest(ctx.api, view);

    view = await driveUntil(
      ctx.api,
      view,
      v => ready(v) && v.public.round === 9 && Boolean(minorSpace(v)),
      v => pickNeutralOrTracked(v, v.public.round === 8),
    );
    assert.equal(view.public.round, 9);
    const space = minorSpace(view);
    const beforeSave = (await ctx.api("/api/save", {})).save_text;
    const beforePublic = view.public;
    const rejected = await ctx.page.request.post(new URL("/api/play", BASE).href, {
      data: {space, detail: {PlayMinor: {card_id: "D079"}}},
    });
    assert.equal(rejected.ok(), false, "round 9 must reject D079");
    assert.equal((await ctx.api("/api/save", {})).save_text, beforeSave, "rejection must be atomic");
    await ctx.reload();
    view = await ctx.page.evaluate(() => state);
    assert.deepEqual(view.public, beforePublic);
    assert.deepEqual(ctx.errors, []);
  }
});
