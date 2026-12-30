"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {drive, finishHarvestApi, idleAction, playMinor, playOccupation, start} = require("./support/verify-batch2.cjs");

const ACCUMULATING = [
  "forest", "clay_pit", "reed_bank", "fishing", "copse", "grove",
  "hollow", "western_quarry", "eastern_quarry",
];
const SIMPLE_SHARED = [
  "day_laborer", "grain_seeds", "lessons", "meeting_place",
  "resource_market", "clay_pit", "reed_bank", "hollow", "forest",
  "copse", "grove",
];

test("A025: Bassinet shares the first non-accumulating space used by another player", {
  timeout: 180000,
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
    if (first && owner !== undefined && owner !== 0 && view.legal.includes(first) &&
        SIMPLE_SHARED.includes(first) &&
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
  const ownerBefore = view.public.space_occupant_owner[shared];
  const roundBefore = view.public.round;
  await reload();
  await ctx.openSpace(shared);
  const settled = await ctx.uiPost("/api/play", () => ctx.page.locator("#confirm").click());
  assert.equal(settled.ok, true, settled.text);
  assert.equal(settled.view.decision, null);
  const finished = settled.view.harvest ? await finishHarvestApi(api, settled.view) : settled.view;
  if (finished.public.round === roundBefore) {
    assert.equal(finished.public.players[0].bassinet_first_occupied_used, true,
      "the Bassinet share is consumed through the Web board");
  }
  const saved = await api("/api/save", {});
  const game = JSON.parse(saved.save_text).game;
  const workActions = game.log.events
    .filter(event => event.kind === "work" && event.player === 0)
    .map(event => event.payload?.Work?.action);
  assert.equal(workActions.at(-1)?.space, shared,
    "the saved action history records the human worker entering the shared space");
  const shareEntries = workActions.filter(action => action?.space === shared).length;
  assert.ok(shareEntries >= 1, "the shared-space entry is an actual committed work action");
  assert.ok(ownerBefore !== undefined && ownerBefore !== 0);
  assert.ok(roundBefore >= 1);
});
