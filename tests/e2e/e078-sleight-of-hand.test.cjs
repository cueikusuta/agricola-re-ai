"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playMinor, playOccupation, richOccupation, saveReload, start,
} = require("./support/verify-batch24.cjs");

const setupIds = ["E2E_SETUP_E078_A", "E2E_SETUP_E078_B", "E2E_SETUP_E078_C"];

// E078 手品 (Sleight of Hand): free minor improvement, prerequisite 3
// occupations. On play, may immediately exchange up to 4 building resources
// for an equal number of other building resources.
test("E078: playing the card offers the up-to-4 building-resource exchange", {
  timeout: 300000,
  todo: "Web に E078 の建築資材交換の決定・フォームがなく、出した直後に交換できない",
}, async t => {
  const definitions = Object.fromEntries(setupIds.map(id => [id, richOccupation(id)]));
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E078", ...setupIds],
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
      !v.decision && !v.harvest && v.hand.includes("E078"),
    idle, 700);
  view = await playMinor(ctx, "E078");
  assert.ok(view.public.players[0].played_cards.includes("E078"));
  assert.ok(view.decision, "an exchange decision is offered right after playing E078");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("E078"));
  });
  assert.deepEqual(errors, []);
});
