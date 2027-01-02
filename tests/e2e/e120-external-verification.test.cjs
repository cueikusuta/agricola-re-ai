"use strict";

// E120 くず回収者 (Scrap Collector) — external Web verification.
// Spec cases covered through the normal browser Lessons path:
//   E120-alternating-placement, E120-collect-wood-rounds,
//   E120-collect-clay-rounds, E120-late-play-fewer-rounds, E120-overflow.
// The card and B007 come from the real registry, while the controlled card
// set keeps the opposing seat on inert fillers so resource deltas remain
// attributable to E120.  E120 is played from Lessons in the browser UI, and
// each future round is reached by ordinary quiet/food actions.  The separate
// zz-e120-canonical-deal.test.cjs covers the ordinary preset:"implemented" deal.

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, playMinor, playOccupation, saveReload, start,
} = require("./support/verify-batch12.cjs");

const CARD_ID = "E120";
// Spaces that grant neither wood nor clay, so a round-over-round supply
// change of exactly +1 is attributable to the E120 marker alone.
const QUIET_SPACES = ["fishing", "day_laborer", "grain_seeds", "reed_bank", "traveling_players"];

function quietPick(view) {
  const space = QUIET_SPACES.find(id => view.legal.includes(id));
  return space ? [space, "None"] : null;
}

// These spaces provide food without providing wood or clay.  With no major
// improvements, B007 supplies a real two-food grant; these ordinary actions
// fund the harvest feeding used on the way to the late play.
const FOOD_SPACES = ["day_laborer", "fishing", "traveling_players"];
function foodPick(view) {
  const space = FOOD_SPACES.find(id => view.legal.includes(id));
  return space ? [space, "None"] : quietPick(view);
}

const owner = view => view.public.players[0];
const deliveriesOf = (view, seat) => view.public.players[seat].round_space_deliveries ?? {};
const woodClay = view => ({wood: owner(view).supply.wood, clay: owner(view).supply.clay});

function scheduleFrom(playRound) {
  const expected = [];
  for (let offset = 1; offset <= 6; offset++) {
    const round = playRound + offset;
    if (round > 14) break; // rounds past 14 are discarded, never shifted/clamped
    expected.push({round, good: offset % 2 === 1 ? "wood" : "clay"});
  }
  return expected;
}

// The owner's remaining E120 markers are exactly `expected` (round -> good),
// every marker carries the E120 card id, and the other seat has none.
function assertMarkers(view, expected) {
  const deliveries = deliveriesOf(view, 0);
  for (const entries of Object.values(deliveries)) {
    for (const entry of entries) {
      assert.equal(entry.card_id, CARD_ID, "only E120 markers are scheduled for the owner");
    }
  }
  assert.deepEqual(
    Object.keys(deliveries).map(Number).sort((a, b) => a - b),
    expected.map(entry => entry.round),
    "remaining E120 round spaces",
  );
  for (const {round, good} of expected) {
    const entries = (deliveries[String(round)] ?? []).filter(entry => entry.card_id === CARD_ID);
    assert.equal(entries.length, 1, `one E120 marker on round ${round}`);
    assert.deepEqual(entries[0].payload, {good: {good, amount: 1}},
      `round ${round} holds 1 ${good}`);
  }
  assert.deepEqual(Object.keys(deliveriesOf(view, 1)), [],
    "the other seat never receives E120 markers");
}

async function advanceOneRound(api, view, choose = quietPick) {
  const round = view.public.round;
  let current = view;
  while (current.public.round === round) {
    assert.ok(!current.decision, "no decision interrupts the quiet round");
    if (current.harvest) { current = await finishHarvest(api, current); continue; }
    const action = choose(current);
    assert.ok(action, `no quiet action at round ${current.public.round}`);
    current = await api("/api/play", {space: action[0], detail: action[1]});
  }
  return current;
}

// Advance to the start of `due.round` and require exactly the due good (+1),
// the other good unchanged, and the due E120 marker consumed.
async function collectDueRound(api, view, due, choose = quietPick) {
  const before = woodClay(view);
  const next = await advanceOneRound(api, view, choose);
  assert.equal(next.public.round, due.round, `round ${due.round} starts`);
  const after = woodClay(next);
  assert.equal(after.wood, before.wood + (due.good === "wood" ? 1 : 0),
    `round ${due.round} start grants exactly 1 wood (due: ${due.good})`);
  assert.equal(after.clay, before.clay + (due.good === "clay" ? 1 : 0),
    `round ${due.round} start grants exactly 1 clay (due: ${due.good})`);
  const dueEntries = (deliveriesOf(next, 0)[String(due.round)] ?? [])
    .filter(entry => entry.card_id === CARD_ID);
  assert.deepEqual(dueEntries, [], `the E120 marker on round ${due.round} is consumed`);
  assert.deepEqual(Object.keys(deliveriesOf(next, 1)), [],
    "the other seat still has no E120 markers after the collection");
  return next;
}

// Save -> browser reload -> load must restore supply and the remaining
// schedule exactly; a reload that re-fired a collected marker would change
// the supply here.
async function saveReloadChecked(ctx, view, remaining) {
  const supplyBefore = {...owner(view).supply};
  const loaded = await saveReload(ctx, restored => {
    assert.deepEqual(restored.public.players[0].supply, supplyBefore,
      "save/load restores the supply without re-granting a collected marker");
    assertMarkers(restored, remaining);
    assert.ok(restored.public.players[0].played_cards.includes(CARD_ID));
  });
  assert.deepEqual(loaded.public.players[0].supply, supplyBefore);
  assertMarkers(loaded, remaining);
  return loaded;
}

function lessonsReady(view, roundReady) {
  return roundReady(view) && view.legal.includes("lessons")
    && view.public.active_player === 0 && view.public.workers_placed[0] === 0
    && !view.decision && !view.harvest;
}

test("E120: alternating placement on the next 6 rounds and one collection per round start", {
  timeout: 180000,
}, async t => {
  const ctx = await start(t, {players: 2, cardIds: [CARD_ID]});
  const {api, errors} = ctx;
  let view = await driveUntil(api, ctx.view, v => lessonsReady(v, () => true), quietPick);
  const playRound = view.public.round;
  const beforePlay = woodClay(view);
  assert.ok(view.hand.includes(CARD_ID), "E120 is dealt into the human hand");

  view = await playOccupation(ctx, CARD_ID);
  assert.ok(owner(view).played_cards.includes(CARD_ID), "E120 is in the played area");
  assert.equal(view.hand.includes(CARD_ID), false, "E120 leaves the hand after being played");
  assert.equal(view.public.round, playRound, "playing E120 does not end the round");
  assert.deepEqual(woodClay(view), beforePlay,
    "no wood or clay is gained on the play round itself");

  const expected = scheduleFrom(playRound);
  assert.equal(expected.length, 6, "an early play schedules the full six rounds");
  assert.deepEqual(expected.map(entry => entry.good),
    ["wood", "clay", "wood", "clay", "wood", "clay"], "wood starts the alternation");
  assertMarkers(view, expected);

  for (let index = 0; index < expected.length; index++) {
    view = await collectDueRound(api, view, expected[index]);
    assertMarkers(view, expected.slice(index + 1));
    if (index === 1) {
      // Mid-schedule save/reload: remaining markers and supply are restored
      // exactly, and the next collections below grant only their own due good.
      view = await saveReloadChecked(ctx, view, expected.slice(index + 1));
    }
  }

  assert.deepEqual(woodClay(view),
    {wood: beforePlay.wood + 3, clay: beforePlay.clay + 3},
    "all six rounds collected: 3 wood and 3 clay in total");
  assertMarkers(view, []);
  view = await saveReloadChecked(ctx, view, []);
  assert.deepEqual(errors, []);
});

test("E120: a late play discards rounds past 14, still collects round 14, and never double-fires", {
  timeout: 300000,
}, async t => {
  // B007 is a real minor improvement with no cost or prerequisite.  With no
  // major improvements its on-play effect grants exactly 2 food and no
  // wood/clay.  Day Laborer/Fishing then fund the ordinary harvest feeding on
  // the way to the late round; there is no injected setup resource grant.
  const ctx = await start(t, {
    players: 2,
    cardIds: [CARD_ID, "B007"],
  });
  const {api, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && !v.harvest && v.hand.includes("B007"),
    quietPick);
  const foodBeforeB007 = owner(view).supply.food;
  view = await playMinor(ctx, "B007");
  assert.equal(owner(view).supply.food, foodBeforeB007 + 2,
    "B007 grants its printed 2 food through the normal minor-improvement path");

  view = await driveUntil(api, view,
    v => lessonsReady(v, current => current.public.round >= 10), foodPick, 600);
  const playRound = view.public.round;
  assert.ok(playRound >= 10 && playRound <= 13,
    `E120 is played late (round ${playRound}, still able to reach round 14)`);
  const beforePlay = woodClay(view);

  view = await playOccupation(ctx, CARD_ID);
  assert.ok(owner(view).played_cards.includes(CARD_ID));
  assert.equal(view.public.round, playRound, "playing E120 does not end the round");
  assert.deepEqual(woodClay(view), beforePlay,
    "no wood or clay is gained on the late play round itself");

  const expected = scheduleFrom(playRound);
  assert.ok(expected.length < 6, "rounds past 14 are discarded, not scheduled");
  assert.equal(expected[expected.length - 1].round, 14,
    "the schedule still ends on round 14 (no clamping onto round 14)");
  assertMarkers(view, expected);

  for (let index = 0; index < expected.length; index++) {
    view = await collectDueRound(api, view, expected[index], foodPick);
    assertMarkers(view, expected.slice(index + 1));
    if (index === 0) {
      view = await saveReloadChecked(ctx, view, expected.slice(index + 1));
    }
  }

  const totals = {
    wood: expected.filter(entry => entry.good === "wood").length,
    clay: expected.filter(entry => entry.good === "clay").length,
  };
  assert.deepEqual(woodClay(view),
    {wood: beforePlay.wood + totals.wood, clay: beforePlay.clay + totals.clay},
    "every surviving late marker, including round 14, is collected exactly once");
  assertMarkers(view, []);
  view = await saveReloadChecked(ctx, view, []);
  assert.deepEqual(errors, []);
});
