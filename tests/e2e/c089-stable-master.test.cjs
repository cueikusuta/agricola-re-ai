"use strict";

// C089 厩の親方 (Stable Master) in the real browser.
//
// Printed text: 「このカードを出したとき、すぐに木材1で厩ちょうど1つを建設できる。
// あなたの柵で囲まれていない厩ちょうど1つは1種類の家畜3頭まで飼育できる。」
//
// The card is played through the ordinary work phase of a normal deal: seat 0
// takes Forest for the wood and then Lessons for the occupation. The tests
// below pin the owner's accept/decline/site choice, its persistence through
// save → reload, the exact 1 wood payment and the exact one-stable build, the
// three-animal capacity of the enhanced stable through the 任意の操作 →
// 家畜を配置換え editor (which submits `stable_extras`), the refusal of a fourth
// animal, and fencing the loaded stable through the Web.

const assert = require("node:assert/strict");
const {after, test} = require("node:test");
const {connectBrowser} = require("./support/browser.cjs");
const h = require("./card-batch3-helpers.cjs");

// The tests run sequentially in this one process, so the browser connection
// and page are opened once and reused; only the pageerror list is cleared per
// test. Each test resets the game through /api/new and reloads the page.
let sharedSession = null;
async function openPage() {
  if (!sharedSession) {
    const chrome = process.env.AGRICOLA_CHROME_BIN;
    const browser = await connectBrowser({
      ...(chrome ? {executablePath: chrome} : {channel: "chrome"}),
      headless: true,
    });
    const page = await browser.newPage({locale: "ja-JP", viewport: {width: 1280, height: 850}});
    page.setDefaultTimeout(15000);
    const errors = [];
    page.on("pageerror", error => errors.push(error.message));
    const send = async (route, data) => {
      const response = await page.request.post(h.endpoint(route), {data});
      const text = await response.text();
      assert.ok(response.ok(), `${route}: ${text}`);
      return JSON.parse(text);
    };
    await page.goto(h.origin);
    await page.waitForFunction(() => typeof state !== "undefined" && state !== null && !busy);
    sharedSession = {browser, page, errors, send};
  }
  sharedSession.errors.length = 0;
  return sharedSession;
}

after(async () => {
  if (!sharedSession) return;
  const {browser, page} = sharedSession;
  sharedSession = null;
  await page.close().catch(() => {});
  await browser.close().catch(() => {});
});

const IDLE_SPACES = [
  "day_laborer", "fishing", "grain_seeds", "clay_pit", "reed_bank",
  "resource_market", "western_quarry", "eastern_quarry", "traveling_players",
  "hollow", "copse", "grove", "forest",
];

async function openC089() {
  const opened = await openPage();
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
  const {page, errors, send, view} = await openC089();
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
  const {page, errors} = await openC089();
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
  const {page, errors, view} = await openC089();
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

/** The server's own state, never the (possibly stale) browser copy. */
async function serverView(page) {
  const response = await page.request.get(new URL("/api/state", h.origin).href);
  assert.ok(response.ok(), await response.text());
  return response.json();
}

async function serverPublic(page) {
  return JSON.stringify((await serverView(page)).public);
}

const WOOD_SPACES = ["copse", "grove", "hollow", "resource_market", "forest", "traveling_players"];

/**
 * Drive the Web 家畜を配置換え editor (任意の操作 → 家畜を配置換え) and report
 * the /api/free outcome. `extras` is the stable-extra field added for C089 and
 * E012; a refused submit leaves the dialog open for the caller to close.
 */
async function uiRearrange(page, {pastures = "", stables = "", extras = "", pet = "none"} = {}) {
  await page.locator("#free").click();
  await page.locator("#freeKind").selectOption("RearrangeAnimals");
  await page.locator("#arrPastures").fill(pastures);
  await page.locator("#arrStables").fill(stables);
  await page.locator("#arrStableExtras").fill(extras);
  await page.locator("#arrPet").selectOption(pet);
  const waiting = page.waitForResponse(response =>
    new URL(response.url()).pathname === "/api/free" && response.request().method() === "POST");
  await page.locator("#confirm").click();
  const response = await waiting;
  const text = await response.text();
  const ok = response.ok();
  if (ok) {
    await page.waitForFunction(() => typeof state !== "undefined" && !busy);
    await page.locator("#editor").waitFor({state: "hidden"});
  }
  return {ok, status: response.status(), text, view: ok ? JSON.parse(text) : null,
    payload: response.request().postDataJSON()};
}

test("C089: three sheep survive the Web rearrange editor and fencing", {
  timeout: 240000,
}, async t => {
  const {page, errors, send, view} = await openC089();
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
  let cell = h.player(current).farm[site];
  assert.equal(cell.stable_animal, "sheep");
  assert.equal(1 + cell.stable_extra, 3, "three sheep of one type");

  // The Web editor must be able to express the same legal layout: the second
  // and third animals of a stable travel in `stable_extras`, which the editor
  // used to omit entirely.
  const twoInStable = await uiRearrange(page, {
    stables: `${site}:羊`, extras: `${site}:1`, pet: "sheep",
  });
  assert.equal(twoInStable.status, 200, twoInStable.text);
  assert.deepEqual(twoInStable.payload.action.RearrangeAnimals.stable_extras, [[site, 1]],
    "the editor submits the extra animals of a stable");
  let moved = h.player(twoInStable.view);
  assert.equal(moved.farm[site].stable_animal, "sheep");
  assert.equal(1 + moved.farm[site].stable_extra, 2, "one sheep stays in the stable with the extra");
  assert.equal(moved.pet, "sheep", "the third sheep moves into the house");

  // …and back to all three in the one stable, so the input is reversible.
  const threeInStable = await uiRearrange(page, {
    stables: `${site}:羊`, extras: `${site}:2`, pet: "none",
  });
  assert.equal(threeInStable.status, 200, threeInStable.text);
  assert.deepEqual(threeInStable.payload.action.RearrangeAnimals.stable_extras, [[site, 2]]);
  moved = h.player(threeInStable.view);
  assert.equal(1 + moved.farm[site].stable_extra, 3, "three sheep are back in one stable");
  assert.equal(moved.pet, null);
  current = threeInStable.view;

  // Without the extra field the same payload keeps only one animal: the server
  // refuses it and nothing changes.
  const before = await serverPublic(page);
  const refused = await uiRearrange(page, {stables: `${site}:羊`, pet: "none"});
  assert.equal(refused.ok, false, "one stable entry alone cannot hold three sheep");
  assert.equal(refused.status, 400, refused.text);
  await page.locator("#cancel").click();
  await page.locator("#editor").waitFor({state: "hidden"});
  assert.equal(await serverPublic(page), before, "the refused arrangement changes nothing");

  // A fourth sheep and a second species are both refused by the server too.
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
    assert.equal(await serverPublic(page), before, "refused placements change nothing");
  } else {
    t.diagnostic("animal_market was unavailable this round; the negative placement stays engine-tested");
  }

  // Fencing the loaded stable costs four edges: gather the wood, then fence the
  // cell through the Web and check that every sheep survives with no extra left
  // behind in the stable cell.
  current = await serverView(page);
  for (let step = 0; step < 4 && h.player(current).supply.wood < 4; step++) {
    const space = WOOD_SPACES.find(id => current.legal.includes(id));
    assert.ok(space, "a wood space to pay for the fence");
    current = await h.play(send, space);
  }
  assert.ok(h.player(current).supply.wood >= 4, "four wood for the four edges");
  await h.syncPage(page);
  const fenced = await h.uiPlay(page, "fencing", async p => {
    await p.locator("#pastures").fill(String(site));
  });
  const fencedPlayer = h.player(fenced.view);
  assert.equal(fencedPlayer.farm[site].stable, true, "the stable stays inside the pasture");
  assert.equal(fencedPlayer.farm[site].stable_animal, null, "fencing clears the stable animal");
  assert.equal(fencedPlayer.farm[site].stable_extra, 0, "fencing clears the extra animals");
  const pasture = fencedPlayer.pastures.find(p => p.cells.includes(site));
  assert.ok(pasture, "the fenced cell became a pasture");
  assert.equal(pasture.animal, "sheep");
  assert.ok(pasture.quantity >= 3, "all three sheep moved into the pasture");

  current = fenced.view;
  if (current.harvest) current = await h.resolveHarvest(send, current);
  const saved = await saveText(page);
  const reloaded = await loadSaved(page, saved, "c089-capacity.json");
  const reloadedCell = reloaded.public.players[0].farm[site];
  assert.equal(reloadedCell.stable_animal, null, "the reload keeps the cleared stable");
  assert.equal(reloadedCell.stable_extra, 0, "the reload keeps the cleared extras");
  const reloadedPasture = reloaded.public.players[0].pastures.find(p => p.cells.includes(site));
  assert.ok(reloadedPasture, "the reload keeps the pasture");
  assert.ok(reloadedPasture.quantity >= 1, "the pasture still holds the animals");
  assert.deepEqual(errors, []);
});
