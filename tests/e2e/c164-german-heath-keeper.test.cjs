"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  animalCount, driveUntil, playOccupation, quietPick, saveReload, setupOccupation, start,
} = require("./support/verify-batch17.cjs");

test("C164: German Heath Keeper gains 1 sheep whenever any player uses the Pig Market", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C164", {food: 20});
  const ctx = await start(t, {
    players: 4,
    cardIds: ["C164", "E2E_SETUP_C164"],
    definitions: {E2E_SETUP_C164: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C164");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest && v.hand.includes("C164"),
    quietPick, 600);
  view = await playOccupation(ctx, "C164");
  assert.ok(view.public.players[0].played_cards.includes("C164"));

  view = await driveUntil(api, view,
    v => v.legal.includes("pig_market") && !v.decision && !v.harvest &&
      (v.public.animal_accumulations?.pig_market ?? 0) > 0,
    quietPick, 900);
  const before = animalCount(view.public.players[0], "sheep");
  const accumulated = view.public.animal_accumulations.pig_market;
  view = await api("/api/play", {
    space: "pig_market",
    detail: {Animals: {
      animal: "boar", to_pastures: [], to_stables: [], pet: false, cook: 0, discard: accumulated,
    }},
  });
  assert.equal(animalCount(view.public.players[0], "sheep"), before + 1,
    "the owner gains 1 sheep from the general supply");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("C164"));
    assert.equal(animalCount(loaded.public.players[0], "sheep"), before + 1);
  });
  assert.deepEqual(errors, []);
});
