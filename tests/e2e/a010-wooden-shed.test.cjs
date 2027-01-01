"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {BASE, drive, idleAction, playOccupation, readSave, saveReload, start} = require("./support/verify-batch2.cjs");

test("A010: Wooden Shed is played only on the Major Improvement space and houses 1 person", {
  timeout: 150000,
}, async t => {
  const setup = {
    id: "E2E_SETUP_A010", kind: "occupation", cost: [], points: 0,
    effects: [
      {OnPlayGain: {good: "wood", amount: 8}},
      {OnPlayGain: {good: "reed", amount: 4}},
      {OnPlayGain: {good: "clay", amount: 4}},
      {OnPlayGain: {good: "stone", amount: 4}},
      {OnPlayGain: {good: "food", amount: 6}},
    ],
  };
  const ctx = await start(t, {cardIds: ["A010", "E2E_SETUP_A010"], definitions: {E2E_SETUP_A010: setup}});
  const {page, errors, api, reload} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A010");
  view = await drive(api, view,
    v => v.legal.includes("major_improvement") && !v.decision, v => idleAction(v));
  await reload();
  const before = view.public.players[0];
  const rejected = await page.request.post(
    new URL("/api/play", BASE).href,
    {data: {space: "meeting_place", detail: {PlayMinor: {card_id: "A010"}}}});
  assert.equal(rejected.ok(), false, "A010 must be rejected on Meeting Place");
  assert.match(await rejected.text(), /PlayViaMajorImprovementOnly/);
  await ctx.openSpace("major_improvement");
  await page.locator("#buyKind").selectOption("minor");
  await page.locator("#minor").selectOption("A010");
  const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  const after = played.view.public.players[0];
  assert.equal(after.supply.wood, before.supply.wood - 2, "2 wood cost");
  assert.equal(after.supply.reed, before.supply.reed - 1, "1 reed cost");
  assert.ok(after.played_cards.includes("A010"));

  const saved = await page.request.post(new URL("/api/save", BASE).href, {data: {}});
  assert.equal(saved.ok(), true);
  const saveText = (await saved.json()).save_text;
  const savedGame = JSON.parse(saveText);
  assert.ok(savedGame.game.public.players[0].card_housing_latches.includes("A010"),
    "the card-housing latch records the 1-person space");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("A010"));
  });
  const reloadedSave = await readSave(ctx);
  assert.ok(reloadedSave.game.public.players[0].card_housing_latches.includes("A010"),
    "the latch survives save/load/reload");
  assert.deepEqual(errors, []);
});
