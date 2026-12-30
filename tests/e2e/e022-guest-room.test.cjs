"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  BASE, driveUntil, finishHarvest, playMinor, playOccupation, setupOccupation, start,
} = require("./support/verify-batch11.cjs");

const SETUP = "E2E_SETUP_E022";
const owner = v => v.public.players[0];
const storedFood = v => v.public.card_accumulations?.["0"]?.E022?.food ?? 0;
const isE022Free = action => action?.CardAnytime?.card_id === "E022";
const QUIET = [
  "forest", "clay_pit", "reed_bank", "hollow", "resource_market",
  "copse", "grove", "day_laborer", "fishing", "grain_seeds",
  "western_quarry", "eastern_quarry", "traveling_players",
];
const quiet = view => {
  const space = QUIET.find(id => view.legal.includes(id));
  return space ? [space, "None"] : null;
};
const QUIET_NO_FOOD = [
  "forest", "clay_pit", "reed_bank", "hollow", "resource_market", "copse", "grove",
];
const quietNoFood = view => {
  const space = QUIET_NO_FOOD.find(id => view.legal.includes(id));
  return space ? [space, "None"] : null;
};

async function replayExact(ctx, view, check) {
  const raw = (await ctx.api("/api/save", {})).save_text;
  assert.equal(typeof raw, "string");
  const before = JSON.parse(raw);
  assert.ok(before.game.log.integrity_hash);
  const response = await ctx.page.request.post(new URL("/api/load", BASE).href, {
    headers: {"content-type": "application/json"},
    data: raw,
  });
  assert.equal(response.ok(), true, "/api/load failed");
  await ctx.reload();
  const loaded = await response.json();
  assert.deepEqual(loaded.public, view.public);
  if (check) check(loaded);
  const after = JSON.parse((await ctx.api("/api/save", {})).save_text);
  assert.equal(after.game.log.integrity_hash, before.game.log.integrity_hash);
  return loaded;
}

async function useGuestRoomUi(ctx, page) {
  await ctx.reload();
  await page.locator("#free").click();
  const picker = page.locator("#freeKind");
  const optVal = await picker.evaluate(el => {
    const opt = Array.from(el.options).find(o =>
      o.textContent.includes("ゲストルーム") && o.textContent.includes("ストックの人物1人を配置"));
    return opt ? opt.value : null;
  });
  assert.ok(optVal, "free action dropdown must offer E022 Guest Room");
  await picker.selectOption(optVal);
  const used = await ctx.uiPost("/api/free", () => page.locator("#confirm").click());
  assert.equal(used.ok, true, used.text);
  return used.view;
}

// Real registry E022 ゲストルーム (Guest Room): cost 4 wood + 1 reed, 0 VP.
// Half 1: on-play ChooseGain places 0..=supply food onto the card.
// Half 2: once per round anytime action discards 1 stored food to grant a
// round-only guest worker (work_quota + 1, returns at round end, no feeding).
test("E022: Guest Room places food on card, grants once-per-round guest, resets, and replays", {
  timeout: 180000,
}, async t => {
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E022", SETUP],
    definitions: {[SETUP]: setupOccupation(SETUP, {wood: 4, reed: 1, food: 12})},
  });
  const {api, errors, page} = ctx;

  let view = await playOccupation(ctx, SETUP);
  // Play E022 on worker 1 of a non-harvest round so the owner has worker 2 left in the same round.
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") &&
      v.public.workers_placed[0] === 0 &&
      ![4, 7, 9, 11, 13, 14].includes(v.public.round) &&
      !v.decision && !v.harvest,
    quiet);
  const playRound = view.public.round;
  const foodBefore = owner(view).supply.food;
  const woodBefore = owner(view).supply.wood;
  const reedBefore = owner(view).supply.reed;
  view = await playMinor(ctx, "E022");
  assert.equal(view.decision?.type, "choose_gain", "E022 play must offer food placement choice");
  assert.equal(view.decision.source_card, "E022");
  assert.equal(view.decision.options.length, foodBefore + 1, "options must cover 0..=supply food");
  assert.deepEqual(
    view.decision.options.map(o => [o.good, o.amount]),
    Array.from({length: foodBefore + 1}, (_, i) => ["food", i]),
  );

  await ctx.reload();
  await page.waitForFunction(() => state?.decision?.type === "choose_gain" && !busy);
  assert.match(await page.locator("#notice").textContent(), /カードの上に置く食料の数を選んでください/);
  const placed = await ctx.uiPost("/api/decision", () => page.locator("#chooseGainOption_2").click());
  assert.equal(placed.ok, true, placed.text);
  view = placed.view;
  assert.equal(view.decision, null);
  assert.ok(owner(view).played_cards.includes("E022"));
  assert.equal(owner(view).supply.wood, woodBefore - 4);
  assert.equal(owner(view).supply.reed, reedBefore - 1);
  assert.equal(owner(view).supply.food, foodBefore - 2, "placed food leaves supply");
  assert.equal(storedFood(view), 2, "2 food placed onto E022");
  view = await replayExact(ctx, view, loaded => {
    assert.equal(storedFood(loaded), 2);
  });

  // Same-round usability (BGA forum p=256451): owner still has worker 2 in playRound.
  assert.equal(view.public.round, playRound);
  assert.equal(view.public.workers_placed[0], 1);
  const e022Free = (view.free_action_hints?.exchanges ?? []).find(isE022Free);
  assert.ok(e022Free, "E022 must be offered as a free action in the round it was played");
  const familyBefore = owner(view).family;
  view = await useGuestRoomUi(ctx, page);
  assert.equal(storedFood(view), 1, "1 stored food discarded");
  assert.equal(view.public.work_quota[0], familyBefore + 1, "guest grants +1 worker quota");
  assert.equal(owner(view).family, familyBefore, "permanent family size stays unchanged");
  assert.equal(view.public.card_uses.E022, 1);
  assert.equal((view.free_action_hints?.exchanges ?? []).some(isE022Free), false,
    "OncePerRound hides E022 after first use this round");

  // Direct second use in the same round must be rejected atomically.
  const snapUsed = view.public;
  const dup = await page.request.post(new URL("/api/free", BASE).href, {
    data: {action: e022Free},
  });
  assert.equal(dup.ok(), false, "E022 must reject a second use in the same round");
  await ctx.reload();
  view = await page.evaluate(() => state);
  assert.deepEqual(view.public, snapUsed);
  view = await replayExact(ctx, view, loaded => {
    assert.equal(storedFood(loaded), 1);
    assert.equal(loaded.public.work_quota[0], familyBefore + 1);
    assert.equal(loaded.public.card_uses.E022, 1);
  });

  // Advance to the next round: guest returns, round latch resets, stored food untouched.
  while (view.public.round === playRound) {
    if (view.harvest) {
      const preview = view.harvest.preview.players[0];
      assert.equal(storedFood(view), 1, "stored food is not used for feeding");
      view = await finishHarvest(api, view);
      assert.equal(owner(view).supply.food, Math.max(0, preview.supply.food - familyBefore * 2),
        "guest worker is exempt from harvest feeding");
    } else {
      const action = quiet(view);
      assert.ok(action);
      view = await api("/api/play", {space: action[0], detail: action[1]});
    }
  }
  assert.equal(owner(view).family, familyBefore);
  assert.equal(view.public.work_quota[0], familyBefore, "guest returned at round boundary");
  assert.equal(view.public.card_uses.E022, undefined, "round latch cleared");
  assert.equal(storedFood(view), 1);
  assert.equal((view.free_action_hints?.exchanges ?? []).some(isE022Free), true,
    "E022 is offered again in the next round");

  // Second use consumes the last stored food.
  const secondRound = view.public.round;
  view = await useGuestRoomUi(ctx, page);
  assert.equal(storedFood(view), 0);
  assert.equal(view.public.work_quota[0], familyBefore + 1);
  view = await replayExact(ctx, view, loaded => {
    assert.equal(storedFood(loaded), 0);
  });

  // Advance past secondRound: with 0 stored food E022 must be unavailable and rejected (E022-empty).
  while (view.public.round === secondRound) {
    if (view.harvest) view = await finishHarvest(api, view);
    else {
      const action = quiet(view);
      assert.ok(action);
      view = await api("/api/play", {space: action[0], detail: action[1]});
    }
  }
  assert.equal((view.free_action_hints?.exchanges ?? []).some(isE022Free), false,
    "E022 must not be offered when empty");
  const snapEmpty = view.public;
  const emptyTry = await page.request.post(new URL("/api/free", BASE).href, {
    data: {action: e022Free},
  });
  assert.equal(emptyTry.ok(), false, "E022 must reject activation with 0 stored food");
  await ctx.reload();
  assert.deepEqual(await page.evaluate(() => state.public), snapEmpty);
  assert.deepEqual(errors, []);
});

test("E022: harvest-round play keeps food choice live and zero-food play skips pause", {
  timeout: 180000,
}, async t => {
  // Sub-case A: harvest round (R4) final worker stages PostWorkSequence cleanly.
  const ctxA = await start(t, {
    players: 2,
    cardIds: ["E022", SETUP],
    definitions: {[SETUP]: setupOccupation(SETUP, {wood: 4, reed: 1, food: 14})},
  });
  let viewA = await playOccupation(ctxA, SETUP);
  const HARVEST_ROUNDS = [4, 7, 9, 11, 13, 14];
  viewA = await driveUntil(ctxA.api, viewA,
    v => HARVEST_ROUNDS.includes(v.public.round) &&
      v.public.workers_placed[0] === 1 &&
      (v.legal.includes("meeting_place") || v.legal.includes("major_improvement")) &&
      !v.decision && !v.harvest,
    quiet);
  const spaceA = ["meeting_place", "major_improvement"].find(s => viewA.legal.includes(s));
  const foodBeforeA = owner(viewA).supply.food;
  viewA = await playMinor(ctxA, "E022", spaceA);
  assert.equal(viewA.decision?.type, "choose_gain", "harvest-round E022 must not auto-place 0");
  assert.equal(viewA.decision.source_card, "E022");
  await ctxA.reload();
  await ctxA.page.waitForFunction(() => state?.decision?.type === "choose_gain" && !busy);
  assert.equal(await ctxA.page.locator("#saveGame").isDisabled(), true,
    "saving must be blocked while harvest-round E022 choice is staged");
  const placedA = await ctxA.uiPost("/api/decision",
    () => ctxA.page.locator("#chooseGainOption_1").click());
  assert.equal(placedA.ok, true, placedA.text);
  viewA = placedA.view;
  assert.equal(storedFood(viewA), 1);
  assert.ok(viewA.harvest, "round 4 harvest begins after food placement");
  assert.equal(viewA.harvest.preview.players[0].supply.food, foodBeforeA - 1,
    "stored food is excluded from harvest feeding supply");
  viewA = await finishHarvest(ctxA.api, viewA);
  assert.equal(storedFood(viewA), 1, "harvest feeding does not spend stored food");
  await replayExact(ctxA, viewA, loaded => assert.equal(storedFood(loaded), 1));
  assert.deepEqual(ctxA.errors, []);

  // Sub-case B: zero food in supply skips the on-play placement offer.
  const ctxB = await start(t, {
    players: 2,
    cardIds: ["E022", SETUP],
    definitions: {[SETUP]: setupOccupation(SETUP, {wood: 4, reed: 1})},
  });
  let viewB = await playOccupation(ctxB, SETUP);
  viewB = await driveUntil(ctxB.api, viewB,
    v => v.legal.includes("meeting_place") && !v.decision && !v.harvest,
    quietNoFood);
  assert.equal(owner(viewB).supply.food, 0);
  viewB = await playMinor(ctxB, "E022");
  assert.equal(viewB.decision, null, "zero-food E022 play must skip food placement pause");
  assert.ok(owner(viewB).played_cards.includes("E022"));
  assert.equal(storedFood(viewB), 0);
  await replayExact(ctxB, viewB);
  assert.deepEqual(ctxB.errors, []);
});
