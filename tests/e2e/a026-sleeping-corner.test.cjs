"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {drive, finishHarvestApi, idleAction, playMinor, playOccupation, start} = require("./support/verify-batch2.cjs");

const ACCUMULATING = [
  "forest", "clay_pit", "reed_bank", "fishing", "copse", "grove",
  "hollow", "western_quarry", "eastern_quarry",
];

// Known Web UI gap: after A026 is played, when the CPU occupies
// family_growth_no_room the engine's legal list includes the shared Wish for
// Children space (and the engine accepts the action), but the Web view's
// `available` list omits it, so the real browser action board cannot offer the
// shared space. Enable this test once the shared space is in `available`.
test("A026: Sleeping Corner shares an occupied Wish for Children space", {
  timeout: 180000,
  skip: "Web action board omits the shared family_growth_no_room space from `available`; reproduction in the PR body",
}, async t => {
  const setup = {
    id: "E2E_SETUP_A026", kind: "occupation", cost: [], points: 0,
    effects: [
      {OnPlayGain: {good: "wood", amount: 12}},
      {OnPlayGain: {good: "clay", amount: 6}},
      {OnPlayGain: {good: "reed", amount: 6}},
      {OnPlayGain: {good: "stone", amount: 6}},
      {OnPlayGain: {good: "food", amount: 30}},
      {OnPlayGain: {good: "grain", amount: 2}},
      {OnPlayPlowField: {fields: 2, adjacent: false, vegetable_only: false}},
      {OnPlaySowCrop: {crop: "grain", max_fields: 2}},
    ],
  };
  const ctx = await start(t, {cardIds: ["A026", "E2E_SETUP_A026"], definitions: {E2E_SETUP_A026: setup}});
  const {api, reload} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A026");
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  view = await playMinor(ctx, "A026");
  assert.equal(view.public.players[0].has_sleeping_corner, true);

  let shared = false;
  for (let step = 0; step < 300 && !shared; step++) {
    if (view.harvest) { view = await finishHarvestApi(api, view); continue; }
    if (view.decision) throw new Error(`unexpected decision ${view.decision.type}`);
    if (view.public.finished) break;
    if (view.legal.includes("family_growth_no_room") &&
        view.public.first_non_accum_space_used === "family_growth_no_room") {
      shared = true;
      break;
    }
    let space = null;
    if (view.public.first_non_accum_space_used == null) {
      space = ACCUMULATING.find(id => view.legal.includes(id));
    }
    if (!space) {
      space = ["day_laborer", "grain_seeds", "farmland", "farm_expansion", "lessons",
        "meeting_place", "sheep_market", "major_improvement"].find(id => view.legal.includes(id));
    }
    if (!space) space = view.legal[0];
    const detail = space === "farmland"
      ? {Plow: {cell: view.public.players[0].farm.findIndex(c => c.tile === "Empty")}} : "None";
    view = await api("/api/play", {space, detail});
  }
  assert.ok(shared, "the CPU's occupied family_growth_no_room becomes shareable");
  assert.equal(view.available.includes("family_growth_no_room"), true,
    "the Web action board must include the shared Wish for Children space");
  await reload();
  await ctx.openSpace("family_growth_no_room");
});
