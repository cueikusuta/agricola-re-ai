"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playMinor, playOccupation, richOccupation, saveReload, start,
} = require("./support/verify-batch24.cjs");

const owner = view => view.public.players[0];
const avoidForest = view => {
  const space = ["day_laborer", "fishing", "clay_pit", "reed_bank", "resource_market", "hollow"]
    .find(id => view.legal.includes(id));
  return space ? [space, "None"] : null;
};

// E066 穀物小屋 (Barn Shed): cost 2 wood, prerequisite 3 occupations.
// Whenever another player uses the Forest accumulation space, the owner gains 1 grain.
test("E066: another player's Forest use pays the owner 1 grain", {
  timeout: 300000,
}, async t => {
  const setupIds = ["E2E_SETUP_E066_A", "E2E_SETUP_E066_B", "E2E_SETUP_E066_C"];
  const definitions = Object.fromEntries(setupIds.map(id => [id, richOccupation(id)]));
  const ctx = await start(t, {
    players: 4,
    cardIds: ["E066", ...setupIds],
    definitions,
  });
  const {api, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes(setupIds[0]),
    idle, 400);
  for (const id of setupIds) {
    view = await driveUntil(api, view,
      v => v.legal.includes("lessons") && v.public.active_player === 0 &&
        !v.decision && !v.harvest && v.hand.includes(id),
      idle, 700);
    view = await playOccupation(ctx, id);
  }
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      !v.decision && !v.harvest && v.hand.includes("E066"),
    idle, 700);
  const beforePlay = owner(view).supply.wood;
  view = await playMinor(ctx, "E066");
  assert.ok(owner(view).played_cards.includes("E066"));
  assert.equal(owner(view).supply.wood, beforePlay - 2, "pays 2 wood");

  let grain = owner(view).supply.grain;
  let observed = false;
  for (let step = 0; step < 120 && !observed; step++) {
    if (view.harvest) {
      view = await api("/api/harvest", {breeding: {births: []}, feeding: {
        priorities: ["stored_food", "joinery", "pottery", "basketry", "vegetables", "grain", "sheep", "boar", "cattle"],
        preserve_pairs_first: false,
        extra_crafting: [],
      }});
      while (view.harvest) {
        view = await api("/api/harvest", {breeding: {births: []}});
      }
      grain = owner(view).supply.grain;
      continue;
    }
    if (view.public.finished) break;
    assert.equal(view.decision, null, `unexpected decision ${JSON.stringify(view.decision)}`);
    const action = avoidForest(view) || idle(view);
    assert.ok(action, `no idle action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: "None"});
    if (owner(view).supply.grain > grain) {
      observed = true;
      assert.equal(owner(view).supply.grain, grain + 1,
        "another player's Forest use adds exactly 1 grain to the Barn Shed owner");
    }
    grain = owner(view).supply.grain;
  }
  assert.ok(observed, "an opponent Forest use observed within the round budget");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("E066"));
  });
  assert.deepEqual(errors, []);
});
