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

      // Gather wood via the ordinary Forest accumulation space.
      view = await advanceUntil(api, played.view, v => v.legal.includes("forest"), avoidTargetSpaces);
      await reload(page);
      const wooded = await placeWithUi(page, "forest");
      assert.ok(owner(wooded.view).supply.wood >= 4, "Forest must fund the first stables");

      // 1st stable -> +1 grain.
      view = await advanceUntil(api, wooded.view, v => v.legal.includes("farm_expansion"), avoidTargetSpaces);
      const cells = view.detail_hints?.farm_expansion?.stable_cells ?? [];
      assert.ok(cells.length >= 4, "canonical farm must offer at least 4 stable cells");
      const before1 = owner(view).supply;
      const built1 = await buildStablesWithUi(page, [cells[0]]);
      assert.equal(owner(built1.view).supply.grain, before1.grain + 1, "1st stable -> 1 grain");
      assert.equal(owner(built1.view).supply.vegetable, before1.vegetable);
      assert.equal(owner(built1.view).supply.wood, before1.wood - 2);
      assert.equal(owner(built1.view).farm[cells[0]].stable, true);

      // 2nd stable -> +1 grain.
      view = await advanceUntil(api, built1.view, v => v.legal.includes("farm_expansion"), avoidTargetSpaces);
      const before2 = owner(view).supply;
      const built2 = await buildStablesWithUi(page, [cells[1]]);
      assert.equal(owner(built2.view).supply.grain, before2.grain + 1, "2nd stable -> 1 grain");
      assert.equal(owner(built2.view).supply.vegetable, before2.vegetable);
      assert.equal(owner(built2.view).supply.wood, before2.wood - 2);

      // Refill wood, then build 3rd and 4th stables in ONE action -> +2 vegetables.
      view = await advanceUntil(api, built2.view, v => v.legal.includes("forest"), avoidTargetSpaces);
      await reload(page);
      const wooded2 = await placeWithUi(page, "forest");
      view = await advanceUntil(api, wooded2.view, v => v.legal.includes("farm_expansion"), avoidTargetSpaces);
      const before3 = owner(view).supply;
      const built3 = await buildStablesWithUi(page, [cells[2], cells[3]]);
      assert.equal(owner(built3.view).supply.grain, before3.grain, "3rd/4th grant no grain");
      assert.equal(owner(built3.view).supply.vegetable, before3.vegetable + 2, "3rd/4th -> 2 veg");
      assert.equal(owner(built3.view).farm[cells[2]].stable, true);
      assert.equal(owner(built3.view).farm[cells[3]].stable, true);

      // Negative: rejected construction (room cell, no wood) leaves resources untouched.
      const beforeFail = owner(built3.view).supply;
      const rejected = await page.request.post(endpoint("/api/play"), {
        data: {space: "farm_expansion", detail: {Build: {rooms: [], stables: [0]}}},
      });
      assert.equal(rejected.ok(), false, "invalid stable build must be rejected");
      const afterFail = owner(await state(page));
      assert.equal(afterFail.supply.grain, beforeFail.grain);
      assert.equal(afterFail.supply.vegetable, beforeFail.vegetable);

      // Negative: other seat's stable builds do not trigger seat 0's E114.
      let s = await state(page);
      for (let step = 0; step < 40; step++) {
        if (s.public.active_player === 1 && s.public.used.indexOf("forest") === -1) {
          s = await api("/api/play", {space: "forest", detail: "None"});
          break;
        }
        s = await api("/api/play", {space: avoidTargetSpaces(s)[0], detail: "None"});
      }
      assert.equal(s.public.active_player, 1, "reached seat 1's turn");
      const otherBefore = owner(await state(page)).supply;
      const opponentCells = s.public.players[1].farm
        .map((cell, index) => [cell, index])
        .filter(([cell]) => cell.tile === "Empty" && !cell.stable)
        .slice(0, 2)
        .map(([, index]) => index);
      assert.equal(opponentCells.length, 2);
      const opponentBuilt = await api("/api/play", {
        space: "farm_expansion",
        detail: {Build: {rooms: [], stables: opponentCells}},
      });
      assert.equal(opponentBuilt.public.players[1].farm[opponentCells[0]].stable, true);
      assert.equal(owner(opponentBuilt).supply.grain, otherBefore.grain, "other seat's build must not grant owner grain");
      assert.equal(owner(opponentBuilt).supply.vegetable, otherBefore.vegetable, "other seat's build must not grant owner veg");

      // Save -> reload -> replay via the real browser session.
      const finalHash = (await state(page)).public;
      await reload(page);
      const reloaded = await state(page);
      assert.deepEqual(reloaded.public, finalHash, "reload must preserve the played state");
      assert.deepEqual(errors, []);
    } finally {
      await page.close();
    }
  });
});
