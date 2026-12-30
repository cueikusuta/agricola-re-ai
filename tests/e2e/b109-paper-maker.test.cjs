"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, setupOccupation, start,
} = require("./support/verify-batch12.cjs");

function quietPick(v) {
  const space = ["fishing", "day_laborer", "grain_seeds", "reed_bank"].find(id => v.legal.includes(id));
  return space ? [space, "None"] : null;
}

test("B109: Paper Maker offers to pay 1 wood for 1 food per occupation when another occupation is played", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B109", {food: 20, wood: 1});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B109", "E2E_SETUP_B109", "B117"],
    definitions: {E2E_SETUP_B109: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B109");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && v.public.round >= 2 && !v.decision && !v.harvest, quietPick);
  view = await playOccupation(ctx, "B109");
  assert.ok(view.public.players[0].played_cards.includes("B109"));
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quietPick);
  const woodBefore = view.public.players[0].supply.wood;
  const foodBefore = view.public.players[0].supply.food;
  view = await playOccupation(ctx, "B117");
  assert.ok(view.decision, "the B109 optional pay-wood offer must be presented before the occupation is played");
  assert.equal(view.decision.source_card, "B109");
  assert.equal(view.decision.food_gain, 2, "B109 counts E2E_SETUP_B109 and B109 before B117 is played");
  assert.ok(!view.public.players[0].played_cards.includes("B117"),
    "B117 must wait until the B109 pre-play choice is answered");
  assert.equal(view.public.players[0].supply.wood, woodBefore,
    "the B109 wood payment is confirmed only by the answer");
  const accepted = await ctx.uiPost("/api/decision", () => ctx.page.locator("#afterWorkerOptionalAccept").click());
  assert.equal(accepted.ok, true, accepted.text);
  assert.ok(accepted.view.public.players[0].played_cards.includes("B117"),
    "the occupation is played after the B109 choice");
  assert.equal(accepted.view.public.players[0].supply.wood, woodBefore,
    "B109 pays 1 wood before B117 adds 1 wood on play");
  assert.equal(accepted.view.public.players[0].supply.food, foodBefore + 1,
    "Lessons costs 1 food, while B109 gains 2 food for the two occupations already in play");
  assert.deepEqual(errors, []);
});
