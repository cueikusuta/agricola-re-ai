"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playMinor, playOccupation, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch7.cjs");

test("B051: Digging Spade pays 1 food per boar when using a brick accumulation space from round 7", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B051", {wood: 14, food: 14});
  const boars = {
    id: "E2E_BOAR_B051", kind: "occupation", cost: [], points: 0,
    effects: [{OnPlayGainAnimal: {animal: "boar", amount: 2}}],
  };
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B051", "E2E_SETUP_B051", "E2E_BOAR_B051"],
    definitions: {E2E_SETUP_B051: setup, E2E_BOAR_B051: boars},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B051");
  view = await driveUntil(api, view, v => v.legal.includes("fencing"), idle);
  view = await api("/api/play", {space: "fencing", detail: {Fence: {pastures: [[1, 2, 3, 6]]}}});
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0, safe);
  view = await playOccupation(ctx, "E2E_BOAR_B051", "lessons");
  assert.equal(view.public.players[0].pastures[0].quantity, 2, "two boars are kept");

  view = await driveUntil(api, view,
    v => v.public.round >= 7 && v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0, safe);
  const wood = view.public.players[0].supply.wood;
  view = await playMinor(ctx, "B051");
  assert.ok(view.public.players[0].played_cards.includes("B051"));
  assert.equal(view.public.players[0].supply.wood, wood - 1, "pays 1 wood");

  const brick = ["clay_pit", "hollow"];
  view = await driveUntil(api, view,
    v => v.legal.some(space => brick.includes(space)) && v.public.workers_placed[0] === 0, safe);
  const space = brick.find(id => view.legal.includes(id));
  const food = view.public.players[0].supply.food;
  view = await api("/api/play", {space, detail: "None"});
  assert.equal(view.public.players[0].supply.food, food + 2, `2 boars pay 2 food on ${space}`);

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B051"));
    assert.equal(loaded.public.players[0].supply.food, food + 2);
  });
  assert.deepEqual(errors, []);
});
