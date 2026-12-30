"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, saveReload, setupOccupation, start,
} = require("./support/verify-batch12.cjs");

function quietPick(v) {
  const space = ["fishing", "day_laborer", "grain_seeds", "meeting_place"].find(id => v.legal.includes(id));
  return space ? [space, "None"] : null;
}

test("B115: Tinsmith Master raises a stable-less pasture capacity so it holds 3 sheep", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B115", {food: 24, wood: 8, reed: 4});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B115", "E2E_SETUP_B115"],
    definitions: {E2E_SETUP_B115: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B115");
  view = await driveUntil(api, view,
    v => v.legal.includes("fencing") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && !v.harvest, quietPick, 200);
  view = await api("/api/play", {space: "fencing", detail: {Fence: {pastures: [[1]]}}});
  assert.equal(view.public.players[0].pastures.length, 1);
  assert.equal(view.public.players[0].pastures[0].cells.length, 1, "a 1-cell pasture");

  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && !v.harvest, quietPick, 400);
  view = await playOccupation(ctx, "B115");
  assert.ok(view.public.players[0].played_cards.includes("B115"));

  view = await driveUntil(api, view,
    v => v.legal.includes("sheep_market") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && !v.harvest &&
      v.public.animal_accumulations.sheep_market >= 3, quietPick, 500);
  const amount = view.public.animal_accumulations.sheep_market;
  const pastureId = view.public.players[0].pastures[0].id;
  view = await api("/api/play", {
    space: "sheep_market",
    detail: {Animals: {
      animal: "sheep", to_pastures: [[pastureId, 3]], to_stables: [],
      pet: false, cook: 0, discard: Math.max(0, amount - 3),
    }},
  });
  const pasture = view.public.players[0].pastures.find(p => p.id === pastureId);
  assert.equal(pasture.animal, "sheep");
  assert.equal(pasture.quantity, 3, "the stable-less 1-cell pasture holds 3 sheep with B115");

  await saveReload(ctx, loaded => {
    const kept = loaded.public.players[0].pastures.find(p => p.id === pastureId);
    assert.equal(kept.quantity, 3, "the 3 sheep are restored after save and reload");
  });
  assert.deepEqual(errors, []);
});

// Known Web gap: choosing the B115 extra crop needs a SowDetailed planting
// with extra=true; the server rejects that request with
// {"error":"actor farm invariants violated"} because the resulting field has
// remaining 4 grain, above the validator's 3-grain cap.
test("B115: Tinsmith Master adds 1 extra crop per sown field when extra=true", {
  timeout: 180000,
  todo: "sowing with B115 extra=true is rejected with 'actor farm invariants violated' (field remaining 4 > 3)",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B115_EXTRA", {food: 24, grain: 4});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B115", "E2E_SETUP_B115_EXTRA"],
    definitions: {E2E_SETUP_B115_EXTRA: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B115_EXTRA");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && !v.harvest, quietPick, 400);
  view = await playOccupation(ctx, "B115");
  assert.ok(view.public.players[0].played_cards.includes("B115"));
  view = await driveUntil(api, view,
    v => v.legal.includes("farmland") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && !v.harvest, quietPick, 400);
  const cell = view.public.players[0].farm.findIndex(cell => cell.tile === "Empty");
  view = await api("/api/play", {space: "farmland", detail: {Plow: {cell}}});
  view = await driveUntil(api, view,
    v => v.legal.includes("grain_utilization") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && !v.harvest, quietPick, 400);
  view = await api("/api/play", {
    space: "grain_utilization",
    detail: {SowDetailed: {plantings: [{cell, crop: "grain", extra: true}], baking: []}},
  });
  const field = view.public.players[0].farm[cell].tile.Field;
  assert.equal(field.remaining, 4, "the extra crop raises the field yield from 3 to 4");
  assert.deepEqual(errors, []);
});
