"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch7.cjs");
const {readGame} = require("./support/verify-batch10.cjs");

async function plowCells(ctx, view) {
  for (const cell of [6, 7, 11, 12]) {
    view = await driveUntil(ctx.api, view,
      v => v.legal.includes("farmland") && v.public.workers_placed[0] === 0 && !v.decision && !v.harvest,
      safe, 400);
    view = await ctx.api("/api/play", {space: "farmland", detail: {Plow: {cell}}});
  }
  return view;
}

// Known gap: B085 prints "may build" once per game, but the Web never
// offers that optional centre-stable decision; the engine applies it
// automatically as soon as a Build Stables action finishes.
test("B085: Farm Hand offers the optional centre stable after building a stable with four fields in a 2x2", {
  timeout: 300000,
  todo: "B085's optional centre stable is applied automatically with decision null",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B085", {wood: 12, food: 24, clay: 4, reed: 4});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B085", "E2E_SETUP_B085"],
    definitions: {E2E_SETUP_B085: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B085");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0, safe);
  view = await playOccupation(ctx, "B085", "lessons");
  assert.ok(view.public.players[0].played_cards.includes("B085"));

  view = await plowCells(ctx, view);
  const fields = view.public.players[0].farm.filter(cell =>
    cell.tile && typeof cell.tile === "object" && cell.tile.Field).length;
  assert.equal(fields, 4, "four fields form the 2x2 block on cells 6,7,11,12");

  view = await driveUntil(api, view,
    v => v.legal.includes("farm_expansion") && v.public.workers_placed[0] === 0 && !v.decision && !v.harvest,
    safe, 400);
  const site = view.public.players[0].farm.findIndex((cell, index) =>
    cell.tile === "Empty" && ![6, 7, 11, 12].includes(index));
  const beforeBuild = await readGame(ctx);
  const beforeOwner = beforeBuild.public.players[0];
  const stablesBefore = beforeOwner.farm.filter(cell => cell.stable).length;
  view = await api("/api/play", {
    space: "farm_expansion",
    detail: {Build: {rooms: [], stables: [site]}},
  });
  const game = await readGame(ctx);
  const owner = game.public.players[0];
  assert.equal(owner.farm.filter(cell => cell.stable).length, stablesBefore + 1,
    "the ordinary stable is built");
  assert.ok((owner.card_housing_latches ?? []).includes("B085"),
    "observed: the centre stable latch is set automatically for B085");
  assert.ok(view.decision, "the printed optional centre stable must be offered as a choice");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B085"));
  });
  const reloaded = await readGame(ctx);
  assert.ok((reloaded.public.players[0].card_housing_latches ?? []).includes("B085"));
  assert.deepEqual(errors, []);
});
