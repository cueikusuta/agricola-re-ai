"use strict";

// E033 ビーバーの巣 (Beaver Colony) Web verification.
// Spec: data/bga-card-specs/E033.json — minor improvement, cost none,
// printed points 1, printed prerequisite `fenced_stable_count >= 1`
// (「柵に囲まれた厩1」), passive `disable_one_stable_pasture`, and
// +1 bonus point each time you get reed from an action space (Reed Bank, or
// Resource Market at 3p reed choice / 4p).
//
// E033 is NOT part of the default implemented pool (`LIVE_MECHANISM_CARD_IDS`
// in `src/registry.rs`), so its real definition is passed through `/api/new`
// `card_set` (same convention as tests/e2e/e036-herbal-garden.test.cjs).

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {connectBrowser} = require("./support/browser.cjs");
const {
  BASE, apiFor, dealWithCards, drive, idleAction, owner, placeWorkerWithUi,
  playMinorWithUi, reload, state, woodAction,
} = require("./support/web-card-batch.cjs");

const CARD = "E033";
const STABLE_CELL = 13;
const NON_STABLE_CELL = 12;
const url = route => new URL(route, BASE).href;

const E033_DEFINITION = {
  id: CARD,
  kind: "minor_improvement",
  cost: [],
  points: 1,
  effects: [
    {Prerequisite: {rule: {minimum_fenced_stables: 1}}},
    {Passive: {rule: "disable_one_stable_pasture"}},
    {AfterWorkerBonusPoints: {space: "reed_bank", amount: 1}},
    {AfterWorkerBonusPoints: {space: "resource_market", amount: 1}},
  ],
};

const pastureId = (view, cell) => {
  const found = owner(view).pastures.find(p => p.cells.includes(cell));
  assert.ok(found, `pasture at cell ${cell} must exist`);
  return found.id;
};

const sheepPile = view => view.public.animal_accumulations?.sheep_market ?? 0;
const endsRound = view => view.public.work_quota.every((q, i) =>
  view.public.workers_placed[i] + (i === 0 ? 1 : 0) >= q);

async function rawPost(page, route, data) {
  const response = await page.request.post(url(route), {data});
  const text = await response.text();
  return {ok: response.ok(), status: response.status(), text};
}

test("E033 (2p): prerequisite, empty stable pasture, Reed Bank bonus, scoring, and save/reload",
  {timeout: 360000}, async t => {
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
      definitions: {[CARD]: E033_DEFINITION},
    });
    let view = deal.view;

    // 1. Negative prerequisite: 0 stables -> rejected atomically.
    const beforeNoStable = await state(page);
    const rejectedNoStable = await rawPost(page, "/api/play", {
      space: "meeting_place",
      detail: {PlayMinor: {card_id: CARD}},
    });
    assert.equal(rejectedNoStable.ok, false, "E033 must fail with 0 stables");
    assert.deepEqual(await state(page), beforeNoStable);

    // 2. Build an unfenced stable on cell 13 and verify E033 is still rejected.
    view = await drive(
      api,
      view,
      current => owner(current).farm[STABLE_CELL].stable && current.legal.includes("meeting_place"),
      current => {
        const player = owner(current);
        if (!player.farm[STABLE_CELL].stable) {
          if (player.supply.wood < 2) return woodAction(current) ?? idleAction(current, ["meeting_place"]);
          if (current.legal.includes("farm_expansion")) {
            return ["farm_expansion", {Build: {rooms: [], stables: [STABLE_CELL]}}];
          }
        }
        return idleAction(current, ["meeting_place"]);
      },
    );
    const beforeUnfenced = await state(page);
    const rejectedUnfenced = await rawPost(page, "/api/play", {
      space: "meeting_place",
      detail: {PlayMinor: {card_id: CARD}},
    });
    assert.equal(rejectedUnfenced.ok, false, "E033 must fail with only an unfenced stable");
    assert.deepEqual(await state(page), beforeUnfenced);

    // 3. Fence the stable cell 13 and play E033 via UI at Meeting Place.
    view = await drive(
      api,
      view,
      current => owner(current).pastures.some(p => p.cells.includes(STABLE_CELL)) &&
        current.legal.includes("meeting_place"),
      current => {
        const player = owner(current);
        if (!player.pastures.some(p => p.cells.includes(STABLE_CELL))) {
          if (player.supply.wood < 4) return woodAction(current) ?? idleAction(current, ["meeting_place"]);
          if (current.legal.includes("fencing")) {
            return ["fencing", {Fence: {pastures: [[STABLE_CELL]]}}];
          }
        }
        return idleAction(current, ["meeting_place"]);
      },
    );
    await reload(page);
    const beforePlay = owner(view);
    const played = await playMinorWithUi(page, CARD);
    const afterPlay = owner(played);
    assert.equal(played.decision, null);
    assert.ok(afterPlay.played_cards.includes(CARD));
    assert.equal(afterPlay.supply.reed, beforePlay.supply.reed, "E033 has no play cost");
    assert.equal(afterPlay.must_have_empty_stable_pasture, true);
    assert.equal(played.public.players[1].must_have_empty_stable_pasture ?? false, false);
    assert.equal(played.standings.scores[0].categories.cards, 1);

    // 4. Add a non-stable pasture on adjacent cell 12 and wait for Sheep Market.
    view = await drive(
      api,
      played,
      current => owner(current).pastures.some(p => p.cells.includes(NON_STABLE_CELL)) &&
        current.legal.includes("sheep_market") && sheepPile(current) >= 1,
      current => {
        const player = owner(current);
        if (!player.pastures.some(p => p.cells.includes(NON_STABLE_CELL))) {
          if (player.supply.wood < 3) return woodAction(current) ?? idleAction(current, ["reed_bank"]);
          if (current.legal.includes("fencing")) {
            return ["fencing", {Fence: {pastures: [[NON_STABLE_CELL]]}}];
          }
        }
        return idleAction(current, ["sheep_market", "reed_bank"]);
      },
    );
    const stablePid = pastureId(view, STABLE_CELL);
    const openPid = pastureId(view, NON_STABLE_CELL);
    const pile = sheepPile(view);

    // 5. Negative animal placement: stable pasture must stay empty.
    const beforeIllegalSheep = await state(page);
    const illegalSheep = await rawPost(page, "/api/play", {
      space: "sheep_market",
      detail: {Animals: {
        animal: "sheep", to_pastures: [[stablePid, 1]], to_stables: [], pet: false,
        cook: 0, discard: pile - 1, to_cards: [],
      }},
    });
    assert.equal(illegalSheep.ok, false, `stable pasture must reject animals: ${illegalSheep.text}`);
    assert.deepEqual(await state(page), beforeIllegalSheep);

    // 6. Legal animal placement into the non-stable pasture.
    view = await api("/api/play", {
      space: "sheep_market",
      detail: {Animals: {
        animal: "sheep", to_pastures: [[openPid, 1]], to_stables: [], pet: false,
        cook: 0, discard: pile - 1, to_cards: [],
      }},
    });
    assert.equal(owner(view).pastures.find(p => p.id === openPid).quantity, 1);
    assert.equal(owner(view).pastures.find(p => p.id === stablePid).quantity, 0);

    // 7. Negative rearrangement into the stable pasture must fail atomically.
    const beforeRearrange = await state(page);
    const illegalRearrange = await rawPost(page, "/api/free", {
      action: {RearrangeAnimals: {
        pasture: [[openPid, null, 0], [stablePid, "sheep", 1]],
        stables: [], stable_extras: [], pet: null, cards: [],
      }},
    });
    assert.equal(illegalRearrange.ok, false, `rearrange into stable pasture must fail: ${illegalRearrange.text}`);
    assert.deepEqual(await state(page), beforeRearrange);

    // 8. Reed Bank via UI awards +1 bonus point; Forest awards nothing.
    view = await drive(
      api,
      view,
      current => current.legal.includes("reed_bank") && current.legal.includes("forest") && !endsRound(current),
      current => idleAction(current, ["reed_bank", "forest"]),
    );
    await reload(page);
    const beforeReed = owner(view);
    const reedPile = view.public.accumulations.reed_bank;
    const totalBeforeReed = view.standings.scores[0].total;
    view = await placeWorkerWithUi(page, "reed_bank");
    assert.equal(owner(view).supply.reed, beforeReed.supply.reed + reedPile);
    assert.equal(owner(view).bonus_points, (beforeReed.bonus_points ?? 0) + 1);
    assert.equal(view.standings.scores[0].categories.bonus_points, 1);
    assert.equal(view.standings.scores[0].categories.cards, 1);
    assert.equal(view.standings.scores[0].total, totalBeforeReed + 1);

    view = await drive(
      api,
      view,
      current => current.legal.includes("forest"),
      current => idleAction(current, ["forest"]),
    );
    await reload(page);
    view = await placeWorkerWithUi(page, "forest");
    assert.equal(owner(view).bonus_points, 1, "Forest grants wood, not reed");

    // 9. Canonical save -> load -> save round-trip preserves state and score.
    const saved = (await api("/api/save", {})).save_text;
    const loadResponse = await page.request.post(url("/api/load"), {
      headers: {"content-type": "application/json"},
      data: saved,
    });
    const loadText = await loadResponse.text();
    assert.equal(loadResponse.ok(), true, `/api/load: ${loadText.slice(0, 400)}`);
    const loaded = JSON.parse(loadText);
    assert.equal(loaded.public.players[0].must_have_empty_stable_pasture, true);
    assert.equal(loaded.public.players[0].bonus_points, 1);
    assert.equal(loaded.standings.scores[0].categories.bonus_points, 1);
    assert.equal(loaded.standings.scores[0].categories.cards, 1);
    assert.equal((await api("/api/save", {})).save_text, saved);

    assert.deepEqual(errors, []);
  });

test("E033 (3p): Resource Market reed choice awards +1 bonus point while stone awards 0",
  {timeout: 360000}, async t => {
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
      players: 3,
      cardIds: [CARD],
      definitions: {[CARD]: E033_DEFINITION},
    });
    let view = await drive(
      api,
      deal.view,
      current => owner(current).pastures.some(p => p.cells.includes(STABLE_CELL)) &&
        current.legal.includes("meeting_place"),
      current => {
        const player = owner(current);
        if (!player.farm[STABLE_CELL].stable) {
          if (player.supply.wood < 2) return woodAction(current) ?? idleAction(current, ["meeting_place"]);
          if (current.legal.includes("farm_expansion")) {
            return ["farm_expansion", {Build: {rooms: [], stables: [STABLE_CELL]}}];
          }
          return idleAction(current, ["meeting_place"]);
        }
        if (!player.pastures.some(p => p.cells.includes(STABLE_CELL))) {
          if (player.supply.wood < 4) return woodAction(current) ?? idleAction(current, ["meeting_place"]);
          if (current.legal.includes("fencing")) {
            return ["fencing", {Fence: {pastures: [[STABLE_CELL]]}}];
          }
          return idleAction(current, ["meeting_place"]);
        }
        return idleAction(current, ["meeting_place"]);
      },
    );
    await reload(page);
    view = await playMinorWithUi(page, CARD);
    assert.equal(owner(view).must_have_empty_stable_pasture, true);
    assert.equal(owner(view).bonus_points ?? 0, 0);

    view = await drive(
      api,
      view,
      current => current.legal.includes("resource_market") && !endsRound(current),
      current => idleAction(current, ["resource_market", "reed_bank"]),
    );
    const reedBefore = owner(view).supply.reed;
    view = await api("/api/play", {space: "resource_market", detail: {MarketChoice: "reed"}});
    assert.equal(owner(view).supply.reed, reedBefore + 1);
    assert.equal(owner(view).bonus_points, 1);
    assert.equal(view.standings.scores[0].categories.bonus_points, 1);

    view = await drive(
      api,
      view,
      current => current.legal.includes("resource_market") && !endsRound(current),
      current => idleAction(current, ["resource_market", "reed_bank"]),
    );
    const stoneBefore = owner(view).supply.stone;
    view = await api("/api/play", {space: "resource_market", detail: {MarketChoice: "stone"}});
    assert.equal(owner(view).supply.stone, stoneBefore + 1);
    assert.equal(owner(view).bonus_points, 1, "choosing stone on Resource Market awards nothing");

    assert.deepEqual(errors, []);
  });
