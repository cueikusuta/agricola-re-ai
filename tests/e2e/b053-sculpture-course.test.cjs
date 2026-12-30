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
  assert.ok(![4, 7, 9, 11, 13, 14].includes(view.public.round),
    `B053 is played in a non-harvest round (round ${view.public.round})`);
  view = await playMinor(ctx, "B053");
  assert.ok(view.public.players[0].played_cards.includes("B053"));
  assert.equal(view.public.players[0].supply.grain, 1, "pays 1 grain");

  const round = view.public.round;
  const quiet = ["clay_pit", "reed_bank", "hollow", "forest", "copse", "grove", "meeting_place"];
  let before = null;
  for (let step = 0; step < 30 && view.public.round === round && !view.decision; step++) {
    const space = quiet.find(id => view.legal.includes(id));
    assert.ok(space, `no quiet action left at round ${round}`);
    const supply = view.public.players[0].supply;
    before = {food: supply.food, stone: supply.stone};
    view = await api("/api/play", {space, detail: "None"});
  }
  assert.equal(view.public.round, round + 1, "the quiet action ended the round");
  assert.ok(!view.harvest, "round 2 ends without a harvest");
  const after = view.public.players[0].supply;
  assert.equal(after.stone, before.stone - 1, "1 stone left the supply at the round end");
  assert.equal(after.food, before.food + 4, "4 food arrived without a decision");
  assert.ok(view.decision, "an optional exchange decision is offered at the round end");
  assert.deepEqual(errors, []);
});
