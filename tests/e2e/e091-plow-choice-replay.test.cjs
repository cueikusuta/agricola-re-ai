"use strict";
const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveQuiet, openHand, playOccupation, richOccupation, setupOccupation, start,
} = require("./support/verify-batch25.cjs");
const {FEED} = require("./support/verify-batch7.cjs");
const {BASE, loadSaveText} = require("./support/verify-batch2.cjs");

const SETUP = "E2E_SETUP_E091_REAL";
const owner = v => v.public.players[0];
const field = (p, cell) => p.farm[cell].tile?.Field;
async function clickPost(ctx, endpoint, click) {
  const [sent, result] = await Promise.all([
    ctx.page.waitForRequest(r => r.method() === "POST" && new URL(r.url()).pathname === endpoint),
    ctx.uiPost(endpoint, click),
  ]);
  assert.equal(result.ok, true, result.text);
  return {view: result.view, payload: sent.postDataJSON()};
}
async function reject(ctx, payload) {
  const url = p => new URL(p, BASE).href;
  const read = async () => (await ctx.page.request.get(url("/api/state"))).json();
  const before = await read();
  const result = await ctx.page.request.post(url("/api/harvest"), {data: payload});
  assert.equal(result.ok(), false, "invalid E091 plow must reject");
  assert.deepEqual(await read(), before);
}

for (const accept of [true, false]) {
  test("E091: actual Joinery minor purchase then " + (accept ? "chosen non-first field" : "decline") +
    ", feeding and save replay", {timeout: 360000}, async t => {
    const ctx = await start(t, {
      players: 2, cardIds: ["E091", SETUP],
      definitions: {[SETUP]: richOccupation(SETUP, [], {food: 30})},
    });
    let v = await openHand(ctx, SETUP, "E091");
    v = await playOccupation(ctx, "E091");
    assert.ok(owner(v).played_cards.includes("E091"));
    v = await driveQuiet(ctx.api, v, x => x.legal.includes("meeting_place") &&
      x.public.active_player === 0 && x.public.workers_placed[0] < x.public.work_quota[0]);
    const beforeBuy = owner(v).supply;
    v = await ctx.api("/api/play", {space: "meeting_place", detail: {
      Buy: {improvement: "joinery", instant_bake: 0},
    }});
    assert.ok(owner(v).improvements.includes("joinery"));
    assert.equal(owner(v).supply.wood, beforeBuy.wood - 2);
    assert.equal(owner(v).supply.stone, beforeBuy.stone - 2);
    v = await driveQuiet(ctx.api, v, x => x.harvest?.phase === "feeding");
    const before = owner(v);
    const sites = v.feeding_hints.e091_plow_sites;
    assert.ok(sites.length >= 2);
    const site = sites[sites.length - 1];
    assert.notEqual(site, sites[0]);
    assert.equal(before.farm[site].tile, "Empty");
    const owed = v.feeding_hints.owed_food;
    assert.ok(before.supply.food >= owed + 1 && before.supply.wood >= 1);
    const rd = v.public.round;
    // Merely owning Joinery is not enough; it must actually be used.
    await reject(ctx, {feeding: {...FEED, e091_plow: site}});
    await reject(ctx, {feeding: {...FEED, extra_crafting: ["joinery"], e091_plow: 99}});
    const room = before.farm.findIndex(c => c.tile === "Room");
    if (room >= 0) await reject(ctx, {feeding: {...FEED, extra_crafting: ["joinery"], e091_plow: room}});
    await ctx.reload();
    await ctx.page.getByRole("button", {name: "収穫の詳細を指定", exact: true}).click();
    await ctx.page.locator("#craft_joinery").check();
    assert.equal(await ctx.page.locator("#e091Plow").inputValue(), "");
    if (accept) await ctx.page.locator("#e091Plow").selectOption(String(site));
    const post = await clickPost(ctx, "/api/harvest", () => ctx.page.locator("#confirm").click());
    assert.equal(post.payload.feeding.e091_plow, accept ? site : undefined);
    assert.ok(post.payload.feeding.extra_crafting.includes("joinery"));
    v = post.view;
    assert.equal(v.harvest.phase, "breeding");
    const preview = v.harvest.preview.players[0];
    assert.equal(!!field(preview, site), accept);
    assert.equal(preview.farm[sites[0]].tile, "Empty");
    assert.equal(preview.supply.wood, before.supply.wood - 1);
    assert.equal(preview.supply.food, before.supply.food - owed + 2 - Number(accept));
    await ctx.reload();
    await ctx.page.getByRole("button", {name: "収穫の詳細を指定", exact: true}).click();
    v = (await clickPost(ctx, "/api/harvest", () => ctx.page.locator("#confirm").click())).view;
    assert.equal(v.public.round, rd + 1);
    assert.equal(!!field(owner(v), site), accept);
    assert.equal(owner(v).farm[sites[0]].tile, "Empty");
    assert.equal(owner(v).supply.wood, preview.supply.wood);
    assert.equal(owner(v).supply.food, preview.supply.food);
    const saved = (await ctx.api("/api/save", {})).save_text;
    assert.deepEqual((await loadSaveText(ctx, saved)).public, v.public);
    assert.equal((await ctx.api("/api/save", {})).save_text, saved);
    assert.deepEqual(ctx.errors, []);
  });
}

test("E091: food shortage and double Joinery use reject the plow", {timeout: 360000}, async t => {
  const poor = "E2E_SETUP_E091_LOW_FOOD";
  const ctx = await start(t, {
    players: 2, cardIds: ["E091", poor],
    definitions: {[poor]: setupOccupation(poor, {wood: 10, stone: 10})},
  });
  // Keep the setup to food-free spaces so the exact food shortage is controlled.
  const foodFree = x => {
    const space = ["clay_pit", "reed_bank", "resource_market", "western_quarry",
      "eastern_quarry", "hollow", "copse", "grove", "forest"]
      .find(id => x.legal.includes(id));
    if (!space) {
      throw new Error(`no food-free quiet space at round ${x.public.round}: ${x.legal.join(",")}`);
    }
    return [space, "None"];
  };
  let v = await openHand(ctx, poor, "E091");
  v = await playOccupation(ctx, "E091");
  v = await driveQuiet(ctx.api, v, x => x.legal.includes("meeting_place") &&
    x.public.active_player === 0 && x.public.workers_placed[0] < x.public.work_quota[0], foodFree);
  v = await ctx.api("/api/play", {space: "meeting_place", detail: {
    Buy: {improvement: "joinery", instant_bake: 0},
  }});
  assert.ok(owner(v).improvements.includes("joinery"));
  v = await driveQuiet(ctx.api, v, x => x.harvest?.phase === "feeding", foodFree);
  const before = owner(v);
  const sites = v.feeding_hints.e091_plow_sites;
  assert.ok(sites.length >= 1);
  const owed = v.feeding_hints.owed_food;
  assert.ok(before.supply.food <= 2, "no food gains during the food-free setup");
  assert.equal(owed, 4, "two adults owe four food");
  // Joinery's 2 food from 1 wood exactly covers the deficit, leaving 0 food
  // for the printed 1 food plow payment.
  await reject(ctx, {feeding: {...FEED, extra_crafting: ["joinery"], e091_plow: sites[0]}});
  // Joinery may not process twice in the same harvest, so a priority use plus
  // extra_crafting cannot unlock a second E091 plow.
  const joineryFirst = ["joinery", ...FEED.priorities.filter(s => s !== "joinery")];
  await reject(ctx, {feeding: {
    ...FEED, priorities: joineryFirst, extra_crafting: ["joinery"], e091_plow: sites[0],
  }});
  assert.deepEqual(ctx.errors, []);
});
