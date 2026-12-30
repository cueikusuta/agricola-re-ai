"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, playOccupation, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch7.cjs");

test("A137: Riverine Shepherd offers the optional 1 good from the other accumulation space", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A137", {food: 30});
  const ctx = await start(t, {
    players: 3,
    cardIds: ["A137", "E2E_SETUP_A137"],
    definitions: {E2E_SETUP_A137: setup},
  });
  const {api} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A137");
  view = await playOccupation(ctx, "A137", "extra_lessons");
  assert.ok(view.public.players[0].played_cards.includes("A137"));
  view = await driveUntil(api, view, v => v.legal.includes("reed_bank") &&
    (v.public.animal_accumulations?.sheep_market ?? 0) > 0, safe);
  const sheepBefore = view.public.animal_accumulations?.sheep_market ?? 0;
  view = await api("/api/play", {space: "reed_bank", detail: "None"});
  assert.ok(view.decision, "an optional take decision is offered after using the Reed Bank");
  assert.equal(view.decision.type, "a137_take_other_accumulation");
  assert.equal(view.decision.source_card, "A137");
  assert.equal(view.decision.animal_side, true);
  assert.equal(view.decision.other_space, "sheep_market");
  await ctx.reload();
  const accepted = await ctx.uiPost("/api/decision", () => ctx.page.locator("#a137TakeAccept").click());
  assert.equal(accepted.ok, true, accepted.text);
  assert.equal(
    accepted.view.public.animal_accumulations?.sheep_market ?? 0,
    sheepBefore - 1,
    "confirming moves one sheep from the Sheep Market",
  );
  const next = await finishHarvest(api, accepted.view);
  const marketAfter = next.public.animal_accumulations?.sheep_market ?? 0;
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("A137"));
    assert.equal(loaded.public.animal_accumulations?.sheep_market ?? 0, marketAfter);
  });
});
