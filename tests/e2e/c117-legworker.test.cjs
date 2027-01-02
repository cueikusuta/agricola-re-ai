"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {connectBrowser} = require("./support/browser.cjs");

const origin = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";
const endpoint = route => new URL(route, origin).href;

// C117 is held out of the ordinary "implemented" deal pool (needs_resolution:
// V11 predicate and full board_geometry remain open holds), so these real-Web
// scenarios use a controlled deal matching `new_mechanism_card_definitions`:
// Occupation, cost [], points 0, Passive OrthogonalAdjacentWood.
const C117_DEFINITION = {
  id: "C117",
  kind: "occupation",
  cost: [],
  points: 0,
  effects: [{Passive: {rule: "orthogonal_adjacent_wood"}}],
};

// Mirror of existing `BoardLayout::revised_2016` (2p, base + round cards).
// No new shared geometry is introduced here.
const ROUND_SLOTS = [
  [3, 0], [3, 1], [3, 2], [3, 3],
  [4, 0], [4, 1], [4, 2],
  [5, 0], [5, 1],
  [6, 0], [6, 1],
  [7, 0], [7, 1],
  [8, 0],
];
const BASE_COORDS = new Map([
  ["farm_expansion", [1, 0]],
  ["meeting_place", [1, 1]],
  ["grain_seeds", [1, 2]],
  ["farmland", [1, 3]],
  ["lessons", [2, 0]],
  ["day_laborer", [2, 1]],
  ["forest", [2, 2]],
  ["clay_pit", [2, 3]],
  ["reed_bank", [2, 4]],
  ["fishing", [2, 5]],
]);

const FEED_PRIORITIES = [
  "stored_food", "joinery", "pottery", "basketry", "vegetables",
  "grain", "sheep", "boar", "cattle",
];
const SAFE_IDLE_SPACES = [
  "day_laborer", "fishing", "grain_seeds", "reed_bank", "clay_pit",
  "meeting_place", "forest",
];
const NON_WOOD_SPACES = new Set([
  "day_laborer", "fishing", "grain_seeds", "reed_bank", "clay_pit",
  "meeting_place", "farmland", "lessons", "sheep_market",
]);
const NO_MEETING_PLACE_SPACES = SAFE_IDLE_SPACES.filter(s => s !== "meeting_place");
const MULTI_CENTER_SPACES = ["meeting_place", "day_laborer", "forest", "grain_seeds", "clay_pit"];

function coordsFor2p(revealed) {
  const coords = new Map(BASE_COORDS);
  revealed.forEach((space, idx) => {
    if (idx < ROUND_SLOTS.length) coords.set(space, ROUND_SLOTS[idx]);
  });
  return coords;
}

function isOrthogonal(coords, a, b) {
  if (a === b) return false;
  const ca = coords.get(a);
  const cb = coords.get(b);
  if (!ca || !cb) return false;
  return Math.abs(ca[0] - cb[0]) + Math.abs(ca[1] - cb[1]) === 1;
}

function adjacentCount(coords, target, usedSpaces) {
  let count = 0;
  for (const s of usedSpaces) {
    if (isOrthogonal(coords, target, s)) count += 1;
  }
  return count;
}

function c117CardSet(players = 2) {
  const fillers = [];
  for (let i = 1; i < 7 * players; i++) {
    fillers.push({id: `C117_FILL_O_${i}`, kind: "occupation", cost: [], points: 0, effects: []});
  }
  for (let i = 0; i < 7 * players; i++) {
    fillers.push({id: `C117_FILL_M_${i}`, kind: "minor_improvement", cost: [], points: 0, effects: []});
  }
  return {definitions: [C117_DEFINITION, ...fillers]};
}

async function openPage(t) {
  const browser = await connectBrowser();
  t.after(() => browser.close());
  const page = await browser.newPage({locale: "ja-JP", viewport: {width: 1280, height: 850}});
  page.setDefaultTimeout(15000);
  const errors = [];
  page.on("pageerror", error => errors.push(error.message));
  const send = async (route, data) => {
    const response = await page.request.post(endpoint(route), {data});
    const text = await response.text();
    assert.ok(response.ok(), `${route}: ${text}`);
    return JSON.parse(text);
  };
  await page.goto(origin);
  await page.waitForFunction(() => typeof state !== "undefined" && state !== null && !busy);
  return {page, errors, send};
}

async function loadRawSave(page, saveText) {
  const response = await page.request.post(endpoint("/api/load"), {
    headers: {"content-type": "application/json"},
    data: saveText,
  });
  const text = await response.text();
  assert.ok(response.ok(), `/api/load: ${text}`);
  return JSON.parse(text);
}

async function syncPage(page) {
  await page.reload();
  await page.waitForFunction(() => typeof state !== "undefined" && state !== null && !busy);
}

async function visibleActionButton(page, space) {
  const button = page.locator(`#actions button[data-space="${space}"]`);
  const next = page.locator("#actionNav").getByRole("button", {name: "次へ", exact: true});
  for (let i = 0; i < 12; i++) {
    if (await button.count() && await button.isVisible()) return button;
    if (!(await next.count()) || !(await next.isVisible())) break;
    await next.click();
  }
  await button.waitFor({state: "visible"});
  return button;
}

async function uiPlay(page, space, prepare) {
  const button = await visibleActionButton(page, space);
  await button.click();
  await page.locator("#editor").waitFor({state: "visible"});
  if (prepare) await prepare(page);
  const waiting = page.waitForResponse(response =>
    new URL(response.url()).pathname === "/api/play" && response.request().method() === "POST");
  await page.locator("#confirm").click();
  const response = await waiting;
  const text = await response.text();
  assert.ok(response.ok(), `${space}: ${text}`);
  const payload = response.request().postDataJSON();
  const view = JSON.parse(text);
  await page.waitForFunction(() => !busy);
  return {view, payload};
}

async function apiPlay(send, space, detail = "None") {
  return send("/api/play", {space, detail});
}

async function resolveHarvest(send, view) {
  for (let guard = 0; guard < 12 && view.harvest; guard++) {
    if (view.harvest.phase === "feeding") {
      view = await send("/api/harvest", {
        feeding: {priorities: FEED_PRIORITIES, preserve_pairs_first: true},
      });
    } else if (view.harvest.phase === "breeding") {
      view = await send("/api/harvest", {breeding: {births: [], before_birth: null}});
    } else {
      throw new Error(`unexpected harvest phase: ${view.harvest.phase}`);
    }
  }
  assert.equal(view.harvest ?? null, null, "harvest must resolve to completion");
  return view;
}

function owner(view, seat = 0) {
  return view.public.players[seat];
}

function usedSpacesOf(view, seat) {
  return view.public.used_by_player?.[seat] ?? [];
}

function accWood(view, space) {
  return space === "forest" ? (view.public.accumulations?.forest ?? 0) : 0;
}

async function revealOrder(send) {
  const save = JSON.parse((await send("/api/save", {})).save_text);
  return [...save.game.public.revealed, ...save.game.hidden_round_deck.slice().reverse()];
}

async function findSeed(send, cardSet, predicate, maxSeed = 200) {
  for (let seed = 1; seed <= maxSeed; seed++) {
    const view = await send("/api/new", {players: 2, seed, budget: 1, extra: false, card_set: cardSet});
    if (view.public.start_player !== 0 || view.public.active_player !== 0) continue;
    if (!view.hand.includes("C117") || view.decision || view.harvest) continue;
    const order = await revealOrder(send);
    if (predicate(view, order)) return {seed, view, order};
  }
  throw new Error("no matching C117 seed found");
}

test("C117: seam crossing, base orthogonal, save/reload, and pre-trigger replay", {
  timeout: 180000,
}, async t => {
  const {page, errors, send} = await openPage(t);
  const cardSet = c117CardSet(2);

  // Pick a seed where R1 is SheepMarket (directly across the base/Stage-1 seam
  // from Lessons) and the CPU leaves SheepMarket open after seat 0 plays C117.
  let chosen = null;
  for (let seed = 1; seed <= 200; seed++) {
    const start = await send("/api/new", {players: 2, seed, budget: 1, extra: false, card_set: cardSet});
    if (start.public.start_player !== 0 || start.public.active_player !== 0) continue;
    if (!start.hand.includes("C117") || start.decision || start.harvest) continue;
    const order = await revealOrder(send);
    if (order[0] !== "sheep_market") continue;
    const afterLessons = await apiPlay(send, "lessons", {PlayOccupation: {card_id: "C117"}});
    if (afterLessons.public.round === 1 && afterLessons.legal.includes("sheep_market")) {
      chosen = seed;
      break;
    }
  }
  assert.ok(chosen !== null, "seed with R1 SheepMarket left open after Lessons");

  await send("/api/new", {players: 2, seed: chosen, budget: 1, extra: false, card_set: cardSet});
  await syncPage(page);

  const hired = await uiPlay(page, "lessons", async p => {
    await p.locator("#occupation").selectOption("C117");
  });
  assert.deepEqual(hired.payload.detail, {PlayOccupation: {card_id: "C117"}});
  assert.ok(owner(hired.view).played_cards.includes("C117"));
  assert.equal(owner(hired.view).supply.wood, 0);

  // Save right before the seam-crossing trigger for later replay comparison.
  const preTriggerSave = await send("/api/save", {});
  const preTriggerJson = JSON.parse(preTriggerSave.save_text);
  assert.ok(preTriggerJson.game.log.integrity_hash);
  await syncPage(page);

  // Cross the base board (2,0) <-> Stage 1 R1 (3,0) seam on SheepMarket.
  const seam = await uiPlay(page, "sheep_market", async p => {
    await p.locator("#pet").check();
    await p.locator("#discard").fill("0");
  });
  assert.equal(owner(seam.view).supply.wood, 1, "Lessons (2,0) -> R1 SheepMarket (3,0) grants +1 wood");

  // Save -> /api/load -> reload -> re-save keeps identical state & integrity_hash.
  const postSeamSave = await send("/api/save", {});
  const postSeamJson = JSON.parse(postSeamSave.save_text);
  assert.ok(postSeamJson.game.log.integrity_hash);
  const loaded = await loadRawSave(page, postSeamSave.save_text);
  assert.deepEqual(loaded.public, seam.view.public);
  assert.deepEqual(loaded.standings, seam.view.standings);
  await syncPage(page);
  assert.deepEqual(await page.evaluate(() => state.public), loaded.public);
  const resaved = JSON.parse((await send("/api/save", {})).save_text);
  assert.equal(resaved.game.log.integrity_hash, postSeamJson.game.log.integrity_hash);
  assert.deepEqual(resaved.game.public, postSeamJson.game.public);

  // Replay from the pre-trigger save through the real UI and verify byte-exact equality.
  await loadRawSave(page, preTriggerSave.save_text);
  await syncPage(page);
  const replayed = await uiPlay(page, "sheep_market", async p => {
    await p.locator("#pet").check();
    await p.locator("#discard").fill("0");
  });
  const replayedSave = JSON.parse((await send("/api/save", {})).save_text);
  assert.deepEqual(replayed.view.public, seam.view.public);
  assert.deepEqual(replayed.view.standings, seam.view.standings);
  assert.equal(owner(replayed.view).supply.wood, 1);
  assert.deepEqual(replayed.view.public.used_by_player, seam.view.public.used_by_player);
  assert.equal(replayedSave.game.log.integrity_hash, postSeamJson.game.log.integrity_hash);

  // Also confirm a base-board orthogonal pair (day_laborer <-> forest, or any free
  // orthogonal pair on the canonical layout) triggers +1 wood on top of accumulation.
  let view = replayed.view;
  let checkedBase = false;
  for (let guard = 0; guard < 12 && !checkedBase && view.public.round <= 4; guard++) {
    if (view.harvest) {
      view = await resolveHarvest(send, view);
      continue;
    }
    const coords = coordsFor2p(view.public.revealed);
    const ours = usedSpacesOf(view, 0);
    const woodBefore = owner(view).supply.wood;
    if (ours.length === 0) {
      const start = ["day_laborer", "clay_pit", "grain_seeds"].find(s => view.legal.includes(s));
      if (start) {
        view = await apiPlay(send, start);
        continue;
      }
    } else {
      const adj = SAFE_IDLE_SPACES.find(
        s => view.legal.includes(s) && adjacentCount(coords, s, ours) === 1,
      );
      if (adj) {
        const expectedDelta = accWood(view, adj) + 1;
        await syncPage(page);
        const res = await uiPlay(page, adj);
        assert.equal(
          owner(res.view).supply.wood,
          woodBefore + expectedDelta,
          `orthogonal ${ours.join(",")} -> ${adj} grants +1 wood`,
        );
        checkedBase = true;
        break;
      }
    }
    const next = SAFE_IDLE_SPACES.find(s => view.legal.includes(s));
    assert.ok(next, "legal fallback space exists");
    view = await apiPlay(send, next);
  }
  assert.ok(checkedBase, "verified a base-board orthogonal edge trigger via real UI");
  assert.deepEqual(errors, []);
});

test("C117: self-play, diagonal, other-seat, and same-space do not trigger", {
  timeout: 180000,
}, async t => {
  const {page, errors, send} = await openPage(t);
  const cardSet = c117CardSet(2);

  // Find a seed where DayLaborer -> Lessons (C117 play) is legal in R1.
  let chosen = null;
  for (let seed = 1; seed <= 200; seed++) {
    const start = await send("/api/new", {players: 2, seed, budget: 1, extra: false, card_set: cardSet});
    if (start.public.start_player !== 0 || start.public.active_player !== 0) continue;
    if (!start.hand.includes("C117") || start.decision || start.harvest) continue;
    if (!start.legal.includes("day_laborer")) continue;
    const afterDl = await apiPlay(send, "day_laborer");
    if (afterDl.public.round === 1 && afterDl.legal.includes("lessons")) {
      chosen = seed;
      break;
    }
  }
  assert.ok(chosen !== null, "seed allowing DayLaborer -> Lessons in R1");

  await send("/api/new", {players: 2, seed: chosen, budget: 1, extra: false, card_set: cardSet});
  await syncPage(page);

  const afterDl = await uiPlay(page, "day_laborer");
  assert.equal(afterDl.view.public.round, 1, "still in Round 1 after worker 1");
  assert.ok(usedSpacesOf(afterDl.view, 0).includes("day_laborer"));

  // Reusing an occupied own space in the same round is rejected with state unchanged.
  const beforeReject = await send("/api/save", {});
  const rejectRes = await page.request.post(endpoint("/api/play"), {
    data: {space: "day_laborer", detail: "None"},
  });
  assert.equal(rejectRes.ok(), false, "same-space reuse must be rejected");
  assert.equal(rejectRes.status(), 400);
  const afterReject = await send("/api/save", {});
  const beforeJson = JSON.parse(beforeReject.save_text);
  const afterJson = JSON.parse(afterReject.save_text);
  assert.equal(
    afterJson.game.log.integrity_hash,
    beforeJson.game.log.integrity_hash,
    "rejected same-space play leaves state unchanged",
  );
  assert.deepEqual(afterJson.game.public, beforeJson.game.public);
  await syncPage(page);

  // Playing C117 at Lessons (2,0) adjacent to own DayLaborer (2,1) must NOT self-trigger.
  const hired = await uiPlay(page, "lessons", async p => {
    await p.locator("#occupation").selectOption("C117");
  });
  assert.equal(owner(hired.view).supply.wood, 0, "C117 must not trigger on its own Lessons play");

  let view = hired.view;
  let checkedDiagonal = false;
  let checkedForeignForOwner = false;
  let checkedOpponentNoBonus = false;

  const seenOpponentPairs = [];
  const checkOpponentAdjacentNoBonus = (before, after) => {
    if (checkedOpponentNoBonus) return;
    if (before.public.round !== after.public.round) return;
    if (!owner(after, 0).played_cards.includes("C117")) return;
    const prevTheirs = usedSpacesOf(before, 1);
    const nextTheirs = usedSpacesOf(after, 1);
    if (prevTheirs.length < 1 || nextTheirs.length !== prevTheirs.length + 1) return;
    const added = nextTheirs.find(s => !prevTheirs.includes(s));
    if (!added) return;
    const coords = coordsFor2p(after.public.revealed);
    const adj = prevTheirs.some(s => isOrthogonal(coords, s, added));
    seenOpponentPairs.push({
      round: after.public.round,
      prevTheirs,
      added,
      adj,
      nonWood: NON_WOOD_SPACES.has(added),
    });
    if (!NON_WOOD_SPACES.has(added) || !adj) return;
    assert.equal(
      owner(after, 1).supply.wood,
      owner(before, 1).supply.wood,
      `non-owner adjacent ${prevTheirs.join(",")} -> ${added} grants no C117 wood`,
    );
    checkedOpponentNoBonus = true;
  };

  for (let guard = 0; guard < 80 && view.public.round <= 12; guard++) {
    if (checkedDiagonal && checkedForeignForOwner && checkedOpponentNoBonus) break;
    if (view.harvest) {
      view = await resolveHarvest(send, view);
      continue;
    }
    const prevView = view;
    const coords = coordsFor2p(view.public.revealed);
    const ours = usedSpacesOf(view, 0);
    const theirs = usedSpacesOf(view, 1);
    const pool = checkedOpponentNoBonus ? SAFE_IDLE_SPACES : NO_MEETING_PLACE_SPACES;

    const woodBefore = owner(view).supply.wood;
    if (!checkedForeignForOwner && theirs.length > 0) {
      const onlyForeignAdj = pool.find(
        s => view.legal.includes(s)
          && adjacentCount(coords, s, theirs) >= 1
          && adjacentCount(coords, s, ours) === 0,
      );
      if (onlyForeignAdj) {
        const expected = woodBefore + accWood(view, onlyForeignAdj);
        await syncPage(page);
        const res = await uiPlay(page, onlyForeignAdj);
        assert.equal(
          owner(res.view).supply.wood,
          expected,
          `foreign-adjacent ${onlyForeignAdj} grants no C117 wood`,
        );
        checkOpponentAdjacentNoBonus(prevView, res.view);
        checkedForeignForOwner = true;
        view = res.view;
        continue;
      }
    }

    if (!checkedDiagonal && ours.length > 0) {
      const diagOnly = pool.find(
        s => view.legal.includes(s)
          && adjacentCount(coords, s, ours) === 0
          && ours.some(o => {
            const ca = coords.get(o);
            const cb = coords.get(s);
            return ca && cb && Math.abs(ca[0] - cb[0]) === 1 && Math.abs(ca[1] - cb[1]) === 1;
          }),
      );
      if (diagOnly) {
        const expected = woodBefore + accWood(view, diagOnly);
        await syncPage(page);
        const res = await uiPlay(page, diagOnly);
        assert.equal(
          owner(res.view).supply.wood,
          expected,
          `diagonal-only ${ours.join(",")} -> ${diagOnly} grants no C117 wood`,
        );
        checkOpponentAdjacentNoBonus(prevView, res.view);
        checkedDiagonal = true;
        view = res.view;
        continue;
      }
    }

    const next = pool.find(
      s => view.legal.includes(s) && adjacentCount(coords, s, ours) === 0,
    ) || pool.find(s => view.legal.includes(s)) || SAFE_IDLE_SPACES.find(s => view.legal.includes(s));
    assert.ok(next, "legal filler space exists");
    view = await apiPlay(send, next);
    checkOpponentAdjacentNoBonus(prevView, view);
  }

  // Fallback: play multi-round games where seat 1 starts and seat 0 blocks
  // non-adjacent high-value spaces (without touching seat 1's adjacent targets).
  if (!checkedOpponentNoBonus) {
    for (let seed = 1; seed <= 40 && !checkedOpponentNoBonus; seed++) {
      let fv = await send("/api/new", {players: 2, seed, budget: 1, extra: false, card_set: cardSet});
      if (fv.public.start_player !== 1 || fv.public.active_player !== 0) continue;
      if (!fv.hand.includes("C117") || !fv.legal.includes("lessons") || fv.decision || fv.harvest) continue;
      for (let g = 0; g < 24 && !checkedOpponentNoBonus && fv.public.round <= 8 && !fv.public.finished; g++) {
        if (fv.harvest) {
          fv = await resolveHarvest(send, fv);
          continue;
        }
        const before = fv;
        if (!owner(fv, 0).played_cards.includes("C117") && fv.legal.includes("lessons")) {
          fv = await apiPlay(send, "lessons", {PlayOccupation: {card_id: "C117"}});
        } else {
          const coords = coordsFor2p(fv.public.revealed);
          const theirs = usedSpacesOf(fv, 1);
          const prefer = ["forest", "grain_seeds", "day_laborer", "fishing", "reed_bank", "clay_pit"];
          const next = prefer.find(
            s => fv.legal.includes(s) && theirs.length > 0 && adjacentCount(coords, s, theirs) === 0,
          ) || prefer.find(s => fv.legal.includes(s)) || SAFE_IDLE_SPACES.find(s => fv.legal.includes(s));
          assert.ok(next, `legal fallback move at round ${fv.public.round}`);
          fv = await apiPlay(send, next);
        }
        checkOpponentAdjacentNoBonus(before, fv);
      }
    }
  }

  assert.ok(checkedDiagonal, "verified diagonal-only non-trigger via real UI");
  assert.ok(checkedForeignForOwner, "verified foreign-adjacent non-trigger for owner via real UI");
  assert.ok(
    checkedOpponentNoBonus,
    `verified non-owner gets no C117 wood; seen=${JSON.stringify(seenOpponentPairs.slice(0, 20))}`,
  );
  assert.deepEqual(errors, []);
});

test("C117: multiple adjacent own workers still grant only 1 wood", {
  timeout: 180000,
}, async t => {
  const {page, errors, send} = await openPage(t);
  const cardSet = c117CardSet(2);

  const found = await findSeed(
    send,
    cardSet,
    (_view, order) => order.slice(4, 7).includes("family_growth_with_room"),
  );
  await send("/api/new", {players: 2, seed: found.seed, budget: 1, extra: false, card_set: cardSet});
  await syncPage(page);

  let view = await uiPlay(page, "lessons", async p => {
    await p.locator("#occupation").selectOption("C117");
  }).then(r => r.view);

  let checkedMulti = false;
  for (let guard = 0; guard < 160 && !checkedMulti && !view.public.finished; guard++) {
    if (view.harvest) {
      view = await resolveHarvest(send, view);
      continue;
    }
    const p0 = owner(view);
    const coords = coordsFor2p(view.public.revealed);
    const ours = usedSpacesOf(view, 0);

    // Build a 3rd room once affordable so FamilyGrowthWithRoom can unlock worker #3.
    const rooms = p0.farm.filter(c => c.tile === "Room").length;
    if (rooms < 3 && p0.supply.wood >= 5 && p0.supply.reed >= 2 && view.legal.includes("farm_expansion")) {
      view = await apiPlay(send, "farm_expansion", {Build: {rooms: [1], stables: []}});
      continue;
    }
    if (p0.family < 3 && rooms >= 3 && view.legal.includes("family_growth_with_room")) {
      view = await apiPlay(send, "family_growth_with_room");
      continue;
    }

    // With 2+ own workers already placed this round, fire a space orthogonally
    // adjacent to at least 2 own workers and verify wood increases by exactly +1.
    if (ours.length >= 2) {
      const multiTarget = SAFE_IDLE_SPACES.find(
        s => view.legal.includes(s) && adjacentCount(coords, s, ours) >= 2,
      );
      if (multiTarget) {
        const adj = adjacentCount(coords, multiTarget, ours);
        const woodBefore = p0.supply.wood;
        const expected = woodBefore + accWood(view, multiTarget) + 1;
        await syncPage(page);
        const res = await uiPlay(page, multiTarget);
        assert.ok(adj >= 2);
        assert.equal(
          owner(res.view).supply.wood,
          expected,
          `${multiTarget} adjacent to ${adj} own workers must grant only +1 wood`,
        );
        // Save/load verification after the multi-adjacent cap trigger.
        const saved = await send("/api/save", {});
        const loaded = await loadRawSave(page, saved.save_text);
        assert.deepEqual(loaded.public, res.view.public);
        assert.equal(owner(loaded).supply.wood, expected);
        checkedMulti = true;
        break;
      }
    }

    // Gather wood/reed early to build the 3rd room quickly; once we have 3 workers,
    // pick non-adjacent spaces first to create a 2-neighbor pocket.
    let next = null;
    if (p0.family >= 3 && ours.length === 0) {
      next = MULTI_CENTER_SPACES.find(s => view.legal.includes(s));
    } else if (p0.family >= 3 && ours.length === 1) {
      next = MULTI_CENTER_SPACES.find(
        s => view.legal.includes(s)
          && adjacentCount(coords, s, ours) === 0
          && SAFE_IDLE_SPACES.some(t => view.legal.includes(t) && t !== s && adjacentCount(coords, t, [...ours, s]) >= 2),
      );
    } else if (rooms < 3) {
      if (p0.supply.wood < 5 && view.legal.includes("forest")) next = "forest";
      else if (p0.supply.reed < 2 && view.legal.includes("reed_bank")) next = "reed_bank";
    }
    next = next || SAFE_IDLE_SPACES.find(s => view.legal.includes(s));
    assert.ok(next, `legal move at round ${view.public.round}`);
    view = await apiPlay(send, next);
  }

  assert.ok(checkedMulti, "verified 2+ adjacent own workers still grant only +1 wood via real UI");
  assert.deepEqual(errors, []);
});
