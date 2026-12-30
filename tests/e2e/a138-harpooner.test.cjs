"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, safe, setupOccupation, start,
} = require("./support/verify-batch7.cjs");

// Known gap: A138's after-worker optional payment on Fishing
// (`AfterWorkerOptionalPayForFoodPerPersonAndGood`) is not presented by the
// Web. After using Fishing with wood in supply the browser response carries
// `decision: null`, so the owner can never pay 1 wood for 1 reed and 1 food
// per family member. Enable once the optional Web decision is wired.
test("A138: Harpooner offers the optional 1 wood -> 1 reed + 1 food per family member on Fishing", {
  timeout: 180000,
  todo: "A138's optional Fishing payment is not presented in the Web (decision null)",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A138", {food: 30, wood: 5});
  const ctx = await start(t, {
    players: 3,
    cardIds: ["A138", "E2E_SETUP_A138"],
    definitions: {E2E_SETUP_A138: setup},
  });
  const {api} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A138");
  view = await playOccupation(ctx, "A138", "extra_lessons");
  assert.ok(view.public.players[0].played_cards.includes("A138"));
  view = await driveUntil(api, view, v => v.legal.includes("fishing"), safe);
  view = await api("/api/play", {space: "fishing", detail: "None"});
  assert.ok(view.decision, "an optional Fishing payment decision is offered");
});
