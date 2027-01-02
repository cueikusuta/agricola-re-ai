"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playMinor, playOccupation, richSetup, saveReload, start,
} = require("./support/verify-batch22.cjs");

const owner = view => view.public.players[0];

// E011 ふれあい動物園 (Petting Zoo): while a pasture touches the house, the
// card holds one animal of any type per room.
test("E011: playing the zoo registers a mixed per-room holding with an adjacent pasture", {
  timeout: 400000,
}, async t => {
  const ctx = await start(t, {
    players: 4,
    cardIds: ["E011", "E2E_SETUP_E011"],
    definitions: {E2E_SETUP_E011: richSetup("E2E_SETUP_E011", {wood: 24})},
  });
  const {api, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes("E2E_SETUP_E011"),
    idle, 400);
  view = await playOccupation(ctx, "E2E_SETUP_E011");
  view = await driveUntil(api, view,
    v => v.legal.includes("fencing") && v.public.active_player === 0 &&
      !v.decision && !v.harvest,
    idle, 800);
  view = await api("/api/play", {space: "fencing", detail: {Fence: {pastures: [[1, 2]]}}});
  assert.equal(owner(view).pastures.length, 1, "a pasture adjacent to the house exists");

  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      v.hand.includes("E011") && !v.decision && !v.harvest,
    idle, 800);
  view = await playMinor(ctx, "E011");
  assert.ok(owner(view).played_cards.includes("E011"));
  const holding = owner(view).card_animal_holdings.find(item => item.card_id === "E011");
  assert.ok(holding, "E011 registers a card animal holding");
  assert.equal(holding.kind, "mixed", "any animal type may be held");
  assert.equal(holding.capacity, "per_room_with_adjacent_pasture",
    "capacity is one animal per room while a pasture touches the house");
  await saveReload(ctx, loaded => {
    const kept = loaded.public.players[0].card_animal_holdings.find(item => item.card_id === "E011");
    assert.ok(kept);
    assert.equal(kept.capacity, "per_room_with_adjacent_pasture");
  });
  assert.deepEqual(errors, []);
});
