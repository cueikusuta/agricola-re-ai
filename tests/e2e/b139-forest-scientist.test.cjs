"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, playOccupation, saveReload, start,
} = require("./support/verify-batch12.cjs");

function noWoodPick(v) {
  const space = ["meeting_place", "day_laborer", "fishing", "grain_seeds"]
    .find(id => v.legal.includes(id));
  return space ? [space, "None"] : null;
}

test("B139: Forest Scientist gains 1 food in rounds 1-4 when no wood remains on the board after the round", {
  timeout: 180000,
}, async t => {
  const ctx = await start(t, {players: 3, cardIds: ["B139"], definitions: {}});
  const {api, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, noWoodPick, 60);
  view = await playOccupation(ctx, "B139");
  assert.ok(view.public.players[0].played_cards.includes("B139"));
  view = await driveUntil(api, view,
    v => ["grove", "forest", "copse"].some(id => v.legal.includes(id)) &&
      v.public.workers_placed[0] === 1 && v.public.active_player === 0 &&
      !v.decision && !v.harvest, v => {
      const space = ["meeting_place", "day_laborer", "fishing", "grain_seeds"]
        .find(id => v.legal.includes(id));
      return space ? [space, "None"] : null;
    }, 60);
  const woodSpace = ["grove", "forest", "copse"].find(id => view.legal.includes(id));
  const round = view.public.round;
  const foodBefore = view.public.players[0].supply.food;
  view = await api("/api/play", {space: woodSpace, detail: "None"});
  while (view.public.round === round) {
    assert.equal(view.decision, null, "no decision interrupts the round");
    if (view.harvest) { view = await finishHarvest(api, view); continue; }
    const action = noWoodPick(view);
    if (!action) break;
    view = await api("/api/play", {space: action[0], detail: action[1]});
  }
  assert.ok(view.public.round > round, "the round ended");
  assert.equal(view.public.players[0].supply.food, foodBefore + 1,
    "B139 pays 1 food at the returning-home phase when no wood remains on the board");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B139"));
  });
  assert.deepEqual(errors, []);
});
