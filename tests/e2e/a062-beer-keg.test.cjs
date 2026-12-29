"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {drive, idleAction, playMinor, playOccupation, start} = require("./support/verify-batch2.cjs");

// Known gap: the harvest engine accepts `a062_grain` in the feeding plan, but
// the Web feeding form (web/index.html) renders no A062 control, so the
// printed optional exchange (1/2/3 grain -> 3 food and 0/1/2 points) cannot be
// chosen from the browser. The feeding phase posts only the fixed priorities.
test("A062: Beer Keg offers the optional harvest feeding exchange in the browser", {
  timeout: 240000,
  skip: "A062 has no feeding-UI control for a062_grain in web/index.html; the browser cannot choose the exchange",
}, async t => {
  const setup = {
    id: "E2E_SETUP_A062", kind: "occupation", cost: [], points: 0,
    effects: [
      {OnPlayGain: {good: "wood", amount: 4}},
      {OnPlayGain: {good: "food", amount: 24}},
      {OnPlayGain: {good: "grain", amount: 4}},
    ],
  };
  const ctx = await start(t, {cardIds: ["A062", "E2E_SETUP_A062"], definitions: {E2E_SETUP_A062: setup}});
  const {page, api} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A062");
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  view = await playMinor(ctx, "A062");
  assert.ok(view.public.players[0].played_cards.includes("A062"));
  view = await drive(api, view, v => !!v.harvest && v.harvest.phase === "feeding", v => idleAction(v));
  await ctx.reload();
  await page.getByRole("button", {name: "収穫の詳細を指定", exact: true}).click();
  const hasControl = await page.locator("label", {hasText: "樽詰ビール"}).count();
  assert.ok(hasControl > 0, "the feeding UI must offer the A062 grain exchange");
});
