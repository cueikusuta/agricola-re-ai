"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {
  buildRoomViaUi, drive, idleAction, playMinor, playOccupation, readSavedGame, start,
} = require("./support/verify-b-batch.cjs");

function toolboxSetup() {
  return setupOccupation("E2E_SETUP_B027", {wood: 12, reed: 6, clay: 6, stone: 6});
}

async function playToolbox(t) {
  const ctx = await start(t, {cardIds: ["B027", "E2E_SETUP_B027"], definitions: {E2E_SETUP_B027: toolboxSetup()}});
  const {api} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B027");
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  view = await playMinor(ctx, "B027");
  assert.ok(view.public.players[0].played_cards.includes("B027"));
  for (const workshop of ["joinery", "pottery", "basketry"]) {
    assert.ok(view.public.improvement_market.includes(workshop), `${workshop} is still in the market`);
  }
  return {ctx, view};
}

// Known gap: B027 prints "労働フェイズに部屋か、厩か、柵を1つ以上建設するたびに
// その手番の後で、大きい進歩の「家具製作所」「製陶所」「カゴ製作所」のうち1つを
// 建設できる". After playing B027 and building a wooden room through the Web
// UI with all three workshops still in the market and enough resources, the
// response has `decision: null` and the saved pending is null.
test("B027: Toolbox offers a market workshop build after building a room in the work phase", {
  timeout: 150000,
  todo: "B027 never offers the post-build workshop after building a room; reproduction in the PR body",
}, async t => {
  const {ctx, view} = await playToolbox(t);
  const cell = view.public.players[0].farm.findIndex(cell => cell.tile === "Empty");
  const built = await buildRoomViaUi(ctx, cell);
  const saved = await readSavedGame(ctx);
  assert.ok(built.decision, "the Toolbox workshop offer must appear after the room build");
  assert.equal(saved.pending === null, false, "a pending workshop decision is recorded");
});

test("B027: Toolbox offers a market workshop build after building fences in the work phase", {
  timeout: 150000,
  todo: "B027 never offers the post-build workshop after building fences; reproduction in the PR body",
}, async t => {
  const {ctx, view} = await playToolbox(t);
  const {page, api} = ctx;
  const fencedView = await drive(api, view,
    v => v.legal.includes("fencing") && !v.decision, v => idleAction(v), 200);
  await ctx.reload();
  await ctx.openSpace("fencing");
  await page.locator("#pastures").fill("1");
  await page.locator("#fenceAnimals").fill("");
  const built = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(built.ok, true, built.text);
  assert.equal(built.view.public.players[0].fences.length, 4, "four fence edges are built");
  const saved = await readSavedGame(ctx);
  assert.ok(built.view.decision, "the Toolbox workshop offer must appear after the fence build");
  assert.equal(saved.pending === null, false, "a pending workshop decision is recorded");
  void fencedView;
});
