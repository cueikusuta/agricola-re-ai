"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  BASE, driveUntil, finishHarvest, playOccupation, safe, saveReload, start,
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
// The 2016 revised harvest years (model.rs HARVEST_ROUNDS).
const HARVEST_ROUNDS = [4, 7, 9, 11, 13, 14];
// The farm view serializes Tile::Field as an object and Tile::Empty as the
// plain string "Empty" (model validation_state neighbors layout: 5 columns,
// 3 rows).
const isFieldTile = tile => typeof tile === "object" && tile !== null && "Field" in tile;
const neighborsOf = i => {
  const x = i % 5;
  const out = [];
  if (x > 0) out.push(i - 1);
  if (x < 4) out.push(i + 1);
  if (i >= 5) out.push(i - 5);
  if (i < 10) out.push(i + 5);
  return out;
};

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

// The authoritative server view (GET /api/state), used to re-sync after a
// rejected play instead of driving on a stale snapshot.
async function serverView(ctx) {
  const response = await ctx.page.request.get(new URL("/api/state", BASE).href);
  assert.ok(response.ok(), await response.text());
  return response.json();
}

// Posts /api/play without asserting, so the driver can react to a rejection.
async function tryPlay(ctx, body) {
  const response = await ctx.page.request.post(new URL("/api/play", BASE).href, {data: body});
  const text = await response.text();
  return response.ok() ? {view: JSON.parse(text)} : {error: text};
}

// Compact farm/round digest for rejection diagnostics.
const stateDigest = view => `r${view.public.round} farm=${owner(view).farm
  .map(c => isFieldTile(c.tile) ? "F" : c.tile === "Empty" ? "." : typeof c.tile === "object" ? "P" : "R")
  .join("")} q${view.public.work_quota.join("")} w${view.public.workers_placed.join("")}`;

// Drives the human seat with neutral filler work until `ready(view)` holds
// on the human turn, then performs `act(view)` once. A rejected action
// (turn raced past the snapshot) re-syncs with the server and keeps
// driving instead of failing the scenario.
async function driveToGoal(ctx, view, ready, act, label, maxSteps = 900) {
  const {api} = ctx;
  let cur = view;
  let rejections = 0;
  for (let i = 0; i < maxSteps; i++) {
    if (cur.harvest) { cur = await finishHarvest(api, cur); continue; }
    assert.equal(cur.decision, null, `${label}: unexpected decision`);
    if (cur.public.finished) throw new Error(`${label}: the game finished first`);
    if (cur.public.active_player === 0 && ready(cur)) {
      const attempt = await act(cur);
      if (attempt.view) {
        assert.equal(attempt.view.decision, null, `${label}: unresolved decision`);
        return attempt.view;
      }
      assert.ok(++rejections <= 6, `${label}: ${attempt.error} @ ${stateDigest(cur)}`);
      cur = await serverView(ctx);
      continue;
    }
    const action = safe(cur);
    assert.ok(action, `${label}: a filler action exists at round ${cur.public.round}`);
    const attempt = await tryPlay(ctx, {space: action[0], detail: action[1] ?? "None"});
    if (attempt.view) {
      cur = attempt.view;
    } else {
      assert.ok(++rejections <= 6, `${label}: ${attempt.error} @ ${stateDigest(cur)}`);
      cur = await serverView(ctx);
    }
  }
  throw new Error(`${label}: not reached within ${maxSteps} steps`);
}

// Grows the family as the round's FINAL placement inside a harvest round.
// The feeding stages for the human only when the human makes the round's
// final placement (will_harvest_after_work + queue_harvest): a CPU-final
// round resolves every seat's feeding with the default policy inside the
// CPU's apply and never stages an editor. The earlier growth gives the
// human a 3-worker quota against the CPUs' 2, which makes the human's last
// placement the round-final one. The growth response then stages the
// feeding with the newborn still flagged; the owed hint and the resolved
// outcome are asserted at the call site. Returns the fed view plus the
// pre-feeding anchors.
async function growNewbornAndFeed(ctx, view, label) {
  const {api} = ctx;
  let cur = view;
  let rejections = 0;
  for (let i = 0; i < 900; i++) {
    if (cur.harvest) { cur = await finishHarvest(api, cur); continue; }
    assert.equal(cur.decision, null, `${label}: unexpected decision`);
    if (cur.public.finished) throw new Error(`${label}: the game finished first`);
    const myLeft = cur.public.work_quota[0] - cur.public.workers_placed[0];
    const totalLeft = cur.public.work_quota.reduce((a, b) => a + b, 0)
      - cur.public.workers_placed.reduce((a, b) => a + b, 0);
    if (cur.public.active_player === 0 && myLeft === 1 && totalLeft === 1
        && HARVEST_ROUNDS.includes(cur.public.round)
        && cur.legal.includes("family_growth_with_room")) {
      const attempt = await tryPlay(ctx, {space: "family_growth_with_room", detail: "None"});
      if (attempt.view) {
        const grown = attempt.view;
        assert.ok(grown.harvest, `${label}: the final-placement growth stages the feeding`);
        assert.equal(grown.harvest.phase, "feeding", `${label}: the feeding phase is staged`);
        assert.equal(owner(grown).newborns, 1, `${label}: the newborn joined this round`);
        const family = owner(grown).family;
        // Adults owe family-1 × (2-1) and the newborn owes max(1-1, 0).
        const owed = family - 1;
        assert.equal(grown.feeding_hints?.owed_food, owed,
          `${label}: the staged feeding owes ${owed} = ${family - 1} adults × 1 + newborn × 0`);
        const foodBefore = owner(grown).supply.food;
        const beggingBefore = owner(grown).begging;
        const fed = await finishHarvest(api, grown);
        return {fed, foodBefore, beggingBefore, family};
      }
      assert.ok(++rejections <= 6, `${label}: ${attempt.error} @ ${stateDigest(cur)}`);
      cur = await serverView(ctx);
      continue;
    }
    const filler = safe(cur);
    assert.ok(filler, `${label}: a filler action exists at round ${cur.public.round}`);
    const attempt = await tryPlay(ctx, {space: filler[0], detail: filler[1] ?? "None"});
    if (attempt.view) {
      cur = attempt.view;
    } else {
      assert.ok(++rejections <= 6, `${label}: ${attempt.error} @ ${stateDigest(cur)}`);
      cur = await serverView(ctx);
    }
  }
  throw new Error(`${label}: no final-placement growth within the step budget`);
}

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

  // A room, then a first growth as early as the space allows: the third
  // family member also raises the human work quota to 3 against the CPUs'
  // 2, which makes the human's last placement the round-final one.
  view = await driveToGoal(ctx, view,
    v => v.legal.includes("farm_expansion"),
    cur => tryPlay(ctx, {
      space: "farm_expansion",
      detail: {Build: {rooms: [cur.detail_hints.farm_expansion.room_cells[0]], stables: []}},
    }),
    "room build");
  view = await driveToGoal(ctx, view,
    v => v.legal.includes("family_growth_with_room"),
    () => tryPlay(ctx, {space: "family_growth_with_room", detail: "None"}),
    "first growth");
  assert.equal(owner(view).family, 3);
  cats = view.standings.scores[0].categories;
  assert.equal(cats.family, 9, "still 3 per member in the family category");
  assert.equal(cats.card_bonus, -3, "the delta tracks the grown family 1:1");

  // Second growth as the round's FINAL placement of a harvest round: the
  // newborn joins with the feeding of the same harvest still ahead, and the
  // staged feeding is resolved by the human.
  const {fed, foodBefore, beggingBefore, family} = await growNewbornAndFeed(ctx, view, "newborn growth");
  assert.equal(owner(fed).family, family, "the grown family stays");
  assert.equal(owner(fed).newborns, 0, "the newborn is reset after the feeding");
  assert.equal(owner(fed).supply.food, foodBefore - (family - 1),
    `only the discounted owed food is eaten (${family - 1} adults × 1 + newborn × 0)`);
  assert.equal(owner(fed).begging, beggingBefore, "no begging markers with enough food");
  cats = fed.standings.scores[0].categories;
  assert.equal(cats.family, family * 3, "the family category itself stays 3 points per member");
  assert.equal(cats.card_bonus, -family, "the 2-per-member replacement tracks the family 1:1");
  assert.equal(fed.standings.scores[0].total, sumCategories(cats), "total equals the category sum");

  await assertReplayIdentical(ctx, fed);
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
  view = await driveToGoal(ctx, view,
    v => v.legal.includes("farm_expansion"),
    cur => tryPlay(ctx, {
      space: "farm_expansion",
      detail: {Build: {rooms: [cur.detail_hints.farm_expansion.room_cells[0]], stables: []}},
    }),
    "room build");
  view = await driveToGoal(ctx, view,
    v => v.legal.includes("family_growth_with_room"),
    () => tryPlay(ctx, {space: "family_growth_with_room", detail: "None"}),
    "first growth");
  assert.equal(owner(view).family, 3);

  const {fed, beggingBefore, family} = await growNewbornAndFeed(ctx, view, "newborn growth");
  // The owed amount floors at 0 per newborn instead of underflowing: the
  // shortage converts exactly the adults' discounted food into begging
  // cards (the newborn adds nothing, and the marker count stays positive).
  assert.equal(owner(fed).begging, beggingBefore + (family - 1),
    `only the discounted owed amount becomes begging cards (${family - 1} adults × 1 + newborn × 0)`);
  assert.equal(owner(fed).supply.food, 0);
  assert.equal(owner(fed).newborns, 0);
  const cats = fed.standings.scores[0].categories;
  assert.equal(cats.begging, -3 * owner(fed).begging, "each begging card costs 3 points");
  assert.equal(fed.standings.scores[0].total, sumCategories(cats));

  await assertReplayIdentical(ctx, fed);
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

  // A clean farmyard keeps every base scoring category non-negative: two
  // fenced pasture blocks (14 of the 15 fences; farmland is usable once per
  // round, so fields stay few) plus 7 plowed fields cover all 13 free cells
  // around the starting wooden house. Each new field touches an existing
  // one (fields 3 → 4 → 9 → 8 → 13 → 12 → 14). With no negative component
  // except E159's bounded replacement, C135's all-players +3 must still
  // reach the owner — the printed replacement is not a negative-points
  // component.
  view = await driveToGoal(ctx, view,
    v => !v.public.used.includes("lessons") && v.legal.includes("lessons"),
    () => tryPlay(ctx, {space: "lessons", detail: {PlayOccupation: {card_id: "C135"}}}),
    "C135 play");
  assert.ok(owner(view).played_cards.includes("C135"), "C135 is played");
  view = await driveToGoal(ctx, view,
    v => v.legal.includes("fencing"),
    () => tryPlay(ctx, {space: "fencing", detail: {Fence: {pastures: [[1, 2, 6, 7]]}}}),
    "pasture block");
  view = await driveToGoal(ctx, view,
    v => v.legal.includes("fencing"),
    () => tryPlay(ctx, {space: "fencing", detail: {Fence: {pastures: [[10, 11]]}}}),
    "pasture pair");
  // Plow adaptively: each action takes the first empty cell that touches an
  // existing field (the farmland adjacency rule), so the chain stays valid
  // whatever the server state is when the turn arrives.
  const plowTarget = view => {
    const farm = owner(view).farm;
    const hasField = farm.some(cell => isFieldTile(cell.tile));
    for (let i = 0; i < 15; i++) {
      if (farm[i].tile !== "Empty") continue;
      if (hasField && !neighborsOf(i).some(j => isFieldTile(farm[j].tile))) continue;
      return i;
    }
    return null;
  };
  while (owner(view).farm.filter(cell => isFieldTile(cell.tile)).length < 7) {
    assert.ok(!view.public.finished, "the game finished before the farmyard was complete");
    view = await driveToGoal(ctx, view,
      v => v.legal.includes("farmland") && plowTarget(v) !== null,
      cur => tryPlay(ctx, {space: "farmland", detail: {Plow: {cell: plowTarget(cur)}}}),
      "plow fields");
  }
  let cats = view.standings.scores[0].categories;
  assert.equal(cats.unused, 0, "the farmyard is fully used");
  assert.equal(cats.fields, 4, "7 plowed fields cap at 4 points");
  assert.equal(cats.pastures, 2, "2 pastures score 2 points");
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
