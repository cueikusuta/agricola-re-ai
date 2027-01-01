"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, idle, playMinor, playOccupation, richSetup, saveReload, start,
} = require("./support/verify-batch21.cjs");

const owner = view => view.public.players[0];

// D075 樹木畑 (Wood Field): counts as 1 field, wood can be planted on it as
// if it were 2 fields, and that wood is sown and harvested like grain.
test("D075: wood is sown on the card field as two slots and harvested like grain", {
  timeout: 300000,
}, async t => {
  const setup = richSetup("E2E_SETUP_D075");
  const ctx = await start(t, {
    players: 3,
    cardIds: ["D075", "E2E_SETUP_D075"],
    definitions: {E2E_SETUP_D075: setup},
  });
  const {api, page, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes("E2E_SETUP_D075"),
    idle, 400);
  view = await playOccupation(ctx, "E2E_SETUP_D075");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      v.hand.includes("D075") && !v.decision && !v.harvest,
    idle, 700);
  view = await playMinor(ctx, "D075");
  assert.ok(owner(view).played_cards.includes("D075"));
  const cardField = owner(view).card_fields.find(field => field.spec.card_id === "D075");
  assert.ok(cardField, "D075 becomes a card field");
  assert.deepEqual(cardField.spec, {
    allowed_crops: ["wood"], card_id: "D075", counts_as_fields: 1,
    is_farmyard_tile: false, plants_as_fields: 2, sow_harvest_like: "like_grain",
  });
  assert.deepEqual(cardField.slots, [null, null]);

  view = await driveUntil(api, view,
    v => v.legal.includes("grain_utilization") && v.public.active_player === 0 &&
      !v.decision && !v.harvest,
    idle, 800);
  await ctx.reload();
  await ctx.openSpace("grain_utilization");
  assert.match(await page.locator("#detailHint").textContent(), /15:木材,16:木材/,
    "the sow form offers both wood slots");
  await page.locator("#plants").fill("15:木材,16:木材");
  const sowed = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(sowed.ok, true, sowed.text);
  const slots = owner(sowed.view).card_fields.find(field => field.spec.card_id === "D075").slots;
  assert.deepEqual(slots, [{crop: "wood", remaining: 3}, {crop: "wood", remaining: 3}],
    "both wood slots are planted");

  let after = sowed.view;
  const woodBefore = owner(after).supply.wood;
  while (after.harvest) after = await finishHarvest(api, after);
  for (let step = 0; step < 80 && !after.harvest && !after.public.finished; step++) {
    if (after.decision) throw new Error(`unexpected decision ${after.decision.type}`);
    const action = idle(after);
    assert.ok(action, `no filler action at round ${after.public.round}`);
    after = await api("/api/play", {space: action[0], detail: "None"});
  }
  while (after.harvest) after = await finishHarvest(api, after);
  assert.ok(owner(after).supply.wood >= woodBefore + 2,
    "the harvest yields at least 2 wood from the two planted slots");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("D075"));
  });
  assert.deepEqual(errors, []);
});
