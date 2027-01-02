"use strict";
// batch 27 before measurement

// E114 物置小屋作り (Shed Builder) — canonical Web acceptance with save/load/replay.
// The deal comes from the real implemented pool via /api/new (no injected cards
// and no direct resource writes). Card play, wood gathering, stable construction,
// save download (#saveGame), and save restore/replay (#loadGame) are driven
// through the rendered browser controls; advancing between target turns uses the
// ordinary /api/play path.
//
// Note: the return-then-rebuild ordinal edge case (e.g. E076 Lumber Pile /
// D102 Sample Stable Maker returning a built stable before rebuilding) remains
// unresolved in data/bga-card-specs/E114.json and is intentionally NOT asserted
// or lifted here.

const assert = require("node:assert/strict");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const {test} = require("node:test");
const {connectBrowser} = require("./support/browser.cjs");
const {
  BASE,
  advanceUntil,
  apiFor,
  finishHarvestApi,
  idleAction,
  openSpace,
  playOccupationWithUi,
  placeWithUi,
  reload,
  state,
  uiPost,
} = require("./support/card-batch1.cjs");

const base = BASE;
const chrome = process.env.AGRICOLA_CHROME_BIN;
const endpoint = route => new URL(route, base).href;

// Replace the numeric literal at `targetPath` directly in the raw JSON text so
// 64-bit seeds (> 2^53) are never rounded through JSON.parse/JSON.stringify.
function replaceJsonIntegerAtPath(rawJson, targetPath, transform) {
  let i = 0;
  const n = rawJson.length;

  function skipWs() {
    while (i < n && /\s/.test(rawJson[i])) i++;
  }

  function readString() {
    assert.equal(rawJson[i], '"', `expected string at offset ${i}`);
    const start = i++;
    while (i < n) {
      const ch = rawJson[i++];
      if (ch === "\\") {
        i++;
      } else if (ch === '"') {
        return JSON.parse(rawJson.slice(start, i));
      }
    }
    throw new Error("unterminated JSON string");
  }

  function walk(depth) {
    skipWs();
    const matched = depth === targetPath.length;
    const ch = rawJson[i];
    if (ch === "{") {
      i++;
      skipWs();
      if (rawJson[i] === "}") {
        i++;
        return null;
      }
      while (i < n) {
        skipWs();
        const key = readString();
        skipWs();
        assert.equal(rawJson[i], ":", `expected ':' at offset ${i}`);
        i++;
        const nextDepth = !matched && targetPath[depth] === key ? depth + 1 : -1;
        const found = walk(nextDepth);
        if (found) return found;
        skipWs();
        if (rawJson[i] === ",") {
          i++;
          continue;
        }
        assert.equal(rawJson[i], "}", `expected '}' at offset ${i}`);
        i++;
        return null;
      }
    } else if (ch === "[") {
      i++;
      skipWs();
      if (rawJson[i] === "]") {
        i++;
        return null;
      }
      let idx = 0;
      while (i < n) {
        const nextDepth = !matched && targetPath[depth] === idx ? depth + 1 : -1;
        const found = walk(nextDepth);
        if (found) return found;
        skipWs();
        if (rawJson[i] === ",") {
          i++;
          idx++;
          continue;
        }
        assert.equal(rawJson[i], "]", `expected ']' at offset ${i}`);
        i++;
        return null;
      }
    } else if (ch === '"') {
      readString();
    } else {
      const start = i;
      while (i < n && !/[\s,\]}]/.test(rawJson[i])) i++;
      if (matched) {
        const token = rawJson.slice(start, i);
        assert.match(token, /^\d+$/, `expected integer token at path ${targetPath.join(".")}, got ${token}`);
        return {start, end: i, token};
      }
    }
    return null;
  }

  const span = walk(0);
  assert.ok(span, `could not locate JSON path ${targetPath.join(".")}`);
  const replacement = String(transform(span.token));
  assert.notEqual(replacement, span.token, "tampered token must differ");
  return rawJson.slice(0, span.start) + replacement + rawJson.slice(span.end);
}

function extractRawIntegerField(rawJson, fieldName) {
  const matches = [...rawJson.matchAll(new RegExp(`"${fieldName}"\\s*:\\s*(\\d+)`, "g"))];
  return matches.map(m => m[1]);
}

function tamperPlayer0Grain(rawJson) {
  const tampered = replaceJsonIntegerAtPath(
    rawJson,
    ["game", "public", "players", 0, "supply", "grain"],
    digits => (BigInt(digits) + 1n).toString(),
  );
  // Confirm 64-bit seeds stayed byte-identical so rejection proves replay/hash verification.
  assert.deepEqual(
    extractRawIntegerField(tampered, "round_seed"),
    extractRawIntegerField(rawJson, "round_seed"),
    "round_seed tokens must remain untouched",
  );
  assert.deepEqual(
    extractRawIntegerField(tampered, "action_seed"),
    extractRawIntegerField(rawJson, "action_seed"),
    "action_seed tokens must remain untouched",
  );
  const origGrain = JSON.parse(rawJson).game.public.players[0].supply.grain;
  const newGrain = JSON.parse(tampered).game.public.players[0].supply.grain;
  assert.equal(newGrain, origGrain + 1);
  return tampered;
}

function assertCanonicalSave(saveText, {expectedGrain, expectedVeg, expectedStables}) {
  const parsed = JSON.parse(saveText);
  assert.equal(parsed.format, "agricola-web-save");
  assert.equal(parsed.schema_version, 1);
  assert.ok(parsed.game?.log?.initial_public_state, "save must include initial_public_state for replay");
  assert.equal(typeof parsed.game.log.initial_state_hash, "string");
  assert.ok(parsed.game.log.initial_state_hash.length > 0, "save must include initial_state_hash");
  assert.equal(typeof parsed.game.log.integrity_hash, "string");
  assert.ok(parsed.game.log.integrity_hash.length > 0, "save must include integrity_hash");
  assert.ok(Array.isArray(parsed.game.log.events) && parsed.game.log.events.length > 0, "save must record events");

  const eventsJson = JSON.stringify(parsed.game.log.events);
  assert.ok(eventsJson.includes("E114"), "canonical event log must include playing E114");
  assert.ok(eventsJson.includes("farm_expansion"), "canonical event log must include farm_expansion");

  const p0 = parsed.game.public.players[0];
  assert.ok(p0.played_cards.includes("E114"));
  assert.equal(p0.supply.grain, expectedGrain);
  assert.equal(p0.supply.vegetable, expectedVeg);
  assert.equal(p0.farm.filter(cell => cell.stable).length, expectedStables);
  return parsed;
}

function assertCanonicalResaveMatches(originalText, originalParsed, resavedText, resavedParsed, label) {
  assert.deepEqual(resavedParsed.game.public, originalParsed.game.public, `${label}: public state matches on resave`);
  assert.deepEqual(resavedParsed.game.log.events, originalParsed.game.log.events, `${label}: event log matches on resave`);
  assert.equal(
    resavedParsed.game.log.initial_state_hash,
    originalParsed.game.log.initial_state_hash,
    `${label}: initial_state_hash matches on resave`,
  );
  assert.equal(
    resavedParsed.game.log.integrity_hash,
    originalParsed.game.log.integrity_hash,
    `${label}: integrity_hash matches on resave`,
  );
  assert.equal(resavedText, originalText, `${label}: canonical unlimited save round-trips verbatim`);
}

test("E114 canonical Web acceptance", {timeout: 900000}, async t => {
  const tempDir = fs.mkdtempSync(path.join(os.tmpdir(), "agricola-e114-"));
  const browser = await connectBrowser({
    ...(chrome ? {executablePath: chrome} : {channel: "chrome"}),
    headless: true,
  });
  t.after(async () => {
    await browser.close();
    fs.rmSync(tempDir, {recursive: true, force: true});
  });

  async function newPage() {
    const page = await browser.newPage({locale: "ja-JP", viewport: {width: 1280, height: 850}});
    const errors = [];
    page.on("pageerror", error => errors.push(error.message));
    await page.goto(base);
    await page.waitForFunction(() => !!state && !busy);
    return {page, errors};
  }

  async function canonicalDealWithE114(api) {
    // Seed 34 is the first canonical deal that puts E114 in seat 0's hand;
    // the full 1..200 scan stays as a fallback.
    const seeds = [34, ...Array.from({length: 200}, (_, i) => i + 1).filter(seed => seed !== 34)];
    for (const seed of seeds) {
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

  async function settleForSave(page, api, view) {
    const settled = view.harvest ? await finishHarvestApi(api, view) : view;
    assert.equal(Boolean(settled.harvest), false, "harvest must be finished before saving");
    assert.equal(Boolean(settled.decision), false, "no pending decision before saving");
    assert.equal(settled.save_blocker ?? null, null, `save blocked: ${settled.save_blocker}`);
    await reload(page);
    return settled;
  }

  async function saveGameViaUi(page, fileName) {
    await page.waitForFunction(() => !!state && !busy && !document.querySelector("#saveGame")?.disabled);
    const downloadPromise = page.waitForEvent("download", {timeout: 15000});
    await page.locator("#saveGame").click();
    const download = await downloadPromise;
    const savePath = path.join(tempDir, fileName);
    await download.saveAs(savePath);
    const text = fs.readFileSync(savePath, "utf8");
    return {savePath, text, suggested: download.suggestedFilename()};
  }

  async function startFreshSession(page, api, seed) {
    const fresh = await api("/api/new", {players: 2, seed: seed + 1, budget: 1, preset: "implemented"});
    assert.equal(fresh.public.round, 1, "fresh session must start at round 1");
    assert.equal(fresh.public.players[0].played_cards.includes("E114"), false, "fresh session must not hold E114");
    assert.equal(fresh.public.players[0].supply.grain, 0, "fresh session starts with 0 grain");
    assert.equal(fresh.public.players[0].supply.vegetable, 0, "fresh session starts with 0 vegetable");
    assert.equal(
      fresh.public.players[0].farm.filter(cell => cell.stable).length,
      0,
      "fresh session starts with 0 stables",
    );
    await reload(page);
    return fresh;
  }

  async function loadGameViaUi(page, savePath, expectedPublic) {
    const baseName = path.basename(savePath);
    const responsePromise = page.waitForResponse(
      res => res.url().endsWith("/api/load") && res.request().method() === "POST",
      {timeout: 30000},
    );
    await page.locator("#loadGame").setInputFiles(savePath);
    const response = await responsePromise;
    const body = await response.text();
    assert.equal(response.ok(), true, `/api/load rejected (${response.status()}): ${body.slice(0, 400)}`);
    await page.waitForFunction(
      name => {
        const status = document.querySelector("#saveStatus")?.textContent || "";
        return !busy && status.includes("読み込みました") && status.includes(name);
      },
      baseName,
      {timeout: 20000},
    );
    const loaded = JSON.parse(body);
    assert.deepEqual(loaded.public, expectedPublic, "loaded public state must match saved state after replay");

    // True browser reload (not cached helper) confirms server session persisted replayed state.
    await page.reload({waitUntil: "domcontentloaded"});
    await page.waitForFunction(() => !!state && !busy);
    const afterReload = await state(page);
    assert.deepEqual(afterReload.public, expectedPublic, "true page reload must preserve replayed state");
    return afterReload;
  }

  async function rejectTamperedSaveViaUi(page, saveText, fileName, expectedPublic) {
    const tamperedText = tamperPlayer0Grain(saveText);
    const tamperedPath = path.join(tempDir, fileName);
    fs.writeFileSync(tamperedPath, tamperedText, "utf8");
    const responsePromise = page.waitForResponse(
      res => res.url().endsWith("/api/load") && res.request().method() === "POST",
      {timeout: 30000},
    );
    await page.locator("#loadGame").setInputFiles(tamperedPath);
    const response = await responsePromise;
    assert.equal(response.ok(), false, "tampered grain save must be rejected by server replay validation");
    await page.waitForFunction(() => {
      const status = document.querySelector("#saveStatus")?.textContent || "";
      return !busy && status.includes("読み込めません");
    }, undefined, {timeout: 20000});
    assert.deepEqual((await state(page)).public, expectedPublic, "rejected tampered save must not mutate state");
  }

  await t.test("normal deal -> E114 -> ordinal 1-2/3-4 -> mid & final canonical save/load/replay, tamper reject and negatives", async () => {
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
      const before1 = actionOwner(view).supply;
      const otherBefore1 = otherSeatSnapshot(view);
      const built1 = await buildStablesWithUi(page, [cells[0], cells[1]]);
      assert.equal(actionOwner(built1.view).supply.grain, before1.grain + 2, "1st/2nd -> 2 grain");
      assert.equal(actionOwner(built1.view).supply.vegetable, before1.vegetable);
      assert.equal(actionOwner(built1.view).supply.wood, before1.wood - 4);
      assert.equal(actionOwner(built1.view).farm[cells[0]].stable, true);
      assert.equal(actionOwner(built1.view).farm[cells[1]].stable, true);
      assert.deepEqual(otherSeatSnapshot(built1.view), otherBefore1, "owner's build must not grant the other seat");

      // Mid-game canonical save -> tamper reject -> fresh session -> UI load/replay -> true reload.
      const midView = await settleForSave(page, api, built1.view);
      const midPublic = midView.public;
      const midOwner = midPublic.players[0];
      const midSave = await saveGameViaUi(page, `e114-mid-${seed}.json`);
      assertCanonicalSave(midSave.text, {
        expectedGrain: midOwner.supply.grain,
        expectedVeg: midOwner.supply.vegetable,
        expectedStables: 2,
      });
      await rejectTamperedSaveViaUi(page, midSave.text, `e114-mid-tampered-${seed}.json`, midPublic);
      await startFreshSession(page, api, seed);
      const resumedMid = await loadGameViaUi(page, midSave.savePath, midPublic);

      // Continue from the replayed mid-game state: 3rd & 4th stables must grant 2 vegetables, NOT reset to grain.
      view = await advanceUntil(api, resumedMid, v => v.legal.includes("forest"), avoidTargetSpaces);
      await reload(page);
      const wooded3 = await placeWithUi(page, "forest");
      view = await advanceUntil(api, wooded3.view, v => v.legal.includes("farm_expansion"), avoidTargetSpaces);
      const remainingCells = view.detail_hints?.farm_expansion?.stable_cells ?? [];
      assert.ok(remainingCells.includes(cells[2]) && remainingCells.includes(cells[3]));
      const before2 = actionOwner(view).supply;
      const otherBefore2 = otherSeatSnapshot(view);
      const built2 = await buildStablesWithUi(page, [cells[2], cells[3]]);
      assert.equal(actionOwner(built2.view).supply.grain, before2.grain, "3rd/4th grant no grain");
      assert.equal(actionOwner(built2.view).supply.vegetable, before2.vegetable + 2, "3rd/4th -> 2 veg");
      assert.equal(actionOwner(built2.view).farm[cells[2]].stable, true);
      assert.equal(actionOwner(built2.view).farm[cells[3]].stable, true);
      assert.deepEqual(otherSeatSnapshot(built2.view), otherBefore2, "owner's build must not grant the other seat");

      // Settle any harvest boundary before checking rejection and final canonical save/replay.
      const afterBuilt2 = await settleForSave(page, api, built2.view);

      // Negative: rejected construction (room cell) leaves state and resources untouched.
      const beforeFail = afterBuilt2.public.players[0].supply;
      const rejected = await page.request.post(endpoint("/api/play"), {
        data: {space: "farm_expansion", detail: {Build: {rooms: [], stables: [0]}}},
      });
      assert.equal(rejected.ok(), false, "invalid stable build must be rejected");
      const afterFail = await state(page);
      assert.equal(afterFail.public.players[0].supply.grain, beforeFail.grain);
      assert.equal(afterFail.public.players[0].supply.vegetable, beforeFail.vegetable);
      assert.deepEqual(afterFail.public, afterBuilt2.public, "rejected build must leave public state untouched");

      // Final canonical save -> tamper reject -> fresh session -> UI load/replay -> true reload -> resave match.
      const finalPublic = afterFail.public;
      const finalOwner = finalPublic.players[0];
      const finalSave = await saveGameViaUi(page, `e114-final-${seed}.json`);
      const finalParsed = assertCanonicalSave(finalSave.text, {
        expectedGrain: finalOwner.supply.grain,
        expectedVeg: finalOwner.supply.vegetable,
        expectedStables: 4,
      });
      await rejectTamperedSaveViaUi(page, finalSave.text, `e114-final-tampered-${seed}.json`, finalPublic);
      await startFreshSession(page, api, seed);
      await loadGameViaUi(page, finalSave.savePath, finalPublic);
      const resaved = await saveGameViaUi(page, `e114-final-resave-${seed}.json`);
      const resavedParsed = JSON.parse(resaved.text);
      assertCanonicalResaveMatches(finalSave.text, finalParsed, resaved.text, resavedParsed, "final");

      assert.deepEqual(errors, []);
    } finally {
      await page.close();
    }
  });

  await t.test("normal deal -> preexisting 2 stables -> E114 (non-retroactive) -> 3rd/4th veg -> canonical save/load/replay", async () => {
    const {page, errors} = await newPage();
    try {
      const api = apiFor(page);
      const {seed, view: dealt} = await canonicalDealWithE114(api);
      assert.ok(dealt.hand.includes("E114"), `canonical seed ${seed} dealt E114`);
      await reload(page);

      // Gather wood and build the first 2 stables BEFORE playing E114.
      let view = await advanceUntil(api, dealt, v => v.legal.includes("forest"), avoidTargetSpaces);
      await reload(page);
      const wooded1 = await placeWithUi(page, "forest");
      view = await advanceUntil(api, wooded1.view, v => v.legal.includes("forest"), avoidTargetSpaces);
      await reload(page);
      const wooded2 = await placeWithUi(page, "forest");
      view = await advanceUntil(api, wooded2.view, v => v.legal.includes("farm_expansion"), avoidTargetSpaces);
      const firstCells = view.detail_hints?.farm_expansion?.stable_cells ?? [];
      assert.ok(firstCells.length >= 4, "canonical farm must offer at least 4 stable cells");
      const preBuilt = await buildStablesWithUi(page, [firstCells[0], firstCells[1]]);
      assert.equal(actionOwner(preBuilt.view).played_cards.includes("E114"), false);
      assert.equal(actionOwner(preBuilt.view).supply.grain, 0);
      assert.equal(actionOwner(preBuilt.view).supply.vegetable, 0);
      assert.equal(actionOwner(preBuilt.view).farm.filter(cell => cell.stable).length, 2);

      // Play E114 with 2 stables already built: must not trigger retroactively.
      view = await advanceUntil(api, preBuilt.view, v => v.legal.includes("lessons"), avoidTargetSpaces);
      await reload(page);
      const beforePlay = actionOwner(view).supply;
      const played = await playOccupationWithUi(page, "E114");
      assert.ok(actionOwner(played.view).played_cards.includes("E114"));
      assert.equal(actionOwner(played.view).supply.grain, beforePlay.grain, "no retroactive grain");
      assert.equal(actionOwner(played.view).supply.vegetable, beforePlay.vegetable, "no retroactive vegetable");

      // Gather wood and build the 3rd & 4th stables: pre-existing stables count toward the ordinal.
      view = await advanceUntil(api, played.view, v => v.legal.includes("forest"), avoidTargetSpaces);
      await reload(page);
      const wooded3 = await placeWithUi(page, "forest");
      view = await advanceUntil(api, wooded3.view, v => v.legal.includes("farm_expansion"), avoidTargetSpaces);
      const nextCells = view.detail_hints?.farm_expansion?.stable_cells ?? [];
      assert.ok(nextCells.length >= 2, "at least 2 stable cells must remain");
      const beforeBuild = actionOwner(view).supply;
      const otherBefore = otherSeatSnapshot(view);
      const builtNext = await buildStablesWithUi(page, [nextCells[0], nextCells[1]]);
      assert.equal(actionOwner(builtNext.view).supply.grain, beforeBuild.grain, "3rd/4th grant no grain");
      assert.equal(actionOwner(builtNext.view).supply.vegetable, beforeBuild.vegetable + 2, "3rd/4th -> 2 veg");
      assert.equal(actionOwner(builtNext.view).farm[nextCells[0]].stable, true);
      assert.equal(actionOwner(builtNext.view).farm[nextCells[1]].stable, true);
      assert.deepEqual(otherSeatSnapshot(builtNext.view), otherBefore, "owner's build must not grant the other seat");

      // Canonical save -> fresh session -> UI load/replay -> true reload -> resave match.
      const finalView = await settleForSave(page, api, builtNext.view);
      const finalPublic = finalView.public;
      const finalOwner = finalPublic.players[0];
      const saved = await saveGameViaUi(page, `e114-preexisting-${seed}.json`);
      const savedParsed = assertCanonicalSave(saved.text, {
        expectedGrain: finalOwner.supply.grain,
        expectedVeg: finalOwner.supply.vegetable,
        expectedStables: 4,
      });
      await startFreshSession(page, api, seed);
      await loadGameViaUi(page, saved.savePath, finalPublic);
      const resaved = await saveGameViaUi(page, `e114-preexisting-resave-${seed}.json`);
      const resavedParsed = JSON.parse(resaved.text);
      assertCanonicalResaveMatches(saved.text, savedParsed, resaved.text, resavedParsed, "preexisting");

      assert.deepEqual(errors, []);
    } finally {
      await page.close();
    }
  });
});
