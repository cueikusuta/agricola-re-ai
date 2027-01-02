"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, saveReload, setupOccupation, start,
} = require("./support/verify-batch17.cjs");

const NON_ACCUMULATION_SPACES = [
  "meeting_place", "day_laborer", "farmland", "lessons", "major_improvement",
];

function avoidAccumulation(view) {
  const space = NON_ACCUMULATION_SPACES.find(id => view.legal.includes(id));
  if (space === "farmland") {
    const cell = view.detail_hints?.farmland?.plow_cells?.[0];
    return cell === undefined ? null : [space, {Plow: {cell}}];
  }
  return space && space !== "lessons" && space !== "major_improvement" ? [space, "None"] : null;
}

test("C163: Material Deliveryman grants wood/clay/reed/stone by the count taken from an accumulation space", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C163", {food: 30});
  const ctx = await start(t, {
    players: 4,
    cardIds: ["C163", "E2E_SETUP_C163"],
    definitions: {E2E_SETUP_C163: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C163");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest && v.hand.includes("C163"),
    v => {
      const space = ["meeting_place", "day_laborer", "farmland"].find(id => v.legal.includes(id));
      if (space === "farmland") {
        const cell = v.detail_hints?.farmland?.plow_cells?.[0];
        return cell === undefined ? null : [space, {Plow: {cell}}];
      }
      return space ? [space, "None"] : null;
    }, 600);
  view = await playOccupation(ctx, "C163");
  assert.ok(view.public.players[0].played_cards.includes("C163"));

  view = await driveUntil(api, view,
    v => Object.entries(v.public.accumulations).some(([space, count]) => count >= 5 && v.legal.includes(space)) &&
      !v.decision && !v.harvest,
    v => {
      const space = avoidAccumulation(v);
      if (space) return space;
      const pick = ["clay_pit", "reed_bank", "fishing", "copse", "grove", "hollow"]
        .find(id => v.legal.includes(id) && (v.public.accumulations?.[id] ?? 0) < 5);
      return pick ? [pick, "None"] : null;
    }, 900);
  const [space, count] = Object.entries(view.public.accumulations)
    .filter(([id, amount]) => amount >= 5 && view.legal.includes(id))
    .sort((a, b) => b[1] - a[1])[0] ?? [];
  assert.ok(space, "an accumulation space holding 5+ goods is offered");
  const tier = {5: "wood", 6: "clay", 7: "reed"}[count] ?? "stone";
  const before = view.public.players[0].supply[tier];
  view = await api("/api/play", {space, detail: "None"});
  assert.equal(view.public.players[0].supply[tier] - before, 1,
    `taking ${count} goods from ${space} grants 1 ${tier}`);

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("C163"));
    assert.equal(loaded.public.players[0].supply[tier], view.public.players[0].supply[tier]);
  });
  assert.deepEqual(errors, []);
});
