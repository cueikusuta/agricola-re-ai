"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {drive, idleAction, playMinor, playOccupation, saveReload, start} = require("./support/verify-batch2.cjs");

test("A052: Throwing Axe adds 2 food on wood accumulation spaces while the Pig Market holds a boar", {
  timeout: 240000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A052", {wood: 4, food: 12});
  const ctx = await start(t, {cardIds: ["A052", "E2E_SETUP_A052"], definitions: {E2E_SETUP_A052: setup}});
  const {page, errors, api, reload} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A052");
  view = await drive(api, view,
    v => v.public.round >= 7 && v.legal.includes("meeting_place") && !v.decision,
    v => idleAction(v));
  await reload();
  const round = view.public.round;
  assert.ok(round >= 7, "A052's round-7 prerequisite is met");
  view = await playMinor(ctx, "A052");
  assert.ok(view.public.players[0].played_cards.includes("A052"));

  const hasBoar = v => (v.public.animal_accumulations?.pig_market ?? 0) >= 1;
  view = await drive(api, view,
    v => hasBoar(v) && v.legal.includes("forest") && !v.decision,
    v => idleAction(v));
  await reload();
  const before = view.public.players[0].supply.food;
  await ctx.openSpace("forest");
  const cut = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(cut.ok, true, cut.text);
  const after = cut.view.public.players[0].supply.food;
  assert.equal(after, before + 2, "the Forest use grants 2 food while the Pig Market holds a boar");
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].supply.food, after);
    assert.ok(loaded.public.players[0].played_cards.includes("A052"));
  });
  assert.deepEqual(errors, []);
});
