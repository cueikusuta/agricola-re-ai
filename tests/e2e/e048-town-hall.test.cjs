"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  BASE, loadSaveText, owner, start,
} = require("./support/verify-batch2.cjs");
const {
  driveUntil, finishHarvest, setupOccupation,
} = require("./support/verify-batch12.cjs");

// Real E048 町役場 (Town Hall) from the compiled registry.
// Printed/compiled contract under test: cost 2 wood + 2 clay, 2 printed points;
// during each harvest feeding phase, gain +1 food in a clay house, +2 food in
// a stone house, and +0 food in a wood house.
//
// Notes / non-goals (recorded, not altered here):
// - `data/bga-card-specs/E048.json` remains `needs_resolution` and
//   `docs/bga-card-shards/issue-225-holds.csv` row 68 stays untouched (play.cost
//   wiki column ambiguity; player-count eligibility 2/3/4 remains `unknown`).
// - During `harvest.phase === "feeding"`, `src/web.rs` quotes
//   `project_harvest_after_preparation(None)` (field phase only, before
//   `apply_automatic_feeding_gains`), so automatic feeding gains appear once
//   feeding resolves (in `harvest.phase === "breeding"` preview and settled
//   `view.public`), not in the initial feeding preview (recorded P2).
// - `web/index.html` lacks a `cardNames` entry for E048 and a `cardEffectLabel`
//   arm for `HarvestFeedingGainIfHouse` (recorded P3).

const HARVEST_ROUNDS = new Set([4, 7, 9, 11, 13, 14]);
const NON_FOOD_SAFE_SPACES = [
  "forest", "clay_pit", "reed_bank", "hollow", "copse", "grove",
  "western_quarry", "eastern_quarry", "resource_market", "meeting_place",
];
const FEED_STORED_ONLY = {
  priorities: ["stored_food"],
  preserve_pairs_first: true,
  extra_crafting: [],
};

const actionPublic = view => view.harvest?.preview ?? view.public;
const actionOwner = view => actionPublic(view).players[0];

function chooseNonFoodSafe(view, {preferMeetingPlace = false, allowFoodFallback = false} = {}) {
  const candidates = preferMeetingPlace
    ? ["meeting_place", ...NON_FOOD_SAFE_SPACES.filter(s => s !== "meeting_place")]
    : NON_FOOD_SAFE_SPACES;
  const space = candidates.find(id => view.legal.includes(id));
  if (space) return [space, "None"];
  if (view.legal.includes("farmland")) {
    const cell = view.detail_hints?.farmland?.plow_cells?.[0];
    if (Number.isInteger(cell)) return ["farmland", {Plow: {cell}}];
  }
  if (allowFoodFallback) {
    for (const fallback of ["day_laborer", "fishing", "traveling_players"]) {
      if (view.legal.includes(fallback)) return [fallback, "None"];
    }
  }
  return null;
}

async function trimFoodTo(api, view, target) {
  const cur = owner(view).supply.food;
  if (cur <= target) return view;
  const next = await api("/api/free", {
    action: {DiscardGood: {good: "food", quantity: cur - target}},
  });
  assert.equal(owner(next).supply.food, target, `trimmed food to ${target}`);
  return next;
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
  return saved;
}

async function settleHarvestCheckingBonus(api, view, expectedBonus, label, {exactDeficit = null} = {}) {
  assert.equal(view.harvest?.phase, "feeding", `${label}: expected feeding phase`);
  const owed = view.feeding_hints?.owed_food;
  assert.equal(owed, 4, `${label}: family of 2 owes exactly 4 food`);
  const preFeedingOwner = view.harvest.preview.players[0];
  const beforeFood = preFeedingOwner.supply.food;
  const beforeBegging = preFeedingOwner.begging;
  if (exactDeficit !== null) {
    assert.equal(beforeFood, exactDeficit,
      `${label}: expected exact pre-feeding food ${exactDeficit}`);
  }
  const available = beforeFood + expectedBonus;
  const expectedFood = Math.max(0, available - owed);
  const expectedBegging = beforeBegging + Math.max(0, owed - available);

  let current = await api("/api/harvest", {feeding: FEED_STORED_ONLY});
  assert.equal(current.harvest?.phase, "breeding", `${label}: expected breeding preview after feeding`);
  const previewAfter = current.harvest.preview.players[0];
  assert.equal(previewAfter.supply.food, expectedFood,
    `${label}: breeding preview food = max(0, ${beforeFood} + ${expectedBonus} - ${owed})`);
  assert.equal(previewAfter.begging, expectedBegging,
    `${label}: breeding preview begging reflects E048 bonus ${expectedBonus}`);

  current = await api("/api/harvest", {breeding: {births: []}});
  assert.equal(current.harvest, null, `${label}: harvest settled`);
  assert.equal(current.decision, null, `${label}: no unexpected decision after harvest`);
  const settled = current.public.players[0];
  assert.equal(settled.supply.food, expectedFood,
    `${label}: settled food matches breeding preview`);
  assert.equal(settled.begging, expectedBegging,
    `${label}: settled begging matches breeding preview`);
  return current;
}

test("E048 Town Hall: genuine Web verification", {timeout: 360000}, async t => {
  await t.test("pool presence, shortage rejections, pure UI play, wood-house harvest (+0) and replay", async t => {
    const ctx = await start(t, {players: 2, cardIds: ["E048"]});
    const {api, page, errors} = ctx;

    // Read-only registry check for 2/3/4p (does not alter eligibility metadata).
    for (const players of [2, 3, 4]) {
      const baseline = await api("/api/new", {players, seed: 1, budget: 1, preset: "implemented"});
      assert.ok(baseline.card_definitions.some(card => card.id === "E048"),
        `E048 must be present in implemented ${players}p card set`);
    }

    // Re-deal pure 2p game with real E048 (no setup occupation).
    const deal = await api("/api/new", {
      players: 2, seed: ctx.seed, budget: 1, card_set: ctx.deal.card_set,
    });
    assert.ok(deal.hand.includes("E048"), "E048 dealt to seat 0 hand");
    let view = deal;

    // Negative 1: 0 wood, 0 clay -> rejected atomically (wait in case CPU goes first).
    view = await driveUntil(api, view,
      v => !v.decision && !v.harvest &&
        v.legal.includes("meeting_place") &&
        owner(v).supply.wood < 2 && owner(v).supply.clay < 2,
      v => {
        const safe = ["reed_bank", "farmland", "day_laborer", "fishing", "traveling_players"];
        const space = safe.find(id => id !== "farmland" && v.legal.includes(id));
        if (space) return [space, "None"];
        if (v.legal.includes("farmland")) {
          const cell = v.detail_hints?.farmland?.plow_cells?.[0];
          if (Number.isInteger(cell)) return ["farmland", {Plow: {cell}}];
        }
        return chooseNonFoodSafe(v, {allowFoodFallback: true});
      });
    const rawBefore0 = (await api("/api/save", {})).save_text;
    assert.ok(view.legal.includes("meeting_place") && owner(view).supply.wood < 2 && owner(view).supply.clay < 2);
    const bad0 = await page.request.post(new URL("/api/play", BASE).href, {
      data: {space: "meeting_place", detail: {PlayMinor: {card_id: "E048"}}},
    });
    assert.equal(bad0.ok(), false, "E048 rejected with 0 wood / 0 clay");
    assert.equal((await api("/api/save", {})).save_text, rawBefore0, "rejected play is atomic");

    // Take wood so we have wood >= 2 and clay < 2, then verify partial shortage rejection.
    view = await driveUntil(api, view,
      v => !v.decision && !v.harvest && v.legal.includes("forest"),
      v => chooseNonFoodSafe(v, {allowFoodFallback: true}));
    view = await api("/api/play", {space: "forest", detail: "None"});
    view = await finishHarvest(api, view);
    view = await driveUntil(api, view,
      v => !v.decision && !v.harvest &&
        v.legal.includes("meeting_place") &&
        owner(v).supply.wood >= 2 && owner(v).supply.clay < 2,
      v => {
        if (v.legal.includes("forest") && owner(v).supply.wood < 2) return ["forest", "None"];
        const noClay = ["reed_bank", "forest", "copse", "grove", "day_laborer", "fishing", "traveling_players"];
        const space = noClay.find(id => v.legal.includes(id));
        return space ? [space, "None"] : chooseNonFoodSafe(v, {allowFoodFallback: true});
      });
    const rawBeforePartial = (await api("/api/save", {})).save_text;
    const badPartial = await page.request.post(new URL("/api/play", BASE).href, {
      data: {space: "meeting_place", detail: {PlayMinor: {card_id: "E048"}}},
    });
    assert.equal(badPartial.ok(), false, "E048 rejected when clay < 2 even with wood >= 2");
    assert.equal((await api("/api/save", {})).save_text, rawBeforePartial, "partial rejection is atomic");

    // Gather clay legally until >= 2 wood and >= 2 clay, then play E048 through the rendered UI.
    view = await driveUntil(api, view,
      v => !v.decision && !v.harvest &&
        v.legal.includes("meeting_place") &&
        v.hand.includes("E048") &&
        owner(v).supply.wood >= 2 && owner(v).supply.clay >= 2,
      v => {
        if (owner(v).supply.wood < 2 && v.legal.includes("forest")) return ["forest", "None"];
        if (owner(v).supply.clay < 2 && v.legal.includes("clay_pit")) return ["clay_pit", "None"];
        return chooseNonFoodSafe(v, {
          preferMeetingPlace: v.public.start_player !== 0 && owner(v).supply.clay < 2,
          allowFoodFallback: true,
        });
      }, 600);
    assert.ok(owner(view).supply.wood >= 2 && owner(view).supply.clay >= 2);
    const beforePlay = owner(view);
    await ctx.reload();
    await ctx.openSpace("meeting_place");
    await page.locator("#minor").selectOption("E048");
    const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
    assert.equal(played.ok, true, played.text);
    const afterPlay = actionOwner(played.view);
    assert.ok(afterPlay.played_cards.includes("E048"), "E048 entered played area");
    assert.equal(afterPlay.supply.wood, beforePlay.supply.wood - 2, "paid 2 wood");
    assert.equal(afterPlay.supply.clay, beforePlay.supply.clay - 2, "paid 2 clay");
    assert.equal(afterPlay.card_points, beforePlay.card_points + 2, "gained 2 printed points");
    assert.equal(afterPlay.house, "wood", "still in a wood house");
    assert.equal(played.view.public.players[1].played_cards.includes("E048"), false);

    // Wait for a harvest while in a wood house (trim to 4 only if above 4 on a non-food last worker).
    view = await finishHarvest(api, played.view);
    while (!view.harvest) {
      assert.equal(view.decision, null, "no unexpected decision before wood harvest");
      assert.equal(view.public.finished, false, "game must not end before wood harvest");
      if (HARVEST_ROUNDS.has(view.public.round) &&
          view.public.workers_placed[0] === owner(view).family - 1) {
        view = await trimFoodTo(api, view, 4);
      }
      const action = owner(view).supply.food < 4
        ? chooseNonFoodSafe(view, {allowFoodFallback: true})
        : chooseNonFoodSafe(view);
      assert.ok(action, `no legal action at round ${view.public.round}`);
      view = await api("/api/play", {space: action[0], detail: action[1]});
    }
    assert.equal(owner(view).house, "wood");
    view = await settleHarvestCheckingBonus(api, view, 0, "E048 wood house harvest");

    const saved = await verifySaveReplay(ctx, view, "E048 wood house");
    assert.ok(
      saved.game.log.events.some(event =>
        event.kind === "work" &&
        event.player === 0 &&
        event.payload?.Work?.action?.detail?.PlayMinor?.card_id === "E048"),
      "canonical event log records seat 0 playing E048");
    assert.deepEqual(errors, []);
  });

  await t.test("clay (+1) and stone (+2) harvests via real renovations with exact zero-begging boundaries", async t => {
    const SETUP = "E2E_SETUP_E048";
    const setup = setupOccupation(SETUP, {wood: 2, clay: 4, reed: 2, stone: 2, food: 20});
    const ctx = await start(t, {
      players: 2, cardIds: ["E048", SETUP], definitions: {[SETUP]: setup},
    });
    const {api, page, errors} = ctx;

    // Play explicit setup occupation and real E048 through the rendered UI.
    let view = await driveUntil(api, ctx.view,
      v => !v.decision && !v.harvest && v.legal.includes("lessons") && v.hand.includes(SETUP),
      v => chooseNonFoodSafe(v));
    await ctx.reload();
    await ctx.openSpace("lessons");
    await page.locator("#occupation").selectOption(SETUP);
    const setupPlayed = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
    assert.equal(setupPlayed.ok, true, setupPlayed.text);
    view = await finishHarvest(api, setupPlayed.view);

    view = await driveUntil(api, view,
      v => !v.decision && !v.harvest && v.legal.includes("meeting_place") && v.hand.includes("E048"),
      v => chooseNonFoodSafe(v));
    const beforeE048 = owner(view);
    await ctx.reload();
    await ctx.openSpace("meeting_place");
    await page.locator("#minor").selectOption("E048");
    const e048Played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
    assert.equal(e048Played.ok, true, e048Played.text);
    const afterE048 = actionOwner(e048Played.view);
    assert.ok(afterE048.played_cards.includes("E048"));
    assert.equal(afterE048.supply.wood, beforeE048.supply.wood - 2);
    assert.equal(afterE048.supply.clay, beforeE048.supply.clay - 2);
    assert.equal(afterE048.card_points, beforeE048.card_points + 2);
    view = await finishHarvest(api, e048Played.view);

    // Renovate Wood -> Clay via rendered UI.
    view = await driveUntil(api, view,
      v => !v.decision && !v.harvest &&
        v.legal.includes("house_redevelopment") && owner(v).house === "wood",
      v => chooseNonFoodSafe(v, {
        preferMeetingPlace: v.public.round >= 5 && v.public.start_player !== 0,
      }), 600);
    assert.ok(view.legal.includes("house_redevelopment"), "house_redevelopment must be reachable");
    await ctx.reload();
    await ctx.openSpace("house_redevelopment");
    const toClay = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
    assert.equal(toClay.ok, true, toClay.text);
    assert.equal(actionOwner(toClay.view).house, "clay", "house renovated from wood to clay");
    view = await finishHarvest(api, toClay.view);

    // Clay house harvest: trim to exactly 3 food on last worker turn so +1 prevents begging.
    let clayTrimmed = false;
    while (!view.harvest) {
      assert.equal(view.decision, null, "no unexpected decision before clay harvest");
      assert.equal(view.public.finished, false, "game must not end before clay harvest");
      if (HARVEST_ROUNDS.has(view.public.round) &&
          view.public.workers_placed[0] === owner(view).family - 1) {
        view = await trimFoodTo(api, view, 3);
        clayTrimmed = owner(view).supply.food === 3;
      }
      const action = chooseNonFoodSafe(view);
      assert.ok(action, `no safe non-food action at round ${view.public.round}`);
      view = await api("/api/play", {space: action[0], detail: action[1]});
    }
    assert.equal(owner(view).house, "clay");
    assert.equal(view.public.players[1].played_cards.includes("E048"), false);
    view = await settleHarvestCheckingBonus(api, view, 1, "E048 clay house harvest",
      {exactDeficit: clayTrimmed ? 3 : null});
    await verifySaveReplay(ctx, view, "E048 clay house");

    // Ensure at least 2 food remains before the stone harvest exact-deficit check.
    view = await driveUntil(api, view,
      v => !v.decision && !v.harvest &&
        v.legal.includes("house_redevelopment") && owner(v).house === "clay",
      v => chooseNonFoodSafe(v, {
        preferMeetingPlace: v.public.start_player !== 0,
        allowFoodFallback: owner(v).supply.food < 2,
      }), 600);
    assert.ok(view.legal.includes("house_redevelopment"), "second house_redevelopment reachable");
    await ctx.reload();
    await ctx.openSpace("house_redevelopment");
    const toStone = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
    assert.equal(toStone.ok, true, toStone.text);
    assert.equal(actionOwner(toStone.view).house, "stone", "house renovated from clay to stone");
    view = await finishHarvest(api, toStone.view);

    // Ensure >= 2 food before stone harvest (day_laborer/fishing if depleted after clay harvest).
    let stoneTrimmed = false;
    while (!view.harvest) {
      assert.equal(view.decision, null, "no unexpected decision before stone harvest");
      assert.equal(view.public.finished, false, "game must not end before stone harvest");
      const needFood = owner(view).supply.food < 2;
      if (!needFood && HARVEST_ROUNDS.has(view.public.round) &&
          view.public.workers_placed[0] === owner(view).family - 1) {
        view = await trimFoodTo(api, view, 2);
        stoneTrimmed = owner(view).supply.food === 2;
      }
      const action = needFood
        ? ["day_laborer", "fishing", "traveling_players"]
            .filter(id => view.legal.includes(id))
            .map(id => [id, "None"])[0] ?? chooseNonFoodSafe(view)
        : chooseNonFoodSafe(view);
      assert.ok(action, `no legal action at round ${view.public.round}`);
      view = await api("/api/play", {space: action[0], detail: action[1]});
    }
    assert.equal(owner(view).house, "stone");
    assert.equal(view.public.players[1].played_cards.includes("E048"), false);
    view = await settleHarvestCheckingBonus(api, view, 2, "E048 stone house harvest",
      {exactDeficit: stoneTrimmed ? 2 : null});
    await verifySaveReplay(ctx, view, "E048 stone house");
    assert.deepEqual(errors, []);
  });
});
