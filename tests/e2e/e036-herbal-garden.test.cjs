"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  BASE, driveUntil, finishHarvest, playMinor, playOccupation, saveReload, setupOccupation, start,
} = require("./support/verify-batch12.cjs");
const {openBrowser} = require("./optional-choice-helpers.cjs");

// E036 ハーブ園 (Herbal Garden): minor improvement, cost 1 wood, prerequisite
// 1 pasture, 2 printed points, "From now on, at least one of your pastures
// must contain no animals." Verified directly from preset:"implemented" with
// no card-definition override for E036.
const SETUP = "E2E_SETUP_E036";
const owner = v => v.public.players[0];
const emptyPastures = p => p.pastures.filter(pasture => pasture.quantity === 0).length;
const QUIET = [
  "day_laborer", "fishing", "meeting_place", "reed_bank", "clay_pit",
  "grain_seeds", "vegetable_seeds", "western_quarry", "eastern_quarry",
  "hollow", "traveling_players", "forest", "copse", "grove",
];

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

async function readSavedGame(ctx) {
  const saved = await ctx.api("/api/save", {});
  assert.equal(typeof saved.save_text, "string");
  return JSON.parse(saved.save_text).game;
}

test("E036: present in implemented preset for 2/3/4 players", {timeout: 120000}, async t => {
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
    const def = view.card_definitions.find(card => card.id === "E036");
    assert.ok(def, `E036 must be dealt from implemented preset at ${players}p`);
    assert.equal(def.kind, "minor_improvement");
    assert.deepEqual(def.cost, [["wood", 1]]);
    assert.equal(def.points, 2);
    assert.deepEqual(def.effects, [
      {Prerequisite: {rule: {pasture_count: 1}}},
      {Passive: {rule: "require_empty_pasture"}},
    ]);
  }
  assert.deepEqual(errors, []);
});

test("E036: prerequisites, live empty-pasture enforcement, breeding, and replay", {timeout: 360000}, async t => {
  const setup = setupOccupation(SETUP, {wood: 25, food: 60});
  const ctx = await start(t, {
    players: 2, cardIds: ["E036", SETUP], definitions: {[SETUP]: setup},
  });
  const {api, page, errors} = ctx;
  const ready = x => !x.decision && !x.harvest && x.public.active_player === 0;
  const wait = (cur, pred) => driveUntil(api, cur, x => ready(x) && pred(x), pick(QUIET), 600);

  let v = await playOccupation(ctx, SETUP);

  // 1. Zero pastures: playing E036 must be rejected atomically.
  v = await wait(v, x => x.legal.includes("meeting_place") && owner(x).pastures.length === 0);
  const woodBefore0 = owner(v).supply.wood;
  await expectRejected(page, "/api/play", {
    space: "meeting_place", detail: {PlayMinor: {card_id: "E036"}},
  });
  const gameAfter0 = await readSavedGame(ctx);
  assert.ok(gameAfter0.cards.hands[0].includes("E036"));
  assert.equal(gameAfter0.public.players[0].supply.wood, woodBefore0);
  assert.equal(gameAfter0.public.players[0].must_have_empty_pasture ?? 0, 0);

  // 2. One occupied pasture (no empty pasture): playing E036 must be rejected atomically.
  v = await wait(v, x => x.legal.includes("fencing"));
  v = await api("/api/play", {space: "fencing", detail: {Fence: {pastures: [[2, 3]]}}});
  assert.equal(owner(v).pastures.length, 1);
  const occupiedId = owner(v).pastures[0].id;

  v = await wait(v, x => x.legal.includes("sheep_market") &&
    (x.public.animal_accumulations.sheep_market ?? 0) >= 1);
  const pile1 = v.public.animal_accumulations.sheep_market;
  await ctx.reload();
  await ctx.openSpace("sheep_market");
  await page.locator("#animalPastures").fill(`${occupiedId}:1`);
  await page.locator("#discard").fill(String(pile1 - 1));
  const placed1 = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(placed1.ok, true, placed1.text);
  v = placed1.view;
  assert.equal(emptyPastures(owner(v)), 0);

  v = await wait(v, x => x.legal.includes("meeting_place"));
  const woodBeforeOcc = owner(v).supply.wood;
  await expectRejected(page, "/api/play", {
    space: "meeting_place", detail: {PlayMinor: {card_id: "E036"}},
  });
  const gameAfterOcc = await readSavedGame(ctx);
  assert.ok(gameAfterOcc.cards.hands[0].includes("E036"));
  assert.equal(gameAfterOcc.public.players[0].supply.wood, woodBeforeOcc);
  assert.equal(gameAfterOcc.public.players[0].must_have_empty_pasture ?? 0, 0);

  // 3. Add a second empty pasture [7, 8] (cap 4, shares 2 edges -> 4 wood) and
  // play E036 through the real Web UI.
  v = await wait(v, x => x.legal.includes("fencing"));
  v = await api("/api/play", {space: "fencing", detail: {Fence: {pastures: [[2, 3], [7, 8]]}}});
  assert.equal(owner(v).pastures.length, 2);
  const occupied = owner(v).pastures.find(p => p.quantity === 1);
  const empty = owner(v).pastures.find(p => p.quantity === 0);
  assert.ok(occupied && empty, "must have one occupied and one empty pasture");
  const occId = occupied.id;
  const emptyId = empty.id;

  v = await wait(v, x => x.legal.includes("meeting_place"));
  const beforePlay = owner(v);
  v = await playMinor(ctx, "E036");
  const afterPlay = owner(v);
  assert.equal(v.decision, null);
  assert.ok(afterPlay.played_cards.includes("E036"));
  assert.equal(afterPlay.supply.wood, beforePlay.supply.wood - 1, "E036 costs 1 wood");
  assert.equal(afterPlay.card_points, beforePlay.card_points + 2, "E036 is worth 2 points");
  assert.equal(v.standings.scores[0].categories.cards, 2);
  assert.equal(afterPlay.must_have_empty_pasture, 1);
  assert.equal(v.hand.includes("E036"), false);

  // 4. Ongoing market placement: filling the last empty pasture is rejected
  // atomically; adding to the already-occupied pasture succeeds.
  v = await wait(v, x => x.legal.includes("sheep_market") &&
    (x.public.animal_accumulations.sheep_market ?? 0) >= 1);
  const pile2 = v.public.animal_accumulations.sheep_market;
  await expectRejected(page, "/api/play", {
    space: "sheep_market",
    detail: {
      Animals: {
        animal: "sheep",
        to_pastures: [[emptyId, 1]],
        to_stables: [],
        pet: false,
        cook: 0,
        discard: pile2 - 1,
      },
    },
  });
  const afterBadSheep = await readSavedGame(ctx);
  assert.equal(afterBadSheep.public.animal_accumulations.sheep_market, pile2);
  assert.equal(
    afterBadSheep.public.players[0].pastures.find(p => p.id === emptyId).quantity, 0);

  await ctx.reload();
  await ctx.openSpace("sheep_market");
  await page.locator("#animalPastures").fill(`${occId}:1`);
  await page.locator("#discard").fill(String(pile2 - 1));
  const placed2 = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(placed2.ok, true, placed2.text);
  v = placed2.view;
  assert.equal(owner(v).pastures.find(p => p.id === occId).quantity, 2);
  assert.equal(owner(v).pastures.find(p => p.id === emptyId).quantity, 0);

  // 5. Ongoing harvest breeding & rearrangement enforcement:
  // drive until breeding phase with 2 sheep in occId (cap 4).
  for (let step = 0; step < 600; step++) {
    if (v.harvest?.phase === "breeding") break;
    if (v.harvest?.phase === "feeding") {
      v = await api("/api/harvest", {
        feeding: {
          priorities: ["stored_food", "joinery", "pottery", "basketry", "vegetables",
            "grain", "sheep", "boar", "cattle"],
          preserve_pairs_first: true,
          extra_crafting: [],
        },
      });
      continue;
    }
    assert.equal(v.public.finished, false, "must reach a breeding phase before game end");
    assert.equal(v.decision, null);
    const action = pick(QUIET)(v);
    assert.ok(action);
    v = await api("/api/play", {space: action[0], detail: action[1]});
  }
  assert.equal(v.harvest?.phase, "breeding");

  // Newborn targeting the only empty pasture must be rejected.
  await expectRejected(page, "/api/harvest", {
    breeding: {births: [{species: "sheep", destination: {Pasture: emptyId}}]},
  });
  // Rearranging 1 sheep into each pasture (0 empty) must be rejected.
  await expectRejected(page, "/api/harvest", {
    breeding: {
      before_birth: {
        pasture: [[occId, "sheep", 1], [emptyId, "sheep", 1]],
        stables: [], stable_extras: [], pet: null, cards: [],
      },
      births: [{species: "sheep", destination: "Discard"}],
    },
  });
  // Legal swap moving all sheep to emptyId (leaving occId empty) and keeping
  // the newborn in emptyId (cap 4) succeeds.
  v = await api("/api/harvest", {
    breeding: {
      before_birth: {
        pasture: [[occId, null, 0], [emptyId, "sheep", 2]],
        stables: [], stable_extras: [], pet: null, cards: [],
      },
      births: [{species: "sheep", destination: {Pasture: emptyId}}],
    },
  });
  assert.equal(owner(v).pastures.find(p => p.id === occId).quantity, 0);
  assert.equal(owner(v).pastures.find(p => p.id === emptyId).quantity, 3);
  assert.equal(emptyPastures(owner(v)), 1);

  // 6. Save/reload preserves state and illegal fencing fails atomically.
  await saveReload(ctx, restored => {
    assert.equal(restored.public.players[0].must_have_empty_pasture, 1);
    assert.ok(restored.public.players[0].played_cards.includes("E036"));
    assert.deepEqual(restored.public, v.public);
    assert.deepEqual(restored.standings, v.standings);
  });

  v = await wait(v, x => x.legal.includes("fencing"));
  const woodBeforeFence = owner(v).supply.wood;
  await expectRejected(page, "/api/play", {
    space: "fencing",
    detail: {
      FenceDetailed: {
        pastures: [[2, 3], [7, 8], [12]],
        occupancy: [
          {animal: "sheep", quantity: 1},
          {animal: "sheep", quantity: 1},
          {animal: "sheep", quantity: 1},
        ],
      },
    },
  });
  const afterBadFence = await readSavedGame(ctx);
  assert.equal(afterBadFence.public.players[0].supply.wood, woodBeforeFence);
  assert.equal(afterBadFence.public.players[0].pastures.length, 2);
  assert.equal(
    afterBadFence.public.players[0].pastures.filter(p => p.quantity === 0).length, 1);

  // 7. Finish to R14 and verify final save/reload parity.
  for (let guard = 0; guard < 800 && !v.public.finished; guard++) {
    if (v.harvest) {
      v = await finishHarvest(api, v);
      continue;
    }
    assert.equal(v.decision, null);
    const action = pick(QUIET)(v);
    assert.ok(action);
    v = await api("/api/play", {space: action[0], detail: action[1]});
  }
  assert.equal(v.public.finished, true);
  assert.equal(owner(v).must_have_empty_pasture, 1);
  assert.equal(v.standings.scores[0].categories.cards, 2);
  assert.ok(emptyPastures(owner(v)) >= 1);
  await saveReload(ctx, restored => {
    assert.equal(restored.public.finished, true);
    assert.deepEqual(restored.public, v.public);
    assert.deepEqual(restored.standings, v.standings);
  });
  assert.deepEqual(errors, []);
});
