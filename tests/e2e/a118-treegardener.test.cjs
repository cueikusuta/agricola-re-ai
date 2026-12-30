"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {drive, idleAction, playOccupation, start} = require("./support/verify-batch2.cjs");

test("A118: Treegardener offers the optional 1 food -> 1 wood harvest purchase", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A118", {food: 20});
  const ctx = await start(t, {cardIds: ["A118", "E2E_SETUP_A118"], definitions: {E2E_SETUP_A118: setup}});
  const {api} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A118");
  view = await drive(api, view, v => v.legal.includes("lessons") && !v.decision, v => idleAction(v));
  view = await playOccupation(ctx, "A118");
  for (let guard = 0; guard < 120 && !view.harvest; guard++) {
    assert.equal(view.decision, null, `unexpected decision ${view.decision?.type}`);
    const action = idleAction(view);
    assert.ok(action, `no legal idle action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  assert.ok(view.harvest, "a harvest reaches the feeding phase");
  await ctx.reload();
  const previewWood = view.harvest.preview.players[0].supply.wood;
  assert.equal(previewWood, view.public.players[0].supply.wood + 1,
    "the field phase's fixed 1 wood is counted separately");
  assert.equal(view.feeding_hints?.a118_wood_buys, 2,
    "A118 offers up to 2 optional wood purchases when food allows");
  await ctx.page.getByRole("button", {name: "収穫の詳細を指定"}).click();
  await ctx.page.locator("#a118WoodBuys").selectOption("2");
  const [response] = await Promise.all([
    ctx.page.waitForResponse(r =>
      new URL(r.url()).pathname === "/api/harvest" && r.request().method() === "POST"),
    ctx.page.locator("#confirm").click(),
  ]);
  const text = await response.text();
  assert.equal(response.ok(), true, `/api/harvest: ${text.slice(0, 400)}`);
  const fed = JSON.parse(text);
  assert.equal(fed.harvest?.phase, "breeding", "feeding advances to the breeding plan");
  assert.equal(fed.harvest.preview.players[0].supply.wood, previewWood + 2,
    "selecting the 2-purchase option adds exactly 2 wood to the preview");
  const finished = await api("/api/harvest", {breeding: {births: []}});
  assert.equal(finished.public.players[0].supply.wood,
    fed.harvest.preview.players[0].supply.wood,
    "the finalised harvest keeps the purchased wood");
});
