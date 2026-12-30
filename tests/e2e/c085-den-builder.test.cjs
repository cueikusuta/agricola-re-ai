"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, setupOccupation, start, quietPick,
} = require("./support/verify-batch16.cjs");

test("C085: Den Builder offers 1 grain + 2 food for a one-person room on play in a clay house", {
  timeout: 300000,
  todo: "C085's optional one-person room is not presented by the Web; playing it in a clay house with grain and food returns decision null",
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
  view = await playOccupation(ctx, "C085");
  assert.ok(view.public.players[0].played_cards.includes("C085"));
  assert.ok(view.decision, "C085 must ask whether to pay 1 grain + 2 food for a one-person room");
  assert.deepEqual(errors, []);
});
