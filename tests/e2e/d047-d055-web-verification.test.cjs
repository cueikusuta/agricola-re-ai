"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {BASE, driveUntil, finishHarvest, playMinor, playOccupation, saveReload, setupOccupation, start} =
  require("./support/verify-batch7.cjs");

const owner = v => v.public.players[0];
const ready = (v, space) => v.public.active_player === 0 && v.public.workers_placed[0] === 0 &&
  v.legal.includes(space) && !v.harvest && !v.decision;
const quietSpaces = ["reed_bank", "clay_pit", "grain_seeds", "western_quarry", "eastern_quarry", "forest"];
const quiet = v => {
  const space = quietSpaces.find(s => v.legal.includes(s));
  return space ? [space, "None"] : null;
};

async function replay(ctx, view) {
  const before = JSON.parse((await ctx.api("/api/save", {})).save_text);
  assert.ok(before.game.log.integrity_hash);
  const restored = await saveReload(ctx, v => assert.deepEqual(v.public, view.public));
  const after = JSON.parse((await ctx.api("/api/save", {})).save_text);
  assert.equal(after.game.log.integrity_hash, before.game.log.integrity_hash);
  return restored;
}

function markers(view, expected) {
  const records = Object.entries(owner(view).round_space_deliveries ?? {})
    .flatMap(([round, entries]) => entries.filter(x => x.card_id === "D047")
      .map(x => ({round: Number(round), payload: x.payload})))
    .sort((a, b) => a.round - b.round);
  assert.deepEqual(records, expected.map(round => ({round, payload: {good: {good: "food", amount: 2}}})));
  assert.equal(view.public.players.slice(1).some(p => Object.values(p.round_space_deliveries ?? {})
    .flat().some(x => x.card_id === "D047")), false);
}

async function nextRound(ctx, view) {
  const round = view.public.round;
  const before = owner(view).supply.food;
  let feed = 0;
  for (let i = 0; i < 30 && view.public.round === round; i++) {
    assert.equal(view.decision, null);
    if (view.harvest) {
      const player = view.harvest.preview.players[0];
      assert.equal(player.supply.food, before, "no unrelated food effect before harvest");
      feed = player.family * 2;
      assert.ok(before >= feed, "food covers ordinary feeding");
      view = await finishHarvest(ctx.api, view);
    } else {
      const a = quiet(view);
      assert.ok(a);
      view = await ctx.api("/api/play", {space: a[0], detail: a[1]});
    }
  }
  assert.equal(view.public.round, round + 1);
  assert.equal(owner(view).supply.food, before - feed + 2, "exactly one 2-food delivery");
  return view;
}

for (const last of [false, true]) {
  test("D047: normal browser prerequisite, " + (last ? "R14 no remaining markers" : "all remaining 2-food markers") + ", canonical replay",
    {timeout: 360000}, async t => {
      // Ten distinct setup cards are actually dealt and played, not injected
      // into played_cards. The five occupation/five minor definitions are inert
      // besides the first two resource setup gains to permit legal feeding.
      const occs = Array.from({length: 5}, (_, i) => "E2E_D047_OCC_" + i);
      const minors = Array.from({length: 5}, (_, i) => "E2E_D047_MINOR_" + i);
      const definitions = {};
      occs.forEach((id, i) => { definitions[id] = setupOccupation(id,
        i === 0 ? {food: 30, stone: 2, reed: 2} : i === 1 ? {food: 10} : {}); });
      minors.forEach(id => { definitions[id] = {id, kind: "minor_improvement",
        cost: [], points: 0, effects: []}; });
      const ctx = await start(t, {players: 2, cardIds: ["D047", ...occs, ...minors], definitions});
      let view = ctx.view;
      // Play all five occupations and four minor improvements using normal
      // rendered controls; Meeting Place and major/minor improvement space
      // can both legally play minors. Drive by ordinary resource spaces.
      for (const id of occs) {
        view = await driveUntil(ctx.api, view, v => v.legal.includes("lessons"), quiet);
        view = await playOccupation(ctx, id);
        if (view.harvest) view = await finishHarvest(ctx.api, view);
      }
      for (const id of minors.slice(0, 4)) {
        view = await driveUntil(ctx.api, view, v => ["meeting_place", "major_improvement"].some(s => v.legal.includes(s)), quiet);
        const space = view.legal.includes("meeting_place") ? "meeting_place" : "major_improvement";
        view = await playMinor(ctx, id, space);
        if (view.harvest) view = await finishHarvest(ctx.api, view);
      }
      view = await driveUntil(ctx.api, view, v => ready(v, "meeting_place"), quiet);
      assert.equal(owner(view).played_cards.length, 9);
      const snapshot = view.public;
      const denied = await ctx.page.request.post(new URL("/api/play", BASE).href, {
        data: {space: "meeting_place", detail: {PlayMinor: {card_id: "D047"}}},
      });
      assert.equal(denied.ok(), false, "nine actual played cards are insufficient");
      await ctx.reload();
      view = await ctx.page.evaluate(() => state);
      assert.deepEqual(view.public, snapshot);
      view = await playMinor(ctx, minors[4]);
      assert.equal(owner(view).played_cards.length, 10);
      view = await driveUntil(ctx.api, view, v => ready(v, "meeting_place") &&
        (last ? v.public.round === 14 : true), quiet);
      const round = view.public.round;
      assert.equal(last ? round === 14 : round <= 13, true);
      const stock = {...owner(view).supply};
      const meetingFood = view.public.accumulations.meeting_place ?? 0;
      view = await playMinor(ctx, "D047");
      assert.ok(owner(view).played_cards.includes("D047"));
      assert.equal(owner(view).supply.stone, stock.stone - 1);
      assert.equal(owner(view).supply.reed, stock.reed - 1);
      assert.equal(owner(view).supply.food, stock.food + meetingFood, "no immediate delivery");
      const expected = Array.from({length: 14 - round}, (_, i) => round + i + 1);
      markers(view, expected);
      view = await replay(ctx, view);
      for (let i = 0; i < expected.length; i++) {
        view = await nextRound(ctx, view);
        markers(view, expected.slice(i + 1));
        if (i === 0) view = await replay(ctx, view);
      }
      await replay(ctx, view);
      assert.deepEqual(ctx.errors, []);
    });
}

test("D055: all four R8–11-revealed spaces pay exactly one extra food, including after R11; ordinary space zero, replay", {
  timeout: 360000,
}, async t => {
  const setup = "E2E_SETUP_D055";
  const definitions = {[setup]: setupOccupation(setup, {wood: 2, clay: 2, food: 30})};
  const ctx = await start(t, {players: 2, cardIds: ["D055", setup], definitions});
  let view = await driveUntil(ctx.api, ctx.view, v => ready(v, "lessons"), quiet);
  view = await playOccupation(ctx, setup);
  view = await driveUntil(ctx.api, view, v => ready(v, "meeting_place"), quiet);
  const stock = owner(view).supply;
  view = await playMinor(ctx, "D055");
  assert.equal(owner(view).supply.wood, stock.wood - 1);
  assert.equal(owner(view).supply.clay, stock.clay - 1);
  assert.ok(owner(view).played_cards.includes("D055"));

  // Use actual board spaces, not a direct call to the card event handler.
  const targets = ["vegetable_seeds", "pig_market", "cattle_market", "eastern_quarry"];
  const seen = new Set();
  let negative = false, after11 = false;
  for (let step = 0; step < 250 && !view.public.finished; step++) {
    if (view.harvest) { view = await finishHarvest(ctx.api, view); continue; }
    assert.equal(view.decision, null);
    const round = view.public.round;
    const first = view.public.workers_placed[0] === 0;
    const target = first && targets.find(s => view.legal.includes(s) &&
      (!seen.has(s) || (!after11 && round >= 12)));
    if (target) {
      const food = owner(view).supply.food;
      await ctx.reload();
      await ctx.openSpace(target);
      if (target === "pig_market" || target === "cattle_market") {
        const n = view.public.animal_accumulations[target];
        assert.ok(n > 0, "real accumulation");
        await ctx.page.locator("#discard").fill(String(n));
      }
      const played = await ctx.uiPost("/api/play", () => ctx.page.locator("#confirm").click());
      assert.equal(played.ok, true, played.text);
      view = played.view;
      assert.equal(view.public.round, round);
      assert.equal(owner(view).supply.food, food + 1, target + " bonus");
      seen.add(target);
      if (round >= 12) after11 = true;
      view = await replay(ctx, view);
    } else if (first && !negative && view.legal.includes("clay_pit")) {
      const food = owner(view).supply.food;
      await ctx.reload();
      await ctx.openSpace("clay_pit");
      const played = await ctx.uiPost("/api/play", () => ctx.page.locator("#confirm").click());
      assert.equal(played.ok, true, played.text);
      view = played.view;
      assert.equal(view.public.round, round);
      assert.equal(owner(view).supply.food, food, "base accumulation space does not trigger");
      negative = true;
    } else {
      const a = view.legal.includes("meeting_place") ? ["meeting_place", "None"] : quiet(view);
      assert.ok(a);
      view = await ctx.api("/api/play", {space: a[0], detail: a[1]});
    }
    if (seen.size === targets.length && negative && after11) break;
  }
  assert.deepEqual([...seen].sort(), [...targets].sort());
  assert.equal(negative, true);
  assert.equal(after11, true, "the revealed card keeps triggering after R11");
  assert.deepEqual(ctx.errors, []);
});
