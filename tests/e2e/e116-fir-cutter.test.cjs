"use strict";

// E116 もみの木切り (Fir Cutter) — real-browser Web verification.
//
// Coverage (no state injection, no synthetic card definitions):
// 1. Canonical unmodified `preset: "implemented"` 2-player deal: verifies the
//    live registry definition, `/api/preview` legal check, UI play via Lessons
//    (+1 food, +0 wood), UI animal-accumulation trigger (+1 wood), `#saveGame`
//    download + `#loadGame` reload, and pre-save UI replay byte-identity.
// 2. Controlled real-definition 2-player game (`makeSet([defs.E116], 2)` with
//    `extra: true`, still using the unmodified `preset: "implemented"` E116
//    definition): organically grows family to 5 through room builds and family
//    growth spaces, and verifies:
//    - on-play +1 food, +0 wood
//    - owner worker ordinals 1/2/3/4/5 on animal accumulation spaces grant
//      exact 1/1/2/2/3 wood
//    - all three animal accumulation spaces (`sheep_market`, `pig_market`,
//      `cattle_market`) trigger E116
//    - invalid `/api/preview` requests (wrong species / quantity mismatch)
//      return `{legal: false}` with state untouched
//    - non-target spaces (`forest` exact pre-accumulation, `clay_pit`,
//      `reed_bank`, `fishing`, and extra non-accumulation `animal_market`)
//      grant 0 E116 wood
//    - round reset: after a round using an animal accumulation space at
//      ordinal >= 2, a later round's 1st worker on an animal accumulation
//      space grants exactly +1 wood
//    - opponent seat isolation (case A): when seat 1 uses an animal
//      accumulation space while seat 0 owns E116, neither seat gains E116 wood
//    - `#saveGame` / `#loadGame` and pre-save UI replay byte-identity on the
//      5th-worker (+3 wood) animal-accumulation move
// 3. Opponent seat isolation (case B): when seat 1 owns and plays the real
//    E116 definition, seat 0 using an animal accumulation space grants 0 wood
//    to seat 0 (and 0 E116 wood to seat 1).
//
// Hold policy: `review.status: "needs_resolution"` (V02 worker ordinal / V03
// animal accumulation), `implementation_status: "tested"`, `web_test_status:
// "not_run"`, `simulator_test_status: "passed"`, card pools, workflows, and
// card costs are untouched by this test PR.

const assert = require("node:assert/strict");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const {test} = require("node:test");
const {
  openBrowser,
  client,
  definitionMap,
  makeSet,
  finishHarvest,
} = require("./optional-choice-helpers.cjs");
const {playOccupation} = require("./support/verify.cjs");

const CARD_ID = "E116";
const ANIMAL_ACCUM_SPACES = ["sheep_market", "pig_market", "cattle_market"];
const WOOD_ACCUM_SPACES = ["forest", "copse", "grove"];
const NON_WOOD_QUIET_SPACES = [
  "day_laborer",
  "fishing",
  "clay_pit",
  "reed_bank",
  "grain_seeds",
  "vegetable_seeds",
  "resource_market",
  "western_quarry",
  "eastern_quarry",
  "traveling_players",
  "hollow",
  "farmland",
];
const EXPECTED_WOOD_BY_ORDINAL = {1: 1, 2: 1, 3: 2, 4: 2, 5: 3};
const SPECIES_BY_SPACE = {
  sheep_market: "sheep",
  pig_market: "boar",
  cattle_market: "cattle",
};

const stateOf = view => view.harvest?.preview ?? view.public;
const roomCount = player => player.farm.filter(cell => cell.tile === "Room").length;

function assertRealE116Definition(def) {
  assert.ok(def, "E116 must exist in preset=implemented");
  assert.equal(def.id, CARD_ID);
  assert.equal(def.kind, "occupation");
  assert.deepEqual(def.cost, []);
  assert.equal(def.points, 0);
  assert.deepEqual(def.effects, [
    {OnPlayGain: {good: "food", amount: 1}},
    {
      AfterWorkerOrdinalAccumulationGain: {
        matcher: "livestock",
        tiers: [
          [null, [["wood", 1]]],
          [null, [["wood", 1]]],
          [null, [["wood", 2]]],
          [null, [["wood", 2]]],
          [null, [["wood", 3]]],
        ],
      },
    },
  ]);
}

function assertResaveMatches(originalText, resavedText, label) {
  const original = JSON.parse(originalText);
  const resaved = JSON.parse(resavedText);
  assert.deepEqual(resaved.game.public, original.game.public, `${label}: public state matches`);
  assert.deepEqual(resaved.game.log.events, original.game.log.events, `${label}: log events match`);
  assert.equal(
    resaved.game.log.initial_state_hash,
    original.game.log.initial_state_hash,
    `${label}: initial_state_hash matches`,
  );
  assert.equal(
    resaved.game.log.integrity_hash,
    original.game.log.integrity_hash,
    `${label}: integrity_hash matches`,
  );
  assert.equal(resavedText, originalText, `${label}: save_text is byte-identical`);
}

async function fetchState(page) {
  const response = await page.request.get(new URL("/api/state", page.url()).href);
  assert.equal(response.ok(), true, `/api/state failed: ${response.status()}`);
  return response.json();
}

async function saveViaApi(page) {
  const response = await page.request.post(new URL("/api/save", page.url()).href, {data: {}});
  const text = await response.text();
  assert.equal(response.ok(), true, `/api/save failed: ${text}`);
  return JSON.parse(text).save_text;
}

async function saveViaUi(page, tempDir, fileName) {
  await page.waitForFunction(
    () => typeof state !== "undefined" && !busy && !document.querySelector("#saveGame")?.disabled,
  );
  const downloadPromise = page.waitForEvent("download", {timeout: 15000});
  await page.locator("#saveGame").click();
  const download = await downloadPromise;
  const savePath = path.join(tempDir, fileName);
  await download.saveAs(savePath);
  return {savePath, text: fs.readFileSync(savePath, "utf8")};
}

async function loadRawSaveViaUi(page, saveText, fileName = "resume.json") {
  const waiting = page.waitForResponse(
    response => new URL(response.url()).pathname === "/api/load" && response.request().method() === "POST",
    {timeout: 30000},
  );
  await page.locator("#loadGame").setInputFiles({
    name: fileName,
    mimeType: "application/json",
    buffer: Buffer.from(saveText),
  });
  const response = await waiting;
  const text = await response.text();
  assert.equal(response.ok(), true, `/api/load failed (${response.status()}): ${text.slice(0, 400)}`);
  await page.waitForFunction(() => typeof state !== "undefined" && !busy);
  return JSON.parse(text);
}

async function playAnimalSpaceUi(ctx, space, {species = null, acc = 1, petFree = false, skipReload = false}) {
  const {page, openSpace, uiPost} = ctx;
  if (!skipReload) await ctx.reload();
  await openSpace(space);
  if (species) await page.locator("#species").selectOption(species);
  if (petFree && acc >= 1) {
    await page.locator("#pet").check();
    await page.locator("#discard").fill(String(acc - 1));
  } else {
    await page.locator("#discard").fill(String(acc));
  }
  const result = await uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(result.ok, true, `${space} UI submit failed: ${result.text}`);
  return result.view;
}

async function playOccupationDirect(ctx, cardId) {
  const {page, openSpace, uiPost} = ctx;
  await openSpace("lessons");
  const played = await uiPost("/api/play", () => page.evaluate(id => {
    document.querySelector("#occupation").value = id;
    document.querySelector("#confirm").click();
  }, cardId));
  assert.equal(played.ok, true, `playOccupation(${cardId}) failed: ${played.text}`);
  return played.view;
}

async function verifySaveReloadAndReplay(ctx, tempDir, label, preSaveText, afterView, replayFn) {
  const {page, api} = ctx;
  const afterState = stateOf(afterView);
  const settledAfter = afterView.harvest ? await finishHarvest(api, afterView) : afterView;
  assert.equal(settledAfter.decision, null, `${label}: no pending decision before save`);
  assert.equal(settledAfter.save_blocker ?? null, null, `${label}: save blocked: ${settledAfter.save_blocker}`);
  await ctx.reload();
  const downloaded = await saveViaUi(page, tempDir, `${label}.json`);
  const reloaded = await loadRawSaveViaUi(page, downloaded.text, `${label}.json`);
  assert.equal(
    reloaded.public.players[0].supply.wood,
    settledAfter.public.players[0].supply.wood,
    `${label}: wood preserved across save/load`,
  );
  assert.equal(
    reloaded.public.players[0].supply.food,
    settledAfter.public.players[0].supply.food,
    `${label}: food preserved across save/load`,
  );
  assert.ok(
    reloaded.public.players[0].played_cards.includes(CARD_ID),
    `${label}: E116 preserved across save/load`,
  );
  assert.deepEqual(reloaded.public, settledAfter.public, `${label}: public state preserved across save/load`);

  await loadRawSaveViaUi(page, preSaveText, `${label}-pre.json`);
  const replayedView = await replayFn();
  assert.deepEqual(
    stateOf(replayedView).players[0].supply,
    afterState.players[0].supply,
    `${label}: replayed immediate supply matches`,
  );
  const settledReplay = replayedView.harvest ? await finishHarvest(api, replayedView) : replayedView;
  assert.deepEqual(settledReplay.public, settledAfter.public, `${label}: settled replay public state matches`);
  const resavedText = await saveViaApi(page);
  assertResaveMatches(downloaded.text, resavedText, label);
  return settledAfter;
}

async function verifyAnimalPreviewRejections(ctx, space, acc) {
  const {api, page} = ctx;
  const before = await fetchState(page);
  const species = SPECIES_BY_SPACE[space];
  const wrongSpecies = species === "sheep" ? "boar" : "sheep";

  const badSpecies = await api("/api/preview", {
    kind: "work",
    space,
    detail: {
      Animals: {
        animal: wrongSpecies,
        to_pastures: [],
        to_stables: [],
        pet: false,
        cook: 0,
        discard: acc,
      },
    },
  });
  assert.deepEqual(badSpecies, {legal: false}, `${space}: wrong species preview must be rejected`);

  const badQty = await api("/api/preview", {
    kind: "work",
    space,
    detail: {
      Animals: {
        animal: species,
        to_pastures: [],
        to_stables: [],
        pet: false,
        cook: 0,
        discard: acc + 1,
      },
    },
  });
  assert.deepEqual(badQty, {legal: false}, `${space}: quantity mismatch preview must be rejected`);

  const okPreview = await api("/api/preview", {
    kind: "work",
    space,
    detail: {
      Animals: {
        animal: species,
        to_pastures: [],
        to_stables: [],
        pet: false,
        cook: 0,
        discard: acc,
      },
    },
  });
  assert.deepEqual(okPreview, {legal: true}, `${space}: valid animal preview must be accepted`);

  const after = await fetchState(page);
  assert.deepEqual(after.public, before.public, `${space}: preview must not mutate game state`);
}

function makeTempDir(t, prefix) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), prefix));
  t.after(() => fs.rmSync(dir, {recursive: true, force: true}));
  return dir;
}

async function setupCtx(t) {
  const {page, errors} = await openBrowser(t, {deferLoad: true});
  const ui = client(page);
  return {page, errors, ...ui};
}

function pickQuietSpace(view, preferred = NON_WOOD_QUIET_SPACES) {
  return preferred.find(space => view.legal.includes(space)) ?? null;
}

function openAnimalAccumSpaces(view) {
  return ANIMAL_ACCUM_SPACES.filter(
    space => view.legal.includes(space) && (view.public.animal_accumulations[space] ?? 0) > 0,
  );
}

function pickNextNonAnimalIdle(view, {allowWood = false} = {}) {
  const nonWood = pickQuietSpace(view);
  if (nonWood) return {space: nonWood, detail: "None"};
  const fallbacks = allowWood
    ? ["meeting_place", "forest", "copse", "grove"]
    : ["meeting_place"];
  const picked = fallbacks.find(space => view.legal.includes(space));
  if (picked) return {space: picked, detail: "None"};
  return null;
}

function chooseRoomBuildAction(view, targetRooms) {
  const me = view.public.players[0];
  const roomCells = view.detail_hints?.farm_expansion?.room_cells ?? [];
  if (
    roomCount(me) < targetRooms &&
    me.supply.wood >= 5 &&
    me.supply.reed >= 2 &&
    view.legal.includes("farm_expansion") &&
    roomCells.length > 0
  ) {
    return {
      space: "farm_expansion",
      detail: {Build: {rooms: [roomCells[0]], stables: []}},
    };
  }
  return null;
}

function chooseGrowthAction(view) {
  const me = view.public.players[0];
  if (me.family >= 5) return null;
  if (me.family === 4 && view.legal.includes("family_growth_no_room")) {
    return {space: "family_growth_no_room", detail: "None"};
  }
  if (roomCount(me) > me.family && view.legal.includes("family_growth_with_room")) {
    return {space: "family_growth_with_room", detail: "None"};
  }
  return null;
}

function isWoodEvent(event) {
  const space = event.payload?.Work?.action?.space;
  return event.kind === "work" && WOOD_ACCUM_SPACES.includes(space);
}

function isAnimalAccumEvent(event) {
  const space = event.payload?.Work?.action?.space;
  return event.kind === "work" && ANIMAL_ACCUM_SPACES.includes(space);
}

test("E116 canonical implemented-pool deal: on-play 1 food, animal market wood, save/load and UI replay", {
  timeout: 240000,
}, async t => {
  const tempDir = makeTempDir(t, "agricola-e116-canon-");
  const ctx = await setupCtx(t);
  const {api, page, errors} = ctx;

  let chosenSeed = null;
  let view = null;
  for (let seed = 1; seed <= 600; seed++) {
    const candidate = await api("/api/new", {players: 2, seed, budget: 1, preset: "implemented"});
    if (!candidate.hand.includes(CARD_ID)) continue;
    assertRealE116Definition(candidate.card_definitions.find(card => card.id === CARD_ID));
    let cur = candidate;
    let ok = true;
    for (let step = 0; step < 20; step++) {
      if (cur.harvest) {
        cur = await finishHarvest(api, cur);
        continue;
      }
      if (cur.decision) {
        ok = false;
        break;
      }
      if (cur.legal.includes("lessons") && cur.public.players[0].played_cards.length === 0) break;
      const space = pickQuietSpace(cur, ["day_laborer", "fishing", "grain_seeds", "clay_pit", "farmland"]);
      if (!space) {
        ok = false;
        break;
      }
      cur = await api("/api/play", {space, detail: "None"});
    }
    if (ok && cur.legal.includes("lessons") && !cur.decision && cur.public.players[0].played_cards.length === 0) {
      chosenSeed = seed;
      view = cur;
      break;
    }
  }
  assert.ok(view, "expected an unmodified preset=implemented 2p seed dealing E116 to seat 0");
  t.diagnostic(`canonical implemented-pool seed=${chosenSeed} round=${view.public.round}`);

  const playPreview = await api("/api/preview", {
    kind: "work",
    space: "lessons",
    detail: {PlayOccupation: {card_id: CARD_ID}},
  });
  assert.deepEqual(playPreview, {legal: true}, "playing E116 via lessons should preview legal");

  await ctx.reload();
  const prePlaySave = await saveViaApi(page);
  const beforePlay = view.public.players[0];
  assert.equal(beforePlay.played_cards.length, 0, "E116 is the 1st occupation (0 food lesson cost)");
  const played = await playOccupation(api, page, ctx, CARD_ID);
  const afterPlay = stateOf(played).players[0];
  assert.ok(afterPlay.played_cards.includes(CARD_ID), "E116 is in played_cards");
  assert.equal(afterPlay.supply.food, beforePlay.supply.food + 1, "on-play grants exactly +1 food");
  assert.equal(afterPlay.supply.wood, beforePlay.supply.wood, "lessons is not an animal accumulation space");

  const settledAfterPlay = await verifySaveReloadAndReplay(
    ctx,
    tempDir,
    "e116-canon-play",
    prePlaySave,
    played,
    () => playOccupationDirect(ctx, CARD_ID),
  );

  // Also observe one real animal accumulation trigger in the same canonical game.
  let cur = settledAfterPlay;
  let marketResult = null;
  for (let step = 0; step < 30; step++) {
    if (cur.harvest) {
      cur = await finishHarvest(api, cur);
      continue;
    }
    if (cur.decision || cur.public.finished) break;
    const markets = openAnimalAccumSpaces(cur);
    if (markets.length > 0) {
      const space = markets[0];
      const acc = cur.public.animal_accumulations[space];
      const ordinal = cur.public.workers_placed[0] + 1;
      const before = cur.public.players[0];
      const oppPlayed = cur.public.players[1].played_cards.slice();
      const after = await playAnimalSpaceUi(ctx, space, {acc, petFree: before.pet === null});
      marketResult = {space, ordinal, before, after: stateOf(after).players[0], oppPlayed};
      break;
    }
    const next = pickNextNonAnimalIdle(cur, {allowWood: false});
    if (!next) break;
    cur = await api("/api/play", next);
  }
  assert.ok(marketResult, "expected to reach an animal accumulation space in the canonical game");
  t.diagnostic(
    `canonical market=${marketResult.space} ord=${marketResult.ordinal} oppPlayed=${JSON.stringify(marketResult.oppPlayed)}`,
  );
  assert.equal(
    marketResult.after.supply.wood,
    marketResult.before.supply.wood + EXPECTED_WOOD_BY_ORDINAL[marketResult.ordinal],
    `canonical ${marketResult.space} ordinal ${marketResult.ordinal} grants expected wood`,
  );
  assert.deepEqual(errors, []);
});

test("E116 full matrix (real def): ordinals 1-5 wood tiers, all 3 animal markets, non-targets, round reset, seat-1 non-trigger, and ordinal-5 replay", {
  timeout: 360000,
}, async t => {
  const tempDir = makeTempDir(t, "agricola-e116-matrix-");
  const ctx = await setupCtx(t);
  const {api, page, errors} = ctx;
  const defs = await definitionMap(page, 2);
  assertRealE116Definition(defs[CARD_ID]);
  const cardSet = makeSet([defs[CARD_ID]], 2);

  let passedSummary = null;
  const attempts = [];

  for (let seed = 1; seed <= 12; seed++) {
    const startView = await api("/api/new", {players: 2, seed, budget: 1, extra: true, card_set: cardSet});
    if (!startView.hand.includes(CARD_ID)) continue;

    let view = startView;
    const seenOrdinals = new Map();
    const seenAnimalSpaces = new Set();
    let highOrdinalRound = null;
    let resetVerified = false;
    let animalMarketVerified = false;
    let forestVerified = false;
    const nonWoodNonTargets = new Set();
    let oppAnimalMarketVerified = false;
    let ordinal5ReplayVerified = false;
    let previewRejectedOnce = false;
    let e116Played = false;

    for (let step = 0; step < 260; step++) {
      if (view.harvest) {
        view = await finishHarvest(api, view);
        continue;
      }
      assert.equal(view.decision, null, `seed ${seed}: unexpected decision ${view.decision?.type}`);
      if (view.public.finished) break;

      const me = view.public.players[0];
      const round = view.public.round;
      const ordinal = view.public.workers_placed[0] + 1;
      const quota = view.public.work_quota[0];

      // 1) Play E116 as soon as Lessons is legal (1st occupation, 0 food cost).
      if (!e116Played && view.legal.includes("lessons")) {
        await ctx.reload();
        const beforePlay = me;
        const played = await playOccupation(api, page, ctx, CARD_ID);
        const afterPlay = stateOf(played).players[0];
        assert.ok(afterPlay.played_cards.includes(CARD_ID));
        assert.equal(afterPlay.supply.food, beforePlay.supply.food + 1, "on-play grants +1 food");
        assert.equal(afterPlay.supply.wood, beforePlay.supply.wood, "lessons grants +0 wood");
        e116Played = true;
        view = played;
        continue;
      }

      if (!e116Played) {
        const space = pickQuietSpace(view, ["day_laborer", "fishing", "reed_bank", "clay_pit"]);
        assert.ok(space, `seed ${seed}: no action before playing E116`);
        view = await api("/api/play", {space, detail: "None"});
        continue;
      }

      // 2) Family growth (highest priority until family === 5 so ordinals 3/4/5 unlock early).
      const growth = chooseGrowthAction(view);
      if (growth) {
        const before = view.public.players[0];
        view = await api("/api/play", growth);
        assert.equal(stateOf(view).players[0].supply.wood, before.supply.wood, `${growth.space} grants +0 wood`);
        continue;
      }

      const markets = openAnimalAccumSpaces(view);
      const resetDue = highOrdinalRound !== null && round > highOrdinalRound && !resetVerified;
      const needsThisOrdinal = !seenOrdinals.has(ordinal) || (ordinal === 1 && resetDue);
      const unseenMarkets = markets.filter(space => !seenAnimalSpaces.has(space));
      const missingHigherOrdinals = [5, 4, 3, 2].filter(ord => !seenOrdinals.has(ord) && ord <= quota);
      const highestReachableMissing = missingHigherOrdinals[0] ?? null;

      // 3) Check animal accumulation space immediately when ordinal matches a needed tier
      //    (prioritizing saving the last market for ordinal 5 once family === 5), or when
      //    we have spare unseen markets.
      const reserveForFive = !seenOrdinals.has(5) && quota === 5 && ordinal < 5 && markets.length === 1;
      const shouldTakeMarketNow = markets.length > 0 && !reserveForFive && (
        needsThisOrdinal ||
        (unseenMarkets.length > 0 && (highestReachableMissing === null || ordinal >= highestReachableMissing || markets.length >= 2))
      );
      if (shouldTakeMarketNow) {
        const space = unseenMarkets[0] ?? markets[0];
        const acc = view.public.animal_accumulations[space];
        const expectedWood = EXPECTED_WOOD_BY_ORDINAL[ordinal];
        assert.ok(expectedWood !== undefined, `unexpected worker ordinal ${ordinal}`);

        if (!previewRejectedOnce) {
          await verifyAnimalPreviewRejections(ctx, space, acc);
          previewRejectedOnce = true;
        }

        const before0 = view.public.players[0];
        const preSave = ordinal === 5 && !ordinal5ReplayVerified ? await saveViaApi(page) : null;
        const afterView = await playAnimalSpaceUi(ctx, space, {acc, petFree: before0.pet === null});
        const after0 = stateOf(afterView).players[0];
        assert.equal(
          after0.supply.wood,
          before0.supply.wood + expectedWood,
          `seed ${seed} r${round} ord${ordinal} ${space}: expected +${expectedWood} wood`,
        );

        seenAnimalSpaces.add(space);
        seenOrdinals.set(ordinal, {round, space, expectedWood});
        if (ordinal >= 2 && highOrdinalRound === null) highOrdinalRound = round;
        if (ordinal === 1 && highOrdinalRound !== null && round > highOrdinalRound) {
          resetVerified = true;
        }

        if (preSave) {
          view = await verifySaveReloadAndReplay(
            ctx,
            tempDir,
            "e116-ordinal5",
            preSave,
            afterView,
            () => playAnimalSpaceUi(ctx, space, {acc, petFree: before0.pet === null, skipReload: true}),
          );
          ordinal5ReplayVerified = true;
        } else {
          view = afterView;
        }
        continue;
      }

      // 4) Build wood rooms while growing toward family 5.
      const targetRooms = round >= 9 ? 4 : 5;
      const roomBuild = chooseRoomBuildAction(view, targetRooms);
      if (roomBuild) {
        const before0 = view.public.players[0];
        view = await api("/api/play", roomBuild);
        assert.equal(
          stateOf(view).players[0].supply.wood,
          before0.supply.wood - 5,
          "building 1 wood room spends exactly 5 wood with 0 E116 bonus",
        );
        continue;
      }

      // 5) Explicitly test non-accumulation extra `animal_market` via UI (0 wood).
      if (!animalMarketVerified && view.legal.includes("animal_market") && (me.family === 5 || highestReachableMissing === null)) {
        const before0 = view.public.players[0];
        const afterView = await playAnimalSpaceUi(ctx, "animal_market", {
          species: "boar",
          acc: 1,
          petFree: before0.pet === null,
        });
        const after0 = stateOf(afterView).players[0];
        assert.equal(after0.supply.wood, before0.supply.wood, "extra animal_market grants 0 E116 wood");
        assert.equal(after0.supply.food, before0.supply.food, "animal_market boar changes 0 food");
        animalMarketVerified = true;
        view = afterView;
        continue;
      }

      // 6) Secure start player when waiting on growth or high-ordinal animal markets.
      const needsGrowth = me.family < 5;
      const needMoreWood = roomCount(me) < targetRooms && me.supply.wood < (targetRooms - roomCount(me)) * 5;
      const needMoreReed = roomCount(me) < targetRooms && me.supply.reed < (targetRooms - roomCount(me)) * 2;

      const candidateMoves = [];
      if (needsGrowth && view.public.start_player !== 0 && view.legal.includes("meeting_place")) {
        candidateMoves.push("meeting_place");
      }
      if (needMoreReed && view.legal.includes("reed_bank") && (view.public.accumulations.reed_bank ?? 0) > 0) {
        candidateMoves.push("reed_bank");
      }
      if (needMoreWood && view.legal.includes("forest") && (view.public.accumulations.forest ?? 0) > 0) {
        candidateMoves.push("forest");
      }
      if (needMoreWood && view.legal.includes("copse") && (view.public.accumulations.copse ?? 0) > 0) {
        candidateMoves.push("copse");
      }
      if (!forestVerified && view.legal.includes("forest") && (view.public.accumulations.forest ?? 0) > 0) {
        candidateMoves.push("forest");
      }
      if (!animalMarketVerified && view.legal.includes("animal_market") && round >= 3) {
        const before0 = view.public.players[0];
        const afterView = await playAnimalSpaceUi(ctx, "animal_market", {
          species: "boar",
          acc: 1,
          petFree: before0.pet === null,
        });
        const after0 = stateOf(afterView).players[0];
        assert.equal(after0.supply.wood, before0.supply.wood, "extra animal_market grants 0 E116 wood");
        assert.equal(after0.supply.food, before0.supply.food, "animal_market boar changes 0 food");
        animalMarketVerified = true;
        view = afterView;
        continue;
      }
      if (view.public.start_player !== 0 && highestReachableMissing !== null && view.legal.includes("meeting_place")) {
        candidateMoves.push("meeting_place");
      }
      for (const space of NON_WOOD_QUIET_SPACES) {
        if (view.legal.includes(space)) candidateMoves.push(space);
      }
      if (view.legal.includes("meeting_place")) candidateMoves.push("meeting_place");
      if (view.legal.includes("forest")) candidateMoves.push("forest");
      if (view.legal.includes("copse")) candidateMoves.push("copse");
      if (view.legal.includes("grove")) candidateMoves.push("grove");

      const chosen = candidateMoves[0];
      assert.ok(chosen, `seed ${seed} r${round} ord${ordinal}: no legal fallback move`);
      const before0 = view.public.players[0];
      const before1 = view.public.players[1];
      const preAccum = WOOD_ACCUM_SPACES.includes(chosen) ? (view.public.accumulations[chosen] ?? 0) : 0;
      const beforeAnimalUsedCount = ANIMAL_ACCUM_SPACES.filter(s => view.public.used.includes(s)).length;
      const prevSave = (!oppAnimalMarketVerified && !WOOD_ACCUM_SPACES.includes(chosen))
        ? await saveViaApi(page)
        : null;
      const prevLogLen = prevSave ? JSON.parse(prevSave).game.log.events.length : 0;

      const afterView = await api("/api/play", {space: chosen, detail: "None"});
      const after0 = stateOf(afterView).players[0];
      const after1 = stateOf(afterView).players[1];

      assert.equal(
        after0.supply.wood,
        before0.supply.wood + preAccum,
        `seed ${seed} r${round} ord${ordinal} ${chosen}: non-target space must grant exact ${preAccum} wood`,
      );
      if (chosen === "forest") forestVerified = true;
      if (["clay_pit", "reed_bank", "fishing"].includes(chosen)) nonWoodNonTargets.add(chosen);

      // Detect opponent seat 1 using an animal accumulation space during this turn window.
      if (prevSave && !oppAnimalMarketVerified) {
        const afterAnimalUsedCount = ANIMAL_ACCUM_SPACES.filter(
          s => (afterView.public.round === round ? afterView.public.used.includes(s) : true),
        ).length;
        if (afterAnimalUsedCount > beforeAnimalUsedCount || afterView.public.round !== round) {
          const postSave = afterView.save_blocker ? null : await saveViaApi(page);
          if (postSave) {
            const deltaEvents = JSON.parse(postSave).game.log.events.slice(prevLogLen);
            const oppEvents = deltaEvents.filter(event => event.player === 1);
            const oppTookAnimal = oppEvents.some(isAnimalAccumEvent);
            const oppTookWood = oppEvents.some(isWoodEvent);
            if (oppTookAnimal) {
              assert.equal(
                after0.supply.wood,
                before0.supply.wood,
                "seat 0 must gain 0 wood when seat 1 uses an animal accumulation space",
              );
              if (!oppTookWood) {
                assert.equal(
                  after1.supply.wood,
                  before1.supply.wood,
                  "seat 1 must gain 0 E116 wood when seat 0 owns E116",
                );
                oppAnimalMarketVerified = true;
              }
            }
          }
        }
      }

      view = afterView;
    }

    const summary = {
      seed,
      ordinals: Object.fromEntries([...seenOrdinals.entries()].sort((a, b) => a[0] - b[0])),
      spaces: [...seenAnimalSpaces].sort(),
      resetVerified,
      animalMarketVerified,
      forestVerified,
      nonWoodNonTargets: [...nonWoodNonTargets].sort(),
      oppAnimalMarketVerified,
      ordinal5ReplayVerified,
      previewRejectedOnce,
    };
    attempts.push(summary);

    const complete = [1, 2, 3, 4, 5].every(ord => seenOrdinals.has(ord)) &&
      ANIMAL_ACCUM_SPACES.every(space => seenAnimalSpaces.has(space)) &&
      resetVerified &&
      animalMarketVerified &&
      forestVerified &&
      nonWoodNonTargets.size >= 2 &&
      oppAnimalMarketVerified &&
      ordinal5ReplayVerified &&
      previewRejectedOnce;
    if (complete) {
      passedSummary = summary;
      break;
    }
  }

  t.diagnostic(`matrix attempts=${JSON.stringify(attempts)}`);
  assert.ok(passedSummary, `expected a seed to complete the full E116 matrix: ${JSON.stringify(attempts)}`);
  assert.deepEqual(errors, []);
});

test("E116 other-seat ownership (real def): seat 1 owning E116 grants 0 wood to seat 0 on animal markets", {
  timeout: 180000,
}, async t => {
  const ctx = await setupCtx(t);
  const {api, page, errors} = ctx;
  const defs = await definitionMap(page, 2);
  assertRealE116Definition(defs[CARD_ID]);
  const cardSet = makeSet([defs[CARD_ID]], 2);

  let verified = null;
  const diagnostics = [];
  for (let seed = 1; seed <= 40; seed++) {
    let view = await api("/api/new", {players: 2, seed, budget: 1, card_set: cardSet});
    if (view.hand.includes(CARD_ID)) continue; // require E116 to be outside seat 0's hand (seat 1 / undealt)

    let oppE116Round = null;
    let sawSeat0OnlyCheck = false;
    for (let step = 0; step < 120; step++) {
      if (view.harvest) {
        view = await finishHarvest(api, view);
        continue;
      }
      if (view.public.finished || view.decision) break;
      const oppHasE116 = view.public.players[1].played_cards.includes(CARD_ID);
      if (oppHasE116) {
        if (oppE116Round === null) oppE116Round = view.public.round;
        const markets = openAnimalAccumSpaces(view);
        if (markets.length > 0) {
          const space = markets[0];
          const acc = view.public.animal_accumulations[space];
          const ordinal = view.public.workers_placed[0] + 1;
          const before0 = view.public.players[0];
          const before1 = view.public.players[1];
          const preSave = await saveViaApi(page);
          const prevLogLen = JSON.parse(preSave).game.log.events.length;

          const afterView = await playAnimalSpaceUi(ctx, space, {acc, petFree: before0.pet === null});
          const after0 = stateOf(afterView).players[0];
          const after1 = stateOf(afterView).players[1];
          assert.equal(after0.supply.wood, before0.supply.wood, "non-owner seat 0 gains 0 wood");
          sawSeat0OnlyCheck = true;

          const postSave = afterView.save_blocker ? null : await saveViaApi(page);
          const oppEvents = postSave
            ? JSON.parse(postSave).game.log.events.slice(prevLogLen).filter(event => event.player === 1)
            : null;
          const oppTookWood = oppEvents ? oppEvents.some(isWoodEvent) : true;
          if (!oppTookWood) {
            assert.equal(
              after1.supply.wood,
              before1.supply.wood,
              "owner seat 1 gains 0 wood when non-owner seat 0 uses an animal accumulation space",
            );
            verified = {seed, oppE116Round, round: view.public.round, ordinal, space, acc, oppMoves: oppEvents.length};
            break;
          }
          view = afterView;
          continue;
        }
        // Let seat 1 finish its round workers without seat 0 consuming animal markets.
        const quiet = pickNextNonAnimalIdle(view, {allowWood: true});
        if (!quiet) break;
        view = await api("/api/play", quiet);
        continue;
      }
      // Leave `lessons` open so CPU seat 1 plays E116 promptly.
      const quiet = pickNextNonAnimalIdle(view, {allowWood: true});
      if (!quiet) break;
      view = await api("/api/play", quiet);
    }
    diagnostics.push({seed, oppE116Round, sawSeat0OnlyCheck});
    if (verified) break;
  }

  t.diagnostic(`other-seat case B diagnostics=${JSON.stringify(diagnostics.slice(0, 15))}`);
  assert.ok(verified, "expected a seed where seat 1 plays E116 and seat 0 uses an animal accumulation space with both seats' wood verified");
  t.diagnostic(`other-seat case B verified: ${JSON.stringify(verified)}`);
  assert.deepEqual(errors, []);
});
