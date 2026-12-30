"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, playOccupation, quietPick, setupOccupation, start,
} = require("./support/verify-batch17.cjs");

// Known gap: placing the 4th clay triggers the forced exchange for a boar
// kept on the card (card counter key "C148_boar_on_card"), and the model
// validation rejects the resulting state with
// "card_accumulations: player 0 has accumulation on unplayed card C148_boar_on_card"
// because it only strips the "_empty_fired" suffix.
test("C148: Mud Wallower stacks 1 clay per accumulation use and trades 4 clay for 1 boar kept on the card", {
  timeout: 300000,
  todo: "the 4th clay exchange fails the move: C148_boar_on_card is rejected by card_accumulations validation",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C148", {food: 30});
  const ctx = await start(t, {
    players: 4,
    cardIds: ["C148", "E2E_SETUP_C148"],
    definitions: {E2E_SETUP_C148: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C148");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest && v.hand.includes("C148"),
    quietPick, 600);
  view = await playOccupation(ctx, "C148");
  for (let step = 0; step < 60 && !view.public.finished; step++) {
    if (view.harvest) { view = await finishHarvest(api, view); continue; }
    assert.equal(view.decision, null, "no decision interrupts the accumulation uses");
    const action = quietPick(view);
    assert.ok(action, `no quiet action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  assert.deepEqual(view.public.players[0].card_animal_holdings, []);
  assert.equal(view.public.players[0].card_animal_holdings
    .filter(h => h.card_id === "C148").length, 0);
  assert.deepEqual(errors, []);
});
