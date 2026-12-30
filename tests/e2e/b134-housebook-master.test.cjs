"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, saveReload, setupOccupation, start,
} = require("./support/verify-batch12.cjs");

function quietPick(v) {
  const space = ["fishing", "day_laborer", "grain_seeds", "meeting_place"]
    .find(id => v.legal.includes(id));
  return space ? [space, "None"] : null;
}

test("B134: Housebook Master pays 3 food and 3 bonus points for the stone renovation in rounds 1-11", {
  timeout: 240000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B134", {food: 24, clay: 4, reed: 4, stone: 4});
  const ctx = await start(t, {
    players: 3,
    cardIds: ["B134", "E2E_SETUP_B134"],
    definitions: {E2E_SETUP_B134: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B134");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quietPick);
  view = await playOccupation(ctx, "B134");
  assert.ok(view.public.players[0].played_cards.includes("B134"));

  const renovate = async () => {
    view = await driveUntil(api, view,
      v => v.legal.includes("house_redevelopment") && v.public.active_player === 0 &&
        v.public.workers_placed[0] === 0 && !v.decision && !v.harvest, quietPick, 600);
    const foodBefore = view.public.players[0].supply.food;
    view = await api("/api/play", {
      space: "house_redevelopment",
      detail: {RenovateDetailed: {
        bonus_improvement: null, instant_baking: [], purchase_mode: "Auto", pastures: [], occupancy: null,
      }},
    });
    return foodBefore;
  };
  await renovate();
  assert.equal(view.public.players[0].house, "clay", "renovated to a clay house");
  const foodBeforeStone = await renovate();
  assert.equal(view.public.players[0].house, "stone", "renovated to a stone house");
  assert.ok(view.public.round <= 11, "the stone renovation happened by round 11");
  assert.equal(view.public.players[0].supply.food, foodBeforeStone + 3,
    "B134 adds 3 food on the stone renovation");
  assert.equal(view.public.players[0].bonus_points, 3, "B134 awards 3 bonus points");
  assert.equal(view.standings.scores[0].categories.bonus_points, 3);
  const foodAfterStone = view.public.players[0].supply.food;

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B134"));
    assert.equal(loaded.public.players[0].house, "stone");
    assert.equal(loaded.public.players[0].supply.food, foodAfterStone, "the food reward survives save/reload");
    assert.equal(loaded.public.players[0].bonus_points, 3, "the bonus points survive save/reload");
  });
  assert.deepEqual(errors, []);
});
