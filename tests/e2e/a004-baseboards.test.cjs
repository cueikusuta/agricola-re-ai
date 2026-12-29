"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {advanceUntil, prepare, playOccupation, setupOccupation} = require("./support/verify.cjs");

async function playA004(t, option) {
  const setup = setupOccupation("E2E_SETUP_A004", {food: 5, grain: 2});
  const ctx = await prepare(t, ["A004", setup], ["A004", "E2E_SETUP_A004"]);
  const {page, errors, api, reload} = ctx;
  await reload();
  let view = await playOccupation(api, page, ctx, "E2E_SETUP_A004");
  view = await advanceUntil(api, view, v => v.legal.includes("meeting_place") && !v.decision);
  await reload();
  const before = view.public.players[0];
  await ctx.openSpace("meeting_place");
  await page.locator("#minor").selectOption("A004");
  const payment = page.locator("#coopPayment");
  await payment.waitFor({state: "visible"});
  assert.deepEqual(await payment.locator("option").allTextContents(),
    ["資材を選ぶ", "食料2", "小麦1"]);
  await payment.selectOption(String(option));
  const [request, response] = await Promise.all([
    page.waitForRequest(r =>
      new URL(r.url()).pathname === "/api/play" && r.method() === "POST"),
    page.waitForResponse(r =>
      new URL(r.url()).pathname === "/api/play" && r.request().method() === "POST"),
    page.locator("#confirm").click(),
  ]);
  const text = await response.text();
  assert.equal(response.ok(), true, text);
  await page.waitForFunction(() => !busy);
  assert.deepEqual(request.postDataJSON().detail,
    {PlayMinorChoice: {card_id: "A004", option}});
  const after = JSON.parse(text).public.players[0];
  const rooms = after.farm.filter(cell => cell.tile === "Room" || (cell.tile && cell.tile.Room)).length;
  const extra = rooms > after.family ? 1 : 0;
  if (option === 0) {
    assert.equal(after.supply.food, before.supply.food - 2, "2 food alternative cost");
    assert.equal(after.supply.grain, before.supply.grain, "grain untouched");
  } else {
    assert.equal(after.supply.food, before.supply.food, "food untouched");
    assert.equal(after.supply.grain, before.supply.grain - 1, "1 grain alternative cost");
  }
  assert.equal(after.supply.wood, before.supply.wood + rooms + extra,
    "wood equals rooms plus the over-room bonus");
  assert.equal(after.played_cards.includes("A004"), false, "A004 passes to the left neighbour");
  assert.deepEqual(errors, []);
}

test("A004: pay 2 food and gain wood per room", {
  timeout: 120000,
}, async t => {
  await playA004(t, 0);
});

test("A004: pay 1 grain and gain wood per room", {
  timeout: 120000,
}, async t => {
  await playA004(t, 1);
});
