"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, setupOccupation, start, quietPick,
} = require("./support/verify-batch17.cjs");

test("C110: Home Brewer offers its after-field-phase grain conversion in the Web", {
  timeout: 240000,
  todo: "C110 Home Brewer's optional conversion of 1 grain after the field phase is not offered by the Web; the harvest view goes straight to feeding with no C110 choice or spend_choices entry.",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C110",
    {food: 20, wood: 10, clay: 10, reed: 10, stone: 10, grain: 5, vegetable: 3});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C110", "E2E_SETUP_C110"],
    definitions: {E2E_SETUP_C110: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C110");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest && v.hand.includes("C110"),
    quietPick, 400);
  view = await playOccupation(ctx, "C110");
  assert.ok(view.public.players[0].played_cards.includes("C110"));

  let guard = 0;
  while (!view.harvest && !view.public.finished && guard++ < 300) {
    if (view.decision) break;
    const action = quietPick(view);
    assert.ok(action, `no quiet action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  const offered = view.decision?.source_card === "C110" ||
    (view.feeding_hints?.spend_choices ?? []).some(choice => choice.card_id === "C110");
  assert.ok(offered,
    "the Web must offer C110's 1 grain -> 3 food or 1 point conversion: " +
      JSON.stringify({decision: view.decision, hints: view.feeding_hints}));
  assert.deepEqual(errors, []);
});
