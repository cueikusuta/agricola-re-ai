"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playMinor, playOccupation, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch7.cjs");

test("B052: Growing Farm pays 2 clay and 1 reed to gain food equal to the current round", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B052", {clay: 4, reed: 2, wood: 8, food: 5});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B052", "E2E_SETUP_B052"],
    definitions: {E2E_SETUP_B052: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B052");
  view = await driveUntil(api, view, v => v.legal.includes("fencing"), idle);
  view = await api("/api/play", {space: "fencing", detail: {Fence: {pastures: [[1, 2, 3, 6]]}}});
  assert.equal(view.public.players[0].pastures[0].cells.length, 4, "4 pasture spaces are enclosed");

  view = await driveUntil(api, view,
    v => v.public.round >= 3 && v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0, safe);
  const round = view.public.round;
  const supply = view.public.players[0].supply;
  view = await playMinor(ctx, "B052");
  assert.ok(view.public.players[0].played_cards.includes("B052"));
  assert.equal(view.public.players[0].supply.clay, supply.clay - 2, "pays 2 clay");
  assert.equal(view.public.players[0].supply.reed, supply.reed - 1, "pays 1 reed");
  assert.equal(view.public.players[0].supply.food, supply.food + round,
    `gains food equal to round ${round}`);
  assert.equal(view.standings.scores[0].categories.cards, 2, "printed 2 points");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B052"));
    assert.equal(loaded.public.players[0].supply.food, supply.food + round);
  });
  assert.deepEqual(errors, []);
});
