"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  BASE, driveUntil, loadSaveText, playOccupationWhenReady, readSave, saveReload, start,
} = require("./support/verify-batch7.cjs");

// The actual C154 definition is taken from the supported four-player
// registry. The controlled deal has inert fillers; no farm or pile edits.
test("C154 Twin Researcher: real matching piles, owner accepts or declines in Chromium and replays", {
  timeout: 240000,
}, async t => {
  const ctx = await start(t, {players: 4, cardIds: ["C154"]});
  const {api, page} = ctx;
  const owner = v => v.public.players[0];
  const groups = [
    ["wood", ["forest", "copse", "grove"]],
    ["clay", ["clay_pit", "hollow"]],
    ["food", ["fishing", "traveling_players"]],
    ["stone", ["western_quarry", "eastern_quarry"]],
  ];
  const pile = (v, id) => v.public.accumulations?.[id] ?? 0;
  const pairs = v => groups.flatMap(([good, spaces]) => spaces.flatMap(space => {
    const amount = pile(v, space);
    const sibling = spaces.find(other => other !== space && pile(v, other) === amount);
    return v.legal.includes(space) && amount > 0 && sibling
      ? [{good, space, amount, sibling}] : [];
  }));
  const beforeHarvestLast = v => [4, 7, 9, 11, 13, 14].includes(v.public.round) &&
    v.public.workers_placed.every((n, i) => n + Number(i === 0) >= v.public.work_quota[i]);
  const quiet = v => {
    const avoid = new Set(pairs(v).map(p => p.space));
    const space = ["day_laborer", "meeting_place", "grain_seeds", "vegetable_seeds",
      "reed_bank", "forest", "copse", "grove", "clay_pit", "hollow", "fishing",
      "traveling_players", "western_quarry", "eastern_quarry"].find(id =>
      v.legal.includes(id) && !avoid.has(id));
    return space ? [space, "None"] : null;
  };
  let view = await playOccupationWhenReady(ctx, ctx.view, "C154", quiet);
  assert.ok((view.harvest?.preview ?? view.public).players[0].played_cards.includes("C154"));
  view = await driveUntil(api, view, v => v.public.active_player === 0 &&
    !beforeHarvestLast(v) && owner(v).supply.food >= 1 && pairs(v).length > 0, quiet);
  assert.equal(view.public.finished, false, "reach a real matching accumulation");
  const {good, space, amount, sibling} = pairs(view)[0];
  assert.equal(pile(view, space), amount);
  assert.equal(pile(view, sibling), amount);
  const stock = owner(view).supply, points = owner(view).bonus_points ?? 0;
  const action = {space, detail: "None"};
  const before = await readSave(ctx);
  assert.equal((await api("/api/preview", {kind: "work", ...action})).legal, true);
  assert.deepEqual((await readSave(ctx)).game, before.game);
  await ctx.reload();
  await ctx.openSpace(space);
  const taken = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(taken.ok, true, taken.text);
  view = taken.view;
  const offer = view.decision;
  assert.equal(offer?.type, "after_worker_optional");
  assert.equal(offer.source_card, "C154");
  assert.equal(offer.action, "buy_bonus_point");
  assert.equal(offer.cost_good, "food");
  assert.equal(offer.cost_amount, 1);
  assert.equal(offer.points, 1);
  assert.equal(pile(view, space), 0);
  assert.equal(pile(view, sibling), amount);
  assert.equal(owner(view).supply[good], stock[good] + amount);
  const pauseFood = stock.food + (good === "food" ? amount : 0);
  assert.equal(owner(view).supply.food, pauseFood);
  assert.equal(owner(view).bonus_points ?? 0, points);
  const checkpoint = (await api("/api/save", {})).save_text;
  await saveReload(ctx, loaded => assert.deepEqual(loaded.decision, offer));
  for (const accept of [false, true]) {
    await loadSaveText(ctx, checkpoint);
    assert.match(await page.locator("#notice").textContent(), /食料1を払ってボーナス1点/);
    const result = await ctx.uiPost("/api/decision", () => page.locator(
      accept ? "#afterWorkerOptionalAccept" : "#afterWorkerOptionalDecline"
    ).click());
    assert.equal(result.ok, true, result.text);
    view = result.view;
    assert.equal(owner(view).supply.food, pauseFood - Number(accept));
    if (good !== "food") assert.equal(owner(view).supply[good], stock[good] + amount);
    assert.equal(owner(view).bonus_points ?? 0, points + Number(accept));
    assert.notEqual(view.decision?.source_card, "C154");
    const committed = await readSave(ctx);
    const stale = await page.request.post(new URL("/api/decision", BASE).href,
      {data: {decision_id: offer.decision_id, confirmed: true}});
    assert.equal(stale.ok(), false);
    assert.deepEqual((await readSave(ctx)).game, committed.game);
    await saveReload(ctx, loaded => assert.deepEqual(loaded.public, view.public));
    assert.equal((await readSave(ctx)).game.log.integrity_hash, committed.game.log.integrity_hash);
  }
  assert.deepEqual(ctx.errors, []);
});
