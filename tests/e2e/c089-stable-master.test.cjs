"use strict";

// C089 厩の親方 (Stable Master) in the real browser.
//
// Printed text: 「このカードを出したとき、すぐに木材1で厩ちょうど1つを建設できる。
// あなたの柵で囲まれていない厩ちょうど1つは1種類の家畜3頭まで飼育できる。」
//
// The card is played through the ordinary work phase of a normal deal: seat 0
// takes Forest for the wood and then Lessons for the occupation. The tests
// below pin the owner's accept/decline/site choice, its persistence through
// save → reload, the exact 1 wood payment and the exact one-stable build.

const assert = require("node:assert/strict");
const {test} = require("node:test");
const h = require("./card-batch3-helpers.cjs");

const IDLE_SPACES = [
  "day_laborer", "fishing", "grain_seeds", "clay_pit", "reed_bank",
  "resource_market", "western_quarry", "eastern_quarry", "traveling_players",
  "hollow", "copse", "grove", "forest",
];

async function openC089(t) {
  const opened = await h.openPage(t);
  const {send, page} = opened;
  const found = await h.findSeed(send, 2, ["C089"], view => view.hand.includes("C089"), {extra: true});
  const view = await h.startGame(send, 2, found.cardSet, found.seed, true);
  await h.syncPage(page);
  return {...opened, view};
}

/** Seat 0 takes Forest (3 wood), then plays C089 on Lessons. */
async function woodThenPlayC089(page) {
  const forest = await h.uiPlay(page, "forest");
  assert.equal(h.player(forest.view).supply.wood, 3, "Forest gives 3 wood");
  await h.syncPage(page);
  return h.uiPlay(page, "lessons", async p => {
    await p.locator("#occupation").selectOption("C089");
  });
}

function stableCells(playerState) {
  return playerState.farm
    .map((cell, index) => (cell.stable ? index : null))
    .filter(index => index !== null);
}

async function saveText(page) {
  const response = await page.request.post(new URL("/api/save", h.origin).href, {data: {}});
  assert.ok(response.ok(), await response.text());
  return (await response.json()).save_text;
}

async function loadSaved(page, text, name) {
  const waiting = page.waitForResponse(response =>
    new URL(response.url()).pathname === "/api/load" && response.request().method() === "POST");
  await page.locator("#loadGame").setInputFiles({
    name, mimeType: "application/json", buffer: Buffer.from(text),
  });
  const response = await waiting;
  assert.ok(response.ok(), await response.text());
  const view = await response.json();
  await page.waitForFunction(() => typeof state !== "undefined" && state !== null && !busy);
  return view;
}

test("C089: the owner declines the paid stable — no wood, no stable, the offer clears", {
  timeout: 120000,
}, async t => {
  const {page, errors, send, view} = await openC089(t);
  assert.ok(view.hand.includes("C089"), "seat 0 holds C089 at the start");

  const played = await woodThenPlayC089(page);
  const offer = played.view.decision;
  assert.equal(offer?.type, "build_stable", "the ordinary Web view offers the build");
  assert.equal(offer?.source_card, "C089");
  assert.equal(offer?.wood_cost, 1, "the printed cost is 1 wood");
  assert.ok(offer.valid_sites.length > 0, "the offer lists the legal sites");
  const owner = h.player(played.view);
  assert.equal(owner.supply.wood, 3, "nothing is paid before the answer");
  assert.equal(stableCells(owner).length, 0, "no stable is built before the answer");
  await page.locator("#buildStableDecline").waitFor({state: "visible"});

  // The open offer survives a browser reload: the server keeps the pending and
  // the view renders the same sites again. (The save endpoint refuses to write
  // while a card choice is open, so the decision itself is answered first.)
  await h.syncPage(page);
  await page.locator("#buildStableDecline").waitFor({state: "visible"});

  const declined = await h.uiDecision(page, () => page.locator("#buildStableDecline").click());
  assert.equal(declined.view.decision ?? null, null);
  const after = h.player(declined.view);
  assert.equal(after.supply.wood, 3, "a decline pays no wood");
  assert.equal(stableCells(after).length, 0, "a decline builds no stable");

  const finished = await saveText(page);
  const reloaded = await loadSaved(page, finished, "c089-declined.json");
  assert.deepEqual(reloaded.public, declined.view.public);
  assert.equal(reloaded.decision ?? null, null, "the answered offer stays answered");
  assert.deepEqual(errors, []);
});

test("C089: the owner accepts — exactly 1 wood and exactly 1 stable on the chosen site", {
  timeout: 120000,
}, async t => {
  const {page, errors} = await openC089(t);
  const played = await woodThenPlayC089(page);
  const offer = played.view.decision;
  assert.equal(offer?.type, "build_stable");
  const site = offer.valid_sites[0];

  // The offer is rendered as one button per legal site plus the decline.
  await page.locator(`#buildStable_${site}`).waitFor({state: "visible"});
  const accepted = await h.uiDecision(page, () => page.locator(`#buildStable_${site}`).click());
  assert.equal(accepted.view.decision ?? null, null);
  const owner = h.player(accepted.view);
  assert.equal(owner.supply.wood, 2, "exactly 1 wood is paid");
  assert.deepEqual(stableCells(owner), [site], "exactly one stable on the chosen site");

  const saved = await saveText(page);
  const reloaded = await loadSaved(page, saved, "c089-accepted.json");
  assert.deepEqual(reloaded.public, accepted.view.public);
  assert.deepEqual(reloaded.decision ?? null, null, "no decision is left after the answer");
  assert.deepEqual(errors, []);
});

test("C089: without the 1 wood the play resolves with no offer and no stable", {
  timeout: 120000,
}, async t => {
  const {page, errors, view} = await openC089(t);
  assert.ok(view.hand.includes("C089"), "seat 0 holds C089 at the start");
  // Lessons owns seat 0's first worker, so the owner holds no wood at all.
  const played = await h.uiPlay(page, "lessons", async p => {
    await p.locator("#occupation").selectOption("C089");
  });
  assert.equal(played.view.decision ?? null, null, "no offer without the wood");
  const owner = h.player(played.view);
  assert.equal(owner.supply.wood, 0);
  assert.equal(stableCells(owner).length, 0, "no stable is built");
  assert.ok(owner.played_cards.includes("C089"));
  const saved = await saveText(page);
  const reloaded = await loadSaved(page, saved, "c089-nowood.json");
  assert.deepEqual(reloaded.public, played.view.public);
  assert.deepEqual(errors, []);
});

/** Play harmless idle actions (resolving harvests) until `done(view)` holds. */
async function idleUntil(send, view, done, maxSteps = 40) {
  let current = view;
  for (let step = 0; step < maxSteps; step++) {
    if (current.harvest) {
      current = await h.resolveHarvest(send, current);
      continue;
    }
    if (current.decision) {
      throw new Error(`unexpected decision ${current.decision.type} while waiting`);
    }
    if (done(current)) return current;
    if (current.public.finished) throw new Error("game finished while waiting");
    const space = IDLE_SPACES.find(id => current.legal.includes(id));
    assert.ok(space, `no idle action available in round ${current.public.round}`);
    current = await h.play(send, space);
  }
  throw new Error("idleUntil exhausted its step budget");
}

/** A sheep space whose whole pile still fits in the enhanced stable. */
function sheepSource(view, free) {
  const market = view.public.animal_accumulations || {};
  const stock = market.sheep_market;
  if (view.legal.includes("sheep_market") && Number.isInteger(stock) && stock > 0 && stock <= free) {
    return {space: "sheep_market", amount: stock};
  }
  if (view.legal.includes("animal_market")) {
    return {space: "animal_market", amount: 1};
  }
  return null;
}

async function rawPlay(page, data) {
  const response = await page.request.post(new URL("/api/play", h.origin).href, {data});
  return {ok: response.ok(), status: response.status(), text: await response.text()};
}

/** The server's own public state, never the (possibly stale) browser copy. */
async function serverPublic(page) {
  const response = await page.request.get(new URL("/api/state", h.origin).href);
  assert.ok(response.ok(), await response.text());
  return JSON.stringify((await response.json()).public);
}

test("C089: the enhanced unfenced stable houses three of one type and refuses a fourth", {
  timeout: 180000,
}, async t => {
  const {page, errors, send, view} = await openC089(t);
  assert.ok(view.hand.includes("C089"), "seat 0 holds C089 at the start");
  const played = await woodThenPlayC089(page);
  const site = played.view.decision.valid_sites[0];
  await page.locator(`#buildStable_${site}`).waitFor({state: "visible"});
  const accepted = await h.uiDecision(page, () => page.locator(`#buildStable_${site}`).click());
  assert.equal(h.player(accepted.view).farm[site].stable, true);

  // Take sheep through the ordinary animal spaces and house them all in the
  // C089 stable. Rounds 2-3 sit before the first harvest, so no breeding or
  // feeding can change the count.
  let current = accepted.view;
  let housed = 0;
  for (let step = 0; step < 6 && housed < 3; step++) {
    const free = 3 - housed;
    current = await idleUntil(send, current, view => sheepSource(view, free) !== null);
    const source = sheepSource(current, free);
    const amount = source.amount;
    await h.syncPage(page);
    const placed = await h.uiPlay(page, source.space, async p => {
      if (source.space === "animal_market") {
        await p.locator("#species").selectOption("sheep");
      }
      await p.locator("#animalStables").fill(Array(amount).fill(site).join(","));
    });
    current = placed.view;
    housed += amount;
  }
  assert.equal(housed, 3, "three sheep reach the enhanced stable");
  const cell = h.player(current).farm[site];
  assert.equal(cell.stable_animal, "sheep");
  assert.equal(1 + cell.stable_extra, 3, "three sheep of one type");

  // A fourth sheep and a second species are both refused: the Web request
  // fails and the server state stays byte-identical.
  const before = await serverPublic(page);
  if (current.legal.includes("animal_market")) {
    const fourth = await rawPlay(page, {
      space: "animal_market",
      detail: {Animals: {
        animal: "sheep", to_pastures: [], to_stables: [site],
        pet: false, cook: 0, discard: 0,
      }},
    });
    assert.equal(fourth.ok, false, "a fourth sheep cannot enter the enhanced stable");
    assert.equal(fourth.status, 400, `a fourth sheep is a client error: ${fourth.text}`);
    const mixed = await rawPlay(page, {
      space: "animal_market",
      detail: {Animals: {
        animal: "boar", to_pastures: [], to_stables: [site],
        pet: false, cook: 0, discard: 0,
      }},
    });
    assert.equal(mixed.ok, false, "a second species cannot enter the same stable");
    assert.equal(mixed.status, 400, `a second species is a client error: ${mixed.text}`);
    const after = await serverPublic(page);
    assert.equal(after, before, "refused placements change nothing");
  } else {
    t.diagnostic("animal_market was unavailable this round; the negative placement stays engine-tested");
  }

  const saved = await saveText(page);
  const reloaded = await loadSaved(page, saved, "c089-capacity.json");
  assert.equal(reloaded.public.players[0].farm[site].stable_animal, "sheep");
  assert.equal(1 + reloaded.public.players[0].farm[site].stable_extra, 3);
  assert.deepEqual(errors, []);
});
