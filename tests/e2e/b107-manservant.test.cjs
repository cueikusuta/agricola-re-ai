"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, playOccupation, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch11.cjs");

const RENOVATE = {
  RenovateDetailed: {
    bonus_improvement: null, instant_baking: [], purchase_mode: "Auto", pastures: [], occupancy: null,
  },
};

test("B107: Manservant gains 3 food at every round start while living in a stone house", {
  timeout: 360000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B107", {clay: 4, reed: 4, stone: 3, food: 24});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B107", "E013", "E2E_SETUP_B107"],
    definitions: {E2E_SETUP_B107: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B107");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, safe);
  view = await playOccupation(ctx, "B107");
  assert.ok(view.public.players[0].played_cards.includes("B107"));

  let e013Played = false;
  for (let step = 0; step < 500; step++) {
    if (view.decision) throw new Error(`unexpected decision ${view.decision.type}`);
    if (view.public.finished) throw new Error("game finished before the stone house was built");
    const owner = view.public.players[0];
    if (owner.house === "stone") break;
    if (view.harvest) {
      view = await finishHarvest(api, view);
      continue;
    }
    const legal = view.legal;
    const hints = view.free_action_hints || {};
    if (owner.house === "clay" && e013Played && hints.e013_renovation) {
      view = await api("/api/free", {action: hints.e013_renovation});
      continue;
    }
    if (owner.house === "clay" && !e013Played && owner.supply.stone >= 1 &&
        legal.includes("meeting_place")) {
      view = await api("/api/play", {space: "meeting_place", detail: {PlayMinor: {card_id: "E013"}}});
      e013Played = true;
      continue;
    }
    if (owner.house === "wood" && owner.supply.clay >= 2 && owner.supply.reed >= 1 &&
        legal.includes("house_redevelopment")) {
      view = await api("/api/play", {space: "house_redevelopment", detail: RENOVATE});
      continue;
    }
    const wanted = owner.house === "wood"
      ? (owner.supply.clay < 2 ? "clay_pit" : owner.supply.reed < 1 ? "reed_bank" : null)
      : (!e013Played && owner.supply.stone < 1 ? ["western_quarry", "eastern_quarry"].find(id => legal.includes(id)) : null);
    const fallback = wanted && legal.includes(wanted) ? wanted
      : ["forest", "clay_pit", "reed_bank", "hollow", "copse", "grove"].find(id => legal.includes(id));
    assert.ok(fallback, `no action at round ${view.public.round}`);
    view = await api("/api/play", {space: fallback, detail: "None"});
  }
  assert.equal(view.public.players[0].house, "stone", "the house was rebuilt in stone");

  let delta = null;
  let startRound = view.public.round;
  if (view.harvest) {
    view = await finishHarvest(api, view);
    startRound = view.public.round;
  }
  for (let step = 0; step < 60 && view.public.round === startRound; step++) {
    assert.equal(view.decision, null, `unexpected decision ${view.decision?.type}`);
    if (view.harvest) {
      const before = view.public.players[0].supply.food;
      const family = view.public.players[0].family;
      view = await finishHarvest(api, view);
      if (view.public.round === startRound + 1) {
        delta = view.public.players[0].supply.food - (before - family * 2);
      }
      continue;
    }
    const before = view.public.players[0].supply.food;
    const action = safe(view);
    assert.ok(action, `no legal action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
    if (view.public.round === startRound + 1) {
      delta = view.public.players[0].supply.food - before;
    }
  }
  assert.equal(delta, 3, "Manservant adds 3 food at the stone-house round start");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B107"));
    assert.equal(loaded.public.players[0].house, "stone");
  });
  assert.deepEqual(errors, []);
});
