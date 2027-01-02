"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {start, playMinor, finishHarvest, saveReload} = require("./support/verify-batch7.cjs");

const CARD = "A081";
const goods = ["wood", "clay", "reed"];
const deposits = {clay_pit: "wood", hollow: "wood", reed_bank: "clay",
  western_quarry: "reed", eastern_quarry: "reed"};
const takes = {forest: "wood", copse: "wood", grove: "wood", clay_pit: "clay",
  hollow: "clay", reed_bank: "reed"};
const releases = [7, 11, 14];
const stored = v => goods.map(g => v.public.card_accumulations?.[0]?.[CARD]?.[g] ?? 0);
const supply = v => goods.map(g => v.public.players[0].supply[g] ?? 0);
const add = (a, b) => a.map((n, i) => n + b[i]);

test("A081: actual four-seat minor, accumulation deposits and R7/R11/R14 release with canonical replay", {timeout: 180000}, async t => {
  // Production definition selected from the implemented pool; controlled
  // legal hands, no injected stock, farm, round or pending state.
  const probe = {t0: Date.now(), api: 0, reload: 0, ui: 0, eval: 0, waitFn: 0, open: 0, uiCount: 0};
  const ctx = await start(t, {players: 4, cardIds: [CARD]});
  probe.start = Date.now() - probe.t0;
  const rawEval = ctx.page.evaluate.bind(ctx.page);
  ctx.page.evaluate = async (...a) => {
    const started = Date.now();
    try { return await rawEval(...a); } finally { probe.eval += Date.now() - started; }
  };
  const rawWaitFn = ctx.page.waitForFunction.bind(ctx.page);
  ctx.page.waitForFunction = async (...a) => {
    const started = Date.now();
    try { return await rawWaitFn(...a); } finally { probe.waitFn += Date.now() - started; }
  };
  const rawOpen = ctx.openSpace;
  ctx.openSpace = async (...a) => {
    const started = Date.now();
    try { return await rawOpen(...a); } finally { probe.open += Date.now() - started; }
  };
  const rawApi = ctx.api;
  ctx.api = async (...a) => {
    const started = Date.now();
    try { return await rawApi(...a); } finally { probe.api += Date.now() - started; }
  };
  const rawReload = ctx.reload;
  ctx.reload = async (...a) => {
    const started = Date.now();
    try { return await rawReload(...a); } finally { probe.reload += Date.now() - started; }
  };
  const rawUiPost = ctx.uiPost;
  ctx.uiPost = async (...a) => {
    const started = Date.now();
    try { return await rawUiPost(...a); } finally { probe.ui += Date.now() - started; probe.uiCount += 1; }
  };
  let view = ctx.view;
  let played = false;
  let expected = [0, 0, 0];
  const seen = new Set();
  const paid = new Set();
  let negative = false;
  let savedMidBatch = false;
  const fallback = ["day_laborer", "fishing", "forest", "copse", "grove", "grain_seeds",
    "traveling_players", "meeting_place"];
  const noForeign = v => {
    for (let seat = 1; seat < 4; seat++) {
      assert.ok(Object.values(v.public.card_accumulations?.[seat]?.[CARD] ?? {}).every(n => n === 0),
        "other seats cannot receive A081 deposits");
    }
  };
  const replay = async v => {
    const saved = (await ctx.api("/api/save", {})).save_text;
    await saveReload(ctx, loaded => assert.deepEqual(loaded.public, v.public));
    assert.equal((await ctx.api("/api/save", {})).save_text, saved);
  };
  for (let step = 0; step < 80 && view.public.round < 14; step++) {
    assert.equal(view.decision, null, "automatic effect has no pending choice");
    assert.equal(view.harvest, null, "previous harvest was settled");
    assert.equal(view.public.active_player, 0);
    const before = view, r = before.public.round;
    assert.deepEqual(stored(before), expected);
    const legal = before.legal;
    const has = s => legal.includes(s);
    const food = before.public.players[0].supply.food;
    if (!played && food >= 2 && has("meeting_place")) {
      view = await playMinor(ctx, CARD);
      assert.ok(view.public.players[0].played_cards.includes(CARD));
      assert.equal(view.public.players[0].supply.food, food - 2, "printed cost paid");
      played = true;
      if (view.harvest) view = await finishHarvest(ctx.api, view);
      assert.deepEqual(stored(view), expected);
      noForeign(view);
      continue;
    }
    // Prioritize both clay spaces and reed, then each quarry when revealed.
    // Feed using ordinary actions when needed; do not alter worker/round state.
    const targets = Object.keys(deposits).sort((a, b) => Number(seen.has(a)) - Number(seen.has(b)));
    const priority = !played || food < 4 || !negative ? ["day_laborer", "fishing", ...targets, ...fallback]
      : [...targets, ...fallback];
    const space = priority.find(has);
    assert.ok(space, "a legal ordinary placement at R" + r);
    const receipt = goods.map(g => takes[space] === g ? (before.public.accumulations[space] ?? 0) : 0);
    if (played && deposits[space]) {
      expected[goods.indexOf(deposits[space])] += 1;
      seen.add(space);
    } else if (played) negative = true;
    // Every owner placement is actual browser input (plain resource takes,
    // not fixture writes). CPU actions remain the normal server driver.
    await ctx.reload();
    await ctx.openSpace(space);
    const committed = await ctx.uiPost("/api/play", () => ctx.page.locator("#confirm").click());
    assert.equal(committed.ok, true, committed.text);
    view = committed.view;
    if (view.harvest) {
      assert.deepEqual(stored(view), expected, "batch remains until next round");
      view = await finishHarvest(ctx.api, view);
    }
    noForeign(view);
    const released = view.public.round !== r && releases.includes(view.public.round);
    if (released) {
      assert.ok(expected.some(n => n > 0), "nonempty batch at R" + view.public.round);
      assert.deepEqual(supply(view), add(add(supply(before), receipt), expected),
        "only actual space receipt plus the full stored batch enters supply");
      assert.deepEqual(stored(view), [0, 0, 0]);
      paid.add(view.public.round);
      expected = [0, 0, 0];
      await replay(view);
    } else {
      assert.deepEqual(stored(view), expected, "one deposit per own qualifying placement; no CPU/other-space deposit");
      assert.deepEqual(supply(view), add(supply(before), receipt), "stored goods are not yet spendable");
    }
    if (!savedMidBatch && expected.some(n => n > 0)) {
      await replay(view);
      savedMidBatch = true;
    }
  }
  assert.ok(played && negative && savedMidBatch, "play, nontrigger and in-batch replay witnessed");
  assert.deepEqual([...paid], releases);
  for (const space of ["hollow", "clay_pit", "reed_bank", "western_quarry", "eastern_quarry"]) {
    assert.ok(seen.has(space), "genuine placement witnessed: " + space);
  }
  assert.deepEqual(ctx.errors, []);
  console.log("PROBE A081", JSON.stringify({total: Date.now() - probe.t0, start: probe.start, api: probe.api, reload: probe.reload, ui: probe.ui, uiCount: probe.uiCount, eval: probe.eval, waitFn: probe.waitFn, open: probe.open, other: Date.now() - probe.t0 - probe.api - probe.reload - probe.ui}));
});
