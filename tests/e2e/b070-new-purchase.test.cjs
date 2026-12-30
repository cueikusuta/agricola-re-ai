"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playMinor, playOccupation, safe, setupOccupation, start,
} = require("./support/verify-batch7.cjs");

// Known gap: B070 prints "may buy up to 1" at each harvest-round start, but
// the Web never presents that optional purchase; the engine deducts 6 food
// and adds 1 grain and 1 vegetable automatically when the food is available.
test("B070: New Purchase offers the optional 2-food grain and 4-food vegetable purchases before harvest rounds", {
  timeout: 240000,
  todo: "B070's optional harvest-start purchases are auto-applied with decision null",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B070", {food: 30});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B070", "E2E_SETUP_B070"],
    definitions: {E2E_SETUP_B070: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B070");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0, safe);
  view = await playMinor(ctx, "B070");
  const playedArea = view.public.players[0].played_cards.includes("B070");

  let last = view;
  for (let step = 0; step < 300 && !view.harvest && !view.public.finished; step++) {
    assert.equal(view.decision, null, "no decision before the harvest round");
    const action = safe(view);
    assert.ok(action, `no action at round ${view.public.round}`);
    last = view;
    view = await api("/api/play", {space: action[0], detail: action[1]});
  }
  assert.ok(view.harvest, "the harvest round was reached");
  const before = last.public.players[0].supply;
  const after = view.public.players[0].supply;
  assert.ok(view.decision, playedArea
    ? `the printed optional purchase must be offered as a choice (B070 in played area; food ${before.food}->${after.food}, grain ${before.grain}->${after.grain}, vegetable ${before.vegetable}->${after.vegetable})`
    : `B070 left the played area after play, so the harvest-start purchase never runs and no choice is offered`);
  assert.deepEqual(errors, []);
});
