"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  finishHarvest, openHand, playOccupation, richOccupation, start,
} = require("./support/verify-batch25.cjs");
const {loadSaveText} = require("./support/verify-batch2.cjs");

const CARD = "E158", SETUP = "E2E_SETUP_E158";
const quarries = ["western_quarry", "eastern_quarry"];
const noFood = ["clay_pit", "forest", "reed_bank", "grain_seeds", "vegetable_seeds", "copse", "grove", "hollow"];
const safe = [...noFood, "day_laborer", "fishing"];
const owner = view => view.public.players[0];

function noFoodAction(view) {
  return noFood.find(s => view.legal.includes(s));
}

function exactLastWorker(view) {
  return view.public.workers_placed[0] + 1 === view.public.work_quota[0] &&
    view.public.workers_placed.slice(1).every((n, i) => n === view.public.work_quota[i + 1]);
}

async function placeUi(ctx, space) {
  await ctx.reload();
  await ctx.openSpace(space);
  const [sent, played] = await Promise.all([
    ctx.page.waitForRequest(r => r.method() === "POST" && new URL(r.url()).pathname === "/api/play"),
    ctx.uiPost("/api/play", () => ctx.page.locator("#confirm").click()),
  ]);
  assert.equal(played.ok, true, played.text);
  assert.equal(sent.postDataJSON().space, space);
  assert.equal(sent.postDataJSON().detail, "None");
  return played.view;
}

async function saveAndReplay(ctx, view) {
  const saved = (await ctx.api("/api/save", {})).save_text;
  const loaded = await loadSaveText(ctx, saved);
  assert.deepEqual(loaded.public, view.public);
  assert.equal((await ctx.api("/api/save", {})).save_text, saved);
  return loaded;
}

test("E158: real final worker counts occupied quarry piles, not their stone quantity", {
  timeout: 300000,
}, async t => {
  const ctx = await start(t, {
    players: 2,
    cardIds: [CARD, SETUP],
    definitions: {[SETUP]: richOccupation(SETUP, [], {food: 30, wood: 20, reed: 12})},
  });
  const {api, errors} = ctx;
  const covered = new Set();
  let checkedMultiStone = false, checkedMidRound = false, attempts = 0;
  const scanStarted = Date.now();
  let scannedSeeds = 0, lastSeed = 0;
  // Genuine random deals only. Seat 1 starting keeps seat 0 last in ordinary
  // two-person rounds, so the pre-action pile observation is independent of
  // any later CPU stone-taking. Try other real seeds if CPU growth prevents
  // an exact last-worker boundary or leaves a quarry empty.
  for (let seed = 1; seed <= 256 && attempts < 18; seed++) {
    if (covered.size === 3 && checkedMultiStone && checkedMidRound) break;
    scannedSeeds++;
    lastSeed = seed;
    let view = await api("/api/new", {
      players: 2, seed, budget: 1, card_set: ctx.deal.card_set,
    });
    if (![CARD, SETUP].every(id => view.hand.includes(id))) continue;
    // Preserve the previously proved seed 3 path; other start orders are useful
    // once genuine family growth leaves the owner with the final worker.
    if (!covered.has(0) && view.public.start_player !== 1) continue;
    attempts++;
    ctx.view = view;
    view = await openHand(ctx, SETUP, CARD);
    view = await playOccupation(ctx, CARD);
    assert.ok(owner(view).played_cards.includes(CARD));

    for (let step = 0; step < 160 && !view.public.finished; step++) {
      if (covered.size === 3 && checkedMultiStone && checkedMidRound) break;
      if (view.harvest) {
        view = await finishHarvest(api, view);
        continue;
      }
      assert.equal(view.decision, null);
      const space = noFoodAction(view);
      if (space && exactLastWorker(view)) {
        const standing = quarries.map(id => view.public.accumulations?.[id] ?? 0);
        const expected = standing.filter(n => n > 0).length;
        const multiple = standing.some(n => n > 1);
        if (!covered.has(expected) || (multiple && !checkedMultiStone)) {
          const before = owner(view);
          const adults = view.public.work_quota[0];
          // With only E158 and a resource-only occupation, each adult has one
          // worker and any child born this round costs one food instead of two.
          const feedingNeed = adults + before.family;
          const round = view.public.round;
          const food = before.supply.food;
          const next = await placeUi(ctx, space);
          // At a harvest boundary the full public state is not committed
          // until feeding and breeding. The staged field preview must show
          // the work-phase gain before the meal is paid.
          if (next.harvest) {
            assert.equal(next.harvest.phase, "feeding");
            assert.equal(next.harvest.preview.players[0].supply.food, food + expected);
            assert.ok(food + expected >= feedingNeed);
            view = await finishHarvest(api, next);
            assert.equal(owner(view).supply.food, food + expected - feedingNeed);
          } else {
            assert.equal(next.public.round, round + 1);
            assert.equal(owner(next).supply.food, food + expected);
            view = next;
          }
          view = await saveAndReplay(ctx, view);
          covered.add(expected);
          if (multiple) checkedMultiStone = true;
          t.diagnostic(`seed=${seed} R${round} actual pre-boundary quarry piles=${standing.join("/")}; food gain=${expected}`);
          continue;
        }
      }
      if (!checkedMidRound && space && view.public.workers_placed[0] + 1 < view.public.work_quota[0]) {
        const before = owner(view).supply.food;
        const round = view.public.round;
        view = await placeUi(ctx, space);
        assert.equal(view.public.round, round);
        assert.equal(owner(view).supply.food, before, "no mid-round bonus");
        checkedMidRound = true;
        continue;
      }
      // To produce a genuine late final-worker opportunity even if CPU
      // changes the start player, build actual rooms and grow normally.
      // Neither quarry is ever consumed by the human in this setup.
      if (view.public.round >= 6 && !covered.has(2)) {
        const me = owner(view);
        const roomCount = me.farm.filter(c => c.tile === "Room").length;
        if (me.family < 4 && view.legal.includes("family_growth_with_room") && roomCount > me.family) {
          view = await api("/api/play", {space: "family_growth_with_room", detail: "None"});
          continue;
        }
        const cells = view.detail_hints?.farm_expansion?.room_cells ?? [];
        if (roomCount < 4 && me.supply.wood >= 5 && me.supply.reed >= 2 &&
            view.legal.includes("farm_expansion") && cells.length) {
          view = await api("/api/play", {space: "farm_expansion", detail: {Build: {rooms: [cells[0]], stables: []}}});
          continue;
        }
      }
      const choices = owner(view).supply.food < 12 ? ["day_laborer", "fishing", ...safe] : safe;
      const idle = choices.find(id => view.legal.includes(id));
      assert.ok(idle, `no idle space at round ${view.public.round}`);
      view = await api("/api/play", {space: idle, detail: "None"});
    }
  }
  t.diagnostic(`E158 scan: lastSeed=${lastSeed} scannedSeeds=${scannedSeeds} attempts=${attempts} elapsedMs=${Date.now() - scanStarted}`);
  assert.deepEqual([...covered].sort(), [0, 1, 2], "true final-work coverage for 0/1/2 occupied quarries");
  assert.equal(checkedMultiStone, true, "multiple stones in one quarry still count once");
  assert.equal(checkedMidRound, true);
  assert.deepEqual(errors, []);
});
