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

// B085 作手: with four fields in a 2x2, after the Build Stables action the
// owner may build the centre stable once per game. The Web offers that choice.
test("B085: Farm Hand offers the optional centre stable after building a stable with four fields in a 2x2", {
  timeout: 300000,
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
  assert.equal(view.decision?.type, "b085_center_stable",
    "the printed optional centre stable is offered as a choice");
  const pending = await readGame(ctx);
  assert.equal(pending.public.players[0].farm.filter(cell => cell.stable).length, stablesBefore + 1,
    "the ordinary stable is built");
  assert.ok(!(pending.public.players[0].card_housing_latches ?? []).includes("B085"),
    "the centre stable is not applied automatically");
  await saveReload(ctx, loaded => {
    assert.equal(loaded.decision?.type, "b085_center_stable");
  });
  assert.equal(await ctx.page.locator("#b085Accept").isVisible(), true,
    "the browser offers the optional centre stable");
  const accepted = await ctx.uiPost("/api/decision", () => ctx.page.locator("#b085Accept").click());
  assert.equal(accepted.ok, true, accepted.text);
  const game = await readGame(ctx);
  const owner = game.public.players[0];
  assert.ok((owner.card_housing_latches ?? []).includes("B085"),
    "the centre stable is built after accepting");
  assert.equal(owner.stables_removed_from_stock, 1, "one stable is consumed from stock");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B085"));
  });
  const reloaded = await readGame(ctx);
  assert.ok((reloaded.public.players[0].card_housing_latches ?? []).includes("B085"));
  assert.deepEqual(errors, []);
});
