"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, idle, playMinor, playOccupation, richOccupation, saveReload, start,
} = require("./support/verify-batch24.cjs");

const owner = view => view.public.players[0];
const setupIds = ["E2E_SETUP_E072_A", "E2E_SETUP_E072_B"];

// E072 アーティチョーク畑 (Artichoke Field): cost 1 wood, prerequisite 2
// occupations, 1 printed point. It is a field; in each harvest field phase
// where at least 1 good is harvested from it, gain 1 food.
test("E072: harvesting the card field also pays 1 food", {
  timeout: 300000,
}, async t => {
  const definitions = Object.fromEntries(setupIds.map(id => [id, richOccupation(id)]));
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E072", ...setupIds],
    definitions,
  });
  const {api, page, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes(setupIds[0]),
    idle, 400);
  for (const id of setupIds) {
    view = await driveUntil(api, view,
      v => v.legal.includes("lessons") && v.public.active_player === 0 &&
        !v.decision && !v.harvest && v.hand.includes(id),
      idle, 700);
    view = await playOccupation(ctx, id);
  }
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      !v.decision && !v.harvest && v.hand.includes("E072"),
    idle, 700);
  const woodBefore = owner(view).supply.wood;
  view = await playMinor(ctx, "E072");
  assert.ok(owner(view).played_cards.includes("E072"));
  assert.equal(owner(view).supply.wood, woodBefore - 1, "pays 1 wood");
  assert.equal(view.standings.scores[0].categories.cards, 1, "printed 1 point");
  const cardField = owner(view).card_fields.find(field => field.spec.card_id === "E072");
  assert.ok(cardField, "E072 becomes a card field");

  view = await driveUntil(api, view,
    v => v.legal.includes("grain_utilization") &&
      v.public.active_player === 0 && !v.decision && !v.harvest &&
      owner(v).supply.grain >= 1,
    idle, 800);
  const sowSpace = "grain_utilization";
  await ctx.reload();
  await ctx.openSpace(sowSpace);
  await page.locator("#plants").fill("15:小麦");
  const sowed = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(sowed.ok, true, sowed.text);
  const slot = owner(sowed.view).card_fields.find(field => field.spec.card_id === "E072").slots[0];
  assert.equal(slot.crop, "grain", "grain is planted on the card field");

  view = sowed.view;
  const foodBefore = owner(view).supply.food;
  for (let step = 0; step < 60 && !view.harvest; step++) {
    const action = idle(view);
    assert.ok(action, `a filler action exists at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: "None"});
  }
  assert.ok(view.harvest, "the harvest was reached");
  assert.equal(view.harvest.preview.players[0].supply.food, foodBefore + 1,
    "harvesting at least 1 good from the card grants 1 food");
  const after = await finishHarvest(api, view);
  assert.ok(after.public.players[0].played_cards.includes("E072"));
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("E072"));
  });
  assert.deepEqual(errors, []);
});
