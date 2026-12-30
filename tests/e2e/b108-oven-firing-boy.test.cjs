"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, safe, setupOccupation, start,
} = require("./support/verify-batch11.cjs");

// Known Web gap: B108's optional bake action after a wood cumulative space is
// resolved with the headless default instead of being offered as a choice.
// With a Fireplace and 4 grain, using Forest immediately converts all 4 grain
// into 8 food (grain 4 -> 0, food +8) and the browser shows `decision: null`
// with no bake confirm/decline controls.
test("B108: Oven Firing Boy offers the extra bake action after a wood space in the browser", {
  timeout: 180000,
  todo: "the optional bake is auto-applied with all grain baked (decision null)",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B108", {food: 20, grain: 4, clay: 4});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B108", "E2E_SETUP_B108"],
    definitions: {E2E_SETUP_B108: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B108");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, safe);
  view = await playOccupation(ctx, "B108");
  assert.ok(view.public.players[0].played_cards.includes("B108"));

  view = await driveUntil(api, view,
    v => v.legal.includes("major_improvement") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, safe);
  view = await api("/api/play", {
    space: "major_improvement",
    detail: {Buy: {improvement: "fireplace2", instant_bake: 0}},
  });
  assert.ok(view.public.players[0].improvements.includes("fireplace2"));

  view = await driveUntil(api, view,
    v => ["forest", "copse", "grove"].some(id => v.legal.includes(id)) &&
      v.public.workers_placed[0] === 0 && v.public.active_player === 0 &&
      !v.decision && !v.harvest, safe);
  const target = ["forest", "copse", "grove"].find(id => view.legal.includes(id));
  const before = {...view.public.players[0].supply};
  view = await api("/api/play", {space: target, detail: "None"});
  assert.ok(view.decision, "the browser must offer the optional B108 bake action");
  if (view.decision) {
    assert.equal(view.public.players[0].supply.grain, before.grain,
      "no bake happens before the owner confirms");
  }
  assert.deepEqual(errors, []);
});
