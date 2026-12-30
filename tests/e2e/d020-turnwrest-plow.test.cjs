"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playMinor, playOccupation, start,
} = require("./support/verify-batch17.cjs");
const {plainOccupation, richSetup} = require("./support/verify-batch19.cjs");

test("D020: Turnwrest Plow offers optional extra plows from its two field tiles", {
  timeout: 300000,
  todo: "農地使用後の D020 任意追加耕作（最大2枚）が提示されず、カード上の畑2枚を自動で耕してしまう",
}, async t => {
  const setup = richSetup("E2E_SETUP_D020");
  const ctx = await start(t, {
    players: 2,
    cardIds: ["D020", "E2E_SETUP_D020", "S1"],
    definitions: {E2E_SETUP_D020: setup, S1: plainOccupation("S1")},
  });
  const {api, errors} = ctx;
  let view = ctx.view;
  for (const id of ["E2E_SETUP_D020", "S1"]) {
    view = await driveUntil(api, view,
      v => v.legal.includes("lessons") && v.public.active_player === 0 &&
        v.public.workers_placed[0] === 0 && v.hand.includes(id) && !v.decision,
      idle, 400);
    view = await playOccupation(ctx, id, "lessons");
  }
  view = await driveUntil(api, view,
    v => v.legal.includes("farmland") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision,
    idle, 400);
  view = await api("/api/play", {space: "farmland", detail: {Plow: {cell: view.detail_hints.farmland.plow_cells[0]}}});
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && v.hand.includes("D020") && !v.decision,
    idle, 400);
  view = await playMinor(ctx, "D020");
  view = await driveUntil(api, view,
    v => v.legal.includes("farmland") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision,
    idle, 400);
  const fieldCount = p => p.farm.filter(c => c.tile && c.tile.Field).length;
  const before = fieldCount(view.public.players[0]);
  view = await api("/api/play", {
    space: "farmland",
    detail: {Plow: {cell: view.detail_hints.farmland.plow_cells[0]}},
  });
  assert.equal(fieldCount(view.public.players[0]), before + 1,
    "only the action's own field is plowed until the optional extra plow is chosen");
  assert.equal(view.decision?.source_card, "D020", "the optional extra-plow offer is presented");
  assert.deepEqual(errors, []);
});
