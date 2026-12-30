"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  BASE, driveUntil, idle, playMinor, playOccupation, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch7.cjs");

test("B038: Future Building Site scores 3 points and locks the unused spaces next to the house first", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B038", {stone: 4, clay: 4, reed: 2});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B038", "E2E_SETUP_B038"],
    definitions: {E2E_SETUP_B038: setup},
  });
  const {api, errors, page} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B038");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0 && v.public.round <= 4, safe);
  view = await playMinor(ctx, "B038");
  assert.ok(view.public.players[0].played_cards.includes("B038"));
  assert.equal(view.standings.scores[0].categories.cards, 3, "printed 3 points");

  view = await driveUntil(api, view,
    v => v.legal.includes("farmland") && v.public.workers_placed[0] === 0, safe);
  // Cell 1 touches the room at cell 0 and stays locked while other spaces are unused.
  const locked = await page.request.post(new URL("/api/play", BASE).href, {
    data: {space: "farmland", detail: {Plow: {cell: 1}}},
  });
  assert.equal(locked.ok(), false, "the locked adjacent space is rejected");
  assert.match(await locked.text(), /locks this space/);

  view = await api("/api/play", {space: "farmland", detail: {Plow: {cell: 2}}});
  assert.equal(typeof view.public.players[0].farm[2].tile, "object", "a non-adjacent space can still be plowed");

  view = await driveUntil(api, view, v => v.legal.includes("farmland") && v.public.workers_placed[0] === 0, safe);
  view = await api("/api/play", {space: "farmland", detail: {Plow: {cell: 3}}});

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B038"));
    assert.equal(loaded.standings.scores[0].categories.cards, 3);
    assert.equal(typeof loaded.public.players[0].farm[2].tile, "object");
  });
  assert.deepEqual(errors, []);
});
