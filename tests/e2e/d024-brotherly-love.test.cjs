"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {openBrowser, client} = require("./optional-choice-helpers.cjs");

// Pool-held: D024 兄弟愛 is implemented and unit-tested, but the shared CardPool
// excludes it from the Web implemented deal pool (the per-card definition is excluded from the band-A deal pool by exact id (verified_band_a_cards) to keep protected seeded deals stable). Without a
// pool entry the card cannot be obtained in the browser, so the Web test
// stays not_run (pool-held).
test("D024: D024 兄弟愛 stays out of the Web implemented deal pool for 2/3/4 players", {
  timeout: 120000,
}, async t => {
  const {page} = await openBrowser(t);
  const ui = client(page);
  for (const players of [2, 3, 4]) {
    const view = await ui.api("/api/new", {players, seed: 1, budget: 1, preset: "implemented"});
    const cardIds = view.card_definitions.map(card => card.id);
    assert.ok(!cardIds.includes("D024"),
      "D024 stays held out of the " + players + "-player implemented pool");
  }
});


test("D024: declare the third and fourth persons in Web and use the same space twice", {
  timeout: 240000,
}, async t => {
  const {BASE, driveUntil, playMinor, playOccupationWhenReady, readSave, saveReload, start, setupOccupation}
    = require("./support/verify-batch7.cjs");
  const card = "D024", setup = "E2E_SETUP_D024";
  // Explicitly controlled, test-only deal. The setup occupation provides
  // building resources by an actual occupation play, not a state mutation.
  const ctx = await start(t, {players: 2, cardIds: [card, setup], definitions: {
    D024: {id: card, kind: "minor_improvement", cost: [["food", 1]], points: 0, effects: []},
    [setup]: setupOccupation(setup, {wood: 10, reed: 4, food: 30}),
  }});
  const owner = v => v.public.players[0];
  const rooms = v => owner(v).farm.filter(c => c.tile === "Room").length;
  const ready = v => !v.harvest && !v.decision && !v.public.finished && v.public.active_player === 0;
  const quiet = v => {
    const s = ["meeting_place", "forest", "clay_pit", "reed_bank", "fishing",
      "western_quarry", "eastern_quarry", "day_laborer", "grain_seeds"].find(id => v.legal.includes(id));
    return s ? [s, "None"] : null;
  };
  let view = await playOccupationWhenReady(ctx, ctx.view, setup, quiet);
  view = await driveUntil(ctx.api, view, v => ready(v) && v.legal.includes("meeting_place"), quiet);
  const beforePlayFood = owner(view).supply.food;
  // Meeting Place awards the actual food pile, which can be empty in 2p.
  const meetingFood = view.public.accumulations?.meeting_place ?? 0;
  view = await playMinor(ctx, card);
  assert.ok(owner(view).played_cards.includes(card));
  assert.equal(owner(view).supply.food, beforePlayFood + meetingFood - 1,
    "actual Meeting Place food minus printed D024 cost");
  assert.equal(view.free_action_hints?.d024_simultaneous, undefined, "two-person owner cannot declare");

  // Build two additional real rooms using the independently offered farm
  // cells. Each ordinary wooden room pays wood5 and reed2.
  while (rooms(view) < 4) {
    view = await driveUntil(ctx.api, view, v => ready(v) && v.legal.includes("farm_expansion") &&
      (v.detail_hints?.farm_expansion?.room_cells ?? []).length > 0 &&
      owner(v).supply.wood >= 5 && owner(v).supply.reed >= 2 &&
      v.public.workers_placed[0] === 0, quiet);
    assert.ok(ready(view), "reach legal room construction");
    const cell = view.detail_hints.farm_expansion.room_cells[0];
    const n = rooms(view), supply = owner(view).supply;
    view = await ctx.api("/api/play", {space: "farm_expansion", detail: {Build: {rooms: [cell], stables: []}}});
    assert.equal(rooms(view), n + 1);
    assert.equal(owner(view).supply.wood, supply.wood - 5);
    assert.equal(owner(view).supply.reed, supply.reed - 2);
  }
  while (owner(view).family < 4) {
    view = await driveUntil(ctx.api, view, v => ready(v) && v.legal.includes("family_growth_with_room") &&
      v.public.workers_placed[0] === 0, quiet);
    assert.ok(ready(view), "reach actual with-room family growth");
    const before = owner(view).family;
    view = await ctx.api("/api/play", {space: "family_growth_with_room", detail: "None"});
    assert.equal(owner(view).family, before + 1);
    assert.equal(rooms(view), 4);
  }
  // Use a non-harvest round with four ordinary workers. Reserve a plain
  // non-accumulating space for the same-space witness if possible.
  const repeatable = v => ["day_laborer", "grain_seeds"].find(id => v.legal.includes(id));
  const notHarvest = r => ![4, 7, 9, 11, 13, 14].includes(r);
  view = await driveUntil(ctx.api, view, v => ready(v) && owner(v).family === 4 &&
    v.public.workers_placed[0] === 2 && v.public.work_quota[0] === 4 &&
    notHarvest(v.public.round) && !!repeatable(v), quiet);
  assert.ok(ready(view), "reach a real third-person offer");
  const round = view.public.round, before = view.public;
  const offered = view.free_action_hints?.d024_simultaneous;
  assert.equal(offered?.CardAnytime?.card_id, card);
  assert.equal((await ctx.api("/api/preview", {kind: "free", action: offered})).legal, true);
  await ctx.reload();
  await ctx.page.locator("#free").click();
  const declared = await ctx.uiPost("/api/free", () => ctx.page.locator("#d024Declare").click());
  assert.equal(declared.ok, true, declared.text);
  view = declared.view;
  assert.equal(view.public.active_player, 0);
  assert.deepEqual(view.public.workers_placed, before.workers_placed);
  assert.deepEqual(owner(view).supply, before.players[0].supply);
  const declaredSave = await readSave(ctx);
  const rejected = await ctx.page.request.post(new URL("/api/free", BASE).href, {data: {action: offered}});
  assert.equal(rejected.ok(), false);
  assert.deepEqual((await readSave(ctx)).game, declaredSave.game, "no second declaration");
  await saveReload(ctx, loaded => assert.deepEqual(loaded.public, view.public));

  const space = repeatable(view);
  assert.ok(space);
  const good = space === "day_laborer" ? "food" : "grain";
  const gain = good === "food" ? 2 : 1;
  const stock = owner(view).supply[good], otherPlaced = view.public.workers_placed[1];
  const place = async () => {
    await ctx.reload();
    await ctx.openSpace(space);
    const result = await ctx.uiPost("/api/play", () => ctx.page.locator("#confirm").click());
    assert.equal(result.ok, true, result.text);
    return result.view;
  };
  view = await place();
  assert.equal(view.public.round, round);
  assert.equal(view.public.active_player, 0, "no rival turn between the pair");
  assert.equal(view.public.workers_placed[0], 3);
  assert.equal(view.public.workers_placed[1], otherPlaced);
  assert.equal(owner(view).supply[good], stock + gain);
  assert.ok(view.legal.includes(space), "occupied first space is reopened for the fourth person");
  const mid = await readSave(ctx);
  await saveReload(ctx, loaded => assert.deepEqual(loaded.public, view.public));
  assert.equal((await readSave(ctx)).game.log.integrity_hash, mid.game.log.integrity_hash);
  view = await place();
  assert.equal(owner(view).supply[good], stock + 2 * gain, "both actual placements earn the printed reward");
  assert.ok(view.public.round > round || view.public.workers_placed[0] === 4);
  assert.equal(view.free_action_hints?.d024_simultaneous, undefined);
  await saveReload(ctx, loaded => assert.deepEqual(loaded.public, view.public));
  assert.deepEqual(ctx.errors, []);
});
