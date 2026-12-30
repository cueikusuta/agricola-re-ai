"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  BASE, drive, finishHarvestApi, idleAction, loadSaveText, playMinor, playOccupation, saveReload, start,
} = require("./support/verify-batch2.cjs");

async function openHandplowDecision(t) {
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
  const {api} = ctx;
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
  return {ctx, view};
}

test("A019: Handplow reserves a field five rounds ahead, offers the free plow or decline, and survives save/load", {
  timeout: 180000,
}, async t => {
  const {ctx, view} = await openHandplowDecision(t);
  const {page, errors, api, reload} = ctx;
  const cell = view.decision.cells[0];
  const before = view.public.players[0];
  assert.equal(before.farm.filter(c => c.tile && c.tile.Field).length, 0);

  await reload();
  const invalid = await page.request.post(new URL("/api/decision", BASE).href,
    {data: {decision_id: view.decision.decision_id, a019_cell: 999}});
  assert.equal(invalid.ok(), false, "an invalid cell is rejected");
  const stale = await page.request.post(new URL("/api/decision", BASE).href,
    {data: {decision_id: view.decision.decision_id + 999, a019_cell: cell}});
  assert.equal(stale.ok(), false, "a stale decision id is rejected");
  const saved = await api("/api/save", {});
  const loaded = await loadSaveText(ctx, saved.save_text);
  assert.equal(loaded.decision.type, "a019_plow", "the pending reservation survives save/load");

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
  await saveReload(ctx, check => {
    assert.equal(check.public.players[0].farm[cell].tile.Field !== undefined, true);
    assert.equal(check.public.players[0].supply.food, before.supply.food);
  });
  assert.deepEqual(errors, []);

  const second = await openHandplowDecision(t);
  const declineCtx = second.ctx;
  const fieldsBefore = second.view.public.players[0].farm.filter(c => c.tile && c.tile.Field).length;
  const foodBefore = second.view.public.players[0].supply.food;
  const declined = await declineCtx.api("/api/decision",
    {decision_id: second.view.decision.decision_id, a019_cell: null});
  assert.equal(declined.decision, null);
  const declinedPlayer = declined.public.players[0];
  assert.equal(declinedPlayer.farm.filter(c => c.tile && c.tile.Field).length, fieldsBefore,
    "declining leaves the farm unchanged");
  assert.equal(declinedPlayer.supply.food, foodBefore);
  await saveReload(declineCtx, check => {
    assert.equal(check.public.players[0].farm.filter(c => c.tile && c.tile.Field).length, fieldsBefore);
  });
  assert.deepEqual(declineCtx.errors, []);
});
