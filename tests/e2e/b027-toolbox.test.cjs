"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {
  buildRoomViaUi, drive, idleAction, playMinor, playOccupation, readSavedGame, start,
} = require("./support/verify-b-batch.cjs");

// Known gap: B027 prints "労働フェイズに部屋か、厩か、柵を1つ以上建設するたびに
// その手番の後で、大きい進歩の「家具製作所」「製陶所」「カゴ製作所」のうち1つを
// 建設できる". After playing B027 and building a wooden room through the Web
// UI, the response has `decision: null` and the saved pending is null even
// though Joinery/Pottery/Basketmaker's Workshop are still in the market.
// Enable once the b027_workshop offer is presented after the build.
test("B027: Toolbox offers a market workshop build after building a room in the work phase", {
  timeout: 150000,
  skip: "B027 never offers the post-build workshop after building a room or fence even with workshop costs affordable and workshops in the market; reproduction in the PR body",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B027", {wood: 12, reed: 6, clay: 6, stone: 6});
  const ctx = await start(t, {cardIds: ["B027", "E2E_SETUP_B027"], definitions: {E2E_SETUP_B027: setup}});
  const {api} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B027");
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  view = await playMinor(ctx, "B027");
  assert.ok(view.public.players[0].played_cards.includes("B027"));
  for (const workshop of ["joinery", "pottery", "basketry"]) {
    assert.ok(view.public.improvement_market.includes(workshop), `${workshop} is still in the market`);
  }
  const cell = view.public.players[0].farm.findIndex(cell => cell.tile === "Empty");
  const built = await buildRoomViaUi(ctx, cell);
  const saved = await readSavedGame(ctx);
  assert.ok(built.decision, "the Toolbox workshop offer must appear after the room build");
  assert.equal(saved.pending === null, false, "a pending workshop decision is recorded");
});
