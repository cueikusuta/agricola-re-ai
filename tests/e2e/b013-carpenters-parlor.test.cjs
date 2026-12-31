"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {
  buildRoomViaUi, drive, idleAction, playMinor, playOccupation, roomCount, saveReload, start,
} = require("./support/verify-b-batch.cjs");

test("B013: Carpenter's Parlor makes wooden rooms cost 2 wood and 2 reed", {
  timeout: 150000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B013", {wood: 4, stone: 2, reed: 2});
  const ctx = await start(t, {cardIds: ["B013", "E2E_SETUP_B013"], definitions: {E2E_SETUP_B013: setup}});
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B013");
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  view = await playMinor(ctx, "B013");
  const afterPlay = view.public.players[0];
  assert.equal(afterPlay.supply.wood, 3, "1 wood printed cost");
  assert.equal(afterPlay.supply.stone, 1, "1 stone printed cost");
  assert.ok(afterPlay.played_cards.includes("B013"));

  const cell = afterPlay.farm.findIndex(cell => cell.tile === "Empty");
  const built = await buildRoomViaUi(ctx, cell);
  const afterBuild = built.public.players[0];
  assert.equal(roomCount(afterBuild), roomCount(afterPlay) + 1, "one wooden room is built");
  assert.equal(afterBuild.supply.wood, 1, "the room costs only 2 wood instead of 5");
  assert.equal(afterBuild.supply.reed, 0, "the room still costs 2 reed");
  await saveReload(ctx, loaded => {
    assert.equal(roomCount(loaded.public.players[0]), 3);
    assert.equal(loaded.public.players[0].supply.wood, 1);
  });
  assert.deepEqual(errors, []);
});
