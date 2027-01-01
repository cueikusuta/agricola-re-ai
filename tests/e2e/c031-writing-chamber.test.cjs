"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, playMinor, playOccupation, saveReload, setupOccupation, start,
} = require("./support/verify-batch12.cjs");

function quietPick(v) {
  const space = ["day_laborer", "fishing", "reed_bank", "clay_pit", "grain_seeds"]
    .find(id => v.legal.includes(id));
  return space ? [space, "None"] : null;
}

test("C031: Writing Chamber adds bonus points equal to the negative point total capped at 7", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C031", {food: 20, wood: 3});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C031", "E2E_SETUP_C031"],
    definitions: {E2E_SETUP_C031: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C031");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quietPick, 400);
  view = await playMinor(ctx, "C031");
  assert.ok(view.public.players[0].played_cards.includes("C031"));

  let guard = 0;
  while (!view.public.finished && guard++ < 800) {
    assert.equal(view.decision, null, "no unexpected decision while finishing the game");
    if (view.harvest) { view = await finishHarvest(api, view); continue; }
    const action = quietPick(view);
    assert.ok(action, `no quiet action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1]});
  }
  assert.equal(view.public.finished, true, "the game reached the end");
  const categories = view.standings.scores[0].categories;
  const negative = Object.entries(categories)
    .filter(([name]) => name !== "cards" && name !== "card_bonus")
    .reduce((sum, [, value]) => sum + Math.max(0, -value), 0);
  assert.ok(negative >= 7, "the unchosen farm leaves at least 7 negative points");
  assert.equal(categories.card_bonus, 7,
    "C031 caps the negative-point offset bonus at 7");

  const scores = JSON.parse(JSON.stringify(view.standings.scores[0]));
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.finished, true);
    assert.deepEqual(loaded.standings.scores[0], scores);
  });
  assert.deepEqual(errors, []);
});
