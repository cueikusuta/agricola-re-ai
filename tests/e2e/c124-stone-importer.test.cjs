"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, setupOccupation, start, quietPick,
} = require("./support/verify-batch17.cjs");

const FEED = {
  priorities: ["stored_food", "joinery", "pottery", "basketry", "vegetables", "grain", "sheep", "boar", "cattle"],
  preserve_pairs_first: false,
};

test("C124: Stone Importer offers its breeding-phase stone purchase in the Web", {
  timeout: 240000,
  todo: "C124 Stone Importer's optional breeding-phase purchase (pay 2 food for 2 stone in the first harvest) is not offered by the Web; the breeding view returns decision null and stone does not change.",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C124",
    {food: 20, wood: 10, clay: 10, reed: 10, stone: 10, grain: 5, vegetable: 3});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C124", "E2E_SETUP_C124"],
    definitions: {E2E_SETUP_C124: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C124");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest && v.hand.includes("C124"),
    quietPick, 400);
  view = await playOccupation(ctx, "C124");
  assert.ok(view.public.players[0].played_cards.includes("C124"));

  let guard = 0;
  while (!view.harvest && !view.public.finished && guard++ < 400) {
    assert.equal(view.decision, null, "no decision interrupts the setup");
    const action = quietPick(view);
    assert.ok(action, `no quiet action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  assert.equal(view.harvest?.phase, "feeding", "reached the feeding phase");
  view = await api("/api/harvest", {feeding: FEED});
  assert.equal(view.harvest?.phase, "breeding", "reached the breeding phase");
  assert.equal(view.decision?.source_card, "C124",
    "C124 must offer its breeding-phase stone purchase");
  assert.deepEqual(errors, []);
});
