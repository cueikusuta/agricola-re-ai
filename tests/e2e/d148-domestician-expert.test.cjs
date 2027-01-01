"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playOccupation, richSetup, saveReload, start,
} = require("./support/verify-batch21.cjs");

const owner = view => view.public.players[0];

// D148 屋内飼育の専門家 (Domestician Expert): the fence space between each
// orthogonally adjacent pair of rooms can hold 2 sheep.
test("D148: playing the card opens a sheep-only two-sheep-per-room-gap holding", {
  timeout: 300000,
}, async t => {
  const setup = richSetup("E2E_SETUP_D148", {wood: 25});
  const ctx = await start(t, {
    players: 4,
    cardIds: ["D148", "E2E_SETUP_D148"],
    definitions: {E2E_SETUP_D148: setup},
  });
  const {api, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes("E2E_SETUP_D148"),
    idle, 400);
  view = await playOccupation(ctx, "E2E_SETUP_D148");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.hand.includes("D148") && !v.decision && !v.harvest,
    idle, 600);
  view = await playOccupation(ctx, "D148");
  assert.ok(owner(view).played_cards.includes("D148"));
  const holding = owner(view).card_animal_holdings.find(item => item.card_id === "D148");
  assert.ok(holding, "D148 registers a card animal holding");
  assert.equal(holding.kind.specific, "sheep", "only sheep may be held between adjacent rooms");
  assert.equal(holding.capacity, "two_sheep_per_room_gap",
    "the capacity is two sheep per adjacent room gap");
  const snapshot = JSON.parse(JSON.stringify(owner(view).card_animal_holdings));
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("D148"));
    assert.deepEqual(loaded.public.players[0].card_animal_holdings, snapshot);
  });
  assert.deepEqual(errors, []);
});
