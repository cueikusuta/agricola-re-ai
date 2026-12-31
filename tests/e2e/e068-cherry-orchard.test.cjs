"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, idle, playMinor, playOccupation, richOccupation, saveReload, start,
} = require("./support/verify-batch24.cjs");

const owner = view => view.public.players[0];
const orchardSlot = view => owner(view).card_fields
  .find(field => field.spec.card_id === "E068")?.slots[0] ?? null;

// E068 サクランボ果樹園 (Cherry Orchard): free minor improvement. It is a field
// where wood is sown and harvested like grain; the last wood harvested from it
// grants 1 vegetable.
test("E068: wood is sown on the card and the last wood harvest pays 1 vegetable", {
  timeout: 400000,
}, async t => {
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E068", "E2E_SETUP_E068"],
    definitions: {E2E_SETUP_E068: richOccupation("E2E_SETUP_E068")},
  });
  const {api, page, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes("E2E_SETUP_E068"),
    idle, 400);
  view = await playOccupation(ctx, "E2E_SETUP_E068");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      !v.decision && !v.harvest && v.hand.includes("E068"),
    idle, 700);
  view = await playMinor(ctx, "E068");
  assert.ok(owner(view).played_cards.includes("E068"));
  const cardField = owner(view).card_fields.find(field => field.spec.card_id === "E068");
  assert.ok(cardField, "E068 becomes a wood card field");
  assert.deepEqual(cardField.spec.allowed_crops, ["wood"]);
  assert.equal(cardField.spec.counts_as_fields, 1);

  view = await driveUntil(api, view,
    v => v.legal.includes("grain_utilization") && v.public.active_player === 0 &&
      !v.decision && !v.harvest && owner(v).supply.wood >= 1,
    idle, 800);
  await ctx.reload();
  await ctx.openSpace("grain_utilization");
  await page.locator("#plants").fill("15:木材");
  const sowed = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(sowed.ok, true, sowed.text);
  assert.deepEqual(orchardSlot(sowed.view), {crop: "wood", remaining: 3},
    "sowing pays 1 wood to place 3 wood on the card field");

  view = sowed.view;
  let lastHarvestGain = false;
  for (let step = 0; step < 400 && !lastHarvestGain; step++) {
    if (view.harvest) {
      const beforeSlot = orchardSlot(view);
      const beforeVegetable = owner(view).supply.vegetable;
      view = await finishHarvest(api, view);
      const afterSlot = orchardSlot(view);
      if (beforeSlot && beforeSlot.remaining === 1) {
        assert.equal(afterSlot ?? null, null, "the last wood is harvested from the orchard");
        assert.equal(owner(view).supply.vegetable, beforeVegetable + 1,
          "harvesting the last wood grants 1 vegetable");
        lastHarvestGain = true;
      }
      continue;
    }
    if (view.public.finished) break;
    assert.equal(view.decision, null, `unexpected decision ${JSON.stringify(view.decision)}`);
    const action = idle(view);
    assert.ok(action, `no filler action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: "None"});
  }
  assert.ok(lastHarvestGain, "the orchard's last wood harvest was reached");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("E068"));
  });
  assert.deepEqual(errors, []);
});
