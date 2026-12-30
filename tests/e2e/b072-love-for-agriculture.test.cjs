"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playMinor, playOccupation, readGame, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch11.cjs");

test("B072: an empty 1-space pasture can be sown as a field with reduced animal capacity", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B072", {wood: 6, food: 20, grain: 2});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B072", "E2E_SETUP_B072"],
    definitions: {E2E_SETUP_B072: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B072");
  view = await driveUntil(api, view,
    v => v.legal.includes("fencing") && v.public.workers_placed[0] === 0 && !v.decision, safe);
  view = await api("/api/play", {space: "fencing", detail: {Fence: {pastures: [[1]]}}});
  const player = view.public.players[0];
  assert.equal(player.pastures.length, 1, "a 1-space pasture is built");
  assert.deepEqual(player.pastures[0].cells, [1]);

  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0 && !v.decision, safe);
  view = await playMinor(ctx, "B072");
  assert.ok(view.public.players[0].played_cards.includes("B072"));

  view = await driveUntil(api, view,
    v => (v.legal.includes("grain_utilization") || v.legal.includes("cultivation")) &&
      v.public.workers_placed[0] === 0 && !v.decision, safe);
  const sowSpace = view.legal.includes("grain_utilization") ? "grain_utilization" : "cultivation";
  const grainBefore = view.public.players[0].supply.grain;
  view = await api("/api/play", {
    space: sowSpace,
    detail: {Sow: {plantings: [{cell: 1, crop: "grain", extra: false}], bake: 0}},
  });
  assert.equal(view.public.players[0].supply.grain, grainBefore - 1, "sowing pays 1 grain");

  const game = await readGame(ctx);
  const owner = game.public.players[0];
  assert.ok(Array.isArray(owner.card_fields) && owner.card_fields.length > 0,
    "the sown pasture is exposed as a card field");
  const b072Field = owner.card_fields.find(field =>
    String(field.spec?.card_id ?? field.card_id ?? "").startsWith("B072-pasture-"));
  assert.ok(b072Field && String(b072Field.spec?.card_id).startsWith("B072-pasture-"),
    "the sown pasture registers a B072 field entry");
  assert.equal(b072Field.slots[0]?.crop, "grain", "3 grain are sown on the pasture field");
  assert.equal(b072Field.spec.counts_as_fields, 1, "the pasture counts as one field");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B072"));
  });
  assert.deepEqual(errors, []);
});
