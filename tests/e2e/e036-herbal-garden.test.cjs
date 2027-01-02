"use strict";

// E036 ハーブ園 (Herbal Garden) external Web verification.
// Spec: data/bga-card-specs/E036.json — minor improvement, cost 1 wood,
// printed prerequisite `pasture_count >= 1` (「牧場1」), 2 points, passive
// `require_empty_pasture count 1` (ゲーム終了時まで、あなたの牧場の
// うち少なくとも1つには、1頭も家畜を飼ってはならない).
//
// The card is NOT in the implemented pool, so its definition is supplied
// through the normal /api/new `card_set` channel (the same path the browser
// uses for external definitions). Every board state is reached through real
// worker actions: Forest for wood, Fencing for two pastures, Meeting Place
// for the play, Sheep Market for the animals. Nothing is injected.

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {connectBrowser} = require("./support/browser.cjs");
const {
  BASE, apiFor, dealWithCards, drive, idleAction, owner, playMinorWithUi,
  reload, state, woodAction,
} = require("./support/web-card-batch.cjs");

const CARD = "E036";
// Two-cell pasture: capacity four, so a newborn always has room and the
// one-cell pasture can stay empty through a harvest.
const PASTURE_A_CELLS = [2, 3];
// One-cell pasture, adjacent to PASTURE_A (the farm invariant requires
// edge-connected pastures).
const PASTURE_B_CELLS = [1];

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

const sameCells = (pasture, cells) =>
  JSON.stringify([...pasture.cells].sort()) === JSON.stringify([...cells].sort());

const pastureId = (view, cells) => {
  const found = owner(view).pastures.find(p => sameCells(p, cells));
  assert.ok(found, `pasture at cells ${cells.join(",")} exists`);
  return found.id;
};

const sheepIn = view => sheepOf(owner(view));

const emptyPastures = view => owner(view).pastures.filter(q => q.quantity === 0).length;

// `must_have_empty_pasture` is omitted from the wire when zero (skip_serializing_if).
const emptyRequired = player => player.must_have_empty_pasture ?? 0;

const sheepOf = player =>
  player.pastures.reduce((n, q) => n + q.quantity, 0) + (player.pet === "sheep" ? 1 : 0);

const sheepPile = view => view.public.animal_accumulations?.sheep_market ?? 0;

async function rawPost(page, route, data) {
  const response = await page.request.post(url(route), {data});
  const text = await response.text();
  return {ok: response.ok(), status: response.status(), text};
}

test("E036: one-pasture prerequisite, an empty pasture stays empty, and illegal input is rejected atomically",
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
    let view = deal.view;

    // ---- 1. the printed prerequisite: no pasture -> the play is rejected ----
    view = await drive(
      api,
      view,
      v => v.public.active_player === 0 && owner(v).pastures.length === 0 &&
        owner(v).supply.wood >= 1 &&
        v.legal.includes("meeting_place") && v.hand.includes(CARD),
      v => v.legal.includes("forest") ? ["forest", "None"] : idleAction(v),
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

    // ---- 2. real fencing: the two-cell pasture, then E036 at the Meeting Place ----
    view = await drive(
      api,
      view,
      v => owner(v).pastures.length >= 1,
      v => {
        if (v.public.active_player === 0 && owner(v).pastures.length === 0 &&
            owner(v).supply.wood >= 6 && v.legal.includes("fencing")) {
          return ["fencing", {Fence: {pastures: [PASTURE_A_CELLS]}}];
        }
        return woodAction(v) ?? idleAction(v);
      },
    );
    assert.equal(owner(view).pastures.length, 1, "the first pasture was built");
    assert.deepEqual([...owner(view).pastures[0].cells].sort(), [...PASTURE_A_CELLS].sort());

    view = await drive(
      api,
      view,
      v => v.public.active_player === 0 && owner(v).pastures.length >= 1 &&
        owner(v).supply.wood >= 1 &&
        v.legal.includes("meeting_place") && v.hand.includes(CARD),
      v => woodAction(v) ?? idleAction(v),
    );
    await reload(page);
    const before = owner(view);
    view = await playMinorWithUi(page, CARD);
    assert.equal(view.decision, null);
    assert.ok(owner(view).played_cards.includes(CARD));
    assert.equal(owner(view).supply.wood, before.supply.wood - 1, "E036 costs exactly one wood");
    assert.equal(owner(view).must_have_empty_pasture, 1, "one pasture must stay empty until game end");
    assert.equal(owner(view).pastures.length, before.pastures.length);
    assert.ok(!view.hand.includes(CARD), "E036 leaves the hand when played");

    // ---- 3. a second real pasture; both start empty ----
    view = await drive(
      api,
      view,
      v => owner(v).pastures.length >= 2,
      v => {
        if (v.public.active_player === 0 && owner(v).pastures.length === 1 &&
            owner(v).supply.wood >= 3 && v.legal.includes("fencing")) {
          return ["fencing", {Fence: {pastures: [PASTURE_B_CELLS]}}];
        }
        return woodAction(v) ?? idleAction(v);
      },
    );
    assert.equal(owner(view).pastures.length, 2, "two pastures exist");
    assert.equal(emptyPastures(view), 2, "both pastures start empty");
    const a = pastureId(view, PASTURE_A_CELLS);
    const b = pastureId(view, PASTURE_B_CELLS);

    // ---- 4. the first sheep goes into the two-cell pasture ----
    view = await drive(
      api,
      view,
      v => v.legal.includes("sheep_market") && !v.decision && sheepPile(v) >= 1 &&
        v.public.active_player === 0 &&
        v.public.workers_placed[0] + 1 < v.public.work_quota[0],
      v => woodAction(v) ?? idleAction(v),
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
    assert.equal(owner(view).pastures.find(p => p.id === b).quantity, 0, "the other pasture stays empty");
    assert.equal(emptyPastures(view), 1, "exactly one pasture stays empty");
    assert.equal(owner(view).must_have_empty_pasture, 1);

    // ---- 5. illegal input: filling the last empty pasture is rejected ----
    view = await drive(
      api,
      view,
      v => v.legal.includes("sheep_market") && !v.decision && sheepPile(v) >= 2 &&
        v.public.active_player === 0 &&
        v.public.workers_placed[0] + 1 < v.public.work_quota[0],
      v => woodAction(v) ?? idleAction(v),
    );
    const pile2 = sheepPile(view);
    assert.ok(pile2 >= 2, "the Sheep Market holds at least two sheep");
    const beforeIllegal = await state(page);
    const aBefore2 = owner(view).pastures.find(p => p.id === a).quantity;
    const illegal = await rawPost(page, "/api/play", {
      space: "sheep_market",
      detail: {Animals: {
        animal: "sheep", to_pastures: [[a, 1], [b, 1]], to_stables: [], pet: false,
        cook: 0, discard: pile2 - 2, to_cards: [],
      }},
    });
    assert.equal(illegal.ok, false, `filling the last empty pasture must be rejected: ${illegal.text}`);
    assert.deepEqual(await state(page), beforeIllegal, "the rejected placement must be atomic");
    assert.equal(sheepPile(await state(page)), pile2, "the rejected placement leaves the market pile untouched");
    assert.equal(owner(view).pastures.find(p => p.id === a).quantity, aBefore2);
    assert.equal(owner(view).pastures.find(p => p.id === b).quantity, 0);
    assert.equal(emptyPastures(view), 1);

    // ---- 6. legal input: keep the sheep in the occupied pasture ----
    view = await api("/api/play", {
      space: "sheep_market",
      detail: {Animals: {
        animal: "sheep", to_pastures: [[a, 1]], to_stables: [], pet: false,
        cook: 0, discard: pile2 - 1, to_cards: [],
      }},
    });
    assert.equal(owner(view).pastures.find(p => p.id === a).quantity, aBefore2 + 1);
    assert.equal(owner(view).pastures.find(p => p.id === b).quantity, 0);
    assert.equal(emptyPastures(view), 1, "the other pasture stays empty");
    // The constraint binds only the card's owner: the other seat keeps no
    // empty-pasture requirement of its own (the CPU seat may hold animals
    // freely; that is its own play, not E036).
    assert.equal(emptyRequired(view.public.players[1]), 0);
    assert.ok(!("must_have_empty_pasture" in view.public.players[1]),
      "the owner's empty-pasture constraint must not leak onto the other seat");
    const sheepBeforeRearrange = sheepIn(view);

    // ---- 7. illegal rearrangement: split the pair so both pastures are stocked ----
    // Vacating the occupied pasture completely is legal (one pasture stays
    // empty); keeping one sheep and moving the other into the empty pasture
    // fills the last empty pasture, which E036 forbids.
    assert.equal(sheepBeforeRearrange, 2, "two sheep are in the occupied pasture");
    const beforeRearrange = await state(page);
    const illegalRearrange = await rawPost(page, "/api/free", {
      action: {RearrangeAnimals: {
        pasture: [[a, "sheep", 1], [b, "sheep", 1]],
        stables: [], stable_extras: [], pet: null, cards: [],
      }},
    });
    assert.equal(illegalRearrange.ok, false, `stocking the last empty pasture must be rejected: ${illegalRearrange.text}`);
    assert.deepEqual(await state(page), beforeRearrange, "the rejected rearrangement must be atomic");
    assert.equal(owner(view).pastures.find(p => p.id === b).quantity, 0);
    assert.equal(emptyPastures(view), 1);

    // ---- 8. legal rearrangement: one sheep moves to the house, the pasture stays empty ----
    const keptInPasture = sheepBeforeRearrange - 1;
    view = await api("/api/free", {
      action: {RearrangeAnimals: {
        pasture: [
          [a, keptInPasture > 0 ? "sheep" : null, keptInPasture],
          [b, null, 0],
        ],
        stables: [], stable_extras: [], pet: "sheep", cards: [],
      }},
    });
    assert.equal(owner(view).pastures.find(p => p.id === a).quantity, keptInPasture);
    assert.equal(owner(view).pastures.find(p => p.id === b).quantity, 0);
    assert.equal(owner(view).pet, "sheep");
    assert.equal(sheepIn(view), sheepBeforeRearrange, "no sheep is created or lost");
    assert.equal(emptyPastures(view), 1);
    assert.equal(owner(view).must_have_empty_pasture, 1);

    // ---- 9. canonical save -> restore -> replay ----
    const saved = (await api("/api/save", {})).save_text;
    assert.equal(typeof saved, "string");
    const loadResponse = await page.request.post(url("/api/load"), {
      headers: {"content-type": "application/json"},
      data: saved,
    });
    const loadText = await loadResponse.text();
    assert.equal(loadResponse.ok(), true, `/api/load: ${loadText.slice(0, 400)}`);
    const loaded = JSON.parse(loadText);
    assert.ok(loaded.public.players[0].played_cards.includes(CARD));
    assert.equal(loaded.public.players[0].must_have_empty_pasture, 1);
    assert.equal(loaded.public.players[0].pastures.find(p => p.id === b).quantity, 0);
    assert.equal(emptyPastures(loaded), 1);
    assert.deepEqual(loaded.public.players.map(p => p.supply), view.public.players.map(p => p.supply));
    const savedAgain = (await api("/api/save", {})).save_text;
    assert.equal(savedAgain, saved, "save -> reload -> save must be byte-identical");

    assert.deepEqual(errors, []);
  });