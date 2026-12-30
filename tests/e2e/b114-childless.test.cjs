"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, playOccupation, saveReload, setupOccupation, start,
} = require("./support/verify-batch12.cjs");

function quietPick(v) {
  const space = ["fishing", "day_laborer", "grain_seeds"].find(id => v.legal.includes(id));
  return space ? [space, "None"] : null;
}

// Known gap: B114's printed effect grants 1 food plus a choice of 1 grain or
// 1 vegetable at round start with 3+ rooms and exactly 2 family. Only the
// food half is implemented; no grain/vegetable choice is offered (decision is
// null) and the engine never grants the second good.
test("B114: Childless offers the 1 grain or 1 vegetable choice at round start with 3 rooms and 2 family", {
  timeout: 180000,
  todo: "B114 grants only 1 food at round start; the grain or vegetable choice is never presented (decision null)",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B114", {food: 20, wood: 12, reed: 4});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B114", "E2E_SETUP_B114"],
    definitions: {E2E_SETUP_B114: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B114");
  view = await driveUntil(api, view,
    v => v.public.active_player === 0 && v.public.workers_placed[0] === 0 &&
      !v.decision && !v.harvest && v.legal.includes("farm_expansion") &&
      (v.detail_hints?.farm_expansion?.room_cells ?? []).length > 0, quietPick);
  view = await api("/api/play", {
    space: "farm_expansion",
    detail: {Build: {rooms: [view.detail_hints.farm_expansion.room_cells[0]], stables: []}},
  });
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && !v.harvest, quietPick);
  view = await playOccupation(ctx, "B114");
  assert.ok(view.public.players[0].played_cards.includes("B114"));
  assert.equal(view.public.players[0].family, 2, "family is exactly 2");
  assert.equal(view.public.players[0].farm.filter(cell => cell.tile === "Room").length, 3, "3 rooms");

  const round = view.public.round;
  while (view.public.round === round) {
    if (view.decision) break;
    if (view.harvest) { view = await finishHarvest(api, view); continue; }
    const action = quietPick(view);
    assert.ok(action, `no quiet action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1]});
  }
  assert.ok(view.decision, "the grain or vegetable choice must be offered at round start");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B114"));
  });
  assert.deepEqual(errors, []);
});
