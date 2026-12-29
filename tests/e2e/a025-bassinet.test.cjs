"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {drive, finishHarvestApi, idleAction, playMinor, playOccupation, start} = require("./support/verify-batch2.cjs");

const ACCUMULATING = [
  "forest", "clay_pit", "reed_bank", "fishing", "copse", "grove",
  "hollow", "western_quarry", "eastern_quarry",
];

// Known Web UI gap: after A025 is played, the engine's legal list includes the
// CPU's first non-accumulating space (for example farmland: legal contains it,
// space_occupants has 1 CPU person), but the Web view's `available` list omits
// it and renderActionBoard draws only `available`. The player therefore cannot
// pick the shared space in the real browser even though the server would accept
// it. Enable this test once the shared space is included in the Web action
// board.
test("A025: Bassinet shares the first non-accumulating space used by another player", {
  timeout: 180000,
  skip: "Web action board omits the Bassinet shared space from `available`; reproduction in the PR body",
}, async t => {
  const setup = {
    id: "E2E_SETUP_A025", kind: "occupation", cost: [], points: 0,
    effects: [
      {OnPlayGain: {good: "wood", amount: 4}},
      {OnPlayGain: {good: "clay", amount: 4}},
      {OnPlayGain: {good: "reed", amount: 4}},
      {OnPlayGain: {good: "stone", amount: 4}},
      {OnPlayGain: {good: "food", amount: 8}},
    ],
  };
  const ctx = await start(t, {cardIds: ["A025", "E2E_SETUP_A025"], definitions: {E2E_SETUP_A025: setup}});
  const {api, reload} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A025");
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  view = await playMinor(ctx, "A025");
  assert.ok(view.public.players[0].played_cards.includes("A025"));

  let shared = null;
  for (let step = 0; step < 80 && !shared; step++) {
    if (view.harvest) { view = await finishHarvestApi(api, view); continue; }
    assert.equal(view.decision, null);
    const first = view.public.first_non_accum_space_used;
    const owner = first ? view.public.space_occupant_owner?.[first] : undefined;
    if (first && owner === 1 && view.legal.includes(first) &&
        !view.public.players[0].bassinet_first_occupied_used) {
      shared = first;
      break;
    }
    if (!first) {
      const space = ACCUMULATING.find(id => view.legal.includes(id));
      view = await api("/api/play", {space, detail: "None"});
    } else {
      const action = idleAction(view);
      view = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
    }
  }
  assert.ok(shared);
  assert.equal(view.available.includes(shared), true,
    "the Web action board must include the Bassinet shared space");
  await reload();
  await ctx.openSpace(shared);
});
