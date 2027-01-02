"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveQuiet, openHand, playOccupation, setupOccupation, start,
} = require("./support/verify-batch25.cjs");
const {BASE} = require("./support/verify-batch2.cjs");

const owner = v => v.public.players[0];
const field = (p, cell) => p.farm[cell].tile?.Field;

async function rejectPlay(ctx, payload) {
  const url = p => new URL(p, BASE).href;
  const read = async () => (await ctx.page.request.get(url("/api/state"))).json();
  const before = await read();
  const result = await ctx.page.request.post(url("/api/play"), {data: payload});
  assert.equal(result.ok(), false, "illegal E091 Meeting Place purchase must reject");
  assert.deepEqual(await read(), before);
}

// E091 畑作り (Plow Builder): Joinery may be built as a minor improvement;
// during harvest when Joinery is used, may pay 1 food to plow 1 field.
test("E091: canonical Web minor purchase of Joinery at normal cost offers the 1-food plow", {
  timeout: 360000,
}, async t => {
  const setup = "E2E_SETUP_E091_NORMAL";
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E091", setup],
    definitions: {[setup]: setupOccupation(setup, {food: 30, wood: 3, stone: 2})},
  });
  const {api, errors} = ctx;
  let view = await openHand(ctx, setup, "E091");
  view = await playOccupation(ctx, "E091");
  assert.ok(owner(view).played_cards.includes("E091"));

  view = await driveQuiet(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      v.public.workers_placed[0] < v.public.work_quota[0]);
  const beforeBuy = owner(view).supply;
  assert.ok(beforeBuy.wood >= 3 && beforeBuy.stone >= 2,
    "E091 owner can fund Joinery and still have wood for harvest use");
  await ctx.reload();
  await ctx.openSpace("meeting_place");
  assert.equal(await ctx.page.locator("#buyKind").count(), 1,
    "the Web Meeting Place form offers the major-via-minor purchase");
  await ctx.page.locator("#buyKind").selectOption("major");
  const majors = await ctx.page.locator("#d131Major option").evaluateAll(xs => xs.map(x => x.value));
  assert.ok(majors.includes("joinery"), "E091 permits Joinery from the minor action");
  for (const unrelated of ["well", "pottery", "basketry", "clay_oven", "stone_oven", "hearth4"]) {
    assert.ok(!majors.includes(unrelated), `E091 must not widen the scope to ${unrelated}`);
  }
  await ctx.page.locator("#d131Major").selectOption("joinery");
  assert.equal(await ctx.page.locator("#d131Tender").inputValue(), "0",
    "Joinery keeps its normal 2 wood + 2 stone cost");
  const bought = await ctx.uiPost("/api/play", () => ctx.page.locator("#confirm").click());
  assert.equal(bought.ok, true, bought.text);
  view = bought.view;
  assert.ok(owner(view).improvements.includes("joinery"));
  assert.equal(owner(view).supply.wood, beforeBuy.wood - 2, "Joinery paid its normal 2 wood");
  assert.equal(owner(view).supply.stone, beforeBuy.stone - 2, "Joinery paid its normal 2 stone");

  view = await driveQuiet(api, view, v => v.harvest?.phase === "feeding");
  await ctx.reload();
  await ctx.page.getByRole("button", {name: "収穫の詳細を指定", exact: true}).click();
  const sites = await ctx.page.evaluate(() => state.feeding_hints?.e091_plow_sites ?? null);
  assert.ok(Array.isArray(sites) && sites.length >= 1,
    "the Web feeding form exposes legal E091 plow sites");
  assert.equal(await ctx.page.locator("#e091Plow").count(), 1,
    "the Web feeding form renders the E091 plow selector");
  assert.equal(await ctx.page.locator("#e091Plow").inputValue(), "", "decline is the default");
  await ctx.page.locator("#craft_joinery").check();
  await ctx.page.locator("#e091Plow").selectOption(String(sites[0]));
  const [sent, result] = await Promise.all([
    ctx.page.waitForRequest(r => r.method() === "POST" && new URL(r.url()).pathname === "/api/harvest"),
    ctx.uiPost("/api/harvest", () => ctx.page.locator("#confirm").click()),
  ]);
  assert.equal(result.ok, true, result.text);
  assert.equal(sent.postDataJSON().feeding.e091_plow, sites[0]);
  assert.deepEqual(sent.postDataJSON().feeding.extra_crafting, ["joinery"]);
  assert.equal(!!field(result.view.harvest.preview.players[0], sites[0]), true,
    "the chosen field appears in the confirmed feeding preview");
  assert.deepEqual(errors, []);
});

test("E091: Joinery is not offered or accepted via a minor action without the owner or with insufficient resources", {
  timeout: 360000,
}, async t => {
  const rich = "E2E_SETUP_E091_NO_OWNER";
  const noOwner = await start(t, {
    players: 2,
    cardIds: ["E091", rich],
    definitions: {[rich]: setupOccupation(rich, {food: 30, wood: 10, stone: 10})},
  });
  let view = await noOwner.api("/api/play", {
    space: "lessons", detail: {PlayOccupation: {card_id: rich}},
  });
  view = await driveQuiet(noOwner.api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      v.public.workers_placed[0] < v.public.work_quota[0]);
  await noOwner.reload();
  await noOwner.openSpace("meeting_place");
  assert.equal(await noOwner.page.locator("#buyKind").count(), 0,
    "without E091 the Meeting Place form offers no major-via-minor option");
  await rejectPlay(noOwner, {
    space: "meeting_place", detail: {Buy: {improvement: "joinery", instant_bake: 0}},
  });
  assert.deepEqual(noOwner.errors, []);

  const poor = "E2E_SETUP_E091_POOR";
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E091", poor],
    definitions: {[poor]: setupOccupation(poor, {food: 30, wood: 1, stone: 1})},
  });
  view = await openHand(ctx, poor, "E091");
  view = await playOccupation(ctx, "E091");
  view = await driveQuiet(ctx.api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      v.public.workers_placed[0] < v.public.work_quota[0]);
  assert.ok(owner(view).supply.wood < 2 || owner(view).supply.stone < 2);
  await ctx.reload();
  await ctx.openSpace("meeting_place");
  assert.equal(await ctx.page.locator("#buyKind").count(), 0,
    "E091 with insufficient wood/stone offers no major-via-minor option");
  await rejectPlay(ctx, {
    space: "meeting_place", detail: {Buy: {improvement: "joinery", instant_bake: 0}},
  });
  assert.deepEqual(ctx.errors, []);
});
