"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playMinor, playOccupation, readSave, richOccupation, saveReload, start,
} = require("./support/verify-batch23.cjs");

// E001 簡易納屋 (Pole Barns): minor improvement, cost 2 wood, prerequisite 15
// fences built. Immediately build up to 3 stables for free; the card is not
// kept in front but goes to the left neighbor's hand.
test("E001: 15 fences allow 3 free stables and the card passes to the left neighbor", {
  timeout: 300000,
  todo: "E001の定義にPostPlayPassLeftがなく、プレイ後に左隣の手札へ移動せず自分の前に残る",
}, async t => {
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E001", "E2E_SETUP_E001"],
    definitions: {E2E_SETUP_E001: richOccupation("E2E_SETUP_E001", [], {wood: 30})},
  });
  const {api, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes("E2E_SETUP_E001"),
    idle, 400);
  view = await playOccupation(ctx, "E2E_SETUP_E001");
  view = await driveUntil(api, view,
    v => v.legal.includes("fencing") && v.public.active_player === 0 &&
      !v.decision && !v.harvest && v.public.workers_placed[0] < v.public.work_quota[0],
    idle, 600);
  view = await api("/api/play", {space: "fencing", detail: {Fence: {pastures: [[1, 2], [3], [6, 7], [8]]}}});
  assert.equal(view.public.players[0].fences.length, 15, "the 15-fence prerequisite is met");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      !v.decision && !v.harvest && v.hand.includes("E001"),
    idle, 800);
  const before = view.public.players[0];
  const stablesBefore = before.farm.filter(cell => cell.stable).length;
  view = await playMinor(ctx, "E001");
  const after = view.public.players[0];
  assert.equal(after.farm.filter(cell => cell.stable).length, stablesBefore + 3,
    "three stables are built for free");
  assert.equal(after.supply.wood, before.supply.wood - 2, "only the printed cost of 2 wood is paid");
  assert.equal(after.played_cards.includes("E001"), false, "the card does not stay in front");
  const save = await readSave(ctx);
  assert.equal(save.game.cards.hands[1].filter(id => id === "E001").length, 1,
    "the left neighbor's hand receives E001");
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].played_cards.includes("E001"), false);
  });
  assert.deepEqual(errors, []);
});
