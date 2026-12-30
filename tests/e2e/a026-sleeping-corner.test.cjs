"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {drive, finishHarvestApi, idleAction, playMinor, playOccupation, start} = require("./support/verify-batch2.cjs");

const ACCUMULATING = [
  "forest", "clay_pit", "reed_bank", "fishing", "copse", "grove",
  "hollow", "western_quarry", "eastern_quarry",
];

test("A026: Sleeping Corner shares an occupied Wish for Children space", {
  timeout: 180000,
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
  const ownerBefore = view.public.space_occupant_owner.family_growth_no_room;
  const familyBefore = view.public.players[0].family;
  assert.equal(view.available.includes("family_growth_no_room"), true,
    "the Web action board must include the shared Wish for Children space");
  await reload();
  await ctx.openSpace("family_growth_no_room");
  const settled = await ctx.uiPost("/api/play", () => ctx.page.locator("#confirm").click());
  assert.equal(settled.ok, true, settled.text);
  assert.equal(settled.view.decision, null);
  assert.equal(settled.view.public.players[0].family, familyBefore + 1,
    "Sleeping Corner grants the Wish for Children family growth despite the other occupant");
  const finished = settled.view.harvest ? await finishHarvestApi(api, settled.view) : settled.view;
  const saved = await api("/api/save", {});
  const game = JSON.parse(saved.save_text).game;
  const workActions = game.log.events
    .filter(event => event.kind === "work" && event.player === 0)
    .map(event => event.payload?.Work?.action);
  assert.equal(workActions.at(-1)?.space, "family_growth_no_room",
    "the saved action history records the human worker entering the shared Wish for Children space");
  assert.ok(ownerBefore !== undefined && ownerBefore !== 0);
  assert.ok(finished.public.players[0].played_cards.includes("A026"));
});
