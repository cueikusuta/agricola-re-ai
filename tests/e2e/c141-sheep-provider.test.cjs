"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, quietPick, saveReload, setupOccupation, start,
} = require("./support/verify-batch17.cjs");

test("C141: Sheep Provider gains 1 grain whenever any player uses the Sheep Market", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C141", {food: 20});
  const ctx = await start(t, {
    players: 3,
    cardIds: ["C141", "E2E_SETUP_C141"],
    definitions: {E2E_SETUP_C141: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C141");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest && v.hand.includes("C141"),
    quietPick, 600);
  view = await playOccupation(ctx, "C141");
  assert.ok(view.public.players[0].played_cards.includes("C141"));

  view = await driveUntil(api, view,
    v => v.legal.includes("sheep_market") && !v.decision && !v.harvest &&
      (v.public.animal_accumulations?.sheep_market ?? 0) > 0,
    quietPick, 600);
  const before = view.public.players[0].supply;
  const accumulated = view.public.animal_accumulations.sheep_market;
  view = await api("/api/play", {
    space: "sheep_market",
    detail: {Animals: {
      animal: "sheep", to_pastures: [], to_stables: [], pet: false, cook: 0, discard: accumulated,
    }},
  });
  const after = view.public.players[0].supply;
  assert.equal(after.grain - before.grain, 1, "the owner gains 1 grain from the Sheep Market use");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("C141"));
    assert.equal(loaded.public.players[0].supply.grain, after.grain);
  });
  assert.deepEqual(errors, []);
});
