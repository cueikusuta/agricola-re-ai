"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playMinor, playOccupation, readSave, richOccupation, saveReload, start,
} = require("./support/verify-batch23.cjs");

// E041 泥水 (Muddy Waters): minor improvement, free, prerequisite 5 cards in
// front, 1 printed point. Place 1 food and 1 clay alternately on the remaining
// even round spaces, starting with food; gain each at the round start.
test("E041: with 5 cards in front, food and clay alternate on remaining even rounds", {
  timeout: 300000,
}, async t => {
  const ids = ["E041", "E2E_SETUP_E041_1", "E2E_SETUP_E041_2", "E2E_SETUP_E041_3", "E2E_SETUP_E041_4", "E2E_SETUP_E041_5"];
  const definitions = Object.fromEntries(ids.slice(1).map(id => [id, richOccupation(id)]));
  const ctx = await start(t, {players: 2, cardIds: ids, definitions});
  const {api, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes("E2E_SETUP_E041_1"),
    idle, 400);
  for (const id of ids.slice(1)) {
    view = await driveUntil(api, view,
      v => v.legal.includes("lessons") && v.public.active_player === 0 &&
        !v.decision && !v.harvest && v.hand.includes(id),
      idle, 800);
    view = await playOccupation(ctx, id);
  }
  assert.equal(view.public.players[0].played_cards.filter(id => id.startsWith("E2E_SETUP")).length, 5);
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      !v.decision && !v.harvest && v.hand.includes("E041"),
    idle, 800);
  const playRoundBefore = view.public.round;
  view = await playMinor(ctx, "E041");
  const playRound = view.public.round;
  assert.ok(view.public.players[0].played_cards.includes("E041"));
  assert.equal(view.standings.scores[0].categories.cards, 1, "printed 1 point");

  const expected = [];
  let index = 0;
  for (let round = playRoundBefore + 1; round <= 14; round++) {
    if (round % 2 !== 0) continue;
    const good = index % 2 === 0 ? "food" : "clay";
    index++;
    if (round > playRound) expected.push([round, good]);
  }
  const save = await readSave(ctx);
  const deliveries = save.game.public.players[0].round_space_deliveries;
  assert.deepEqual(Object.keys(deliveries).map(Number), expected.map(([round]) => round),
    "only the remaining even rounds carry a delivery");
  for (const [round, good] of expected) {
    assert.deepEqual(deliveries[round][0].payload, {good: {good, amount: 1}},
      `round ${round} carries 1 ${good}`);
  }
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("E041"));
  });
  assert.deepEqual(errors, []);
});
