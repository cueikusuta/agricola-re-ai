"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch11.cjs");

function animalCount(player, species) {
  let count = 0;
  for (const pasture of player.pastures || []) {
    if (pasture.animal === species) count += pasture.quantity;
  }
  for (const cell of player.farm || []) {
    if (cell.stable_animal === species) count += 1;
  }
  if (player.pet === species) count += 1;
  for (const holding of player.card_animal_holdings || []) {
    for (const animal of holding.animals || []) {
      if (animal === species) count += 1;
    }
  }
  return count;
}

test("B102: Consultant in a 4-player game gains 2 sheep on play", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B102", {food: 20, wood: 6});
  const ctx = await start(t, {
    players: 4,
    cardIds: ["B102", "E2E_SETUP_B102"],
    definitions: {E2E_SETUP_B102: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B102");
  view = await driveUntil(api, view,
    v => v.legal.includes("fencing") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, safe);
  view = await api("/api/play", {space: "fencing", detail: {Fence: {pastures: [[1]]}}});
  assert.equal(view.public.players[0].pastures.length, 1, "1-space pasture holds 2 sheep");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 1 &&
      v.public.active_player === 0 && !v.decision, safe);
  const before = animalCount(view.public.players[0], "sheep");
  view = await playOccupation(ctx, "B102");
  assert.ok(view.public.players[0].played_cards.includes("B102"));
  assert.equal(view.decision, null, "the sheep are placed without an extra decision");
  const after = animalCount(view.public.players[0], "sheep");
  assert.equal(after, before + 2, "2 sheep are gained on play");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B102"));
    assert.equal(animalCount(loaded.public.players[0], "sheep"), after);
  });
  assert.deepEqual(errors, []);
});
