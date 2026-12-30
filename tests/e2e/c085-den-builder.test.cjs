"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, saveReload, setupOccupation, start, quietPick,
} = require("./support/verify-batch16.cjs");

test("C085: Den Builder offers 1 grain + 2 food for a one-person room on play in a clay house", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C085", {food: 20, wood: 10, clay: 10, reed: 6, grain: 3});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C085", "E2E_SETUP_C085"],
    definitions: {E2E_SETUP_C085: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C085");
  view = await driveUntil(api, view,
    v => v.legal.includes("house_redevelopment") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quietPick, 400);
  view = await api("/api/play", {
    space: "house_redevelopment",
    detail: {RenovateDetailed: {bonus_improvement: null, instant_baking: [], purchase_mode: "Auto", pastures: [], occupancy: null}},
  });
  assert.equal(view.public.players[0].house, "clay", "the house was renovated to clay");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest && v.hand.includes("C085"),
    quietPick, 400);
  const suppliesBefore = JSON.parse(JSON.stringify(view.public.players[0].supply));
  view = await playOccupation(ctx, "C085");
  assert.equal(view.decision?.type, "c085_housing",
    "C085 must ask whether to pay 1 grain + 2 food for a one-person room");
  assert.equal(view.decision.source_card, "C085");

  const resolved = await api("/api/decision", {
    decision_id: view.decision.decision_id, option: 0,
  });
  assert.equal(resolved.decision, null);
  const owner = resolved.public.players[0];
  assert.ok(owner.played_cards.includes("C085"), "accepting the housing payment plays C085");
  assert.equal(owner.supply.grain, suppliesBefore.grain - 1, "C085 spends 1 grain");
  assert.equal(owner.supply.food, suppliesBefore.food - 3,
    "C085 spends 2 food plus the 1-food Lessons fee");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("C085"));
    assert.ok((loaded.public.players[0].card_housing_latches ?? []).includes("C085"),
      "C085 keeps its one-person housing after reload");
  });
  assert.deepEqual(errors, []);
});
