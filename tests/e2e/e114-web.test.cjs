"use strict";

// E114 物置小屋作り (Shed Builder) — canonical Web acceptance.
// The deal comes from the real implemented pool via /api/new (no injected cards
// and no direct resource writes). Card play and stable construction are driven
// through the rendered browser controls; turn progression between human turns
// uses the ordinary /api/play path.

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {chromium} = require("playwright-core");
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
  const browser = await chromium.launch({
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

  async function buildStablesWithUi(page, cells) {
    await reload(page);
    await openSpace(page, "farm_expansion");
    await page.locator("#stables").fill(cells.join(","));
    return uiPost(page, "/api/play", () => page.locator("#confirm").click());
  }

  async function advanceOnSeat(api, view, seat, space, detail, avoid) {
    let current = view;
    for (let step = 0; step < 40; step++) {
      if (current.harvest) {
        current = await finishHarvestApi(api, current);
        continue;
      }
      if (current.public.active_player === seat && !current.public.used.includes(space)) {
        return api("/api/play", {space, detail});
      }
      const action = avoid(current);
      assert.ok(action, `no neutral action available while advancing to seat ${seat}`);
      current = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
    }
    throw new Error(`did not reach seat ${seat} with ${space} available`);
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
      assert.ok(owner(played.view).played_cards.includes("E114"));
      assert.equal(owner(played.view).supply.grain, 0, "playing E114 grants nothing");
      assert.equal(owner(played.view).supply.vegetable, 0);

      // Starting supply is empty: gather wood from the ordinary Forest accumulation space.
      view = await advanceUntil(api, played.view, v => v.legal.includes("forest"), avoidTargetSpaces);
      await reload(page);
      const wooded1 = await placeWithUi(page, "forest");
      assert.equal(owner(wooded1.view).supply.wood, 3);
      view = await advanceUntil(api, wooded1.view, v => v.legal.includes("forest"), avoidTargetSpaces);
      await reload(page);
      const wooded2 = await placeWithUi(page, "forest");
      assert.equal(owner(wooded2.view).supply.wood, 6);

      // Build 1st and 2nd stables in ONE action -> 2 grain.
      view = await advanceUntil(api, wooded2.view, v => v.legal.includes("farm_expansion"), avoidTargetSpaces);
      const cells = view.detail_hints?.farm_expansion?.stable_cells ?? [];
      assert.ok(cells.length >= 4, "canonical farm must offer at least 4 stable cells");
      const before1 = owner(view).supply;
      const built1 = await buildStablesWithUi(page, [cells[0], cells[1]]);
      assert.equal(owner(built1.view).supply.grain, before1.grain + 2, "1st/2nd -> 2 grain");
      assert.equal(owner(built1.view).supply.vegetable, before1.vegetable);
      assert.equal(owner(built1.view).supply.wood, before1.wood - 4);
      assert.equal(owner(built1.view).farm[cells[0]].stable, true);
      assert.equal(owner(built1.view).farm[cells[1]].stable, true);

      // Refill wood, then build 3rd and 4th stables in ONE action -> 2 vegetables.
      view = await advanceUntil(api, built1.view, v => v.legal.includes("forest"), avoidTargetSpaces);
      await reload(page);
      const wooded3 = await placeWithUi(page, "forest");
      view = await advanceUntil(api, wooded3.view, v => v.legal.includes("farm_expansion"), avoidTargetSpaces);
      const before2 = owner(view).supply;
      const built2 = await buildStablesWithUi(page, [cells[2], cells[3]]);
      assert.equal(owner(built2.view).supply.grain, before2.grain, "3rd/4th grant no grain");
      assert.equal(owner(built2.view).supply.vegetable, before2.vegetable + 2, "3rd/4th -> 2 veg");
      assert.equal(owner(built2.view).farm[cells[2]].stable, true);
      assert.equal(owner(built2.view).farm[cells[3]].stable, true);

      // Negative: rejected construction (room cell, wood 1) leaves resources untouched.
      const beforeFail = owner(built2.view).supply;
      const rejected = await page.request.post(endpoint("/api/play"), {
        data: {space: "farm_expansion", detail: {Build: {rooms: [], stables: [0]}}},
      });
      assert.equal(rejected.ok(), false, "invalid stable build must be rejected");
      const afterFail = owner(await state(page));
      assert.equal(afterFail.supply.grain, beforeFail.grain);
      assert.equal(afterFail.supply.vegetable, beforeFail.vegetable);

      // Negative: other seat's stable builds do not trigger seat 0's E114.
      let s = await state(page);
      const prevOwner = owner(s).supply;
      const opponentForest = await advanceOnSeat(
        api, s, 1, "forest", "None",
        v => [avoidTargetSpaces(v)[0], "None"],
      );
      const opponentCells = opponentForest.public.players[1].farm
        .map((cell, index) => [cell, index])
        .filter(([cell]) => cell.tile === "Empty" && !cell.stable)
        .slice(0, 2)
        .map(([, index]) => index);
      assert.equal(opponentCells.length, 2);
      const opponentBuilt = await advanceOnSeat(
        api, opponentForest, 1, "farm_expansion",
        {Build: {rooms: [], stables: opponentCells}},
        v => [avoidTargetSpaces(v)[0], "None"],
      );
      assert.equal(opponentBuilt.public.players[1].farm[opponentCells[0]].stable, true);
      assert.equal(owner(opponentBuilt).supply.grain, prevOwner.grain, "other seat's build must not grant owner grain");
      assert.equal(owner(opponentBuilt).supply.vegetable, prevOwner.vegetable, "other seat's build must not grant owner veg");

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
