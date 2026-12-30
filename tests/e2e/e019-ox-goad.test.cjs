"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, idle, playMinor, playOccupation, richSetup, start,
} = require("./support/verify-batch22.cjs");

const owner = view => view.public.players[0];
const plainOccupation = id => ({id, kind: "occupation", cost: [], points: 0, effects: []});

// E019 牛突き棒 (Ox Goad): after using Cattle Market the owner may pay
// 2 food to plow 1 field.
test("E019: Cattle Market offers the optional 2 food for 1 plowed field", {
  timeout: 400000,
  todo: "E019 の任意プラウ決定（PlowFields source_card=E019）が Web に提示されず、食料2を払って畑1を耕す処理が自動適用される",
}, async t => {
  const ctx = await start(t, {
    players: 4,
    cardIds: ["E019", "E2E_SETUP_E019", "E2E_OCC_E019"],
    definitions: {
      E2E_SETUP_E019: richSetup("E2E_SETUP_E019", {food: 25}),
      E2E_OCC_E019: plainOccupation("E2E_OCC_E019"),
    },
  });
  const {api, errors} = ctx;
  const ready = v => v.legal.includes("lessons") && v.public.active_player === 0 &&
    v.public.workers_placed[0] === 0 && !v.decision && !v.harvest;
  let view = await driveUntil(api, ctx.view, v => ready(v) && v.hand.includes("E2E_SETUP_E019"), idle, 400);
  view = await playOccupation(ctx, "E2E_SETUP_E019");
  view = await driveUntil(api, view, v => ready(v) && v.hand.includes("E2E_OCC_E019"), idle, 600);
  view = await playOccupation(ctx, "E2E_OCC_E019");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      v.hand.includes("E019") && !v.decision && !v.harvest,
    idle, 600);
  view = await playMinor(ctx, "E019");
  assert.ok(owner(view).played_cards.includes("E019"));

  view = await driveUntil(api, view,
    v => v.legal.includes("cattle_market") && v.public.active_player === 0 &&
      !v.decision && !v.harvest &&
      (v.public.animal_accumulations?.cattle_market ?? 0) >= 1,
    idle, 800);
  const pile = view.public.animal_accumulations.cattle_market;
  const foodBefore = owner(view).supply.food;
  view = await api("/api/play", {
    space: "cattle_market",
    detail: {Animals: {
      animal: "cattle", to_pastures: [], to_stables: [], pet: false,
      cook: 0, discard: pile, to_cards: [],
    }},
  });
  assert.equal(view.decision?.source_card, "E019",
    "the optional E019 plow offer is presented instead of being applied automatically");
  assert.equal(owner(view).supply.food, foodBefore, "no food is charged before accepting");
  assert.deepEqual(errors, []);
  assert.ok(owner(view).played_cards.includes("E019"));
  assert.ok(!view.public.finished);
  void finishHarvest;
});
