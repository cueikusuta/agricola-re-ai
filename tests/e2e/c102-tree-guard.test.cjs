"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, saveReload, setupOccupation, start, quietPick,
} = require("./support/verify-batch17.cjs");

test("C102: Tree Guard offers its 4 wood exchange after using Forest", {
  timeout: 240000,
  todo: "C102 Tree Guard's optional after-worker exchange (return 4 wood to the used wood accumulation space for 2 stone, 1 clay, 1 reed, 1 grain) is not offered after Forest; the play returns decision null.",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C102",
    {food: 20, wood: 10, clay: 10, reed: 10, stone: 10, grain: 5, vegetable: 3});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C102", "E2E_SETUP_C102"],
    definitions: {E2E_SETUP_C102: setup},
  });
  const {api, errors, page} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C102");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest && v.hand.includes("C102"),
    quietPick, 400);
  view = await playOccupation(ctx, "C102");
  assert.ok(view.public.players[0].played_cards.includes("C102"));
  view = await driveUntil(api, view,
    v => v.legal.includes("forest") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest,
    quietPick, 400);
  const before = view.public.players[0].supply;
  const beforeForest = view.public.accumulations?.forest ?? 0;
  view = await api("/api/play", {space: "forest", detail: "None"});
  assert.equal(view.decision?.type, "after_worker_optional", "C102 must offer its optional exchange");
  assert.equal(view.decision?.source_card, "C102");

  await ctx.reload();
  const accepted = await ctx.uiPost("/api/decision", () =>
    page.locator("#afterWorkerOptionalAccept").click());
  assert.equal(accepted.ok, true, accepted.text);
  const after = accepted.view.public.players[0].supply;
  assert.equal(after.stone - before.stone, 2, "2 stone are gained");
  assert.equal(after.clay - before.clay, 1, "1 clay is gained");
  assert.equal(after.reed - before.reed, 1, "1 reed is gained");
  assert.equal(after.grain - before.grain, 1, "1 grain is gained");
  assert.equal(after.wood - before.wood, beforeForest - 4,
    "the Forest wood is taken and 4 wood are returned to Forest");
  assert.equal(accepted.view.public.accumulations?.forest, 4,
    "Forest holds the 4 returned wood");
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].supply.stone, after.stone);
  });
  assert.deepEqual(errors, []);
});
