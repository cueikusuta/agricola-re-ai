"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch11.cjs");

test("B112: Silokeeper gains 1 grain when using the round space revealed before the latest harvest", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B112", {food: 30});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B112", "E2E_SETUP_B112"],
    definitions: {E2E_SETUP_B112: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B112");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, safe);
  view = await playOccupation(ctx, "B112");
  assert.ok(view.public.players[0].played_cards.includes("B112"));

  view = await driveUntil(api, view,
    v => v.public.round === 4 && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, safe);
  const revealed = view.public.revealed;
  assert.ok(revealed.length >= 4, "Four round cards are revealed by round 4");
  const target = revealed[3];
  assert.ok(target, "the round 4 revealed space is known");

  const fieldCell = view.public.players[0].farm.findIndex(item => item.tile === "Empty");
  view = await api("/api/play", {space: "farmland", detail: {Plow: {cell: fieldCell}}});
  view = await driveUntil(api, view,
    v => v.public.round === 4 && v.public.workers_placed[0] === 1 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, safe);
  view = await api("/api/play", {space: "grain_seeds", detail: "None"});
  assert.ok(view.public.players[0].supply.grain >= 1, "Grain Seeds yields grain");

  view = await driveUntil(api, view,
    v => v.public.round === 5 && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision, safe, 200);
  assert.equal(view.public.round, 5, "the harvest ends and round 5 begins");
  const before = view.public.players[0].supply.grain;
  const detail = target === "fencing" ? {Fence: {pastures: [[1]]}}
    : (target === "grain_utilization" || target === "cultivation")
      ? {Sow: {plantings: [{cell: fieldCell, crop: "grain", extra: false}], bake: 0}}
      : target === "farmland"
        ? {Plow: {cell: view.public.players[0].farm.findIndex(item => item.tile === "Empty")}}
        : "None";
  view = await api("/api/play", {space: target, detail});
  if (view.decision) {
    throw new Error(`unexpected decision ${view.decision.type} after using ${target}`);
  }
  const after = view.public.players[0].supply.grain;
  assert.equal(after, before,
    `using ${target} adds 1 grain from B112 while the grain sow pays 1 grain`);

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B112"));
  });
  assert.deepEqual(errors, []);
});
