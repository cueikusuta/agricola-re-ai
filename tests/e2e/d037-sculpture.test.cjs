"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playMinor, playOccupation, richSetup, saveReload, start,
} = require("./support/verify-batch20.cjs");

test("D037: Sculpture becomes playable once unused farm spaces fall below unplayed rounds", {
  timeout: 240000,
}, async t => {
  const setup = richSetup("E2E_SETUP_D037");
  const ctx = await start(t, {
    players: 2,
    cardIds: ["D037", "E2E_SETUP_D037"],
    definitions: {E2E_SETUP_D037: setup},
  });
  const {api, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && v.hand.includes("E2E_SETUP_D037") && !v.decision,
    idle, 300);
  view = await playOccupation(ctx, "E2E_SETUP_D037");
  let plows = 0;
  while (plows < 2) {
    view = await driveUntil(api, view,
      v => v.legal.includes("farmland") && v.public.active_player === 0 &&
        v.public.workers_placed[0] < v.public.work_quota[0] && !v.decision && !v.harvest,
      idle, 400);
    const cell = view.detail_hints.farmland.plow_cells[0];
    assert.ok(cell !== undefined, "a field cell can be plowed");
    view = await api("/api/play", {space: "farmland", detail: {Plow: {cell}}});
    plows += 1;
  }
  const unused = view.public.players[0].farm.filter(c => c.tile === "Empty" && !c.stable).length;
  const round = view.public.round;
  assert.ok(14 - round > unused, `round ${round} has more unplayed rounds than ${unused} unused spaces`);
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      v.public.round === round && v.hand.includes("D037") && !v.decision,
    idle, 400);
  const before = view.public.players[0];
  view = await playMinor(ctx, "D037");
  const after = view.public.players[0];
  assert.ok(after.played_cards.includes("D037"), "Sculpture stays in front of the owner");
  assert.equal(before.supply.stone - after.supply.stone, 1, "the printed 1 stone cost is paid");
  assert.equal(after.card_points - before.card_points, 2, "Sculpture is worth 2 points");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("D037"));
    assert.equal(loaded.public.players[0].card_points, after.card_points);
  });
  assert.deepEqual(errors, []);
});
