"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playMinor, playOccupation, readSave, richOccupation, saveReload, start,
} = require("./support/verify-batch23.cjs");

// E038 釣竿集め (Rod Collection): minor improvement, free, prerequisite 3
// occupations, 1 printed point. Each time Fishing is used, may place up to 2
// wood on the card; at scoring, 1 point per wood there except the 1st, 4th,
// 7th and 10th.
test("E038: with 3 occupations, Fishing stores 2 wood and the card scores them", {
  timeout: 300000,
}, async t => {
  const ids = ["E038", "E2E_SETUP_E038_A", "E2E_SETUP_E038_B", "E2E_SETUP_E038_C"];
  const definitions = Object.fromEntries(ids.slice(1).map(id => [id, richOccupation(id)]));
  const ctx = await start(t, {players: 2, cardIds: ids, definitions});
  const {api, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes("E2E_SETUP_E038_A"),
    idle, 400);
  for (const id of ids.slice(1)) {
    view = await driveUntil(api, view,
      v => v.legal.includes("lessons") && v.public.active_player === 0 &&
        !v.decision && !v.harvest && v.hand.includes(id),
      idle, 800);
    view = await playOccupation(ctx, id);
  }
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      !v.decision && !v.harvest && v.hand.includes("E038"),
    idle, 800);
  view = await playMinor(ctx, "E038");
  assert.ok(view.public.players[0].played_cards.includes("E038"));
  console.log("DBG E038", JSON.stringify(view.standings.scores[0].categories));
  assert.equal(view.standings.scores[0].categories.cards, 1, "printed 1 point");

  view = await driveUntil(api, view,
    v => v.legal.includes("fishing") && v.public.active_player === 0 &&
      !v.decision && !v.harvest && v.public.workers_placed[0] < v.public.work_quota[0],
    idle, 800);
  view = await api("/api/play", {space: "fishing", detail: "None"});
  const save = await readSave(ctx);
  const stored = save.game.public.card_accumulations?.["0"]?.["E038"]?.wood ?? 0;
  assert.equal(stored, 2, "Fishing places 2 wood on Rod Collection");
  const scoring = view.standings.scores[0].categories.card_bonus;
  assert.equal(scoring, 1, "2 wood on the card score 1 point (the 1st is excluded)");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("E038"));
  });
  assert.deepEqual(errors, []);
});
