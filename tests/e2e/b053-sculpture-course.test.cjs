"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playMinor, playOccupation, safe, setupOccupation, start,
} = require("./support/verify-batch7.cjs");

// Known gap: B053's optional end-of-round exchange (non-harvest rounds) is not
// presented as a decision. The engine silently takes the best affordable
// conversion (here 1 stone -> 4 food), so the owner cannot decline or choose
// wood instead. Enable once an optional Web decision is wired.
test("B053: Sculpture Course offers an optional stone/wood exchange at the end of a non-harvest round", {
  timeout: 180000,
  todo: "B053's optional end-of-round exchange is applied automatically (stone -> 4 food) without a Web decision",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B053", {grain: 2, wood: 4, stone: 3, food: 5});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B053", "E2E_SETUP_B053"],
    definitions: {E2E_SETUP_B053: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B053");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0, safe);
  view = await playMinor(ctx, "B053");
  assert.ok(view.public.players[0].played_cards.includes("B053"));
  assert.equal(view.public.players[0].supply.grain, 1, "pays 1 grain");

  const round = view.public.round;
  for (let step = 0; step < 30 && view.public.round === round && !view.decision; step++) {
    const action = safe(view);
    assert.ok(action, `no safe action at round ${round}`);
    view = await api("/api/play", {space: action[0], detail: action[1]});
  }
  assert.ok(view.decision, "an optional exchange decision is offered at the round end");
  assert.deepEqual(errors, []);
});
