"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  animalCount, driveUntil, filler, playOccupation, richSetup, saveReload, start,
} = require("./support/verify-batch20.cjs");

test("D083: Pigswill is paid with 2 food or 1 grain and grants 1 boar after Fencing", {
  timeout: 300000,
}, async t => {
  const setup = richSetup("E2E_SETUP_D083");
  const ctx = await start(t, {
    players: 2,
    cardIds: ["D083", "E2E_SETUP_D083"],
    definitions: {E2E_SETUP_D083: setup},
  });
  const {api, errors} = ctx;
  const choose = filler(["lessons", "meeting_place", "fencing"]);
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && v.hand.includes("E2E_SETUP_D083") && !v.decision,
    choose, 300);
  view = await playOccupation(ctx, "E2E_SETUP_D083");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      v.hand.includes("D083") && !v.decision && !v.harvest,
    choose, 400);
  const before = view.public.players[0];
  await ctx.reload();
  await ctx.openSpace("meeting_place");
  await ctx.page.locator("#minor").selectOption("D083");
  await ctx.page.locator("#coopPayment").selectOption("0");
  const played = await ctx.uiPost("/api/play", () => ctx.page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  view = played.view;
  const after = view.public.players[0];
  assert.ok(after.played_cards.includes("D083"));
  const paidFood = before.supply.food - after.supply.food;
  const paidGrain = before.supply.grain - after.supply.grain;
  assert.ok((paidFood === 2 && paidGrain === 0) || (paidFood === 0 && paidGrain === 1),
    `D083 pays exactly 2 food or 1 grain (food ${paidFood}, grain ${paidGrain})`);
  const boarsBefore = animalCount(after, "boar");
  view = await driveUntil(api, view,
    v => v.legal.includes("fencing") && v.public.active_player === 0 &&
      v.public.workers_placed[0] < v.public.work_quota[0] && !v.decision && !v.harvest,
    choose, 600);
  view = await api("/api/play", {
    space: "fencing",
    detail: {Fence: {pastures: [[1]]}},
  });
  const boarsAfter = animalCount(view.public.players[0], "boar");
  assert.equal(boarsAfter, boarsBefore + 1, "D083 grants 1 boar after using Fencing");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("D083"));
    assert.equal(animalCount(loaded.public.players[0], "boar"), boarsAfter);
  });
  assert.deepEqual(errors, []);
});
