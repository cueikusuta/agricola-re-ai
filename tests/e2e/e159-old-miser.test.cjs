"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, playOccupation, safe, saveReload, start,
} = require("./support/verify-batch7.cjs");
const {openBrowser, client} = require("./optional-choice-helpers.cjs");

// E159 老いた守銭奴 (Old Miser): 4-player-only occupation. Passive: each of
// the owner's family members needs 1 less food at every harvest feeding
// phase (adults 2→1, newborns 1→0). Scoring: the owner's family members are
// worth 2 points each instead of 3; the replacement is a bounded card_bonus
// delta, never a negative-points component for C135 村長 (Constable).
// Spec: data/bga-card-specs/E159.json; ledger web_test_status=not_run is
// what these normal-game (real Chromium) scenarios upgrade to `passed`.

const owner = view => view.public.players[0];
const sumCategories = categories => Object.values(categories).reduce((a, b) => a + b, 0);

// Rich filler occupation so the E159 owner can build a room, grow the
// family and pay every harvest without touching food-granting filler
// actions. Each OnPlayGain amount stays within the card-set validation
// ceiling of 30 (effect_validation.rs), splitting larger totals across
// several grants.
const richSetup = (id, {food = 40} = {}) => ({
  id,
  kind: "occupation",
  cost: [],
  points: 0,
  effects: [
    ...(food > 0
      ? [{OnPlayGain: {good: "food", amount: Math.min(food, 30)}},
         ...(food > 30 ? [{OnPlayGain: {good: "food", amount: food - 30}}] : [])]
      : []),
    {OnPlayGain: {good: "wood", amount: 12}},
    {OnPlayGain: {good: "clay", amount: 8}},
    {OnPlayGain: {good: "reed", amount: 8}},
    {OnPlayGain: {good: "stone", amount: 4}},
  ],
});

// Saves the finished state, reloads it and asserts the public state and the
// log integrity hash replay identically (the d065 saved-replay pattern).
async function assertReplayIdentical(ctx, view) {
  const before = JSON.parse((await ctx.api("/api/save", {})).save_text);
  assert.ok(before.game.log.integrity_hash, "the save records a log integrity hash");
  await saveReload(ctx, loaded => assert.deepEqual(loaded.public, view.public,
    "the public state replays identically after save/load"));
  const after = JSON.parse((await ctx.api("/api/save", {})).save_text);
  assert.equal(after.game.log.integrity_hash, before.game.log.integrity_hash,
    "the replayed log has the same integrity hash");
}

// Drives player 0 with neutral filler work until the harvest reaches the
// feeding phase (no fields, so the field phase never appears).
async function driveToFeeding(api, view, maxSteps = 800) {
  let cur = view;
  for (let i = 0; i < maxSteps && !(cur.harvest && cur.harvest.phase === "feeding"); i++) {
    if (cur.harvest) { cur = await finishHarvest(api, cur); continue; }
    assert.equal(cur.decision, null);
    if (cur.public.finished) throw new Error("game finished before the feeding phase");
    const action = safe(cur);
    assert.ok(action, `a filler action exists at round ${cur.public.round}`);
    cur = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  assert.ok(cur.harvest && cur.harvest.phase === "feeding", "a harvest feeding phase is reached");
  return cur;
}

test("E159: the 4-player feeding owes 1 food per adult and 0 for the newborn", {
  timeout: 400000,
}, async t => {
  const ctx = await start(t, {
    players: 4,
    cardIds: ["E159", "E2E_SETUP_E159"],
    definitions: {E2E_SETUP_E159: richSetup("E2E_SETUP_E159")},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_E159");
  view = await playOccupation(ctx, "E159", "extra_lessons");
  assert.ok(owner(view).played_cards.includes("E159"), "E159 is played");

  // Live scoring preview: the family category stays 3 per member; the
  // printed 2-per-member replacement lands as a -family card_bonus delta
  // (2 adults: family 6, card_bonus -2, net 4 = 2 per member).
  let cats = view.standings.scores[0].categories;
  assert.equal(cats.family, 6, "the family category itself stays 3 points per member");
  assert.equal(cats.card_bonus, -2, "the replacement subtracts 1 point per member via card_bonus");
  assert.equal(view.standings.scores[0].total, sumCategories(cats), "total equals the category sum");

  // A room and a family growth: the newborn joins before the first harvest.
  view = await driveUntil(api, view, v => v.legal.includes("farm_expansion") &&
    (v.detail_hints?.farm_expansion?.room_cells ?? []).length >= 1, safe);
  view = await api("/api/play", {
    space: "farm_expansion",
    detail: {Build: {rooms: [view.detail_hints.farm_expansion.room_cells[0]], stables: []}},
  });
  view = await driveUntil(api, view, v => v.legal.includes("family_growth_with_room"), safe);
  view = await api("/api/play", {space: "family_growth_with_room", detail: "None"});
  assert.equal(owner(view).family, 3);
  assert.equal(owner(view).newborns, 1, "a newborn joined the family");
  cats = view.standings.scores[0].categories;
  assert.equal(cats.family, 9, "still 3 per member in the family category");
  assert.equal(cats.card_bonus, -3, "the delta tracks the grown family 1:1");

  // Feeding phase of the first harvest (round 4): 2 adults owe 1 each and
  // the newborn owes 0, so the web hint must report 2 owed.
  view = await driveToFeeding(api, view);
  assert.equal(view.feeding_hints?.owed_food, 2,
    "2 adults × (2-1) + 1 newborn × max(1-1, 0) = 2");
  assert.equal(view.feeding_hints?.stored_food, 40);

  view = await finishHarvest(api, view);
  assert.equal(owner(view).supply.food, 38, "40 stored − 2 owed");
  assert.equal(owner(view).begging, 0, "no begging markers with enough food");
  assert.equal(owner(view).newborns, 0, "the newborn is reset after the feeding");
  cats = view.standings.scores[0].categories;
  assert.equal(cats.family, 9, "family 3 members stay 3 points each after the harvest");
  assert.equal(cats.card_bonus, -3, "the 2-per-member replacement persists");
  assert.equal(view.standings.scores[0].total, sumCategories(cats));

  await assertReplayIdentical(ctx, view);
  assert.deepEqual(errors, []);
});

test("E159: a food shortage takes begging cards for the discounted owed amount only", {
  timeout: 400000,
}, async t => {
  const ctx = await start(t, {
    players: 4,
    cardIds: ["E159", "E2E_SETUP_E159_POOR"],
    definitions: {E2E_SETUP_E159_POOR: richSetup("E2E_SETUP_E159_POOR", {food: 0})},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_E159_POOR");
  view = await playOccupation(ctx, "E159", "extra_lessons");
  view = await driveUntil(api, view, v => v.legal.includes("farm_expansion") &&
    (v.detail_hints?.farm_expansion?.room_cells ?? []).length >= 1, safe);
  view = await api("/api/play", {
    space: "farm_expansion",
    detail: {Build: {rooms: [view.detail_hints.farm_expansion.room_cells[0]], stables: []}},
  });
  view = await driveUntil(api, view, v => v.legal.includes("family_growth_with_room"), safe);
  view = await api("/api/play", {space: "family_growth_with_room", detail: "None"});
  assert.equal(owner(view).newborns, 1);

  view = await driveToFeeding(api, view);
  assert.equal(view.feeding_hints?.owed_food, 2, "2 adults owe 1 each; the newborn owes 0");
  assert.equal(view.feeding_hints?.stored_food, 0, "no food is stored");

  view = await finishHarvest(api, view);
  // The owed amount floors at 0 per newborn instead of underflowing: the
  // shortage converts exactly the 2 adult food into 2 begging cards (never
  // 3, and never a negative marker count).
  assert.equal(owner(view).begging, 2, "only the discounted owed amount becomes begging cards");
  assert.equal(owner(view).supply.food, 0);
  assert.equal(owner(view).newborns, 0);
  const cats = view.standings.scores[0].categories;
  assert.equal(cats.begging, -6, "2 begging cards cost 3 points each at scoring");
  assert.equal(view.standings.scores[0].total, sumCategories(cats));

  await assertReplayIdentical(ctx, view);
  assert.deepEqual(errors, []);
});

test("E159: final scoring pays 2 per family member and C135 still qualifies the owner", {
  timeout: 590000,
}, async t => {
  const ctx = await start(t, {
    players: 4,
    cardIds: ["E159", "C135", "E2E_SETUP_E159_END"],
    definitions: {E2E_SETUP_E159_END: richSetup("E2E_SETUP_E159_END")},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_E159_END");
  view = await playOccupation(ctx, "E159", "extra_lessons");

  // A clean farmyard keeps every base scoring category non-negative: one
  // 1-cell pasture (4 of the 15 fences) plus 12 plowed fields cover all 13
  // free cells around the starting wooden house. With no negative component
  // except E159's bounded replacement, C135's all-players +3 must still
  // reach the owner — the printed replacement is not a negative-points
  // component.
  const plowCells = [1, 2, 3, 4, 6, 7, 8, 9, 10, 11, 12, 13];
  const goals = [
    view => view.legal.includes("lessons"),
    view => view.legal.includes("fencing"),
    ...plowCells.map(() => view => view.legal.includes("farmland")),
  ];
  const acts = [
    () => playOccupation(ctx, "C135", "lessons"),
    () => api("/api/play", {space: "fencing", detail: {Fence: {pastures: [[14]]}}}),
    ...plowCells.map(cell => () => api("/api/play", {space: "farmland", detail: {Plow: {cell}}})),
  ];
  for (let goal = 0; goal < goals.length; goal++) {
    view = await driveUntil(api, view, goals[goal], safe, 600);
    view = await acts[goal]();
    assert.equal(view.decision, null, `goal ${goal} resolves without a pending decision`);
  }
  let cats = view.standings.scores[0].categories;
  assert.equal(cats.unused, 0, "the farmyard is fully used");
  assert.equal(cats.fields, 4, "12 plowed fields cap at 4 points");
  assert.equal(cats.pastures, 1, "1 pasture scores 1 point");
  assert.equal(cats.family, 6);
  // C135 pays its +3 through card_bonus on top of E159's -2: exactly 1. If
  // the family replacement were treated as a negative-points component the
  // owner would be disqualified and card_bonus would stay -2.
  assert.equal(cats.card_bonus, 1,
    "C135's +3 lands despite E159's -2 family replacement");
  assert.equal(view.standings.scores[0].total, sumCategories(cats));

  // Drive the remaining rounds to the real end of the 4-player game.
  view = await driveUntil(api, view, v => v.public.finished, safe, 900);
  assert.ok(view.public.finished, "the 4-player game reaches its final scoring");
  cats = view.standings.scores[0].categories;
  assert.equal(cats.family, 6, "final scoring keeps 3 per member in the family category");
  assert.equal(cats.card_bonus, 1, "final card_bonus = E159 −2 + C135 +3 (net family: 4 = 2 per member)");
  assert.equal(cats.begging, 0, "no begging cards at the final scoring");
  assert.equal(cats.unused, 0);
  assert.equal(view.standings.scores[0].total, sumCategories(cats));

  await assertReplayIdentical(ctx, view);
  assert.deepEqual(errors, []);
});

test("E159: the pure final scoring subtracts exactly 1 point per family member", {
  timeout: 590000,
}, async t => {
  const ctx = await start(t, {
    players: 4,
    cardIds: ["E159", "E2E_SETUP_E159_PURE"],
    definitions: {E2E_SETUP_E159_PURE: richSetup("E2E_SETUP_E159_PURE", {food: 60})},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_E159_PURE");
  view = await playOccupation(ctx, "E159", "extra_lessons");
  view = await driveUntil(api, view, v => v.public.finished, safe, 900);
  assert.ok(view.public.finished, "the 4-player game reaches its final scoring");
  const cats = view.standings.scores[0].categories;
  assert.equal(cats.family, 6, "2 members score 3 each in the family category");
  assert.equal(cats.card_bonus, -2, "the printed replacement subtracts 1 per member");
  assert.equal(cats.begging, 0);
  assert.equal(view.standings.scores[0].total, sumCategories(cats));

  await assertReplayIdentical(ctx, view);
  assert.deepEqual(errors, []);
});

test("E159: the normal web deal excludes the 4-player-only occupation at 2p and 3p", {
  timeout: 120000,
}, async t => {
  const {page, errors} = await openBrowser(t, {deferLoad: true});
  const ui = client(page);
  for (const players of [2, 3]) {
    const view = await ui.api("/api/new", {players, seed: 42, budget: 1, preset: "implemented"});
    assert.ok(!view.card_definitions.some(card => card.id === "E159"),
      `the ${players}-player implemented pool must not contain E159`);
    assert.ok(!view.hand.includes("E159"),
      `E159 must never be dealt into a ${players}-player hand`);
  }
  const four = await ui.api("/api/new", {players: 4, seed: 42, budget: 1, preset: "implemented"});
  assert.ok(four.card_definitions.some(card => card.id === "E159"),
    "the 4-player implemented pool contains E159");
  assert.deepEqual(errors, []);
});
