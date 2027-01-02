"use strict";

// E036 ハーブ園 (Herbal Garden) external Web verification.
// Spec: data/bga-card-specs/E036.json — minor improvement, cost 1 wood,
// printed prerequisite `pasture_count >= 1` (「牧場1」), 2 points, passive
// `require_empty_pasture count 1` (ゲーム終了時まで、あなたの牧場の
// うち少なくとも1つには、1頭も家畜を飼ってはならない).
//
// E036 is NOT in the implemented pool (`LIVE_MECHANISM_CARD_IDS`), so its
// definition is supplied through the normal /api/new `card_set` channel (the
// same path the browser uses for external definitions). Every board state is
// reached through real worker actions: Forest/Copse/Grove for wood, Fencing
// for pastures, Meeting Place for the play, Sheep Market for the animals, and
// real harvests through R14 end-of-game scoring. Nothing is injected.

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {connectBrowser} = require("./support/browser.cjs");
const {
  BASE, apiFor, dealWithCards, idleAction, owner, playMinorWithUi,
  reload, state, woodAction,
} = require("./support/web-card-batch.cjs");

const CARD = "E036";
// Two adjacent one-cell pastures in row 0 (initial wooden rooms sit at cells 0
// and 5). Cell 2 costs 4 wood and holds at most 2 sheep, so two sheep fill it
// completely; adding adjacent cell 3 costs 3 more wood (7 wood total) and lets
// us exercise both room-available breeding and full-pasture breeding rejection.
const PASTURE_A_CELLS = [2];
const PASTURE_B_CELLS = [3];
const FEEDING_PRIORITIES = [
  "stored_food", "joinery", "pottery", "basketry", "vegetables",
  "grain", "sheep", "boar", "cattle",
];

const url = route => new URL(route, BASE).href;

const definition = {
  id: CARD,
  kind: "minor_improvement",
  cost: [["wood", 1]],
  points: 2,
  effects: [
    {Prerequisite: {rule: {pasture_count: 1}}},
    {Passive: {rule: "require_empty_pasture"}},
  ],
};

const sorted = cells => [...cells].sort((x, y) => x - y);

const sameCells = (pasture, cells) =>
  JSON.stringify(sorted(pasture.cells)) === JSON.stringify(sorted(cells));

const pastureId = (view, cells) => {
  const found = owner(view).pastures.find(p => sameCells(p, cells));
  assert.ok(found, `pasture at cells ${cells.join(",")} exists`);
  return found.id;
};

const sheepOf = player =>
  player.pastures.reduce((n, q) => n + q.quantity, 0) + (player.pet === "sheep" ? 1 : 0);

const sheepIn = view => sheepOf(owner(view));

const emptyPastures = view => owner(view).pastures.filter(q => q.quantity === 0).length;

// `must_have_empty_pasture` is omitted from the wire when zero (skip_serializing_if).
const emptyRequired = player => player.must_have_empty_pasture ?? 0;

const sheepPile = view => view.public.animal_accumulations?.sheep_market ?? 0;

const scoreOf = (view, playerId = 0) =>
  view.standings.scores.find(score => score.player_id === playerId);

async function rawPost(page, route, data) {
  const response = await page.request.post(url(route), {data});
  const text = await response.text();
  return {ok: response.ok(), status: response.status(), text};
}

async function previewLegal(page, payload) {
  const res = await rawPost(page, "/api/preview", payload);
  assert.equal(res.ok, true, `/api/preview: ${res.text}`);
  return JSON.parse(res.text).legal;
}

async function loadSave(page, saveText) {
  const response = await page.request.post(url("/api/load"), {
    headers: {"content-type": "application/json"},
    data: saveText,
  });
  const text = await response.text();
  assert.equal(response.ok(), true, `/api/load: ${text.slice(0, 400)}`);
  return JSON.parse(text);
}

async function finishHarvest(api, page, view, ctx) {
  let guard = 0;
  while (view.harvest) {
    assert.ok(guard++ < 12, "harvest should finish within its phases");
    if (view.harvest.phase === "feeding") {
      view = await api("/api/harvest", {
        feeding: {
          priorities: FEEDING_PRIORITIES,
          preserve_pairs_first: true,
          extra_crafting: [],
        },
      });
    } else if (view.harvest.phase === "breeding") {
      const eligible = view.breeding_hints?.eligible ?? [];
      const births = [];
      for (const entry of eligible) {
        assert.equal(entry.species, "sheep", `unexpected breeding species ${entry.species}`);
        const pastureA = ctx.a !== null ? owner(view).pastures.find(p => p.id === ctx.a) : null;
        if (pastureA && pastureA.quantity < 2) {
          births.push({species: "sheep", destination: {Pasture: ctx.a}});
          ctx.bredIntoA = true;
        } else if (owner(view).pet === null) {
          births.push({species: "sheep", destination: "Pet"});
          ctx.bredIntoPet = true;
        } else {
          // Both pasture A (2/2) and the house pet slot (1/1) are full;
          // pasture B is the sole empty pasture and must stay empty.
          if (ctx.b !== null && !ctx.illegalBreedRejected) {
            const beforeIllegal = await state(page);
            const rejected = await rawPost(page, "/api/harvest", {
              breeding: {births: [{species: "sheep", destination: {Pasture: ctx.b}}]},
            });
            assert.equal(rejected.ok, false,
              `breeding into the last empty pasture must be rejected: ${rejected.text}`);
            assert.deepEqual(await state(page), beforeIllegal,
              "the rejected breeding choice must be atomic");
            ctx.illegalBreedRejected = true;
          }
          births.push({species: "sheep", destination: "Discard"});
          ctx.discardedToKeepEmpty = true;
        }
      }
      view = await api("/api/harvest", {breeding: {births}});
      if (ctx.b !== null) {
        assert.equal(owner(view).pastures.find(p => p.id === ctx.b).quantity, 0,
          "pasture B must stay empty after harvest breeding");
        assert.equal(emptyPastures(view), 1);
      }
      assert.equal(emptyRequired(view.public.players[1]), 0);
      assert.ok(!("must_have_empty_pasture" in view.public.players[1]),
        "the owner's empty-pasture constraint must not leak onto the other seat");
    } else {
      throw new Error(`unexpected harvest phase ${view.harvest.phase}`);
    }
  }
  return view;
}

async function driveUntil(api, page, view, done, choose, ctx, maxSteps = 120) {
  for (let step = 0; step < maxSteps; step++) {
    if (view.harvest) {
      view = await finishHarvest(api, page, view, ctx);
      continue;
    }
    if (view.decision) {
      throw new Error(`unexpected decision ${view.decision.type} during setup`);
    }
    if (done(view)) return view;
    if (view.public.finished) throw new Error("game finished before reaching the target state");
    const action = choose(view);
    assert.ok(action, `no legal action at round ${view.public.round}`);
    const [space, detail] = action;
    view = await api("/api/play", {space, detail: detail ?? "None"});
  }
  if (view.harvest) view = await finishHarvest(api, page, view, ctx);
  if (done(view)) return view;
  throw new Error("game did not reach the requested state within the step budget");
}

function assertSeatOneUnconstrained(view) {
  assert.equal(emptyRequired(view.public.players[1]), 0);
  assert.ok(!("must_have_empty_pasture" in view.public.players[1]),
    "the owner's empty-pasture constraint must not leak onto the other seat");
}

test("E036: one-pasture prerequisite, empty pasture retained through end scoring, rejections, other seat, and replay",
  {timeout: 420000}, async t => {
    const chrome = process.env.AGRICOLA_CHROME_BIN;
    const browser = await connectBrowser({
      ...(chrome ? {executablePath: chrome} : {channel: "chrome"}), headless: true,
    });
    t.after(() => browser.close());
    const page = await browser.newPage({locale: "ja-JP", viewport: {width: 1280, height: 850}});
    const errors = [];
    page.on("pageerror", error => errors.push(error.message));
    const api = apiFor(page);
    await page.goto(BASE);
    await page.waitForFunction(() => state !== null && !busy);

    const baseline = await api("/api/new", {players: 2, seed: 1, budget: 1, preset: "implemented"});
    assert.equal(baseline.card_definitions.some(card => card.id === CARD), false,
      "E036 remains outside the implemented pool (controlled external definition)");

    const deal = await dealWithCards(api, {
      players: 2,
      cardIds: [CARD],
      definitions: {[CARD]: definition},
    });
    const ctx = {
      a: null,
      b: null,
      bredIntoA: false,
      bredIntoPet: false,
      illegalBreedRejected: false,
      discardedToKeepEmpty: false,
    };
    let view = deal.view;

    // ---- 1. printed prerequisite: no pasture -> preview and play are rejected ----
    view = await driveUntil(
      api, page, view,
      v => v.public.active_player === 0 && owner(v).pastures.length === 0 &&
        owner(v).supply.wood >= 1 &&
        v.legal.includes("meeting_place") && v.hand.includes(CARD),
      v => v.legal.includes("forest") ? ["forest", "None"] : idleAction(v),
      ctx,
    );
    assert.equal(
      await previewLegal(page, {
        kind: "work", space: "meeting_place", detail: {PlayMinor: {card_id: CARD}},
      }),
      false,
      "preview must reject E036 without a pasture",
    );
    const beforeReject = await state(page);
    const rejectedPlay = await rawPost(page, "/api/play", {
      space: "meeting_place",
      detail: {PlayMinor: {card_id: CARD}},
    });
    assert.equal(rejectedPlay.ok, false, `E036 must be rejected without a pasture: ${rejectedPlay.text}`);
    assert.deepEqual(await state(page), beforeReject, "the rejected play must be atomic");
    assert.equal(emptyRequired(owner(view)), 0);
    assert.ok(view.hand.includes(CARD), "the rejected play keeps the card in hand");

    // ---- 2. real fencing: one-cell pasture A, then E036 UI play + pre-play replay ----
    view = await driveUntil(
      api, page, view,
      v => owner(v).pastures.length >= 1,
      v => {
        if (v.public.active_player === 0 && owner(v).pastures.length === 0 &&
            owner(v).supply.wood >= 4 && v.legal.includes("fencing")) {
          return ["fencing", {Fence: {pastures: [PASTURE_A_CELLS]}}];
        }
        return woodAction(v) ?? idleAction(v);
      },
      ctx,
    );
    assert.equal(owner(view).pastures.length, 1, "the first pasture was built");
    assert.deepEqual(sorted(owner(view).pastures[0].cells), sorted(PASTURE_A_CELLS));

    view = await driveUntil(
      api, page, view,
      v => v.public.active_player === 0 && owner(v).pastures.length >= 1 &&
        owner(v).supply.wood >= 1 &&
        v.legal.includes("meeting_place") && v.hand.includes(CARD),
      v => woodAction(v) ?? idleAction(v),
      ctx,
    );
    await reload(page);
    const prePlaySave = (await api("/api/save", {})).save_text;
    const before = owner(view);
    view = await playMinorWithUi(page, CARD);
    assert.equal(view.decision, null);
    assert.ok(owner(view).played_cards.includes(CARD));
    assert.equal(owner(view).supply.wood, before.supply.wood - 1, "E036 costs exactly one wood");
    assert.equal(owner(view).must_have_empty_pasture, 1, "one pasture must stay empty until game end");
    assert.equal(owner(view).pastures.length, before.pastures.length);
    assert.ok(!view.hand.includes(CARD), "E036 leaves the hand when played");
    assert.equal(scoreOf(view, 0).categories.cards, 2, "E036 prints 2 victory points");
    assertSeatOneUnconstrained(view);
    const postPlaySave = (await api("/api/save", {})).save_text;

    // Replay the exact UI play from the pre-play save and confirm byte identity.
    const rewound = await loadSave(page, prePlaySave);
    assert.equal(emptyRequired(owner(rewound)), 0);
    assert.ok(rewound.hand.includes(CARD));
    await reload(page);
    view = await playMinorWithUi(page, CARD);
    assert.ok(owner(view).played_cards.includes(CARD));
    assert.equal(owner(view).must_have_empty_pasture, 1);
    assert.equal((await api("/api/save", {})).save_text, postPlaySave,
      "replaying E036 from the pre-play save must produce byte-identical save state");

    // ---- 3. second real pasture B; both start empty ----
    view = await driveUntil(
      api, page, view,
      v => owner(v).pastures.length >= 2,
      v => {
        if (v.public.active_player === 0 && owner(v).pastures.length === 1 &&
            owner(v).supply.wood >= 3 && v.legal.includes("fencing")) {
          return ["fencing", {Fence: {pastures: [PASTURE_B_CELLS]}}];
        }
        return woodAction(v) ?? idleAction(v);
      },
      ctx,
    );
    assert.equal(owner(view).pastures.length, 2, "two pastures exist");
    assert.equal(emptyPastures(view), 2, "both pastures start empty");
    const a = pastureId(view, PASTURE_A_CELLS);
    const b = pastureId(view, PASTURE_B_CELLS);
    ctx.a = a;
    ctx.b = b;

    // ---- 4. first sheep goes into pasture A ----
    view = await driveUntil(
      api, page, view,
      v => v.legal.includes("sheep_market") && !v.decision && sheepPile(v) >= 1 &&
        v.public.active_player === 0 &&
        v.public.workers_placed[0] + 1 < v.public.work_quota[0],
      v => woodAction(v) ?? idleAction(v),
      ctx,
    );
    const pile1 = sheepPile(view);
    const aBefore1 = owner(view).pastures.find(p => p.id === a).quantity;
    view = await api("/api/play", {
      space: "sheep_market",
      detail: {Animals: {
        animal: "sheep", to_pastures: [[a, 1]], to_stables: [], pet: false,
        cook: 0, discard: pile1 - 1, to_cards: [],
      }},
    });
    assert.equal(owner(view).pastures.find(p => p.id === a).quantity, aBefore1 + 1);
    assert.equal(owner(view).pastures.find(p => p.id === b).quantity, 0, "pasture B stays empty");
    assert.equal(emptyPastures(view), 1, "exactly one pasture stays empty");
    assert.equal(owner(view).must_have_empty_pasture, 1);

    // ---- 5. illegal placement: filling the last empty pasture is rejected ----
    view = await driveUntil(
      api, page, view,
      v => v.legal.includes("sheep_market") && !v.decision && sheepPile(v) >= 2 &&
        v.public.active_player === 0 &&
        v.public.workers_placed[0] + 1 < v.public.work_quota[0],
      v => woodAction(v) ?? idleAction(v),
      ctx,
    );
    const pile2 = sheepPile(view);
    assert.ok(pile2 >= 2, "the Sheep Market holds at least two sheep");
    const illegalPlacement = {
      space: "sheep_market",
      detail: {Animals: {
        animal: "sheep", to_pastures: [[a, 1], [b, 1]], to_stables: [], pet: false,
        cook: 0, discard: pile2 - 2, to_cards: [],
      }},
    };
    assert.equal(
      await previewLegal(page, {kind: "work", ...illegalPlacement}),
      false,
      "preview must reject filling the last empty pasture",
    );
    const beforeIllegal = await state(page);
    const aBefore2 = owner(view).pastures.find(p => p.id === a).quantity;
    const illegal = await rawPost(page, "/api/play", illegalPlacement);
    assert.equal(illegal.ok, false, `filling the last empty pasture must be rejected: ${illegal.text}`);
    assert.deepEqual(await state(page), beforeIllegal, "the rejected placement must be atomic");
    assert.equal(sheepPile(await state(page)), pile2, "the rejected placement leaves the market pile untouched");
    assert.equal(owner(view).pastures.find(p => p.id === a).quantity, aBefore2);
    assert.equal(owner(view).pastures.find(p => p.id === b).quantity, 0);
    assert.equal(emptyPastures(view), 1);

    // ---- 6. legal placement: keep the second sheep in pasture A (now 2/2 full) ----
    view = await api("/api/play", {
      space: "sheep_market",
      detail: {Animals: {
        animal: "sheep", to_pastures: [[a, 1]], to_stables: [], pet: false,
        cook: 0, discard: pile2 - 1, to_cards: [],
      }},
    });
    assert.equal(owner(view).pastures.find(p => p.id === a).quantity, aBefore2 + 1);
    assert.equal(owner(view).pastures.find(p => p.id === b).quantity, 0);
    assert.equal(emptyPastures(view), 1, "pasture B stays empty");
    assertSeatOneUnconstrained(view);
    const sheepBeforeRearrange = sheepIn(view);
    assert.equal(sheepBeforeRearrange, 2, "two sheep are in pasture A");

    // ---- 7. illegal rearrangement: splitting into both pastures is rejected ----
    const illegalRearrangeAction = {RearrangeAnimals: {
      pasture: [[a, "sheep", 1], [b, "sheep", 1]],
      stables: [], stable_extras: [], pet: null, cards: [],
    }};
    assert.equal(
      await previewLegal(page, {kind: "free", action: illegalRearrangeAction}),
      false,
      "preview must reject rearranging into the last empty pasture",
    );
    const beforeRearrange = await state(page);
    const illegalRearrange = await rawPost(page, "/api/free", {action: illegalRearrangeAction});
    assert.equal(illegalRearrange.ok, false, `stocking the last empty pasture must be rejected: ${illegalRearrange.text}`);
    assert.deepEqual(await state(page), beforeRearrange, "the rejected rearrangement must be atomic");
    assert.equal(owner(view).pastures.find(p => p.id === b).quantity, 0);
    assert.equal(emptyPastures(view), 1);

    // ---- 8. legal rearrangement: one sheep moves to the house, B stays empty ----
    view = await api("/api/free", {
      action: {RearrangeAnimals: {
        pasture: [[a, "sheep", 1], [b, null, 0]],
        stables: [], stable_extras: [], pet: "sheep", cards: [],
      }},
    });
    assert.equal(owner(view).pastures.find(p => p.id === a).quantity, 1);
    assert.equal(owner(view).pastures.find(p => p.id === b).quantity, 0);
    assert.equal(owner(view).pet, "sheep");
    assert.equal(sheepIn(view), sheepBeforeRearrange, "no sheep is created or lost");
    assert.equal(emptyPastures(view), 1);
    assert.equal(owner(view).must_have_empty_pasture, 1);
    const sheepRound = view.public.round;

    // ---- 9. drive through harvest breeding to R14 end-of-game scoring ----
    view = await driveUntil(
      api, page, view,
      v => v.public.finished,
      v => idleAction(v),
      ctx,
    );
    assert.equal(view.public.finished, true, "the game reaches its natural end");
    assert.ok(owner(view).played_cards.includes(CARD));
    assert.equal(owner(view).must_have_empty_pasture, 1);
    assert.equal(owner(view).pastures.find(p => p.id === b).quantity, 0,
      "pasture B remains empty at game end");
    assert.equal(emptyPastures(view), 1);
    assert.equal(ctx.bredIntoA, true, "breeding used the occupied pasture A while room remained");
    assert.equal(ctx.illegalBreedRejected, true,
      "breeding into the last empty pasture B was rejected atomically when A and Pet were full");
    assert.equal(ctx.discardedToKeepEmpty, true,
      "discarding the surplus newborn legally kept pasture B empty");
    assertSeatOneUnconstrained(view);
    const finalScore = scoreOf(view, 0);
    assert.equal(finalScore.categories.cards, 2, "E036 printed 2 points persist at end scoring");
    assert.equal(finalScore.categories.pastures, 2, "both pastures remain scored at end scoring");
    t.diagnostic(
      `lifecycle seed=${deal.seed} sheepAtR=${sheepRound} finalR=${view.public.round}` +
      ` bredIntoA=${ctx.bredIntoA} illegalBreedRejected=${ctx.illegalBreedRejected}` +
      ` discarded=${ctx.discardedToKeepEmpty}` +
      ` seat1Pastures=${view.public.players[1].pastures.length}` +
      ` seat1Sheep=${sheepOf(view.public.players[1])}` +
      ` cardsPts=${finalScore.categories.cards} pasturesPts=${finalScore.categories.pastures}`,
    );

    // ---- 10. finished-game canonical save -> load -> save byte identity ----
    const saved = (await api("/api/save", {})).save_text;
    assert.equal(typeof saved, "string");
    const loaded = await loadSave(page, saved);
    assert.equal(loaded.public.finished, true);
    assert.ok(loaded.public.players[0].played_cards.includes(CARD));
    assert.equal(loaded.public.players[0].must_have_empty_pasture, 1);
    assert.equal(loaded.public.players[0].pastures.find(p => p.id === b).quantity, 0);
    assert.equal(emptyPastures(loaded), 1);
    assert.deepEqual(loaded.public.players.map(p => p.supply), view.public.players.map(p => p.supply));
    assert.deepEqual(loaded.standings, view.standings);
    assert.equal((await api("/api/save", {})).save_text, saved,
      "save -> reload -> save must be byte-identical at game end");

    assert.deepEqual(errors, []);
  });

test("E036: playing with only an occupied pasture is rejected atomically until emptied",
  {timeout: 420000}, async t => {
    const chrome = process.env.AGRICOLA_CHROME_BIN;
    const browser = await connectBrowser({
      ...(chrome ? {executablePath: chrome} : {channel: "chrome"}), headless: true,
    });
    t.after(() => browser.close());
    const page = await browser.newPage({locale: "ja-JP", viewport: {width: 1280, height: 850}});
    const errors = [];
    page.on("pageerror", error => errors.push(error.message));
    const api = apiFor(page);
    await page.goto(BASE);
    await page.waitForFunction(() => state !== null && !busy);

    const deal = await dealWithCards(api, {
      players: 2,
      cardIds: [CARD],
      definitions: {[CARD]: definition},
    });
    const ctx = {
      a: null,
      b: null,
      bredIntoA: false,
      bredIntoPet: false,
      illegalBreedRejected: false,
      discardedToKeepEmpty: false,
    };
    let view = deal.view;

    view = await driveUntil(
      api, page, view,
      v => owner(v).pastures.length >= 1,
      v => {
        if (v.public.active_player === 0 && owner(v).pastures.length === 0 &&
            owner(v).supply.wood >= 4 && v.legal.includes("fencing")) {
          return ["fencing", {Fence: {pastures: [PASTURE_A_CELLS]}}];
        }
        return woodAction(v) ?? idleAction(v);
      },
      ctx,
    );
    const a = pastureId(view, PASTURE_A_CELLS);
    ctx.a = a;

    // Stock the sole pasture so zero pastures are empty.
    view = await driveUntil(
      api, page, view,
      v => v.legal.includes("sheep_market") && !v.decision && sheepPile(v) >= 1 &&
        v.public.active_player === 0 &&
        v.public.workers_placed[0] + 1 < v.public.work_quota[0],
      v => woodAction(v) ?? idleAction(v),
      ctx,
    );
    const pile = sheepPile(view);
    view = await api("/api/play", {
      space: "sheep_market",
      detail: {Animals: {
        animal: "sheep", to_pastures: [[a, 1]], to_stables: [], pet: false,
        cook: 0, discard: pile - 1, to_cards: [],
      }},
    });
    assert.equal(owner(view).pastures.length, 1);
    assert.equal(emptyPastures(view), 0);

    view = await driveUntil(
      api, page, view,
      v => v.public.active_player === 0 && owner(v).supply.wood >= 1 &&
        v.legal.includes("meeting_place") && v.hand.includes(CARD),
      v => woodAction(v) ?? idleAction(v),
      ctx,
    );
    assert.equal(owner(view).pastures.length, 1);
    assert.equal(emptyPastures(view), 0);
    assert.equal(
      await previewLegal(page, {
        kind: "work", space: "meeting_place", detail: {PlayMinor: {card_id: CARD}},
      }),
      false,
      "preview must reject E036 when all existing pastures hold animals",
    );
    const beforeReject = await state(page);
    const rejected = await rawPost(page, "/api/play", {
      space: "meeting_place",
      detail: {PlayMinor: {card_id: CARD}},
    });
    assert.equal(rejected.ok, false, `E036 must be rejected when no pasture is empty: ${rejected.text}`);
    assert.deepEqual(await state(page), beforeReject, "the rejected play must be atomic");
    assert.equal(emptyRequired(owner(view)), 0);
    assert.ok(view.hand.includes(CARD));

    // Vacate the sole pasture legally by moving the sheep into the house.
    view = await api("/api/free", {
      action: {RearrangeAnimals: {
        pasture: [[a, null, 0]],
        stables: [], stable_extras: [], pet: "sheep", cards: [],
      }},
    });
    assert.equal(emptyPastures(view), 1);
    assert.equal(owner(view).pet, "sheep");

    await reload(page);
    view = await playMinorWithUi(page, CARD);
    assert.ok(owner(view).played_cards.includes(CARD));
    assert.equal(owner(view).must_have_empty_pasture, 1);
    assert.equal(emptyPastures(view), 1);
    assert.equal(owner(view).pet, "sheep");
    assert.equal(scoreOf(view, 0).categories.cards, 2);
    assertSeatOneUnconstrained(view);
    t.diagnostic(`occupied-only seed=${deal.seed} playedAtR=${view.public.round}`);

    assert.deepEqual(errors, []);
  });
