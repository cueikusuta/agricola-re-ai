"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, playMinor, playOccupation, saveReload, setupOccupation, start,
} = require("./support/verify-batch12.cjs");

function quietPick(v) {
  const space = ["fishing", "day_laborer", "grain_seeds", "meeting_place"]
    .find(id => v.legal.includes(id));
  return space ? [space, "None"] : null;
}

test("B133: Village Peasant adds vegetables at end scoring equal to the smallest of major, minor and occupation counts", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B133", {food: 30, wood: 8, clay: 4, stone: 4, reed: 4});
  const minor = {id: "E2E_MINOR_B133", kind: "minor_improvement", cost: [], points: 0, effects: []};
  const ctx = await start(t, {
    players: 3,
    cardIds: ["B133", "E2E_SETUP_B133", "E2E_MINOR_B133"],
    definitions: {E2E_SETUP_B133: setup, E2E_MINOR_B133: minor},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B133");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quietPick);
  view = await playOccupation(ctx, "B133");
  assert.ok(view.public.players[0].played_cards.includes("B133"));
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quietPick);
  view = await playMinor(ctx, "E2E_MINOR_B133");
  view = await driveUntil(api, view,
    v => v.legal.includes("major_improvement") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quietPick, 400);
  view = await api("/api/play", {
    space: "major_improvement",
    detail: {BuyWithMode: {improvement: "fireplace2", instant_baking: [], mode: "Auto"}},
  });
  assert.ok(view.public.players[0].improvements.includes("fireplace2"));

  let guard = 0;
  while (!view.public.finished && guard++ < 700) {
    assert.equal(view.decision, null, "no unexpected decision during the full game");
    if (view.harvest) { view = await finishHarvest(api, view); continue; }
    const action = quietPick(view);
    assert.ok(action, `no quiet action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1]});
  }
  assert.equal(view.public.finished, true, "the game reached its end");
  assert.equal(view.public.players[0].supply.vegetable, 0, "no vegetable was grown or gained during play");
  assert.equal(view.standings.scores[0].categories.vegetables, 1,
    "B133 contributes 1 vegetable to the end scoring (min of 1 major, 1 minor, 2 occupations)");

  const scoresBeforeReload = JSON.parse(JSON.stringify(view.standings.scores[0]));
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.finished, true);
    assert.deepEqual(loaded.standings.scores[0], scoresBeforeReload);
    assert.equal(loaded.standings.scores[0].categories.vegetables, 1,
      "B133 still contributes 1 vegetable after save/reload");
  });
  assert.deepEqual(errors, []);
});
