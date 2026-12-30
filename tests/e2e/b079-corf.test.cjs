"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playMinor, playOccupation, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch7.cjs");
const {chooseAvoiding} = require("./support/verify-batch10.cjs");

test("B079: Corf gains 1 stone whenever a player takes 3 or more stone from a quarry", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B079", {reed: 2, food: 24});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B079", "E2E_SETUP_B079"],
    definitions: {E2E_SETUP_B079: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B079");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0, safe);
  const before = view.public.players[0];
  view = await playMinor(ctx, "B079");
  assert.ok(view.public.players[0].played_cards.includes("B079"));
  assert.equal(view.public.players[0].supply.reed, before.supply.reed - 1, "1 reed cost");

  const quarry = v => ["western_quarry", "eastern_quarry"].find(space =>
    v.legal.includes(space) && (v.public.accumulations?.[space] ?? 0) >= 3);
  view = await driveUntil(api, view, v => !!quarry(v) && v.public.workers_placed[0] === 0 && !v.decision,
    chooseAvoiding(["western_quarry", "eastern_quarry"]), 500);
  const space = quarry(view);
  const pile = view.public.accumulations[space];
  const stoneBefore = view.public.players[0].supply.stone;
  view = await api("/api/play", {space, detail: "None"});
  assert.equal(view.public.players[0].supply.stone, stoneBefore + pile + 1,
    `taking ${pile} stone from ${space} also gives Corf's 1 stone`);

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B079"));
    assert.equal(loaded.public.players[0].supply.stone, view.public.players[0].supply.stone);
  });
  assert.deepEqual(errors, []);
});
