"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {drive, finishHarvestApi, idleAction, playMinor, playOccupation, start} = require("./support/verify-batch2.cjs");

// A062 樽詰ビール: the printed optional feeding exchange (1/2/3 grain -> 3 food
// and 0/1/2 points) is offered as a control in the Web feeding form and posted
// as `a062_grain`.
async function openFeedingOffer(t) {
  const setup = {
    id: "E2E_SETUP_A062", kind: "occupation", cost: [], points: 0,
    effects: [
      {OnPlayGain: {good: "wood", amount: 4}},
      {OnPlayGain: {good: "food", amount: 24}},
      {OnPlayGain: {good: "grain", amount: 4}},
    ],
  };
  const ctx = await start(t, {cardIds: ["A062", "E2E_SETUP_A062"], definitions: {E2E_SETUP_A062: setup}});
  const {api} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A062");
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  view = await playMinor(ctx, "A062");
  assert.ok(view.public.players[0].played_cards.includes("A062"));
  for (let step = 0; step < 120; step++) {
    if (view.harvest) {
      if (view.harvest.phase === "feeding") break;
      view = await finishHarvestApi(api, view);
      continue;
    }
    if (view.decision) throw new Error(`unexpected decision ${view.decision.type} before feeding`);
    if (view.public.finished) throw new Error("game finished before the feeding phase");
    const action = idleAction(view);
    assert.ok(action, `no idle action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  assert.equal(view.harvest?.phase, "feeding", "the harvest feeding phase is reached");
  assert.ok(view.public.players[0].supply.grain >= 2, "two grain are available for the exchange");
  await ctx.reload();
  return {ctx, view};
}

async function submitFeeding(ctx, grain) {
  await ctx.page.getByRole("button", {name: "収穫の詳細を指定", exact: true}).click();
  const control = ctx.page.locator("#a062Grain");
  assert.equal(await control.count(), 1, "the feeding UI must offer the A062 grain exchange");
  assert.ok(await ctx.page.locator("label", {hasText: "樽詰ビール"}).count() > 0);
  await control.selectOption(String(grain));
  const response = await ctx.uiPost("/api/harvest", () => ctx.page.locator("#confirm").click());
  assert.equal(response.ok, true, response.text);
  return response.view;
}

function afterFeeding(view) {
  return view.harvest ? view.harvest.preview.players[0] : view.public.players[0];
}

test("A062: Beer Keg exchanges 2 grain for 3 food and 1 point in the feeding UI", {
  timeout: 240000,
}, async t => {
  const {ctx, view} = await openFeedingOffer(t);
  const before = view.harvest.preview.players[0];
  const submitted = await submitFeeding(ctx, 2);
  const projected = afterFeeding(submitted);
  assert.equal(projected.supply.grain, before.supply.grain - 2, "2 grain are exchanged");
  assert.equal(projected.supply.food, before.supply.food + 3 - 4,
    "3 food are gained and the 4-food feeding cost is paid");
  assert.equal(projected.bonus_points ?? 0, (before.bonus_points ?? 0) + 1,
    "the 2-grain exchange grants 1 bonus point");
  const finished = await finishHarvestApi(ctx.api, submitted);
  assert.equal(finished.public.round, 5);
  assert.equal(finished.public.players[0].supply.grain, projected.supply.grain);
  assert.equal(finished.public.players[0].supply.food, projected.supply.food);
  assert.equal(finished.public.players[0].bonus_points ?? 0, projected.bonus_points ?? 0);
  assert.deepEqual(ctx.errors, []);
});

test("A062: declining the Beer Keg exchange leaves grain and points unchanged", {
  timeout: 240000,
}, async t => {
  const {ctx, view} = await openFeedingOffer(t);
  const before = view.harvest.preview.players[0];
  const submitted = await submitFeeding(ctx, 0);
  const projected = afterFeeding(submitted);
  assert.equal(projected.supply.grain, before.supply.grain, "declining keeps every grain");
  assert.equal(projected.supply.food, before.supply.food - 4,
    "only the 4-food feeding cost is paid");
  assert.equal(projected.bonus_points ?? 0, before.bonus_points ?? 0, "declining gives no point");
  assert.deepEqual(ctx.errors, []);
});
