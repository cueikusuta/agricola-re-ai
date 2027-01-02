"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  BASE,
  animalCount,
  driveUntil,
  finishHarvest,
  playMinor,
  playOccupation,
  saveReload,
  setupOccupation,
  start,
} = require("./support/verify-batch7.cjs");

// D038 搾乳台 (Milking Stool), external Web verification.
// Spec: data/bga-card-specs/D038.json (cost 1 wood, prerequisite 2
// occupations, printed points 0). Each harvest field phase: 1/2/3 food for
// at least 1/3/5 cattle. End scoring: 1 bonus point per 2 cattle (floor).
//
// Route: real registered D038 definition dealt by /api/new, played through
// the browser UI at the meeting place. Cattle and farm shape are obtained
// only through ordinary actions (lessons occupations and a fenced pasture),
// never by injecting state. The 4-cell pasture used below legally holds up
// to 8 cattle, so 0..6 cattle need no capacity repair.

const HARVEST_FOOD_BY_CATTLE = [0, 1, 1, 2, 2, 3, 3];
// Ordinary livestock score for cattle, distinct from the D038 card bonus.
const CATTLE_SCORE_BY_COUNT = [-1, 1, 2, 2, 3, 3, 4];
// Ordinary resource/work spaces playable with detail "None". Farmland and
// the meeting place are deliberately excluded from generic driving so the
// pasture cells and the D038 play cannot be disturbed by filler actions.
const IDLE_SPACES = [
  "forest", "clay_pit", "reed_bank", "hollow", "copse", "grove",
  "western_quarry", "eastern_quarry", "day_laborer", "fishing",
  "grain_seeds", "traveling_players",
];

function idleChoice(view) {
  const space = IDLE_SPACES.find(id => view.legal.includes(id));
  return space ? [space, "None"] : null;
}

function freshWorker(view, space) {
  return view.legal.includes(space) &&
    view.public.workers_placed[0] === 0 && !view.decision && !view.harvest;
}

// Plays setup occupation (1st occupation), fences a legal 4-cell pasture,
// plays a second occupation, plays D038 through the UI, then optionally
// plays a cattle-gaining occupation. With checkPrerequisite, first proves
// the Web/API route rejects D038 with only 1 occupation and 1+ wood.
async function preparePlayed(t, cattle, {checkPrerequisite = true} = {}) {
  // Amounts stay within the card-structure bound (each amount <= 30);
  // the server rejects a custom card set with a larger single amount.
  const setup = setupOccupation("E2E_SETUP_D038", {wood: 24, food: 30});
  const second = {
    id: "E2E_OCC_D038", kind: "occupation", cost: [], points: 0,
    effects: [{OnPlayGain: {good: "grain", amount: 1}}],
  };
  const definitions = {
    E2E_SETUP_D038: setup,
    E2E_OCC_D038: second,
  };
  const cardIds = ["D038", "E2E_SETUP_D038", "E2E_OCC_D038"];
  if (cattle > 0) {
    definitions.E2E_CATTLE_D038 = {
      id: "E2E_CATTLE_D038", kind: "occupation", cost: [], points: 0,
      effects: [{OnPlayGainAnimal: {animal: "cattle", amount: cattle}}],
    };
    cardIds.push("E2E_CATTLE_D038");
  }
  const ctx = await start(t, {players: 2, cardIds, definitions});
  const {api, errors, page} = ctx;

  let view = await playOccupation(ctx, "E2E_SETUP_D038");

  if (checkPrerequisite) {
    view = await driveUntil(api, view, v => freshWorker(v, "meeting_place"), idleChoice);
    const beforeSupply = {...view.public.players[0].supply};
    const beforePlayed = [...view.public.players[0].played_cards];
    assert.ok(beforePlayed.includes("E2E_SETUP_D038"));
    assert.ok(!beforePlayed.includes("E2E_OCC_D038"),
      "exactly one occupation is played before the prerequisite check");
    assert.ok(beforeSupply.wood >= 1, "the 1-wood cost alone is affordable");
    const rejected = await page.request.post(new URL("/api/play", BASE).href, {
      data: {space: "meeting_place", detail: {PlayMinor: {card_id: "D038"}}},
    });
    assert.equal(rejected.ok(), false,
      `D038 with only 1 occupation must be rejected: ${await rejected.text()}`);
    await ctx.reload();
    const after = await page.evaluate(() => state.public.players[0]);
    assert.deepEqual(after.supply, beforeSupply, "rejected play pays nothing");
    assert.deepEqual(after.played_cards, beforePlayed, "rejected play is not played");
    view = await page.evaluate(() => state);
  }

  // Legal 4-cell pasture (capacity 8 cattle) built by the fencing action.
  view = await driveUntil(api, view, v => v.legal.includes("fencing") && !v.decision, idleChoice);
  view = await api("/api/play", {
    space: "fencing", detail: {Fence: {pastures: [[1, 2, 6, 7]]}},
  });
  assert.equal(view.public.players[0].pastures.length, 1);
  assert.equal(view.public.players[0].pastures[0].cells.length, 4,
    "a 4-cell pasture legally holds up to 8 cattle");

  // Second occupation, satisfying the printed prerequisite of 2.
  view = await driveUntil(api, view, v => freshWorker(v, "lessons"), idleChoice);
  view = await playOccupation(ctx, "E2E_OCC_D038", "lessons");

  // Normal play of the real D038 through the browser UI.
  view = await driveUntil(api, view, v => freshWorker(v, "meeting_place"), idleChoice);
  const woodBeforeMinor = view.public.players[0].supply.wood;
  assert.ok(woodBeforeMinor >= 1, "1 wood is available for D038");
  view = await playMinor(ctx, "D038");
  assert.ok(view.public.players[0].played_cards.includes("D038"));
  assert.equal(view.public.players[0].supply.wood, woodBeforeMinor - 1,
    "D038 costs exactly 1 wood");
  assert.equal(view.standings.scores[0].categories.cards, 0, "printed points are 0");
  assert.equal(view.standings.scores[0].categories.card_bonus, 0,
    "no cattle yet, so no end-game bonus");
  assert.equal(view.standings.scores[1].categories.card_bonus, 0,
    "the other seat receives no D038 bonus");

  if (cattle > 0) {
    // Gaining cattle while D038 is already in play must not pay food until
    // the harvest field phase; the only food change is the Lessons fee.
    view = await driveUntil(api, view, v => freshWorker(v, "lessons"), idleChoice);
    const foodBeforeCattle = view.public.players[0].supply.food;
    const woodBeforeCattle = view.public.players[0].supply.wood;
    view = await playOccupation(ctx, "E2E_CATTLE_D038", "lessons");
    assert.equal(animalCount(view.public.players[0], "cattle"), cattle);
    assert.equal(view.public.players[0].pastures[0].quantity, cattle);
    assert.equal(view.public.players[0].supply.food, foodBeforeCattle - 1,
      "acquiring cattle does not fire D038 before harvest (Lessons fee only)");
    assert.equal(view.public.players[0].supply.wood, woodBeforeCattle);
    assert.equal(view.standings.scores[0].categories.card_bonus, Math.floor(cattle / 2),
      "scoring preview reflects floor(cattle/2) bonus points");
    assert.equal(view.standings.scores[0].categories.cattle, CATTLE_SCORE_BY_COUNT[cattle],
      "ordinary cattle score stays in its own category");
    assert.equal(view.standings.scores[0].categories.cards, 0,
      "printed points stay 0 after gaining cattle");
  }
  return {ctx, view, errors};
}

async function advanceToFirstHarvest(api, view) {
  let current = view;
  for (let step = 0; step < 160 && !current.harvest; step++) {
    assert.equal(current.decision, null, `unexpected decision ${current.decision?.type}`);
    assert.equal(current.public.finished, false, "game finished before the first harvest");
    const action = idleChoice(current);
    assert.ok(action, `no legal ordinary action at round ${current.public.round}`);
    current = await api("/api/play", {space: action[0], detail: action[1]});
  }
  assert.ok(current.harvest, "a harvest starts");
  return current;
}

// Drives to the first harvest after D038, asserts the field-phase preview
// (after preparation, before feeding and before breeding), then settles
// feeding/breeding. Returns the settled view.
async function runFirstHarvest(ctx, view, cattle) {
  const {api} = ctx;
  view = await advanceToFirstHarvest(api, view);
  const pub0 = view.public.players[0];
  const pub1 = view.public.players[1];
  const prev0 = view.harvest.preview.players[0];
  const prev1 = view.harvest.preview.players[1];
  assert.equal(animalCount(pub0, "cattle"), cattle);
  assert.equal(animalCount(prev0, "cattle"), cattle,
    "the field-phase preview count is the pre-breeding count");
  assert.equal(prev0.supply.food - pub0.supply.food, HARVEST_FOOD_BY_CATTLE[cattle],
    `${cattle} cattle pay ${HARVEST_FOOD_BY_CATTLE[cattle]} food in the field phase`);
  assert.equal(prev1.supply.food - pub1.supply.food, 0,
    "the seat without D038 gains no field-phase food");
  assert.equal(prev1.played_cards.includes("D038"), false);
  assert.equal(view.standings.scores[0].categories.card_bonus, Math.floor(cattle / 2));
  assert.equal(view.standings.scores[0].categories.cattle, CATTLE_SCORE_BY_COUNT[cattle]);
  assert.equal(view.standings.scores[0].categories.cards, 0);
  assert.equal(view.standings.scores[1].categories.card_bonus, 0,
    "the other seat receives no D038 bonus at harvest");

  const family = prev0.family;
  const settled = await finishHarvest(api, view);
  assert.equal(settled.public.players[0].supply.food, prev0.supply.food - family * 2,
    "settled food is preview food minus feeding only");
  assert.equal(animalCount(settled.public.players[0], "cattle"), cattle,
    "discarded breeding newborns do not change the field-phase count");
  return settled;
}

for (const cattle of [0, 1, 2, 3, 4, 5, 6]) {
  test(`D038 external Web: ${cattle} cattle pays ${HARVEST_FOOD_BY_CATTLE[cattle]} food in the field phase and scores ${Math.floor(cattle / 2)} bonus points`, {
    timeout: 240000,
  }, async t => {
    const {ctx, view, errors} = await preparePlayed(t, cattle);
    const settled = await runFirstHarvest(ctx, view, cattle);
    const ownerFood = settled.public.players[0].supply.food;
    await saveReload(ctx, loaded => {
      assert.ok(loaded.public.players[0].played_cards.includes("D038"));
      assert.equal(animalCount(loaded.public.players[0], "cattle"), cattle);
      assert.equal(loaded.public.players[0].supply.food, ownerFood);
      assert.equal(loaded.standings.scores[0].categories.card_bonus, Math.floor(cattle / 2));
      assert.equal(loaded.standings.scores[0].categories.cattle, CATTLE_SCORE_BY_COUNT[cattle]);
      assert.equal(loaded.standings.scores[0].categories.cards, 0);
    });
    assert.deepEqual(errors, []);
  });
}

test("D038 external Web: a full R14 game with 5 cattle floors the bonus to 2 points and replays", {
  timeout: 360000,
}, async t => {
  const {ctx, view, errors} = await preparePlayed(t, 5, {checkPrerequisite: false});
  const {api} = ctx;
  let current = await runFirstHarvest(ctx, view, 5);

  // runFirstHarvest proved the first field phase. The spec frequency is
  // every_harvest, so each later field phase in this same real game must
  // pay the same 3 food for 5 cattle again (preview is before feeding and
  // before any breeding), and the seat without D038 must still gain none.
  let fieldApplications = 1;
  for (let guard = 0; guard < 900 && !current.public.finished; guard++) {
    if (current.harvest) {
      const pub0 = current.public.players[0];
      const prev0 = current.harvest.preview.players[0];
      const prev1 = current.harvest.preview.players[1];
      assert.equal(animalCount(prev0, "cattle"), 5,
        `field phase #${fieldApplications + 1} uses the pre-breeding cattle count`);
      assert.equal(prev0.supply.food - pub0.supply.food, 3,
        `field phase #${fieldApplications + 1} pays 3 food for 5 cattle again`);
      // The preview-vs-public food delta for the seat whose final worker
      // triggered this harvest also includes that worker action's gain
      // (e.g. accumulated Day Laborer food), so the other seat is checked
      // by card possession and bonus instead of by food delta.
      assert.equal(prev1.played_cards.includes("D038"), false,
        `field phase #${fieldApplications + 1} still has no D038 in the other seat`);
      assert.equal(current.standings.scores[1].categories.card_bonus, 0,
        `field phase #${fieldApplications + 1} gives the other seat no D038 bonus`);
      fieldApplications++;
      current = await finishHarvest(api, current);
      continue;
    }
    assert.equal(current.decision, null, `unexpected decision ${current.decision?.type}`);
    const action = idleChoice(current);
    assert.ok(action, `no legal ordinary action at round ${current.public.round}`);
    current = await api("/api/play", {space: action[0], detail: action[1]});
  }
  assert.equal(current.public.finished, true, "the real R14 game completes");
  assert.ok(fieldApplications >= 3,
    `D038 fired at ${fieldApplications} field phases (first harvest plus repeats)`);

  const score = current.standings.scores[0];
  assert.equal(animalCount(current.public.players[0], "cattle"), 5,
    "five cattle are kept legally through every harvest (breeding discarded)");
  assert.equal(current.public.players[0].pastures[0].cells.length, 4,
    "the 4-cell pasture needs no capacity repair for 5 cattle");
  assert.equal(current.public.players[0].pastures[0].quantity, 5);
  assert.equal(score.categories.cattle, 3, "ordinary cattle score for 5 cattle");
  assert.equal(score.categories.card_bonus, 2, "floor(5/2) D038 bonus points");
  assert.equal(score.categories.cards, 0, "printed points are 0");
  assert.equal(current.standings.scores[1].categories.card_bonus, 0,
    "the other seat receives no D038 bonus at the end");
  assert.equal(score.total, Object.values(score.categories).reduce((sum, points) => sum + points, 0),
    "the total is the sum of the separated categories");

  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.finished, true);
    assert.deepEqual(loaded.public, current.public);
    assert.deepEqual(loaded.standings, current.standings);
    assert.equal(animalCount(loaded.public.players[0], "cattle"), 5);
    assert.equal(loaded.standings.scores[0].categories.card_bonus, 2);
    assert.equal(loaded.standings.scores[0].categories.cattle, 3);
  });
  assert.deepEqual(errors, []);
});
