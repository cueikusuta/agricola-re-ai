"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  advanceUntil, drive, fieldCount, playMinor, readSavedGame, safeIdle, saveReload, start,
} = require("./support/verify-b-batch.cjs");

test("B018: Grassland Harrow places a field on a round space ahead and plows it at that round's start", {
  timeout: 180000,
}, async t => {
  const definitions = {
    E2E_SETUP_B018_0: {id: "E2E_SETUP_B018_0", kind: "occupation", cost: [], points: 0, effects: []},
    E2E_SETUP_B018_1: {
      id: "E2E_SETUP_B018_1", kind: "occupation", cost: [], points: 0,
      effects: [{OnPlayGain: {good: "wood", amount: 3}}],
    },
  };
  const ctx = await start(t, {
    cardIds: ["B018", "E2E_SETUP_B018_0", "E2E_SETUP_B018_1"], definitions,
  });
  const {page, errors, api} = ctx;
  await ctx.reload();
  await ctx.openSpace("lessons");
  await page.locator("#occupation").selectOption("E2E_SETUP_B018_0");
  let played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  let view = played.view;

  view = await drive(api, view,
    v => v.public.round >= 2 && v.legal.includes("lessons") && !v.decision, v => safeIdle(v), 160);
  await ctx.reload();
  await ctx.openSpace("lessons");
  await page.locator("#occupation").selectOption("E2E_SETUP_B018_1");
  played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  view = played.view;

  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => safeIdle(v), 160);
  const playRound = view.public.round;
  const playStock = view.public.players[0].supply;
  const buildingMaterials = playStock.wood + playStock.clay + playStock.reed + playStock.stone;
  view = await playMinor(ctx, "B018");
  assert.ok(view.public.players[0].played_cards.includes("B018"));
  const player = view.public.players[0];
  assert.equal(player.supply.wood, 1, "2 wood printed cost leaves 1 building material");
  assert.equal(fieldCount(player), 0, "the field is only promised, not plowed yet");

  const saved = await readSavedGame(ctx);
  const deliveries = saved.public.players[0].round_space_deliveries;
  const rounds = Object.keys(deliveries ?? {});
  assert.deepEqual(rounds, [String(playRound + buildingMaterials)],
    "the field tile is scheduled on the round space current-round + building materials in stock at play");

  view = await advanceUntil(ctx, view,
    v => v.public.round >= playRound + buildingMaterials && fieldCount(v.public.players[0]) === 1, safeIdle, 200);
  assert.equal(view.public.round, playRound + buildingMaterials);
  assert.equal(fieldCount(view.public.players[0]), 1, "the marked round start plows the field");
  await saveReload(ctx, loaded => {
    assert.equal(fieldCount(loaded.public.players[0]), 1);
  });
  assert.deepEqual(errors, []);
});
