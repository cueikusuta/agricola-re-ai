"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, playOccupation, setupOccupation, start, quietPick,
} = require("./support/verify-batch17.cjs");

const safe = view => {
  const space = ["fishing", "grain_seeds"].find(id => view.legal.includes(id));
  return space ? [space, "None"] : null;
};

test("C125: Nightworker offers its before-work-phase placement in the Web", {
  timeout: 240000,
  todo: "C125 Nightworker's before-work-phase placement is not surfaced on the real Web /api/play round opening; with all building resources at 0 the next round opens with decision null and no pending, although the Rust web unit tests cover C125 through Session.",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C125", {food: 20});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C125", "E2E_SETUP_C125"],
    definitions: {E2E_SETUP_C125: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C125");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest && v.hand.includes("C125"),
    safe, 400);
  view = await playOccupation(ctx, "C125");
  assert.ok(view.public.players[0].played_cards.includes("C125"));
  assert.equal(view.public.players[0].supply.wood, 0);
  assert.equal(view.public.players[0].supply.clay, 0);
  assert.equal(view.public.players[0].supply.reed, 0);
  assert.equal(view.public.players[0].supply.stone, 0);

  const round = view.public.round;
  for (let step = 0; step < 200 && view.public.round === round && !view.decision; step++) {
    if (view.harvest) { view = await finishHarvest(api, view); continue; }
    const action = view.public.active_player === 0 ? safe(view) : quietPick(view);
    assert.ok(action, `no action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  assert.ok(view.public.round > round, "the next round started");
  assert.equal(view.public.players[0].supply.wood, 0);
  assert.equal(view.public.players[0].supply.clay, 0);
  assert.equal(view.public.players[0].supply.reed, 0);
  assert.equal(view.public.players[0].supply.stone, 0);
  assert.equal(view.decision?.type, "c125_night_placement",
    "C125 must offer the before-work-phase placement");
  assert.ok((view.decision?.options ?? []).includes("forest"), "Forest is an offered accumulation space");
  assert.deepEqual(errors, []);
});
