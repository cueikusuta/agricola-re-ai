"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  BASE, driveUntil, finishHarvest, playMinor, playOccupation, saveReload, setupOccupation, start,
} = require("./support/verify-batch12.cjs");

const {openBrowser} = require("./optional-choice-helpers.cjs");

// E035 人間不信 (Misanthropy): minor improvement, cost 1 wood, 0 printed points,
// no prerequisite, at end scoring 2/3/5 bonus points for exactly 4/3/2 family
// members (5+ and 1 score 0). Dealt directly from preset:"implemented" with no
// card-definition override for E035.
const SETUP = "E2E_SETUP_E035";
const owner = v => v.public.players[0];
const rooms = p => p.farm.filter(c => c.tile === "Room").length;
const QUIET = [
  "day_laborer", "fishing", "meeting_place", "reed_bank", "clay_pit",
  "grain_seeds", "vegetable_seeds", "western_quarry", "eastern_quarry",
  "hollow", "traveling_players",
];
const QUIET_NO_WOOD = QUIET;
const QUIET_WITH_WOOD = [...QUIET, "forest", "copse", "grove"];

function pick(list) {
  return v => {
    const space = list.find(id => v.legal.includes(id));
    return space ? [space, "None"] : null;
  };
}

async function expectRejected(page, route, data) {
  const response = await page.request.post(new URL(route, BASE).href, {data});
  const text = await response.text();
  assert.equal(response.ok(), false, `${route} should reject: ${text.slice(0, 300)}`);
  return text;
}

function assertScore(v, family, bonus) {
  const p = owner(v);
  assert.equal(p.family, family, `expected family=${family}`);
  assert.ok(p.played_cards.includes("E035"), "E035 must stay in played_cards");
  const score = v.standings.scores[0];
  assert.equal(score.categories.cards, 0, "E035 has 0 printed points");
  assert.equal(score.categories.card_bonus, bonus, `E035 family=${family} bonus`);
  assert.equal(v.standings.scores[1].categories.card_bonus, 0, "opponent has no E035 bonus");
}

async function finishToEnd(api, view) {
  let v = view;
  for (let guard = 0; guard < 800 && !v.public.finished; guard++) {
    if (v.harvest) {
      v = await finishHarvest(api, v);
      continue;
    }
    assert.equal(v.decision, null, "no unexpected decision during quiet finish");
    const action = pick(QUIET_WITH_WOOD)(v);
    assert.ok(action, `a legal quiet action must exist at round ${v.public.round}`);
    v = await api("/api/play", {space: action[0], detail: action[1]});
  }
  assert.equal(v.public.finished, true, "must reach genuine R14 end scoring");
  return v;
}

test("E035: present in implemented preset for 2/3/4 players", {timeout: 120000}, async t => {
  const {page, errors} = await openBrowser(t);
  await page.goto(BASE);
  await page.waitForFunction(() => state !== null && !busy);
  for (const players of [2, 3, 4]) {
    const response = await page.request.post(new URL("/api/new", BASE).href, {
      data: {players, seed: 1, budget: 1, preset: "implemented"},
    });
    const text = await response.text();
    assert.equal(response.ok(), true, `${players}p /api/new: ${text.slice(0, 300)}`);
    const view = JSON.parse(text);
    const def = view.card_definitions.find(card => card.id === "E035");
    assert.ok(def, `E035 must be dealt from implemented preset at ${players}p`);
    assert.equal(def.kind, "minor_improvement");
    assert.deepEqual(def.cost, [["wood", 1]]);
    assert.equal(def.points, 0);
    assert.deepEqual(def.effects, [{EndGameBonus: {rule: "exact_family_members"}}]);
  }
  assert.deepEqual(errors, []);
});

test("E035: wood cost gate, family=2 final +5 bonus, and save/reload", {timeout: 360000}, async t => {
  const setup = setupOccupation(SETUP, {food: 40});
  const ctx = await start(t, {
    players: 2, cardIds: ["E035", SETUP], definitions: {[SETUP]: setup},
  });
  const {api, page, errors} = ctx;
  const ready = x => !x.decision && !x.harvest && x.public.active_player === 0 &&
    x.public.workers_placed[0] === 0;
  let v = await driveUntil(api, ctx.view, x => ready(x) && x.legal.includes("meeting_place"), pick(QUIET_NO_WOOD), 200);
  assert.equal(owner(v).supply.wood, 0, "starts without wood");
  await expectRejected(page, "/api/play", {
    space: "meeting_place", detail: {PlayMinor: {card_id: "E035"}},
  });
  const afterReject = await ctx.api("/api/save", {});
  const afterRejectGame = JSON.parse(afterReject.save_text).game;
  assert.ok(afterRejectGame.cards.hands[0].includes("E035"), "rejected play keeps E035 in hand");
  assert.equal(afterRejectGame.public.players[0].played_cards.includes("E035"), false);

  v = await playOccupation(ctx, SETUP);
  v = await driveUntil(api, v, x => ready(x) && owner(x).supply.wood >= 1, pick(["forest", "copse", "grove", ...QUIET_NO_WOOD]), 200);
  v = await driveUntil(api, v, x => ready(x) && x.legal.includes("meeting_place") && x.hand.includes("E035"), pick(QUIET_NO_WOOD), 200);
  const before = owner(v);
  v = await playMinor(ctx, "E035");
  assert.equal(v.decision, null);
  assert.equal(owner(v).supply.wood, before.supply.wood - 1, "E035 costs exactly one wood");
  assert.equal(owner(v).card_points, before.card_points, "E035 has 0 printed points");
  assert.equal(v.hand.includes("E035"), false);
  assertScore(v, 2, 5);

  v = await finishToEnd(api, v);
  assertScore(v, 2, 5);
  await saveReload(ctx, restored => {
    assert.equal(restored.public.finished, true);
    assert.deepEqual(restored.public, v.public);
    assert.deepEqual(restored.standings, v.standings);
    assertScore(restored, 2, 5);
  });
  assert.deepEqual(errors, []);
});

test("E035: real growth 2->3->4->5 scores +5/+3/+2/0 and persists at game end", {timeout: 360000}, async t => {
  const setup = setupOccupation(SETUP, {wood: 20, reed: 10, food: 80});
  const ctx = await start(t, {
    players: 2, cardIds: ["E035", SETUP], definitions: {[SETUP]: setup},
  });
  const {api, page, errors} = ctx;
  const ready = x => !x.decision && !x.harvest && x.public.active_player === 0;
  const wait = (cur, pred) => driveUntil(api, cur, x => ready(x) && pred(x), pick(QUIET_WITH_WOOD), 600);

  let v = await playOccupation(ctx, SETUP);
  v = await wait(v, x => x.legal.includes("meeting_place") && x.hand.includes("E035"));
  const beforePlay = owner(v);
  v = await playMinor(ctx, "E035");
  assert.equal(owner(v).supply.wood, beforePlay.supply.wood - 1);
  assertScore(v, 2, 5);

  // Build rooms 3, 4, and 5 via Web UI so growth spaces are always reachable
  // without relying on late-stage FamilyGrowthNoRoom timing.
  for (let targetRooms = 3; targetRooms <= 5; targetRooms++) {
    v = await wait(v, x => x.legal.includes("farm_expansion") &&
      (x.detail_hints?.farm_expansion?.room_cells?.length ?? 0) > 0);
    const cell = v.detail_hints.farm_expansion.room_cells[0];
    const before = owner(v);
    await ctx.reload();
    await ctx.openSpace("farm_expansion");
    await page.locator("#rooms").fill(String(cell));
    const built = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
    assert.equal(built.ok, true, built.text);
    v = built.view;
    assert.equal(rooms(owner(v)), targetRooms);
    assert.equal(owner(v).supply.wood, before.supply.wood - 5);
    assert.equal(owner(v).supply.reed, before.supply.reed - 2);
  }

  for (const [targetFamily, expectedBonus] of [[3, 3], [4, 2], [5, 0]]) {
    v = await wait(v, x =>
      x.legal.includes("family_growth_with_room") || x.legal.includes("family_growth_no_room"));
    const space = v.legal.includes("family_growth_with_room")
      ? "family_growth_with_room"
      : "family_growth_no_room";
    v = await api("/api/play", {space, detail: "None"});
    // Score both right after placement (newborn present) and after next round
    // rollover (adult family member) when the game has not ended yet.
    assertScore(v, targetFamily, expectedBonus);
    const grownRound = v.public.round;
    if (grownRound < 14) {
      v = await wait(v, x => x.public.round > grownRound);
      assert.equal(owner(v).newborns, 0, "newborn becomes adult next round");
      assertScore(v, targetFamily, expectedBonus);
    }
  }

  v = await finishToEnd(api, v);
  assertScore(v, 5, 0);
  await saveReload(ctx, restored => {
    assert.equal(restored.public.finished, true);
    assert.deepEqual(restored.public, v.public);
    assert.deepEqual(restored.standings, v.standings);
    assertScore(restored, 5, 0);
  });
  assert.deepEqual(errors, []);
});
