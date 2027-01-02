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
// The todo marker was recorded by the batch24 Web survey (PR #4537) when the
// exchange decision had no Web wiring; the wiring landed via PR #4593
// (offer + answer + UI form), and the main-line web-e2e run 52946081872
// (job 163924732067) already passed this test body. The marker is removed so
// a regression now fails CI instead of being annotated as todo.
test("E078: playing the card offers the up-to-4 building-resource exchange", {
  timeout: 300000,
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
