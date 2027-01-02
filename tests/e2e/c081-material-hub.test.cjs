"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playMinor, playOccupation, saveReload, setupOccupation, start,
} = require("./support/verify-batch16.cjs");

const AVOID = ["reed_bank", "clay_pit", "eastern_quarry", "western_quarry"];
const QUICK = ["day_laborer", "fishing", "grain_seeds", "forest", "copse", "grove", "hollow", "meeting_place"];

function pickAvoiding(v) {
  const space = QUICK.find(id => v.legal.includes(id));
  return space ? [space, "None"] : null;
}

async function stacks(ctx) {
  const saved = await ctx.api("/api/save", {});
  return JSON.parse(saved.save_text).game.public.card_stacks["0:C081"].counts;
}

test("C081: Material Hub starts with 2 markers per kind and pays 1 marker when any player takes the threshold", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C081", {food: 20, wood: 20, clay: 6, reed: 6, stone: 6});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C081", "E2E_SETUP_C081"],
    definitions: {E2E_SETUP_C081: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C081");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, pickAvoiding, 400);
  view = await playMinor(ctx, "C081");
  assert.ok(view.public.players[0].played_cards.includes("C081"));
  assert.deepEqual(await stacks(ctx), {
    "good:clay": 2, "good:reed": 2, "good:stone": 2, "good:wood": 2,
  }, "C081 places 2 markers of each kind on itself");

  let triggered = false;
  for (let step = 0; step < 400 && !triggered; step++) {
    if (view.harvest) { view = await finishHarvest(api, view); continue; }
    if (view.decision) throw new Error(`unexpected decision ${view.decision.type}`);
    const acc = view.public.accumulations || {};
    const thresholds = {clay_pit: 4, reed_bank: 3, eastern_quarry: 3, western_quarry: 3};
    const target = AVOID.find(id => (acc[id] ?? 0) >= thresholds[id] && view.legal.includes(id));
    if (target) {
      const before = await stacks(ctx);
      const kind = target === "reed_bank" ? "reed" : (target === "clay_pit" ? "clay" : "stone");
      view = await api("/api/play", {space: target, detail: "None"});
      const after = await stacks(ctx);
      assert.equal(after[`good:${kind}`], before[`good:${kind}`] - 1,
        `taking the accumulation on ${target} consumes one ${kind} marker from C081`);
      triggered = true;
      break;
    }
    const action = pickAvoiding(view);
    assert.ok(action, `no quiet action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1]});
  }
  assert.equal(triggered, true, "a threshold-sized accumulation take was reached");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("C081"));
  });
  assert.deepEqual(errors, []);
});
