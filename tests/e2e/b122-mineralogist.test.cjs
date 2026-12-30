"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, saveReload, setupOccupation, start,
} = require("./support/verify-batch12.cjs");

function quietPick(v) {
  const space = ["fishing", "day_laborer", "grain_seeds", "reed_bank", "meeting_place"]
    .find(id => v.legal.includes(id));
  if (space) return [space, "None"];
  if (v.legal.includes("farmland")) {
    const cell = v.public.players[0].farm.findIndex(cell => cell.tile === "Empty");
    return cell >= 0 ? ["farmland", {Plow: {cell}}] : null;
  }
  return null;
}

test("B122: Mineralogist adds 1 stone on clay accumulation spaces and 1 clay on stone accumulation spaces", {
  timeout: 240000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B122", {food: 24});
  const ctx = await start(t, {
    players: 3,
    cardIds: ["B122", "E2E_SETUP_B122"],
    definitions: {E2E_SETUP_B122: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B122");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quietPick);
  view = await playOccupation(ctx, "B122");
  assert.ok(view.public.players[0].played_cards.includes("B122"));

  for (const space of ["clay_pit", "hollow"]) {
    view = await driveUntil(api, view,
      v => v.legal.includes(space) && v.public.active_player === 0 &&
        v.public.workers_placed[0] === 0 && !v.decision && !v.harvest, quietPick, 500);
    const stoneBefore = view.public.players[0].supply.stone;
    view = await api("/api/play", {space, detail: "None"});
    assert.equal(view.public.players[0].supply.stone, stoneBefore + 1,
      `Mineralogist adds 1 stone on ${space}`);
  }

  view = await driveUntil(api, view,
    v => (v.legal.includes("western_quarry") || v.legal.includes("eastern_quarry")) &&
      v.public.active_player === 0 && v.public.workers_placed[0] === 0 &&
      !v.decision && !v.harvest, quietPick, 800);
  const quarry = ["western_quarry", "eastern_quarry"].find(id => view.legal.includes(id));
  const clayBefore = view.public.players[0].supply.clay;
  view = await api("/api/play", {space: quarry, detail: "None"});
  assert.equal(view.public.players[0].supply.clay, clayBefore + 1,
    `Mineralogist adds 1 clay on ${quarry}`);

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B122"));
  });
  assert.deepEqual(errors, []);
});
