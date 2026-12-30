"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, quiet, saveReload, setupOccupation, start,
} = require("./support/verify-batch13.cjs");

test("B148: Pet Broker grants a sheep on play and a per-occupation sheep holding", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B148", {food: 20});
  const ctx = await start(t, {
    players: 4,
    cardIds: ["B148", "E2E_SETUP_B148"],
    definitions: {E2E_SETUP_B148: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B148");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quiet);
  view = await playOccupation(ctx, "B148");
  assert.ok(view.public.players[0].played_cards.includes("B148"));

  const me = view.public.players[0];
  assert.equal(me.pet, "sheep", "B148 grants a sheep on play");
  const holding = (me.card_animal_holdings || []).find(item => item.card_id === "B148");
  assert.ok(holding, "B148 provides an animal holding");
  assert.equal(holding.capacity, "per_occupation", "the holding holds 1 sheep per occupation card");
  assert.equal(holding.kind.specific, "sheep", "the holding accepts sheep");

  await saveReload(ctx, loaded => {
    const saved = loaded.public.players[0];
    assert.ok(saved.played_cards.includes("B148"));
    assert.equal(saved.pet, "sheep");
    assert.ok((saved.card_animal_holdings || []).some(item => item.card_id === "B148"),
      "the B148 holding survives save/reload");
  });
  assert.deepEqual(errors, []);
});
