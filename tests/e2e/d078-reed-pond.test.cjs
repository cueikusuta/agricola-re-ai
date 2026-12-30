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

// Zero-reed action spaces in a 2-player game. `reed_bank` is intentionally
// excluded so every +1 reed at round opening is attributable purely to D078.
const ZERO_REED_SPACES = [
  "day_laborer", "fishing", "clay_pit", "grain_seeds",
  "forest", "western_quarry", "eastern_quarry", "meeting_place",
];

function zeroReedChoice(v, preferMeetingPlace = false) {
  if (preferMeetingPlace && v.legal.includes("meeting_place")) {
    return ["meeting_place", "None"];
  }
  const space = ZERO_REED_SPACES.find(id => v.legal.includes(id));
  return space ? [space, "None"] : null;
}

async function replay(ctx, view) {
  const before = JSON.parse((await ctx.api("/api/save", {})).save_text);
  assert.ok(before.game.log.integrity_hash, "canonical save must include integrity_hash");
  const restored = await saveReload(ctx, v => assert.deepEqual(v.public, view.public));
  const after = JSON.parse((await ctx.api("/api/save", {})).save_text);
  assert.equal(after.game.log.integrity_hash, before.game.log.integrity_hash);
  return restored;
}

function assertD078Markers(view, expectedRounds) {
  const records = Object.entries(owner(view).round_space_deliveries ?? {})
    .flatMap(([round, entries]) => entries
      .filter(entry => entry.card_id === "D078")
      .map(entry => ({round: Number(round), payload: entry.payload})))
    .sort((a, b) => a.round - b.round);
  assert.deepEqual(
    records,
    expectedRounds.map(round => ({round, payload: {good: {good: "reed", amount: 1}}})),
  );
  for (const rival of view.public.players.slice(1)) {
    const rivalEntries = Object.values(rival.round_space_deliveries ?? {})
      .flat()
      .filter(entry => entry.card_id === "D078");
    assert.equal(rivalEntries.length, 0, "rival seats must not receive D078 deliveries");
  }
}

async function advanceOneRound(ctx, view, expectedReedDelta) {
  const startRound = view.public.round;
  const beforeReed = owner(view).supply.reed;
  let current = view;
  for (let step = 0; step < 30 && current.public.round === startRound && !current.public.finished; step++) {
    assert.equal(current.decision, null, `unexpected decision at round ${startRound}`);
    if (current.harvest) {
      assert.equal(
        owner(current).supply.reed,
        beforeReed,
        "D078 must not deliver reed before the next round starts",
      );
      current = await finishHarvest(ctx.api, current);
    } else {
      const action = zeroReedChoice(current, false);
      assert.ok(action, `no zero-reed legal action at round ${startRound}`);
      current = await ctx.api("/api/play", {space: action[0], detail: action[1]});
    }
  }
  assert.equal(current.public.round, startRound + 1, "expected exactly one round transition");
  assert.equal(
    owner(current).supply.reed,
    beforeReed + expectedReedDelta,
    `round ${startRound + 1} start must grant ${expectedReedDelta} reed`,
  );
  return current;
}

async function finishFinalRound(ctx, view, expectedReedDelta) {
  assert.equal(view.public.round, 14);
  const beforeReed = owner(view).supply.reed;
  let current = view;
  for (let step = 0; step < 30 && !current.public.finished; step++) {
    assert.equal(current.decision, null, "unexpected decision in round 14");
    if (current.harvest) {
      current = await finishHarvest(ctx.api, current);
    } else {
      const action = zeroReedChoice(current, false);
      assert.ok(action, "no zero-reed legal action in round 14");
      current = await ctx.api("/api/play", {space: action[0], detail: action[1]});
    }
  }
  assert.equal(current.public.finished, true);
  assert.equal(owner(current).supply.reed, beforeReed + expectedReedDelta);
  return current;
}

function makeSetupOccs() {
  const occs = ["E2E_D078_OCC_0", "E2E_D078_OCC_1", "E2E_D078_OCC_2"];
  const definitions = {};
  // Inert occupations except food for 2p Lessons fees and harvest feeding.
  // No reed, wood, clay, stone, or marker injection.
  occs.forEach((id, index) => {
    definitions[id] = setupOccupation(id, index === 0 ? {food: 50} : {});
  });
  return {occs, definitions};
}

async function playThreeSetupOccupations(ctx, occs) {
  let view = ctx.view;
  for (const id of occs) {
    view = await driveUntil(
      ctx.api,
      view,
      v => !v.harvest && !v.decision && v.public.active_player === 0 && v.legal.includes("lessons"),
      v => zeroReedChoice(v, false),
    );
    view = await playOccupation(ctx, id);
    if (view.harvest) view = await finishHarvest(ctx.api, view);
  }
  assert.equal(owner(view).played_cards.length, 3);
  return view;
}

test("D078: normal pool (2-4p), 2-occ atomic reject, 3-occ free play, 3-round reed receipt, no 4th reed, replay", {
  timeout: 300000,
}, async t => {
  const {occs, definitions} = makeSetupOccs();
  const ctx = await start(t, {players: 2, cardIds: ["D078", ...occs], definitions});

  // Verify D078 is in the real implemented pool for 2, 3, and 4 players.
  for (const players of [2, 3, 4]) {
    const baseline = await ctx.api("/api/new", {players, seed: 1, budget: 1, preset: "implemented"});
    const def = baseline.card_definitions.find(card => card.id === "D078");
    assert.ok(def, `D078 must be present in the ${players}-player normal pool`);
    assert.equal(def.kind, "minor_improvement");
    assert.deepEqual(def.cost, []);
    assert.equal(def.points, 0);
  }
  // Restart clean 2p game with D078 dealt from the real registry.
  const deal = await ctx.api("/api/new", {players: 2, seed: ctx.seed, budget: 1, card_set: ctx.deal.card_set});
  ctx.view = deal;
  await ctx.reload();

  // Play only 2 occupations first -> D078 must be rejected atomically.
  let view = ctx.view;
  for (const id of occs.slice(0, 2)) {
    view = await driveUntil(
      ctx.api,
      view,
      v => !v.harvest && !v.decision && v.public.active_player === 0 && v.legal.includes("lessons"),
      v => zeroReedChoice(v, false),
    );
    view = await playOccupation(ctx, id);
    if (view.harvest) view = await finishHarvest(ctx.api, view);
  }
  view = await driveUntil(
    ctx.api,
    view,
    v => ready(v) && Boolean(minorSpace(v)),
    v => zeroReedChoice(v, false),
  );
  const rejectSpace = minorSpace(view);
  assert.ok(rejectSpace);
  assert.equal(owner(view).played_cards.length, 2);
  const beforeRejectSave = (await ctx.api("/api/save", {})).save_text;
  const beforeRejectPublic = view.public;
  const rejected = await ctx.page.request.post(new URL("/api/play", BASE).href, {
    data: {space: rejectSpace, detail: {PlayMinor: {card_id: "D078"}}},
  });
  assert.equal(rejected.ok(), false, "two occupations are insufficient for D078");
  assert.equal((await ctx.api("/api/save", {})).save_text, beforeRejectSave, "rejection must be atomic");
  await ctx.reload();
  view = await ctx.page.evaluate(() => state);
  assert.deepEqual(view.public, beforeRejectPublic);

  // Play the 3rd occupation through real Lessons UI.
  view = await driveUntil(
    ctx.api,
    view,
    v => !v.harvest && !v.decision && v.public.active_player === 0 && v.legal.includes("lessons"),
    v => zeroReedChoice(v, false),
  );
  view = await playOccupation(ctx, occs[2]);
  if (view.harvest) view = await finishHarvest(ctx.api, view);
  assert.equal(owner(view).played_cards.length, 3);

  // Play D078 through real browser UI with at least 4 rounds left (<= 10) so we
  // can prove both all 3 reed deliveries and zero delivery on the 4th round.
  view = await driveUntil(
    ctx.api,
    view,
    v => ready(v) && v.public.round <= 10 && Boolean(minorSpace(v)),
    v => zeroReedChoice(v, false),
  );
  const playRound = view.public.round;
  const playSpace = minorSpace(view);
  assert.ok(playRound <= 10, `expected round <= 10, got ${playRound}`);
  assert.ok(view.hand.includes("D078"));
  const beforePlay = {...owner(view).supply};
  const meetingFood = playSpace === "meeting_place" ? (view.public.accumulations.meeting_place ?? 0) : 0;

  view = await playMinor(ctx, "D078", playSpace);
  assert.equal(view.public.round, playRound);
  assert.ok(owner(view).played_cards.includes("D078"));
  assert.equal(view.hand.includes("D078"), false);
  assert.equal(owner(view).supply.reed, beforePlay.reed, "D078 costs no reed and grants none immediately");
  assert.equal(owner(view).supply.wood, beforePlay.wood);
  assert.equal(owner(view).supply.clay, beforePlay.clay);
  assert.equal(owner(view).supply.stone, beforePlay.stone);
  assert.equal(owner(view).supply.food, beforePlay.food + meetingFood);

  const expected = [playRound + 1, playRound + 2, playRound + 3];
  assertD078Markers(view, expected);
  view = await replay(ctx, view);

  for (let i = 0; i < 3; i++) {
    view = await advanceOneRound(ctx, view, 1);
    assertD078Markers(view, expected.slice(i + 1));
    if (i === 0) view = await replay(ctx, view);
  }
  // 4th round start after playing D078 must grant 0 reed.
  view = await advanceOneRound(ctx, view, 0);
  assertD078Markers(view, []);
  await replay(ctx, view);
  assert.deepEqual(ctx.errors, []);
});

for (const targetRound of [12, 13, 14]) {
  const expectedCount = Math.min(3, 14 - targetRound);
  test(`D078: R${targetRound} play caps deliveries at R14 (${expectedCount} future reed marker${expectedCount === 1 ? "" : "s"}), replay`, {
    timeout: 300000,
  }, async t => {
    const {occs, definitions} = makeSetupOccs();
    const ctx = await start(t, {players: 2, cardIds: ["D078", ...occs], definitions});
    let view = await playThreeSetupOccupations(ctx, occs);

    // Prefer Meeting Place in targetRound - 1 to become start player in
    // targetRound; accept either Meeting Place or Major Improvement.
    view = await driveUntil(
      ctx.api,
      view,
      v => ready(v) && v.public.round === targetRound && Boolean(minorSpace(v)),
      v => zeroReedChoice(v, v.public.round === targetRound - 1),
    );
    const space = minorSpace(view);
    assert.equal(view.public.round, targetRound);
    const beforeReed = owner(view).supply.reed;
    view = await playMinor(ctx, "D078", space);
    assert.ok(owner(view).played_cards.includes("D078"));
    assert.equal(owner(view).supply.reed, beforeReed, "no immediate reed on play");

    const expected = Array.from({length: expectedCount}, (_, i) => targetRound + i + 1);
    assertD078Markers(view, expected);
    view = await replay(ctx, view);

    for (let i = 0; i < expected.length; i++) {
      view = await advanceOneRound(ctx, view, 1);
      assertD078Markers(view, expected.slice(i + 1));
    }
    assertD078Markers(view, []);
    if (view.public.round === 14 && !view.public.finished) {
      view = await finishFinalRound(ctx, view, 0);
    }
    await replay(ctx, view);
    assert.deepEqual(ctx.errors, []);
  });
}
