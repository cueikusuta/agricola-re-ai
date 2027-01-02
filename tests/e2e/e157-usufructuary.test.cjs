"use strict";

// E157 — 使用権利人 / Usufructuary (deck E, occupation, cost 0, 0 points)
//
// Card text (BGA wiki / ledger):
// "If this is your first occupation, immediately gain 1 food for each other
// occupation already in play (by any player), up to 7 food."
// When played as the owner's 2nd+ occupation, it remains legal to play
// (paying the normal Lessons/ExtraLessons fee) and grants 0 food.
//
// Verification strategy (real Chromium Web UI, no state injection, no E157
// definition overrides — always copied verbatim from preset="implemented"):
//   1. Pure unmodified preset="implemented" 2p deal plays real E157 via
//      Lessons UI with preview, exact delta assertion, post-play save/reload,
//      and pre-play save + UI replay byte-identical determinism.
//   2. Controlled legal 2p deal: minor improvement already played + 0 other
//      occupations -> E157 grants +0 food (minors never block first-occ check).
//   3. Controlled legal 4p deal: minor already played + 2..6 real opponent
//      occupations -> E157 grants +otherOccs food exactly.
//   4. Controlled legal 4p deal: >=8 real opponent occupations across seats
//      1..3 -> E157 caps gain strictly at +7 food.
//   5. Controlled legal 2p deal: not-first occupation with >=1 opponent
//      occupation -> legal play pays 1 food fee and grants +0 food.
//   6. Controlled legal 2p deal: not-first occupation with 0 food and >=1
//      opponent occupation -> preview and submit reject (E157 cannot subsidize
//      its own occupation fee).

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {openBrowser, client, finishHarvest} = require("./optional-choice-helpers.cjs");
const {BASE, loadSaveText} = require("./support/verify-batch2.cjs");

const CARD = "E157";
const OWN_OCC = "E2E_OWN_OCC_E157";
const OWN_MINOR = "E2E_OWN_MINOR_E157";
const SAFE_SPACES = [
  "clay_pit", "reed_bank", "grain_seeds", "day_laborer", "fishing",
  "traveling_players", "forest", "copse", "grove", "hollow",
  "resource_market", "western_quarry", "eastern_quarry",
];
const NO_FOOD_SPACES = ["clay_pit", "reed_bank", "grain_seeds", "forest", "copse", "grove"];

function defMap(view) {
  return new Map(view.card_definitions.map(card => [card.id, card]));
}

function playedByKind(view, seat, kind) {
  const defs = defMap(view);
  return view.public.players[seat].played_cards.filter(id => defs.get(id)?.kind === kind);
}

function otherOccupationsCount(view, ownerSeat = 0) {
  let total = 0;
  for (let seat = 0; seat < view.public.players.length; seat++) {
    if (seat === ownerSeat) continue;
    total += playedByKind(view, seat, "occupation").length;
  }
  return total;
}

function filler(kind, index) {
  return {
    id: `E2E_FILL_${kind}_${index}`,
    kind,
    cost: [],
    points: 0,
    effects: [{Prerequisite: {rule: {minimum_round: 14}}}],
  };
}

function isFoodSharingCard(card) {
  if (!card) return false;
  return card.effects.some(effect => {
    const key = typeof effect === "string" ? effect : Object.keys(effect)[0];
    return key === "OnPlayGainEachOtherPlayer" ||
      key === "OnPlayEachPlayerChooseGain" ||
      key.startsWith("AfterOtherPlayer") ||
      key.startsWith("AfterAnyPlayer");
  });
}

function expectedFee(space, playersCount, ownOccCountBefore) {
  if (space === "lessons") return ownOccCountBefore > 0 ? 1 : 0;
  if (space === "extra_lessons") return (playersCount === 3 || ownOccCountBefore >= 2) ? 2 : 1;
  throw new Error(`unexpected occupation space: ${space}`);
}

async function fetchState(ctx) {
  const response = await ctx.page.request.get(new URL("/api/state", BASE).href);
  assert.equal(response.ok(), true, await response.text());
  return response.json();
}

async function saveText(ctx) {
  const saved = await ctx.api("/api/save", {});
  assert.equal(typeof saved.save_text, "string");
  return saved.save_text;
}

async function realE157Definition(api, players) {
  const baseline = await api("/api/new", {players, seed: 1, budget: 1, preset: "implemented"});
  const card = baseline.card_definitions.find(c => c.id === CARD);
  assert.ok(card, `${CARD} must be present in preset="implemented" for ${players}p`);
  assert.equal(card.kind, "occupation");
  assert.deepEqual(card.cost, []);
  assert.equal(card.points, 0);
  assert.deepEqual(card.effects, [{OnPlayGainPerOtherOccupationIfFirstOwn: {good: "food", cap: 7}}]);
  return card;
}

async function dealControlled(api, {players, ownOccs = [], ownMinors = [], oppOccFactory = null, minSeed = 1, maxSeed = 96}) {
  const occFillers = Array.from({length: players * 7}, (_, i) => filler("occupation", i));
  const minorFillers = Array.from({length: players * 7}, (_, i) => filler("minor_improvement", i));
  const baseDefs = [...occFillers, ...minorFillers];
  for (let seed = minSeed; seed <= maxSeed; seed++) {
    const trial = await api("/api/new", {players, seed, budget: 1, card_set: {definitions: baseDefs}});
    const humanOccSlots = trial.hand.filter(id => id.startsWith("E2E_FILL_occupation_"));
    const humanMinorSlots = trial.hand.filter(id => id.startsWith("E2E_FILL_minor_improvement_"));
    if (humanOccSlots.length < ownOccs.length || humanMinorSlots.length < ownMinors.length) continue;

    const replacements = new Map();
    ownOccs.forEach((def, i) => replacements.set(humanOccSlots[i], def));
    ownMinors.forEach((def, i) => replacements.set(humanMinorSlots[i], def));
    if (oppOccFactory) {
      const humanOccSet = new Set(humanOccSlots);
      let idx = 0;
      for (const card of occFillers) {
        if (!humanOccSet.has(card.id)) replacements.set(card.id, oppOccFactory(idx++));
      }
    }
    const definitions = baseDefs.map(card => replacements.get(card.id) ?? card);
    const dealt = await api("/api/new", {players, seed, budget: 1, card_set: {definitions}});
    const wanted = [...ownOccs, ...ownMinors].map(card => card.id);
    if (wanted.every(id => dealt.hand.includes(id))) {
      return {seed, view: dealt};
    }
  }
  throw new Error(`could not create controlled ${players}p deal`);
}

async function openAndSelectOcc(ctx, space, cardId) {
  await ctx.reload();
  await ctx.openSpace(space);
  const select = ctx.page.locator("#occupation");
  await select.selectOption(cardId);
  assert.equal(await select.inputValue(), cardId);
}

async function clickPreview(ctx) {
  const [response] = await Promise.all([
    ctx.page.waitForResponse(r =>
      r.request().method() === "POST" && new URL(r.url()).pathname === "/api/preview"),
    ctx.page.locator("#actionPreview").click(),
  ]);
  const text = await response.text();
  assert.equal(response.ok(), true, `/api/preview: ${text}`);
  const result = JSON.parse(text);
  const expectedText = result.legal
    ? "実行できます。まだ確定していません。"
    : "現在の入力では実行できません。";
  await ctx.page.waitForFunction(
    expected => document.querySelector("#actionPreviewStatus")?.textContent === expected,
    expectedText,
  );
  return result.legal;
}

async function submitOccUi(ctx, space, cardId) {
  const [request, result] = await Promise.all([
    ctx.page.waitForRequest(r =>
      r.method() === "POST" && new URL(r.url()).pathname === "/api/play"),
    ctx.uiPost("/api/play", () => ctx.page.locator("#confirm").click()),
  ]);
  assert.deepEqual(request.postDataJSON(), {
    space,
    detail: {PlayOccupation: {card_id: cardId}},
  });
  return result;
}

async function playMinorUi(ctx, cardId) {
  await ctx.reload();
  await ctx.openSpace("meeting_place");
  await ctx.page.locator("#minor").selectOption(cardId);
  const played = await ctx.uiPost("/api/play", () => ctx.page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  return played.view;
}

async function verifySaveAndReplay(ctx, space, cardId, prePlaySave, committedView) {
  const postSave = await saveText(ctx);
  const loaded = await loadSaveText(ctx, postSave);
  assert.deepEqual(loaded.public, committedView.public, "post-play reload preserves public state");
  assert.ok(loaded.public.players[0].played_cards.includes(cardId), `${cardId} stays played after reload`);
  assert.equal(await saveText(ctx), postSave, "re-saving reloaded state is byte-identical");

  // Reload the pre-play save and replay the exact same UI action.
  await loadSaveText(ctx, prePlaySave);
  await openAndSelectOcc(ctx, space, cardId);
  const replayed = await submitOccUi(ctx, space, cardId);
  assert.equal(replayed.ok, true, replayed.text);
  assert.deepEqual(replayed.view.public, committedView.public, "pre-play save + UI replay matches public state");
  assert.equal(await saveText(ctx), postSave, "replayed save is byte-identical");
}

async function driveQuiet(api, view, done, preferredSpaces = SAFE_SPACES, maxSteps = 220) {
  let cur = view;
  for (let step = 0; step < maxSteps; step++) {
    if (cur.harvest) {
      cur = await finishHarvest(api, cur);
      continue;
    }
    if (cur.decision) {
      throw new Error(`unexpected decision ${cur.decision.type} at round ${cur.public.round}`);
    }
    if (done(cur)) return cur;
    if (cur.public.finished) break;
    const space = preferredSpaces.find(id => cur.legal.includes(id));
    assert.ok(space, `no quiet space at round ${cur.public.round}; legal=${cur.legal.join(",")}`);
    cur = await api("/api/play", {space, detail: "None"});
  }
  return cur;
}

function attractiveOppOcc(index) {
  return {
    id: `E2E_OPP_OCC_${index}`,
    kind: "occupation",
    cost: [],
    points: 6,
    effects: [
      {OnPlayGain: {good: "food", amount: 5}},
      {OnPlayGain: {good: "wood", amount: 2}},
    ],
  };
}

test("E157: ordinary implemented 2p deal plays real E157 through Lessons UI with replay", {
  timeout: 180000,
}, async t => {
  const {page, errors} = await openBrowser(t, {deferLoad: true});
  const ctx = {page, errors, ...client(page)};
  const {api} = ctx;

  let chosen = null;
  for (let seed = 1; seed <= 400; seed++) {
    const view = await api("/api/new", {players: 2, seed, budget: 1, preset: "implemented"});
    if (!view.hand.includes(CARD)) continue;
    if (!view.legal.includes("lessons") || view.decision || view.harvest) continue;
    if (view.public.workers_placed[0] !== 0) continue;
    const defs = defMap(view);
    const rivalPlayed = view.public.players[1].played_cards;
    if (rivalPlayed.some(id => isFoodSharingCard(defs.get(id)))) continue;
    chosen = {seed, view};
    break;
  }
  assert.ok(chosen, "found an ordinary preset='implemented' 2p seed dealing E157 with Lessons open");

  const card = defMap(chosen.view).get(CARD);
  assert.deepEqual(card.effects, [{OnPlayGainPerOtherOccupationIfFirstOwn: {good: "food", cap: 7}}]);

  const before = await fetchState(ctx);
  const ownOccsBefore = playedByKind(before, 0, "occupation").length;
  const otherOccsBefore = otherOccupationsCount(before, 0);
  const foodBefore = before.public.players[0].supply.food;
  const rivalBefore = [...before.public.players[1].played_cards];
  assert.equal(ownOccsBefore, 0);

  const prePlaySave = await saveText(ctx);
  await openAndSelectOcc(ctx, "lessons", CARD);
  assert.equal(await clickPreview(ctx), true, "preview accepts ordinary first-occ E157");
  const played = await submitOccUi(ctx, "lessons", CARD);
  assert.equal(played.ok, true, played.text);
  assert.equal(played.view.harvest, null);
  assert.equal(played.view.decision, null);
  assert.ok(played.view.public.players[0].played_cards.includes(CARD));

  const defsAfter = defMap(played.view);
  const rivalNew = played.view.public.players[1].played_cards.filter(id => !rivalBefore.includes(id));
  const rivalFoodShare = rivalNew.some(id => isFoodSharingCard(defsAfter.get(id)));
  const expected = Math.min(otherOccsBefore, 7);
  const foodAfter = played.view.public.players[0].supply.food;
  if (!rivalFoodShare) {
    assert.equal(foodAfter, foodBefore + expected,
      `ordinary E157 delta (otherOccsBefore=${otherOccsBefore}, before=${foodBefore}, after=${foodAfter})`);
  }
  t.diagnostic(`ordinary 2p seed=${chosen.seed} R${before.public.round} start=${before.public.start_player} otherOccs=${otherOccsBefore} food ${foodBefore}->${foodAfter} (expected +${expected}) rivalNew=${rivalNew.join(",") || "none"} rivalFoodShare=${rivalFoodShare}`);

  await verifySaveAndReplay(ctx, "lessons", CARD, prePlaySave, played.view);
  assert.deepEqual(errors, []);
});

test("E157: first occ with minor played and 0 other occs yields +0 food", {
  timeout: 180000,
}, async t => {
  const {page, errors} = await openBrowser(t, {deferLoad: true});
  const ctx = {page, errors, ...client(page)};
  const {api} = ctx;

  const e157 = await realE157Definition(api, 2);
  const minor = {
    id: OWN_MINOR, kind: "minor_improvement", cost: [], points: 0,
    effects: [{OnPlayGain: {good: "wood", amount: 1}}],
  };
  const dealt = await dealControlled(api, {
    players: 2,
    ownOccs: [e157],
    ownMinors: [minor],
  });
  let view = dealt.view;
  view = await driveQuiet(api, view, v => v.legal.includes("meeting_place") && v.hand.includes(OWN_MINOR));
  view = await playMinorUi(ctx, OWN_MINOR);
  assert.ok(view.public.players[0].played_cards.includes(OWN_MINOR));
  view = await driveQuiet(api, view, v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0);

  const before = await fetchState(ctx);
  assert.equal(playedByKind(before, 0, "minor_improvement").length, 1);
  assert.equal(playedByKind(before, 0, "occupation").length, 0);
  assert.equal(otherOccupationsCount(before, 0), 0);
  const foodBefore = before.public.players[0].supply.food;

  const prePlaySave = await saveText(ctx);
  await openAndSelectOcc(ctx, "lessons", CARD);
  assert.equal(await clickPreview(ctx), true);
  const played = await submitOccUi(ctx, "lessons", CARD);
  assert.equal(played.ok, true, played.text);
  assert.equal(played.view.harvest, null);
  assert.equal(played.view.public.players[0].supply.food, foodBefore,
    "0 other occupations yields +0 food");
  assert.ok(played.view.public.players[0].played_cards.includes(CARD));

  t.diagnostic(`zero-others 2p seed=${dealt.seed} R${before.public.round} minorPlayed=1 otherOccs=0 food ${foodBefore}->${played.view.public.players[0].supply.food}`);
  await verifySaveAndReplay(ctx, "lessons", CARD, prePlaySave, played.view);
  assert.deepEqual(errors, []);
});

test("E157: 4p first occ grants exact food for 2..6 others (minor ignored) and caps at 7 when >=8 others", {
  timeout: 240000,
}, async t => {
  const {page, errors} = await openBrowser(t, {deferLoad: true});
  const ctx = {page, errors, ...client(page)};
  const {api} = ctx;

  const e157 = await realE157Definition(api, 4);
  const minor = {
    id: OWN_MINOR, kind: "minor_improvement", cost: [], points: 0,
    effects: [{OnPlayGain: {good: "wood", amount: 1}}],
  };

  // Sub-case A: 2..6 other occupations across 3 CPU opponents with a minor already played.
  let midDone = false;
  let nextMidSeed = 1;
  for (let attempt = 0; attempt < 4 && !midDone; attempt++) {
    const dealt = await dealControlled(api, {
      players: 4,
      ownOccs: [e157],
      ownMinors: [minor],
      oppOccFactory: attractiveOppOcc,
      minSeed: nextMidSeed,
      maxSeed: 96,
    });
    nextMidSeed = dealt.seed + 1;
    let view = dealt.view;
    view = await driveQuiet(api, view, v =>
      v.legal.includes("meeting_place") && v.hand.includes(OWN_MINOR) &&
      otherOccupationsCount(v, 0) < 6);
    if (!view.legal.includes("meeting_place")) continue;
    view = await playMinorUi(ctx, OWN_MINOR);
    view = await driveQuiet(api, view, v => {
      const others = otherOccupationsCount(v, 0);
      const space = ["lessons", "extra_lessons"].find(s =>
        v.legal.includes(s) && v.public.players[0].supply.food >= expectedFee(s, 4, 0));
      return Boolean(space) && v.public.workers_placed[0] === 0 && others >= 2 && others <= 6;
    });
    const others = otherOccupationsCount(view, 0);
    const space = ["lessons", "extra_lessons"].find(s =>
      view.legal.includes(s) && view.public.players[0].supply.food >= expectedFee(s, 4, 0));
    if (!space || view.public.workers_placed[0] !== 0 || others < 2 || others > 6) continue;

    const before = await fetchState(ctx);
    const fee = expectedFee(space, 4, 0);
    const foodBefore = before.public.players[0].supply.food;
    assert.equal(playedByKind(before, 0, "minor_improvement").length, 1);
    assert.equal(playedByKind(before, 0, "occupation").length, 0);

    const prePlaySave = await saveText(ctx);
    await openAndSelectOcc(ctx, space, CARD);
    assert.equal(await clickPreview(ctx), true);
    const played = await submitOccUi(ctx, space, CARD);
    assert.equal(played.ok, true, played.text);
    assert.equal(played.view.harvest, null);
    const foodAfter = played.view.public.players[0].supply.food;
    assert.equal(foodAfter, foodBefore - fee + others,
      `4p mid-range E157 delta (space=${space}, fee=${fee}, others=${others})`);
    t.diagnostic(`mid-range 4p seed=${dealt.seed} R${before.public.round} space=${space} fee=${fee} minorPlayed=1 otherOccs=${others} seats=${[1, 2, 3].map(s => playedByKind(before, s, "occupation").length).join("/")} food ${foodBefore}->${foodAfter}`);
    await verifySaveAndReplay(ctx, space, CARD, prePlaySave, played.view);
    midDone = true;
  }
  assert.equal(midDone, true, "reached genuine 4p mid-range (2..6 other occupations)");

  // Sub-case B: >=8 other occupations across 3 CPU opponents -> strictly capped at +7 food.
  let capDone = false;
  for (let startSeed = 1; startSeed <= 120 && !capDone; startSeed += 30) {
    const occFillers = Array.from({length: 4 * 7}, (_, i) => filler("occupation", i));
    const minorFillers = Array.from({length: 4 * 7}, (_, i) => filler("minor_improvement", i));
    const baseDefs = [...occFillers, ...minorFillers];
    let dealt = null;
    for (let seed = startSeed; seed < startSeed + 30; seed++) {
      const trial = await api("/api/new", {players: 4, seed, budget: 1, card_set: {definitions: baseDefs}});
      const humanOccSlots = trial.hand.filter(id => id.startsWith("E2E_FILL_occupation_"));
      const humanOccSet = new Set(humanOccSlots);
      const replacements = new Map([[humanOccSlots[0], e157]]);
      let idx = 0;
      for (const card of occFillers) {
        if (!humanOccSet.has(card.id)) replacements.set(card.id, attractiveOppOcc(idx++));
      }
      const definitions = baseDefs.map(card => replacements.get(card.id) ?? card);
      const view = await api("/api/new", {players: 4, seed, budget: 1, card_set: {definitions}});
      if (view.hand.includes(CARD)) {
        dealt = {seed, view};
        break;
      }
    }
    if (!dealt) continue;
    const view = await driveQuiet(api, dealt.view, v => {
      const others = otherOccupationsCount(v, 0);
      const space = ["lessons", "extra_lessons"].find(s =>
        v.legal.includes(s) && v.public.players[0].supply.food >= expectedFee(s, 4, 0));
      return Boolean(space) && v.public.workers_placed[0] === 0 && others >= 8;
    });
    const others = otherOccupationsCount(view, 0);
    const space = ["lessons", "extra_lessons"].find(s =>
      view.legal.includes(s) && view.public.players[0].supply.food >= expectedFee(s, 4, 0));
    if (!space || view.public.workers_placed[0] !== 0 || others < 8) {
      t.diagnostic(`cap attempt seed=${dealt.seed} ended R${view.public.round} maxOthers=${others}`);
      continue;
    }

    const before = await fetchState(ctx);
    const fee = expectedFee(space, 4, 0);
    const foodBefore = before.public.players[0].supply.food;
    assert.equal(playedByKind(before, 0, "occupation").length, 0);
    assert.ok(others >= 8, `expected >=8 other occupations, got ${others}`);

    const prePlaySave = await saveText(ctx);
    await openAndSelectOcc(ctx, space, CARD);
    assert.equal(await clickPreview(ctx), true);
    const played = await submitOccUi(ctx, space, CARD);
    assert.equal(played.ok, true, played.text);
    assert.equal(played.view.harvest, null);
    const foodAfter = played.view.public.players[0].supply.food;
    assert.equal(foodAfter, foodBefore - fee + 7,
      `4p cap E157 delta (space=${space}, fee=${fee}, others=${others})`);
    t.diagnostic(`cap 4p seed=${dealt.seed} R${before.public.round} space=${space} fee=${fee} otherOccs=${others} seats=${[1, 2, 3].map(s => playedByKind(before, s, "occupation").length).join("/")} food ${foodBefore}->${foodAfter}`);
    await verifySaveAndReplay(ctx, space, CARD, prePlaySave, played.view);
    capDone = true;
  }
  assert.equal(capDone, true, "reached genuine 4p cap scenario (>=8 other occupations)");
  assert.deepEqual(errors, []);
});

test("E157: not-first occ plays legally for -1 fee and +0 food, and rejects at 0 food", {
  timeout: 180000,
}, async t => {
  const {page, errors} = await openBrowser(t, {deferLoad: true});
  const ctx = {page, errors, ...client(page)};
  const {api} = ctx;

  const e157 = await realE157Definition(api, 2);
  const ownOcc = {
    id: OWN_OCC, kind: "occupation", cost: [], points: 0,
    effects: [{OnPlayGain: {good: "food", amount: 2}}],
  };

  // Sub-case A: not-first occupation with food >= 1 -> legal, pays 1 food fee, gains 0 food.
  const dealt = await dealControlled(api, {
    players: 2,
    ownOccs: [e157, ownOcc],
    oppOccFactory: attractiveOppOcc,
  });
  let view = dealt.view;
  view = await driveQuiet(api, view, v => v.legal.includes("lessons") && v.hand.includes(OWN_OCC));
  await openAndSelectOcc(ctx, "lessons", OWN_OCC);
  const firstPlayed = await submitOccUi(ctx, "lessons", OWN_OCC);
  assert.equal(firstPlayed.ok, true, firstPlayed.text);
  view = firstPlayed.view;
  assert.equal(playedByKind(view, 0, "occupation").length, 1);

  view = await driveQuiet(api, view, v =>
    v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
    otherOccupationsCount(v, 0) >= 1 && v.public.players[0].supply.food >= 1);
  const before = await fetchState(ctx);
  const others = otherOccupationsCount(before, 0);
  const foodBefore = before.public.players[0].supply.food;
  assert.equal(playedByKind(before, 0, "occupation").length, 1);
  assert.ok(others >= 1, `expected >=1 opponent occupation, got ${others}`);
  assert.ok(foodBefore >= 1);

  const prePlaySave = await saveText(ctx);
  await openAndSelectOcc(ctx, "lessons", CARD);
  assert.equal(await clickPreview(ctx), true);
  const played = await submitOccUi(ctx, "lessons", CARD);
  assert.equal(played.ok, true, played.text);
  assert.equal(played.view.harvest, null);
  assert.ok(played.view.public.players[0].played_cards.includes(CARD));
  const foodAfter = played.view.public.players[0].supply.food;
  assert.equal(foodAfter, foodBefore - 1,
    `not-first E157 pays 1 food fee and grants +0 food (others=${others})`);
  t.diagnostic(`not-first 2p seed=${dealt.seed} R${before.public.round} ownOccs=1 otherOccs=${others} food ${foodBefore}->${foodAfter}`);
  await verifySaveAndReplay(ctx, "lessons", CARD, prePlaySave, played.view);

  // Sub-case B: not-first occupation with 0 food after R4 feeding -> cannot use E157 to pay fee.
  const noFoodOwnOcc = {
    id: OWN_OCC, kind: "occupation", cost: [], points: 0, effects: [],
  };
  const dealtZero = await dealControlled(api, {
    players: 2,
    ownOccs: [e157, noFoodOwnOcc],
    oppOccFactory: attractiveOppOcc,
  });
  let z = dealtZero.view;
  z = await driveQuiet(api, z, v => v.legal.includes("lessons") && v.hand.includes(OWN_OCC), NO_FOOD_SPACES);
  await openAndSelectOcc(ctx, "lessons", OWN_OCC);
  const firstZero = await submitOccUi(ctx, "lessons", OWN_OCC);
  assert.equal(firstZero.ok, true, firstZero.text);
  z = firstZero.view;

  z = await driveQuiet(api, z, v =>
    v.public.round >= 5 && !v.public.used.includes("lessons") &&
    v.public.players[0].supply.food === 0 && otherOccupationsCount(v, 0) >= 1,
  NO_FOOD_SPACES);
  assert.equal(z.public.finished, false, "game still active when checking 0-food rejection");
  assert.equal(z.public.used.includes("lessons"), false, "lessons is unoccupied");
  assert.equal(z.public.players[0].supply.food, 0, "R4 feeding leaves owner with 0 food");
  assert.ok(otherOccupationsCount(z, 0) >= 1);
  assert.equal(playedByKind(z, 0, "occupation").length, 1);

  const preRejectSave = await saveText(ctx);
  const inLegal = z.legal.includes("lessons");
  let rejectedStatus = null;
  if (inLegal) {
    await openAndSelectOcc(ctx, "lessons", CARD);
    assert.equal(await clickPreview(ctx), false, "0-food not-first E157 preview must report illegal");
    const rejected = await submitOccUi(ctx, "lessons", CARD);
    assert.equal(rejected.ok, false, "0-food not-first E157 submit must be rejected");
    rejectedStatus = rejected.status;
  } else {
    await ctx.reload();
    assert.equal(
      await ctx.page.locator('#actions button[data-space="lessons"]').count(),
      0,
      "UI must not offer unaffordable Lessons button at 0 food",
    );
    const previewRes = await ctx.page.request.post(new URL("/api/preview", BASE).href, {
      data: {
        kind: "work",
        space: "lessons",
        detail: {PlayOccupation: {card_id: CARD}},
        ...(z.clock?.work_revision !== undefined ? {work_revision: z.clock.work_revision} : {}),
      },
    });
    const previewText = await previewRes.text();
    assert.equal(previewRes.ok(), true, `/api/preview: ${previewText}`);
    assert.equal(JSON.parse(previewText).legal, false, "0-food not-first E157 preview must report illegal");
    const playRes = await ctx.page.request.post(new URL("/api/play", BASE).href, {
      data: {space: "lessons", detail: {PlayOccupation: {card_id: CARD}}},
    });
    assert.equal(playRes.ok(), false, "0-food not-first E157 /api/play must be rejected");
    rejectedStatus = playRes.status();
  }
  assert.equal(await saveText(ctx), preRejectSave, "rejected play leaves state completely unchanged");
  t.diagnostic(`not-first-zero-food 2p seed=${dealtZero.seed} R${z.public.round} inLegal=${inLegal} otherOccs=${otherOccupationsCount(z, 0)} rejectedStatus=${rejectedStatus}`);

  assert.deepEqual(errors, []);
});
