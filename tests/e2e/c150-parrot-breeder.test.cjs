"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, quietPick, setupOccupation, start,
} = require("./support/verify-batch17.cjs");

// Known Web gap: C150 is a PassiveRule::ReuseRightNeighborLastSpace marker
// that admits the right neighbour's just-used space into the engine's legal
// spaces, but the Web's legal list never offers an occupied space after C150
// is in play.
test("C150: Parrot Breeder offers the right neighbour's last-used space for 1 grain on the owner's turn", {
  timeout: 300000,
  todo: "the shared right-neighbour space never appears in the Web legal list",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C150", {food: 30, grain: 3});
  const ctx = await start(t, {
    players: 4,
    cardIds: ["C150", "E2E_SETUP_C150"],
    definitions: {E2E_SETUP_C150: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C150");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest && v.hand.includes("C150"),
    quietPick, 600);
  view = await playOccupation(ctx, "C150");
  let offered = false;
  for (let step = 0; step < 24 && !view.public.finished; step++) {
    if (view.harvest) break;
    const occupied = Object.keys(view.public.space_occupants ?? {});
    if (view.legal.some(space => occupied.includes(space))) offered = true;
    const action = quietPick(view);
    if (!action) break;
    view = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  assert.ok(offered, "the right neighbour's occupied space is offered as a legal action");
  assert.deepEqual(errors, []);
});
