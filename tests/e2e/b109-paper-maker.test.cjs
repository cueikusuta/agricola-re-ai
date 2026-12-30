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

// Known Web gap: playing another Occupation while B109 is in play creates an
// "after_worker_optional" offer in the engine, but after_worker_optional_offer
// in src/web.rs does not list (B109, optional_food_per_occupation), so the
// play response returns decision null and the offer is silently declined.
test("B109: Paper Maker offers to pay 1 wood for 1 food per occupation when another occupation is played", {
  timeout: 180000,
  todo: "B109 optional offer is not presented by the Web; the second occupation play returns decision null",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B109", {food: 20, wood: 5});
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
  assert.ok(view.public.players[0].played_cards.includes("B117"));
  assert.ok(view.decision, "the B109 optional pay-wood offer must be presented as a decision");
  assert.equal(view.decision.source_card, "B109");
  assert.equal(view.public.players[0].supply.wood, woodBefore + 1,
    "B117 adds 1 wood on play; the B109 payment is still pending");
  const accepted = await ctx.uiPost("/api/decision", () => ctx.page.locator("#choices button").first().click());
  assert.equal(accepted.ok, true, accepted.text);
  assert.equal(accepted.view.public.players[0].supply.wood, woodBefore,
    "1 wood is paid after accepting the B109 offer (B117 +1, B109 -1)");
  assert.ok(accepted.view.public.players[0].supply.food >= foodBefore + 1,
    "B109 gains 1 food per duty-filled occupation after paying the play cost");
  assert.deepEqual(errors, []);
});
