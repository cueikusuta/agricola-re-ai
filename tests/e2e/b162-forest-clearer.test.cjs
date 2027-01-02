"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveQuiet, playOccupation, saveReload, setupOccupation, start,
} = require("./support/verify-batch14.cjs");

const WOOD_SPACES = ["grove", "copse", "forest"];
const pile = (view, space) => view.public.accumulations?.[space] ?? 0;

test("B162: Forest Clearer adds 1 wood and 1/0/1 food when exactly 2/3/4 wood is taken", {
  timeout: 360000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B162", {food: 20});
  const ctx = await start(t, {
    players: 4,
    cardIds: ["B162", "E2E_SETUP_B162"],
    definitions: {E2E_SETUP_B162: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B162");
  view = await driveQuiet(ctx, view,
    v => v.public.round >= 2 && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && v.legal.includes("lessons") &&
      !v.decision && !v.harvest);
  view = await playOccupation(ctx, "B162");
  assert.ok(view.public.players[0].played_cards.includes("B162"));

  view = await driveQuiet(ctx, view,
    v => v.public.active_player === 0 && !v.decision && !v.harvest &&
      v.public.workers_placed[0] < v.public.work_quota[0] &&
      WOOD_SPACES.some(space => v.legal.includes(space) && [2, 3, 4].includes(pile(v, space))),
    600);
  const space = WOOD_SPACES.find(id =>
    view.legal.includes(id) && [2, 3, 4].includes(pile(view, id)));
  const taken = pile(view, space);
  const before = view.public.players[0].supply;
  view = await api("/api/play", {space, detail: "None"});
  const after = view.public.players[0].supply;
  assert.equal(after.wood, before.wood + taken + 1,
    `taking exactly ${taken} wood grants 1 additional wood`);
  assert.equal(after.food, before.food + (taken === 2 || taken === 4 ? 1 : 0),
    `taking exactly ${taken} wood grants the printed food bonus`);
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B162"));
    assert.equal(loaded.public.players[0].supply.wood, after.wood);
    assert.equal(loaded.public.players[0].supply.food, after.food);
  });
  assert.deepEqual(errors, []);
});
