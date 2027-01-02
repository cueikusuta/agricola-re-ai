"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {openBrowser, client} = require("./optional-choice-helpers.cjs");

// Pool-held: D053 茶屋 is implemented and unit-tested, but the shared CardPool
// excludes it from the Web implemented deal pool (the per-card definition is excluded from the band-A deal pool by exact id (verified_band_a_cards) to keep protected seeded deals stable). Without a
// pool entry the card cannot be obtained in the browser, so the Web test
// stays not_run (pool-held).
test("D053: D053 茶屋 stays out of the Web implemented deal pool for 2/3/4 players", {
  timeout: 120000,
}, async t => {
  const {page} = await openBrowser(t);
  const ui = client(page);
  for (const players of [2, 3, 4]) {
    const view = await ui.api("/api/new", {players, seed: 1, budget: 1, preset: "implemented"});
    const cardIds = view.card_definitions.map(card => card.id);
    assert.ok(!cardIds.includes("D053"),
      "D053 stays held out of the " + players + "-player implemented pool");
  }
});


// Controlled deal of the printed D053 definition; the default pool hold
// above stays intact. All resources and turns come from legal placements.
test("D053: owner skips the second person for one food and still places that person", {
  timeout: 180000,
}, async t => {
  const {BASE, driveUntil, playMinor, readSave, saveReload, start} = require("./support/verify-batch7.cjs");
  const card = "D053";
  const ctx = await start(t, {players: 2, cardIds: [card], definitions: {
    D053: {
      id: card, kind: "minor_improvement", cost: [["wood", 1], ["stone", 1]], points: 2,
      effects: [{Prerequisite: {rule: {minimum_round: 6}}}],
    },
  }});
  const owner = v => v.public.players[0];
  const ready = v => !v.harvest && !v.decision && v.public.active_player === 0;
  const quiet = v => {
    const p = owner(v).supply;
    const wanted = [
      ...(p.wood < 1 ? ["forest"] : []),
      ...(p.stone < 1 ? ["western_quarry", "eastern_quarry"] : []),
      "meeting_place", "day_laborer", "fishing", "forest", "clay_pit", "reed_bank",
      "grain_seeds", "western_quarry", "eastern_quarry",
    ];
    const space = wanted.find(id => v.legal.includes(id));
    return space ? [space, "None"] : null;
  };
  let view = await driveUntil(ctx.api, ctx.view, v => ready(v) && v.public.round >= 6 &&
    v.public.workers_placed[0] === 0 && owner(v).supply.wood >= 1 && owner(v).supply.stone >= 1 &&
    v.legal.includes("meeting_place"), quiet);
  assert.equal(view.public.finished, false, "must reach a legal paid D053 play");
  const beforePlay = owner(view).supply;
  view = await playMinor(ctx, card);
  assert.ok(owner(view).played_cards.includes(card));
  assert.equal(owner(view).supply.wood, beforePlay.wood - 1);
  assert.equal(owner(view).supply.stone, beforePlay.stone - 1);
  const playedRound = view.public.round;
  view = await driveUntil(ctx.api, view, v => ready(v) && v.public.round > playedRound &&
    v.public.workers_placed[0] === 0 && v.public.workers_placed[1] === 0, quiet);
  assert.equal(view.public.finished, false);
  assert.equal(view.free_action_hints?.d053_skip, undefined, "first placement cannot be skipped");
  const round = view.public.round;
  const first = quiet(view);
  assert.ok(first);
  view = await ctx.api("/api/play", {space: first[0], detail: first[1]});
  assert.equal(view.public.round, round);
  assert.equal(view.public.active_player, 0);
  assert.equal(view.public.workers_placed[0], 1);
  const offered = view.free_action_hints?.d053_skip;
  assert.equal(offered?.CardAnytime?.card_id, card, "legal second-person offer is projected");
  const before = view.public;
  const preview = await ctx.api("/api/preview", {kind: "free", action: offered});
  assert.equal(preview.legal, true);
  await ctx.reload();
  await ctx.page.locator("#free").click();
  await ctx.page.locator("#freeKind").selectOption("d053-skip");
  const skipped = await ctx.uiPost("/api/free", () => ctx.page.locator("#confirm").click());
  assert.equal(skipped.ok, true, skipped.text);
  view = skipped.view;
  assert.equal(owner(view).supply.food, before.players[0].supply.food + 1);
  assert.equal(view.public.round, round, "skip does not advance the round");
  assert.equal(view.public.workers_placed[0], 1, "second person was not consumed");
  assert.ok(view.public.workers_placed[1] > before.workers_placed[1], "rival legitimately placed before owner acts again");
  assert.equal(view.public.active_player, 0, "CPU continuation returns the turn");
  assert.equal(view.free_action_hints?.d053_skip, undefined, "once-per-round cap");
  const snapshot = await readSave(ctx);
  const rejected = await ctx.page.request.post(new URL("/api/free", BASE).href, {data: {action: offered}});
  assert.equal(rejected.ok(), false, "repeated skip is illegal");
  assert.deepEqual((await readSave(ctx)).game, snapshot.game, "rejected repeat is atomic");
  await saveReload(ctx, loaded => assert.deepEqual(loaded.public, view.public));
  const afterLoad = await readSave(ctx);
  assert.equal(afterLoad.game.log.integrity_hash, snapshot.game.log.integrity_hash);
  const second = quiet(view);
  assert.ok(second);
  view = await ctx.api("/api/play", {space: second[0], detail: second[1]});
  assert.ok(view.public.round > round || view.harvest || view.public.workers_placed[0] === 2,
    "the skipped person can actually be placed");
  assert.deepEqual(ctx.errors, []);
});
