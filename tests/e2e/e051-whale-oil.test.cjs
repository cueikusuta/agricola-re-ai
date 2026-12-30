"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  BASE, loadSaveText, owner, start,
} = require("./support/verify-batch2.cjs");
const {
  driveUntil, finishHarvest,
} = require("./support/verify-batch12.cjs");

// Real E051 鯨油 (Whale Oil), B121, and B107 from the compiled registry.
// No setup occupations, no state mutation: pure legal actions through Web UI.
// Printed/compiled contract under test:
// - Cost: 1 wood, 0 printed points.
// - Each time the owner uses Fishing, place 1 food from the general supply onto E051.
// - Before paying any occupation fee, copy E051's food count into the owner's
//   supply without removing counters from E051.
// - Replay validates saved E051 food reserve against the canonical event log.
//
// Notes / non-goals (recorded, not altered here):
// - Player-count eligibility 2/3/4 remains `unknown` in spec/ledger (untouched).
// - `src/on_play_real_actions.rs:427` (B003 Moonshine offer `can_pay`) passes
//   `None` for `card_counters`, disabling `#b003Pay` in `web/index.html:2024`
//   when relying solely on E051 food (deferred: 4 open PRs touch
//   `src/on_play_real_actions.rs`).
// - `web/index.html` renders `card_stacks`, not `card_accumulations`, and lacks
//   `cardNames` / `cardEffectLabel` entries for E051 (recorded P3).

const SAFE_SPACES = [
  "forest", "clay_pit", "reed_bank", "hollow", "copse", "grove",
  "western_quarry", "eastern_quarry", "resource_market", "day_laborer",
];

const actionPublic = view => view.harvest?.preview ?? view.public;
const actionOwner = view => actionPublic(view).players[0];
const e051Stock = (view, seat = 0) =>
  actionPublic(view).card_accumulations?.[String(seat)]?.E051?.food ?? 0;

function chooseSafeAvoiding(avoid = [], preferMeetingPlace = false) {
  return view => {
    const base = preferMeetingPlace ? ["meeting_place", ...SAFE_SPACES] : SAFE_SPACES;
    const space = base.find(id => !avoid.includes(id) && view.legal.includes(id));
    if (space) return [space, "None"];
    if (!avoid.includes("meeting_place") && view.legal.includes("meeting_place")) {
      return ["meeting_place", "None"];
    }
    if (!avoid.includes("fishing") && view.legal.includes("fishing")) {
      return ["fishing", "None"];
    }
    if (view.legal.includes("farmland")) {
      const cell = view.detail_hints?.farmland?.plow_cells?.[0];
      if (Number.isInteger(cell)) return ["farmland", {Plow: {cell}}];
    }
    if (view.legal.includes("traveling_players")) return ["traveling_players", "None"];
    return null;
  };
}

function countFishingEventsAfterE051(saved) {
  const events = saved.game.log.events;
  const playIndex = events.findIndex(event =>
    event.kind === "work" &&
    event.player === 0 &&
    event.payload?.Work?.action?.detail?.PlayMinor?.card_id === "E051");
  assert.ok(playIndex >= 0, "canonical event log must record playing E051");
  let ownerFishing = 0;
  let otherFishing = 0;
  for (const event of events.slice(playIndex + 1)) {
    if (event.kind === "work" && event.payload?.Work?.action?.space === "fishing") {
      if (event.player === 0) ownerFishing += 1;
      else otherFishing += 1;
    }
  }
  return {ownerFishing, otherFishing};
}

async function verifySaveReplay(ctx, expectedView, label) {
  const savedRaw = (await ctx.api("/api/save", {})).save_text;
  assert.equal(typeof savedRaw, "string", `${label}: save_text must be a string`);
  const saved = JSON.parse(savedRaw);
  assert.equal(typeof saved.game?.log?.integrity_hash, "string",
    `${label}: canonical save must carry an integrity_hash`);
  assert.ok(saved.game.log.integrity_hash.length > 0, `${label}: non-empty integrity_hash`);

  const restored = await loadSaveText(ctx, savedRaw);
  assert.deepEqual(restored.public, expectedView.public,
    `${label}: /api/load + reload must preserve public state`);

  const savedAgain = JSON.parse((await ctx.api("/api/save", {})).save_text);
  assert.deepEqual(savedAgain.game.public, saved.game.public,
    `${label}: re-saved public state must match`);
  assert.equal(savedAgain.game.log.integrity_hash, saved.game.log.integrity_hash,
    `${label}: re-saved integrity_hash must match`);
  return {savedRaw, saved};
}

test("E051 Whale Oil: genuine Web verification", {timeout: 360000}, async t => {
  await t.test("2p: shortage reject, UI Fishing counters, non-consuming copies (fee 0 & fee 1 from 0 food), replay & tamper reject", async t => {
    const ctx = await start(t, {players: 2, cardIds: ["E051", "B121", "B107"]});
    const {api, page, errors} = ctx;

    // Read-only registry check for 2/3/4p (does not alter eligibility metadata).
    for (const players of [2, 3, 4]) {
      const baseline = await api("/api/new", {players, seed: 1, budget: 1, preset: "implemented"});
      assert.ok(baseline.card_definitions.some(card => card.id === "E051"),
        `E051 must be present in implemented ${players}p card set`);
    }

    // Re-deal pure 2p game with real E051, B121, and B107 (no setup occupation).
    let view = await api("/api/new", {
      players: 2, seed: ctx.seed, budget: 1, card_set: ctx.deal.card_set,
    });
    assert.ok(["E051", "B121", "B107"].every(id => view.hand.includes(id)));

    // Shortage rejection at 0 wood must be atomic (wait in case CPU goes first).
    view = await driveUntil(api, view,
      v => !v.decision && !v.harvest &&
        v.legal.includes("meeting_place") && owner(v).supply.wood === 0,
      chooseSafeAvoiding(["forest", "copse", "grove", "resource_market", "fishing", "lessons"]));
    const rawBefore0 = (await api("/api/save", {})).save_text;
    assert.equal(owner(view).supply.wood, 0);
    const bad = await page.request.post(new URL("/api/play", BASE).href, {
      data: {space: "meeting_place", detail: {PlayMinor: {card_id: "E051"}}},
    });
    assert.equal(bad.ok(), false, "E051 rejected with 0 wood");
    assert.equal((await api("/api/save", {})).save_text, rawBefore0, "rejected play is atomic");

    // Take wood and play E051 through the rendered UI.
    view = await driveUntil(api, view,
      v => !v.decision && !v.harvest && v.legal.includes("forest"),
      chooseSafeAvoiding(["fishing", "lessons"]));
    view = await api("/api/play", {space: "forest", detail: "None"});
    view = await finishHarvest(api, view);

    view = await driveUntil(api, view,
      v => !v.decision && !v.harvest &&
        v.legal.includes("meeting_place") && owner(v).supply.wood >= 1,
      chooseSafeAvoiding(["fishing", "lessons"]));
    const beforeE051 = owner(view);
    await ctx.reload();
    await ctx.openSpace("meeting_place");
    await page.locator("#minor").selectOption("E051");
    const e051Played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
    assert.equal(e051Played.ok, true, e051Played.text);
    const afterE051 = actionOwner(e051Played.view);
    assert.ok(afterE051.played_cards.includes("E051"));
    assert.equal(afterE051.supply.wood, beforeE051.supply.wood - 1, "E051 pays exactly 1 wood");
    assert.equal(afterE051.card_points, beforeE051.card_points, "E051 has 0 printed points");
    assert.equal(e051Stock(e051Played.view, 0), 0, "E051 starts with 0 food counters");
    assert.equal(e051Stock(e051Played.view, 1), 0, "seat 1 has no E051 counters");
    view = await finishHarvest(api, e051Played.view);

    // Fishing #1 through rendered UI -> counter becomes 1.
    view = await driveUntil(api, view,
      v => !v.decision && !v.harvest && v.legal.includes("fishing"),
      v => chooseSafeAvoiding(["lessons"], v.public.start_player !== 0)(v), 600);
    const fishPile1 = view.public.accumulations.fishing ?? 0;
    const foodBeforeFish1 = owner(view).supply.food;
    const stockBeforeFish1 = e051Stock(view, 0);
    await ctx.reload();
    await ctx.openSpace("fishing");
    const fish1 = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
    assert.equal(fish1.ok, true, fish1.text);
    assert.equal(actionOwner(fish1.view).supply.food, foodBeforeFish1 + fishPile1,
      "Fishing grants its board food pile normally");
    assert.equal(e051Stock(fish1.view, 0), stockBeforeFish1 + 1,
      "Fishing places 1 food from general supply onto E051");
    assert.equal(actionPublic(fish1.view).card_accumulations?.["1"], undefined,
      "non-owner receives no card_accumulations");
    view = await finishHarvest(api, fish1.view);

    // Occupation #1 (B121, fee = 0) through rendered UI -> copies 1 food, counter remains 1.
    view = await driveUntil(api, view,
      v => !v.decision && !v.harvest && v.legal.includes("lessons") && v.hand.includes("B121"),
      chooseSafeAvoiding(["fishing"]), 600);
    const foodBeforeOcc1 = owner(view).supply.food;
    await ctx.reload();
    await ctx.openSpace("lessons");
    await page.locator("#occupation").selectOption("B121");
    const occ1 = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
    assert.equal(occ1.ok, true, occ1.text);
    assert.ok(actionOwner(occ1.view).played_cards.includes("B121"));
    assert.equal(actionOwner(occ1.view).supply.food, foodBeforeOcc1 + 1,
      "1st occupation (fee 0) still copies 1 food from E051 before payment");
    assert.equal(e051Stock(occ1.view, 0), 1, "E051 counter is NOT consumed");
    view = await finishHarvest(api, occ1.view);

    // Fishing #2 through rendered UI -> counter becomes 2.
    view = await driveUntil(api, view,
      v => !v.decision && !v.harvest && v.legal.includes("fishing"),
      v => chooseSafeAvoiding(["lessons"], v.public.start_player !== 0)(v), 600);
    const fishPile2 = view.public.accumulations.fishing ?? 0;
    const foodBeforeFish2 = owner(view).supply.food;
    await ctx.reload();
    await ctx.openSpace("fishing");
    const fish2 = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
    assert.equal(fish2.ok, true, fish2.text);
    assert.equal(actionOwner(fish2.view).supply.food, foodBeforeFish2 + fishPile2);
    assert.equal(e051Stock(fish2.view, 0), 2, "second Fishing raises E051 counter to 2");
    view = await finishHarvest(api, fish2.view);

    // Occupation #2 (B107, fee = 1) with 0 personal food -> still legal via E051!
    view = await driveUntil(api, view,
      v => !v.decision && !v.harvest && v.legal.includes("lessons") && v.hand.includes("B107"),
      chooseSafeAvoiding(["fishing"]), 600);
    const curFood = owner(view).supply.food;
    if (curFood > 0) {
      view = await api("/api/free", {
        action: {DiscardGood: {good: "food", quantity: curFood}},
      });
    }
    assert.equal(owner(view).supply.food, 0, "owner starts with 0 personal food");
    assert.ok(view.legal.includes("lessons"),
      "Lessons stays legal because E051 copies 2 food before paying the 1-food fee");
    assert.ok(view.detail_hints.lessons.occupations.includes("B107"),
      "B107 stays selectable in detail_hints with 0 personal food");
    await ctx.reload();
    await ctx.openSpace("lessons");
    await page.locator("#occupation").selectOption("B107");
    const occ2 = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
    assert.equal(occ2.ok, true, occ2.text);
    assert.ok(actionOwner(occ2.view).played_cards.includes("B107"));
    assert.equal(actionOwner(occ2.view).supply.food, 1,
      "0 personal + 2 copied from E051 - 1 occupation fee = 1");
    assert.equal(e051Stock(occ2.view, 0), 2, "E051 counter remains 2 (non-consuming)");
    assert.equal(actionPublic(occ2.view).card_accumulations?.["1"], undefined);
    view = await finishHarvest(api, occ2.view);

    // Verify canonical save/load/reload and Fishing event-log count (CPU Fishing must not add counters).
    const {savedRaw, saved} = await verifySaveReplay(ctx, view, "E051 2p");
    const {ownerFishing} = countFishingEventsAfterE051(saved);
    assert.equal(ownerFishing, 2, "exactly 2 owner Fishing actions logged after E051");
    assert.equal(e051Stock(view, 0), ownerFishing,
      "E051 counter equals owner Fishing count only (unaffected by any opponent Fishing)");

    // Tampered E051 counter in save JSON must be rejected by /api/load without altering live state.
    const tampered = JSON.parse(savedRaw);
    tampered.game.public.card_accumulations["0"].E051.food = 5;
    const tamperedRes = await page.request.post(new URL("/api/load", BASE).href, {
      headers: {"content-type": "application/json"},
      data: JSON.stringify(tampered),
    });
    const tamperedBody = await tamperedRes.text();
    assert.equal(tamperedRes.ok(), false, "tampered E051 food reserve must be rejected");
    assert.match(tamperedBody, /saved E051 food reserve/i, tamperedBody);
    const liveAfterReject = await (await page.request.get(new URL("/api/state", BASE).href)).json();
    assert.deepEqual(liveAfterReject.public, view.public, "rejected load leaves live state intact");
    assert.deepEqual(errors, []);
  });

  await t.test("3p ExtraLessons (fee 2): 0 personal food paid strictly from E051 counter of 2", async t => {
    const ctx = await start(t, {players: 3, cardIds: ["E051", "B121"]});
    const {api, page, errors} = ctx;
    let view = ctx.view;
    assert.ok(["E051", "B121"].every(id => view.hand.includes(id)));

    view = await driveUntil(api, view,
      v => !v.decision && !v.harvest && v.legal.includes("forest"),
      chooseSafeAvoiding(["fishing", "lessons", "extra_lessons"]));
    view = await api("/api/play", {space: "forest", detail: "None"});
    view = await finishHarvest(api, view);

    view = await driveUntil(api, view,
      v => !v.decision && !v.harvest &&
        v.legal.includes("meeting_place") && owner(v).supply.wood >= 1,
      chooseSafeAvoiding(["fishing", "lessons", "extra_lessons"]));
    await ctx.reload();
    await ctx.openSpace("meeting_place");
    await page.locator("#minor").selectOption("E051");
    const e051Played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
    assert.equal(e051Played.ok, true, e051Played.text);
    view = await finishHarvest(api, e051Played.view);

    // Take Fishing twice in 3p -> counter reaches 2.
    for (let i = 1; i <= 2; i++) {
      view = await driveUntil(api, view,
        v => !v.decision && !v.harvest && v.legal.includes("fishing"),
        v => chooseSafeAvoiding(["lessons", "extra_lessons"], v.public.start_player !== 0)(v), 600);
      await ctx.reload();
      await ctx.openSpace("fishing");
      const fished = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
      assert.equal(fished.ok, true, fished.text);
      assert.equal(e051Stock(fished.view, 0), i, `3p Fishing #${i} sets E051 counter to ${i}`);
      view = await finishHarvest(api, fished.view);
    }

    // Play B121 on 3p ExtraLessons (fee 2) with 0 personal food.
    view = await driveUntil(api, view,
      v => !v.decision && !v.harvest && v.legal.includes("extra_lessons") && v.hand.includes("B121"),
      v => chooseSafeAvoiding(["fishing", "lessons"], v.public.start_player !== 0)(v), 600);
    const curFood = owner(view).supply.food;
    if (curFood > 0) {
      view = await api("/api/free", {
        action: {DiscardGood: {good: "food", quantity: curFood}},
      });
    }
    assert.equal(owner(view).supply.food, 0, "3p owner has 0 personal food");
    assert.ok(view.legal.includes("extra_lessons"),
      "3p ExtraLessons (fee 2) stays legal via E051's 2 food counters");
    assert.ok(view.detail_hints.extra_lessons.occupations.includes("B121"),
      "B121 offered in ExtraLessons hints");
    await ctx.reload();
    await ctx.openSpace("extra_lessons");
    await page.locator("#occupation").selectOption("B121");
    const occ = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
    assert.equal(occ.ok, true, occ.text);
    assert.ok(actionOwner(occ.view).played_cards.includes("B121"));
    assert.equal(actionOwner(occ.view).supply.food, 0,
      "0 personal + 2 copied from E051 - 2 ExtraLessons fee = 0");
    assert.equal(e051Stock(occ.view, 0), 2, "E051 counter remains 2 (non-consuming)");
    assert.equal(actionPublic(occ.view).card_accumulations?.["1"], undefined);
    assert.equal(actionPublic(occ.view).card_accumulations?.["2"], undefined);
    view = await finishHarvest(api, occ.view);

    const {saved} = await verifySaveReplay(ctx, view, "E051 3p ExtraLessons");
    const {ownerFishing} = countFishingEventsAfterE051(saved);
    assert.equal(ownerFishing, 2);
    assert.equal(e051Stock(view, 0), ownerFishing);
    assert.deepEqual(errors, []);
  });
});
