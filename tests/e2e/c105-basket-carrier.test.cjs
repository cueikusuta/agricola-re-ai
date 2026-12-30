"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, playOccupation, setupOccupation, start, quietPick,
} = require("./support/verify-batch17.cjs");
const {openHarvestEditor} = require("./support/verify-batch15.cjs");

test("C105: Basket Carrier offers its once-per-harvest 2 food purchase in the Web harvest editor", {
  timeout: 240000,
  todo: "C105 Basket Carrier's once-per-harvest purchase (pay 2 food for 1 wood, 1 reed, 1 grain) has no control in the Web harvest editor; the feeding editor labels list no Basket Carrier option.",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C105",
    {food: 20, wood: 10, clay: 10, reed: 10, stone: 10, grain: 5, vegetable: 3});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C105", "E2E_SETUP_C105"],
    definitions: {E2E_SETUP_C105: setup},
  });
  const {api, errors, page} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C105");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest && v.hand.includes("C105"),
    quietPick, 400);
  view = await playOccupation(ctx, "C105");
  assert.ok(view.public.players[0].played_cards.includes("C105"));

  let guard = 0;
  while (!view.harvest && !view.public.finished && guard++ < 300) {
    assert.equal(view.decision, null, "no decision interrupts the setup");
    const action = quietPick(view);
    assert.ok(action, `no quiet action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  assert.equal(view.harvest?.phase, "feeding", "the harvest reached its feeding phase");

  const editor = await openHarvestEditor(page);
  const labels = await editor.locator("label").allTextContents();
  assert.ok(labels.some(label => label.includes("かご運び") || label.includes("C105")),
    "the harvest editor must offer C105's purchase: " + JSON.stringify(labels));

  let after = await finishHarvest(api, view);
  assert.ok(after.public.players[0].supply.wood >= view.public.players[0].supply.wood + 1);
  assert.deepEqual(errors, []);
});
