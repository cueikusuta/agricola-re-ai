"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  animalCount, driveUntil, idle, playOccupation, richOccupation, saveReload, start,
} = require("./support/verify-batch24.cjs");

const owner = view => view.public.players[0];

// E085 皮なめし職人 (Master Tanner): occupation, free. When converting a boar
// or cattle to food, may place 1 of that food on this card; once the food on
// the card equals the number of rooms, the card becomes a room for 1 person.
test("E085: cooking boars places food on the card and turns it into a room", {
  timeout: 300000,
}, async t => {
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E085", "E2E_SETUP_E085", "E2E_SETUP_E085_BOARS"],
    definitions: {
      E2E_SETUP_E085: richOccupation("E2E_SETUP_E085", [], {wood: 16}),
      E2E_SETUP_E085_BOARS: {
        id: "E2E_SETUP_E085_BOARS", kind: "occupation", cost: [], points: 0,
        effects: [{OnPlayGainAnimal: {animal: "boar", amount: 2}}],
      },
    },
  });
  const {api, page, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes("E2E_SETUP_E085"),
    idle, 400);
  view = await playOccupation(ctx, "E2E_SETUP_E085");
  view = await driveUntil(api, view,
    v => v.legal.includes("farm_expansion") && v.public.active_player === 0 &&
      !v.decision && !v.harvest &&
      (v.detail_hints?.farm_expansion?.stable_cells ?? []).length > 0,
    idle, 600);
  const stableCell = view.detail_hints.farm_expansion.stable_cells[0];
  view = await api("/api/play", {
    space: "farm_expansion",
    detail: {Build: {rooms: [], stables: [stableCell]}},
  });
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      !v.decision && !v.harvest && v.hand.includes("E2E_SETUP_E085_BOARS"),
    idle, 700);
  view = await playOccupation(ctx, "E2E_SETUP_E085_BOARS");
  assert.equal(animalCount(owner(view), "boar"), 2, "two boars are housed on the farm");
  view = await driveUntil(api, view,
    v => v.legal.includes("major_improvement") && v.public.active_player === 0 &&
      !v.decision && !v.harvest &&
      v.public.workers_placed[0] < v.public.work_quota[0],
    idle, 700);
  await ctx.reload();
  await ctx.openSpace("major_improvement");
  await page.locator("#buyKind").selectOption("major");
  await page.locator("#buy").selectOption("fireplace2");
  const bought = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(bought.ok, true, bought.text);
  view = bought.view;

  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      !v.decision && !v.harvest && v.hand.includes("E085"),
    idle, 700);
  view = await playOccupation(ctx, "E085");
  assert.ok(owner(view).played_cards.includes("E085"));

  const cook = async sourceType => {
    await ctx.reload();
    await page.locator("#free").click();
    await page.locator("#freeKind").selectOption("CookAnimal");
    await page.locator("#animal").selectOption("boar");
    await page.locator("#sourceType").selectOption(sourceType);
    if (sourceType === "Stable") await page.locator("#sourceIndex").fill(String(stableCell));
    await page.locator("#quantity").fill("1");
    const cooked = await ctx.uiPost("/api/free", () => page.locator("#confirm").click());
    assert.equal(cooked.ok, true, cooked.text);
    return cooked.view;
  };
  view = await cook("Stable");
  assert.equal(animalCount(owner(view), "boar"), 1, "the stable boar is cooked");
  assert.equal(owner(view).e085_food_on_card, 1, "1 cooked food is placed on the card");
  view = await cook("Pet");
  assert.equal(animalCount(owner(view), "boar"), 0, "the pet boar is cooked");
  assert.equal(owner(view).e085_food_on_card, 2, "2 cooked foods are on the card");
  const rooms = owner(view).farm.filter(cell =>
    cell.tile === "Room" || (cell.tile && cell.tile.Room)).length;
  assert.equal(owner(view).e085_food_on_card, rooms,
    "the card has as many food as the owner's rooms");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("E085"));
    assert.equal(loaded.public.players[0].e085_food_on_card, 2);
  });
  assert.deepEqual(errors, []);
});
