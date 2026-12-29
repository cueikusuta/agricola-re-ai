"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {drive, finishHarvestApi, idleAction, playMinor, playOccupation, start} = require("./support/verify-batch2.cjs");

test("A019: Handplow reserves a field five rounds ahead and plows it free at round start", {
  timeout: 180000,
}, async t => {
  const setup = {
    id: "E2E_SETUP_A019", kind: "occupation", cost: [], points: 0,
    effects: [
      {OnPlayGain: {good: "wood", amount: 4}},
      {OnPlayGain: {good: "clay", amount: 4}},
      {OnPlayGain: {good: "reed", amount: 4}},
      {OnPlayGain: {good: "stone", amount: 4}},
      {OnPlayGain: {good: "food", amount: 10}},
    ],
  };
  const ctx = await start(t, {cardIds: ["A019", "E2E_SETUP_A019"], definitions: {E2E_SETUP_A019: setup}});
  const {page, errors, api, reload} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A019");
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  view = await playMinor(ctx, "A019");
  assert.ok(view.public.players[0].played_cards.includes("A019"));
  assert.equal(view.public.card_uses["A019:RoundStart"], 1, "marker scheduled five rounds ahead");
  const playedRound = view.public.players[0].card_play_rounds["A019"];

  let guard = 0;
  while (!view.decision && guard++ < 160) {
    if (view.harvest) { view = await finishHarvestApi(api, view); continue; }
    const action = idleAction(view);
    assert.ok(action, `no idle action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  assert.equal(view.decision.type, "a019_plow");
  assert.equal(view.public.round, playedRound + 5, "fires at the reserved round's start");
  const cell = view.decision.cells[0];
  const before = view.public.players[0];
  assert.equal(before.farm.filter(c => c.tile && c.tile.Field).length, 0);

  await reload();
  const label = `マス${cell}に畑`;
  const button = page.locator("#actions button", {hasText: label});
  await button.waitFor({state: "visible"});
  const resolved = await ctx.uiPost("/api/decision", () => button.click());
  assert.equal(resolved.ok, true, resolved.text);
  assert.equal(resolved.view.decision, null);
  const after = resolved.view.public.players[0];
  assert.equal(after.farm[cell].tile.Field !== undefined, true, "the chosen cell is now a field");
  assert.equal(after.supply.food, before.supply.food, "the reserved plow is free");
  assert.deepEqual(errors, []);
});
