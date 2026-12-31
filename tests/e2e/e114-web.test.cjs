"use strict";

// E114 物置小屋作り (Shed Builder) — canonical Web acceptance.
// The deal comes from the real implemented pool via /api/new (no injected cards
// and no direct resource writes). Card play and stable construction are driven
// through the rendered browser controls; turn progression between human turns
// uses the ordinary /api/play path.

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {connectBrowser} = require("./support/browser.cjs");
const {
  BASE,
  advanceUntil,
  apiFor,
  finishHarvestApi,
  idleAction,
  openSpace,
  owner,
  playOccupationWithUi,
  placeWithUi,
  reload,
  state,
  uiPost,
} = require("./support/card-batch1.cjs");

const base = BASE;
const chrome = process.env.AGRICOLA_CHROME_BIN;
const endpoint = route => new URL(route, base).href;

test("E114 canonical Web acceptance", {timeout: 900000}, async t => {
  const browser = await connectBrowser({
    ...(chrome ? {executablePath: chrome} : {channel: "chrome"}),
    headless: true,
  });
  t.after(() => browser.close());

  async function newPage() {
    const page = await browser.newPage({locale: "ja-JP", viewport: {width: 1280, height: 850}});
    const errors = [];
    page.on("pageerror", error => errors.push(error.message));
    await page.goto(base);
    await page.waitForFunction(() => !!state && !busy);
    return {page, errors};
  }

  async function canonicalDealWithE114(api) {
    for (let seed = 1; seed <= 200; seed++) {
      const view = await api("/api/new", {players: 2, seed, budget: 1, preset: "implemented"});
      if (view.hand.includes("E114")) return {seed, view};
    }
    throw new Error("no canonical implemented-pool seed dealt E114 to seat 0");
  }

  function avoidTargetSpaces(view) {
    return idleAction(view, ["forest", "farm_expansion", "lessons"]);
  }

  function actionState(view) {
    return view.harvest?.preview ?? view.public;
  }

  function actionOwner(view) {
    return actionState(view).players[0];
  }

  function otherSeatSnapshot(view) {
    const other = actionState(view).players[1];
    return {
      grain: other.supply.grain,
      vegetable: other.supply.vegetable,
      played_cards: other.played_cards,
    };
  }

  async function buildStablesWithUi(page, cells) {
    await reload(page);
    await openSpace(page, "farm_expansion");
    await page.locator("#stables").fill(cells.join(","));
    return uiPost(page, "/api/play", () => page.locator("#confirm").click());
  }

  await t.test("normal deal -> E114 -> ordinal grain/veg, negatives and reload", async () => {
    const {page, errors} = await newPage();
    try {
      const api = apiFor(page);
      const {seed, view: dealt} = await canonicalDealWithE114(api);
      assert.ok(dealt.hand.includes("E114"), `canonical seed ${seed} dealt E114`);
      await reload(page);

      // Advance to Lessons and play E114 through the UI.
      let view = await advanceUntil(api, dealt, v => v.legal.includes("lessons"), avoidTargetSpaces);
      await reload(page);
      const played = await playOccupationWithUi(page, "E114");
      assert.ok(actionOwner(played.view).played_cards.includes("E114"));
      assert.equal(actionOwner(played.view).supply.grain, 0, "playing E114 grants nothing");
      assert.equal(actionOwner(played.view).supply.vegetable, 0);

      // Starting supply is empty: gather wood from the ordinary Forest accumulation space.
      view = await advanceUntil(api, played.view, v => v.legal.includes("forest"), avoidTargetSpaces);
      await reload(page);
      const wooded1 = await placeWithUi(page, "forest");
      assert.equal(actionOwner(wooded1.view).supply.wood, 3);
      view = await advanceUntil(api, wooded1.view, v => v.legal.includes("forest"), avoidTargetSpaces);
      await reload(page);
      const wooded2 = await placeWithUi(page, "forest");
      assert.equal(actionOwner(wooded2.view).supply.wood, 6);

      // Build 1st and 2nd stables in ONE action -> 2 grain.
      view = await advanceUntil(api, wooded2.view, v => v.legal.includes("farm_expansion"), avoidTargetSpaces);
      const cells = view.detail_hints?.farm_expansion?.stable_cells ?? [];
      assert.ok(cells.length >= 4, "canonical farm must offer at least 4 stable cells");
      const before1 = owner(view).supply;
      const otherBefore1 = otherSeatSnapshot(view);
      const built1 = await buildStablesWithUi(page, [cells[0], cells[1]]);
      assert.equal(actionOwner(built1.view).supply.grain, before1.grain + 2, "1st/2nd -> 2 grain");
      assert.equal(actionOwner(built1.view).supply.vegetable, before1.vegetable);
      assert.equal(actionOwner(built1.view).supply.wood, before1.wood - 4);
      assert.equal(actionOwner(built1.view).farm[cells[0]].stable, true);
      assert.equal(actionOwner(built1.view).farm[cells[1]].stable, true);
      assert.deepEqual(otherSeatSnapshot(built1.view), otherBefore1, "owner's build must not grant the other seat");

      // Refill wood, then build 3rd and 4th stables in ONE action -> 2 vegetables.
      view = await advanceUntil(api, built1.view, v => v.legal.includes("forest"), avoidTargetSpaces);
      await reload(page);
      const wooded3 = await placeWithUi(page, "forest");
      view = await advanceUntil(api, wooded3.view, v => v.legal.includes("farm_expansion"), avoidTargetSpaces);
      const before2 = owner(view).supply;
      const otherBefore2 = otherSeatSnapshot(view);
      const built2 = await buildStablesWithUi(page, [cells[2], cells[3]]);
      assert.equal(actionOwner(built2.view).supply.grain, before2.grain, "3rd/4th grant no grain");
      assert.equal(actionOwner(built2.view).supply.vegetable, before2.vegetable + 2, "3rd/4th -> 2 veg");
      assert.equal(actionOwner(built2.view).farm[cells[2]].stable, true);
      assert.equal(actionOwner(built2.view).farm[cells[3]].stable, true);
      assert.deepEqual(otherSeatSnapshot(built2.view), otherBefore2, "owner's build must not grant the other seat");

      // Settle a harvest boundary before checking rejection and reload on committed state.
      const afterBuilt2 = built2.view.harvest ? await finishHarvestApi(api, built2.view) : built2.view;

      // Negative: rejected construction (room cell, wood 1) leaves resources untouched.
      const beforeFail = owner(afterBuilt2).supply;
      const rejected = await page.request.post(endpoint("/api/play"), {
        data: {space: "farm_expansion", detail: {Build: {rooms: [], stables: [0]}}},
      });
      assert.equal(rejected.ok(), false, "invalid stable build must be rejected");
      const afterFail = owner(await state(page));
      assert.equal(afterFail.supply.grain, beforeFail.grain);
      assert.equal(afterFail.supply.vegetable, beforeFail.vegetable);

      // Save -> reload -> replay via the real browser session.
      const finalPublic = (await state(page)).public;
      await reload(page);
      assert.deepEqual((await state(page)).public, finalPublic, "reload must preserve the played state");
      assert.deepEqual(errors, []);
    } finally {
      await page.close();
    }
  });
});
