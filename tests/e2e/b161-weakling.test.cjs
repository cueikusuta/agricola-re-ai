"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, pick, playOccupation, saveReload, setupOccupation, start,
} = require("./support/verify-batch14.cjs");

// Judgment basis for the boundaries exercised below:
// - The current printed condition is whether one or more accumulation spaces
//   have 5+ goods standing before the owner's placement and the owner uses
//   none of those qualifying spaces. The revision history at
//   http://playagricola.com/Agricola/Cards/index.php?id=8933 shows the older
//   word "available" was removed on 2018-11-04 when the counted category
//   became "goods" again (food included), so this test applies no
//   availability/occupancy filter to the GET /api/state piles: any standing
//   pile of 5+ is a qualifying space. (In ordinary play an occupied
//   accumulation pile has normally already been taken, so this mainly matters
//   for piles left standing by another effect.)
// - "Do not use any of them" is applied to the whole qualifying set: using
//   one qualifying space pays 0 even if another qualifying space remains,
//   and using a non-qualifying space while several spaces qualify pays
//   exactly 1 vegetable, once for the placement.
// - The Web server advances the CPU opponents between two human posts, so a
//   returned view is (again) the human's turn and there is no opponent-turn
//   view to drive. Opponent attribution is therefore checked two ways on
//   every post: the fresh `last_actions` entries prove an opponent worker
//   placement happened inside the post (the B138 pattern), and the owner's
//   vegetable delta across the whole post must equal exactly the amount the
//   owner's own placement earns, so an opponent placement paying the owner
//   would break the assertion.
// - Setup actions deliberately avoid the fast-growing accumulation spaces
//   (Forest/Grove/Hollow) so their piles can reach 5+ through ordinary
//   round replenishment while the boundaries are hunted. CPU opponents may
//   still take those piles first, so genuine deals are retried with other
//   seeds (the E158 pattern) until every boundary has been observed in
//   normal play; nothing about the piles is injected.
const QUALIFYING_PREFERENCE = [
  "forest", "grove", "hollow", "copse", "fishing", "traveling_players",
  "clay_pit", "reed_bank", "western_quarry", "eastern_quarry",
];
const SACRIFICE_SPACES = [
  "reed_bank", "clay_pit", "fishing", "traveling_players",
  "western_quarry", "eastern_quarry", "copse",
];
const PRESERVE_SPACES = ["forest", "grove", "hollow"];

function qualifyingSpaces(view) {
  return Object.entries(view.public.accumulations ?? {})
    .filter(([, count]) => count >= 5)
    .map(([space]) => space);
}

function pileOf(view, space) {
  return view.public.accumulations?.[space] ?? 0;
}

// mode "nonqualifying": the chosen space must not be a qualifying one.
// mode "qualifying": the chosen space must be a qualifying one.
// mode "any": spend workers on non-accumulation spaces first, then on the
// smallest standing accumulation pile, preserving the fast-growing piles.
function chooseAction(view, mode) {
  const qualifying = qualifyingSpaces(view);
  const legal = id => view.legal.includes(id);
  if (mode === "qualifying") {
    const space = QUALIFYING_PREFERENCE.find(id => legal(id) && qualifying.includes(id));
    if (space) return [space, "None"];
  }
  for (const space of ["day_laborer", "grain_seeds"]) {
    if (legal(space)) return [space, "None"];
  }
  if (legal("farmland")) {
    const cell = view.public.players[0].farm
      .findIndex(entry => entry.tile === "Empty" && !entry.stable);
    if (cell >= 0) return ["farmland", {Plow: {cell}}];
  }
  const smallest = spaces => spaces
    .filter(id => legal(id) && (mode !== "nonqualifying" || pileOf(view, id) < 5))
    .sort((a, b) => pileOf(view, a) - pileOf(view, b) ||
      SACRIFICE_SPACES.indexOf(a) - SACRIFICE_SPACES.indexOf(b))[0];
  const sacrifice = smallest(SACRIFICE_SPACES);
  if (sacrifice) return [sacrifice, "None"];
  const preserved = smallest(PRESERVE_SPACES);
  if (preserved) return [preserved, "None"];
  const fallback = pick(view);
  if (fallback) return fallback;
  const lastResort = ["resource_market", "sheep_market", "pig_market",
    "cattle_market", "modest_family_growth", "family_growth_with_room"]
    .find(id => legal(id));
  if (lastResort) return [lastResort, "None"];
  return view.legal.length > 0 ? [view.legal[0], "None"] : null;
}

function freshOpponentWorks(beforeView, afterView) {
  const marker = (beforeView.last_actions ?? [])[0];
  const fresh = [];
  for (const entry of afterView.last_actions ?? []) {
    if (marker && JSON.stringify(entry) === JSON.stringify(marker)) break;
    fresh.push(entry);
  }
  return fresh.filter(entry => entry.kind === "work" && entry.player !== 0);
}

const ALL_SEEN = {
  harvest: true,
  opponent: true,
  positive: true,
  multipleOnce: true,
  usedOneOfMultiple: true,
  below: true,
};

test("B161: Weakling pays 1 vegetable once per own placement that uses no 5+ accumulation space", {
  timeout: 360000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B161", {food: 24});
  const ctx = await start(t, {
    players: 4,
    cardIds: ["B161", "E2E_SETUP_B161"],
    definitions: {E2E_SETUP_B161: setup},
  });
  const {api, errors} = ctx;

  const seen = {
    harvest: false,
    opponent: false,
    positive: false,
    multipleOnce: false,
    usedOneOfMultiple: false,
    below: false,
  };
  const allSeen = () => Object.entries(ALL_SEEN).every(([key, value]) => seen[key] === value);

  let view = null;
  let attempts = 0;
  let scannedSeeds = 0;
  let winningSeed = 0;
  const scanStart = Date.now();
  // Genuine random deals only (see the header note): retry other real seeds
  // when the CPU opponents take the standing 5+ piles before the owner's
  // turn can observe a boundary.
  for (let seed = 1; seed <= 1200 && attempts < 10 && !allSeen(); seed++) {
    scannedSeeds++;
    const dealt = await api("/api/new", {
      players: 4, seed, budget: 1, card_set: ctx.deal.card_set,
    });
    if (!dealt.hand.includes("B161") || !dealt.hand.includes("E2E_SETUP_B161")) continue;
    attempts++;
    winningSeed = seed;

    view = await playOccupation(ctx, "E2E_SETUP_B161");
    view = await driveUntil(api, view,
      v => v.public.round >= 2 && v.public.active_player === 0 &&
        v.public.workers_placed[0] === 0 && v.legal.includes("lessons") &&
        !v.decision && !v.harvest,
      v => chooseAction(v, "any"), 600);
    const vegetableBeforePlay = view.public.players[0].supply.vegetable;
    view = await playOccupation(ctx, "B161");
    assert.ok(view.public.players[0].played_cards.includes("B161"),
      "B161 was legally played from the dealt hand");
    assert.ok(view.public.players[0].supply.vegetable >= vegetableBeforePlay,
      "playing B161 through Lessons did not remove vegetables");

    let guard = 0;
    while (guard++ < 1500 && !view.public.finished && !allSeen()) {
      assert.equal(view.decision ?? null, null,
        `unexpected decision ${view.decision?.type} at round ${view.public.round}`);
      if (view.harvest) {
        seen.harvest = true;
        view = await finishHarvest(api, view);
        continue;
      }
      assert.equal(view.public.active_player, 0,
        `view is not at the human turn (round ${view.public.round})`);

      const before = view;
      const qualifying = qualifyingSpaces(before);
      const pilesBefore = {...(before.public.accumulations ?? {})};
      const vegetableBefore = before.public.players[0].supply.vegetable;

      const mode = qualifying.length >= 2 && !seen.multipleOnce
        ? "nonqualifying"
        : qualifying.length >= 2 && !seen.usedOneOfMultiple
          ? "qualifying"
          : qualifying.length >= 1 && !seen.positive
            ? "nonqualifying"
            : "any";
      const action = chooseAction(before, mode);
      assert.ok(action, `no legal action at round ${before.public.round}`);
      const [space, detail] = action;
      const usedQualifying = qualifying.includes(space);
      const expectedVegetable = qualifying.length > 0 && !usedQualifying
        ? vegetableBefore + 1
        : vegetableBefore;

      view = await api("/api/play", {space, detail: detail ?? "None"});
      const vegetableAfter = view.public.players[0].supply.vegetable;
      assert.ok(view.public.players[0].played_cards.includes("B161"),
        "B161 remains in the owner's played area");
      assert.equal(vegetableAfter, expectedVegetable,
        `B161 boundary mismatch: space=${space} ` +
        `qualifying=${JSON.stringify(qualifying)} piles=${JSON.stringify(pilesBefore)} ` +
        `round=${before.public.round} used=${JSON.stringify(before.public.used ?? [])} ` +
        `seed=${seed}`);

      if (freshOpponentWorks(before, view).length > 0) {
        seen.opponent = true;
      }
      if (qualifying.length > 0 && !usedQualifying &&
        vegetableAfter === vegetableBefore + 1) {
        seen.positive = true;
        if (qualifying.length >= 2) seen.multipleOnce = true;
      } else if (qualifying.length >= 2 && usedQualifying &&
        vegetableAfter === vegetableBefore) {
        seen.usedOneOfMultiple = true;
      } else if (qualifying.length === 0 &&
        vegetableAfter === vegetableBefore) {
        seen.below = true;
      }
    }
  }

  t.diagnostic(`B161 scan: lastSeed=${winningSeed} scannedSeeds=${scannedSeeds} attempts=${attempts} elapsedMs=${Date.now() - scanStart}`);
  assert.ok(attempts > 0, "no genuine deal contained both B161 and the setup occupation");
  assert.deepEqual(seen, ALL_SEEN,
    `not all B161 boundaries were reached through ordinary play ` +
    `(attempts=${attempts}): ${JSON.stringify(seen)}`);

  if (view.harvest) view = await finishHarvest(api, view);
  const vegetableAtSave = view.public.players[0].supply.vegetable;
  const accumulationsAtSave = {...(view.public.accumulations ?? {})};
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B161"),
      "B161 is still played after canonical save/load");
    assert.equal(loaded.public.players[0].supply.vegetable, vegetableAtSave,
      "save -> load preserves the B161 vegetable balance");
    assert.deepEqual(loaded.public.accumulations, accumulationsAtSave,
      "save -> load preserves the standing accumulations");
  });
  assert.deepEqual(errors, []);
});
