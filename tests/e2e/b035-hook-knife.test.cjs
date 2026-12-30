"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playMinor, playOccupation, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch7.cjs");

test("B035: Hook Knife pays 2 points once when the owner keeps 8 sheep in a 2-player game", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B035", {wood: 20, food: 20});
  const sheep = {
    id: "E2E_SHEEP_B035", kind: "occupation", cost: [], points: 0,
    effects: [{OnPlayGainAnimal: {animal: "sheep", amount: 8}}],
  };
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B035", "E2E_SETUP_B035", "E2E_SHEEP_B035"],
    definitions: {E2E_SETUP_B035: setup, E2E_SHEEP_B035: sheep},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B035");
  view = await driveUntil(api, view, v => v.legal.includes("fencing"), idle);
  view = await api("/api/play", {space: "fencing", detail: {Fence: {pastures: [[1, 2, 3, 6]]}}});
  assert.equal(view.public.players[0].pastures[0].cells.length, 4, "capacity for 8 sheep");

  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0, safe);
  view = await playMinor(ctx, "B035");
  assert.ok(view.public.players[0].played_cards.includes("B035"));
  assert.equal(view.standings.scores[0].categories.cards, 0, "no bonus before keeping the sheep");

  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0, safe);
  view = await playOccupation(ctx, "E2E_SHEEP_B035", "lessons");
  assert.equal(view.public.players[0].pastures[0].quantity, 8, "eight sheep are kept");
  assert.equal(view.public.players[0].animal_acquisition_bonus_fired?.includes("B035"), true,
    "Hook Knife fires once at 8 sheep");
  assert.equal(view.standings.scores[0].categories.cards, 2, "the 2 bonus points are scored");

  await saveReload(ctx, loaded => {
    assert.equal(loaded.standings.scores[0].categories.cards, 2);
    assert.ok(loaded.public.players[0].played_cards.includes("B035"));
  });
  assert.deepEqual(errors, []);
});
