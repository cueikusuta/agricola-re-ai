"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {drive, idleAction, playOccupation, saveReload, start} = require("./support/verify-batch2.cjs");

test("A085: Homekeeper lets a clay room adjacent to a field and pasture house one more person", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A085", {wood: 10, reed: 6, clay: 6, food: 14});
  const ctx = await start(t, {cardIds: ["A085", "E2E_SETUP_A085"], definitions: {E2E_SETUP_A085: setup}});
  const {errors, api, reload} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A085");
  view = await drive(api, view, v => v.legal.includes("lessons") && !v.decision, v => idleAction(v));
  await reload();
  view = await playOccupation(ctx, "A085");
  assert.ok(view.public.players[0].played_cards.includes("A085"));

  view = await drive(api, view, v => v.legal.includes("farmland") && !v.decision, v => idleAction(v));
  view = await api("/api/play", {space: "farmland", detail: {Plow: {cell: 6}}});
  view = await drive(api, view, v => v.legal.includes("fencing") && !v.decision, v => idleAction(v));
  view = await api("/api/play", {space: "fencing", detail: {Fence: {pastures: [[10]]}}});
  view = await drive(api, view, v => v.legal.includes("house_redevelopment") && !v.decision, v => idleAction(v));
  view = await api("/api/play", {
    space: "house_redevelopment",
    detail: {Renovate: {bonus_improvement: null, instant_bake: 0, pastures: []}},
  });
  assert.equal(view.public.players[0].house, "clay", "the house is renovated to clay");
  assert.equal(view.public.players[0].farm.filter(c => c.tile === "Room").length, 2,
    "the player has two clay rooms");

  view = await drive(api, view,
    v => v.legal.includes("family_growth_with_room") && !v.decision,
    v => idleAction(v));
  const familyBefore = view.public.players[0].family;
  assert.equal(familyBefore, 2);
  view = await api("/api/play", {space: "family_growth_with_room", detail: "None"});
  assert.equal(view.public.players[0].family, familyBefore + 1,
    "the clay room next to the field and pasture holds the third family member");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("A085"));
    assert.equal(loaded.public.players[0].family, familyBefore + 1);
  });
  assert.deepEqual(errors, []);
});
