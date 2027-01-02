"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, playOccupation, quietExcept, saveReload, setupOccupation, start,
} = require("./support/verify-batch13.cjs");

test("B143: Clay Warden gains 2 clay when another player uses Hollow in a 3-player game", {
  timeout: 420000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B143", {food: 20});
  const ctx = await start(t, {
    players: 3,
    cardIds: ["B143", "E2E_SETUP_B143"],
    definitions: {E2E_SETUP_B143: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B143");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quietExcept(["hollow", "clay_pit"]));
  view = await playOccupation(ctx, "B143");
  assert.ok(view.public.players[0].played_cards.includes("B143"));

  const choose = view => {
    const space = ["fishing", "day_laborer", "grain_seeds", "meeting_place", "reed_bank"]
      .find(id => view.legal.includes(id));
    return space ? [space, "None"] : null;
  };
  let triggered = 0;
  let guard = 0;
  while (!view.public.finished && guard++ < 700 && triggered === 0) {
    if (view.harvest) { view = await finishHarvest(api, view); continue; }
    if (view.decision) throw new Error(`unexpected decision ${view.decision.type}`);
    const action = choose(view);
    assert.ok(action, `no quiet action at round ${view.public.round}`);
    const marker = view.last_actions[0];
    const clayBefore = view.public.players[0].supply.clay;
    view = await api("/api/play", {space: action[0], detail: "None"});
    const fresh = [];
    for (const entry of view.last_actions) {
      if (marker && JSON.stringify(entry) === JSON.stringify(marker)) break;
      fresh.push(entry);
    }
    const hollowUses = fresh.filter(entry =>
      entry.kind === "work" && entry.player !== 0 && entry.space === "hollow");
    if (hollowUses.length > 0) {
      assert.equal(view.public.players[0].supply.clay, clayBefore + hollowUses.length * 2,
        "B143 gives 1 clay plus the 3-player extra clay on every opponent Hollow use");
      triggered += hollowUses.length;
    }
  }
  assert.ok(triggered >= 1, "an opponent used Hollow while the owner had B143");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B143"));
  });
  assert.deepEqual(errors, []);
});
