"use strict";

// C112 脱穀者 (Thresher) canonical Web verification.
//
// Spec: data/bga-card-specs/C112.json (before_worker_space; Grain Utilization,
// Farmland, Cultivation; optional 1 food -> 1 grain; owner's choice).
// Source: BGA Agricola card wiki https://agricola.cloudfree.jp/?p=2977
// (third-party transcription; no official ruling specific to C112 is recorded
// in the Lookout 2016 rules / Appendix).
//
// Pool note: C112 remains excluded from the ordinary Web deal pool by the
// shared registry hold (see c112-pool-held.test.cjs). This suite uses ONLY the
// existing test-only `card_set` dealing mechanism of /api/new with the
// production C112 definition, then drives legal turns through the browser UI
// and the canonical /api/play, /api/preview, /api/decision, /api/harvest,
// /api/save and /api/load paths. No state/resource/pending injection.
//
// Engine facts the scenarios build on (mirroring src/web/tests/c112.rs):
// a fresh farmyard has no fields, so Grain Utilization is illegal until the
// owner plows one on Farmland; the C112 grant supplies exactly the missing
// grain seed at legality time. A round-final placement in a harvest round is
// staged as a PostWorkSequence (offer cancellable: true, saves refused, the
// harvest view only appears after the answer), while any other placement
// pauses live (cancellable: false, saves allowed).

const assert = require("node:assert/strict");
const {test} = require("node:test");
const h = require("./card-batch3-helpers.cjs");

const CARD = "C112";
const HARVEST_ROUNDS = new Set([4, 7, 9, 11, 13, 14]);

// A seat-0 turn whose placement ends the round (work quota met by this
// placement and every seat) in a harvest round: the PostWorkSequence turn.
function isFinalWorkerTurn(view) {
  const placed = view.public.workers_placed.map(
    (count, seat) => (seat === 0 ? count + 1 : count));
  return HARVEST_ROUNDS.has(view.public.round) &&
    JSON.stringify(placed) === JSON.stringify(view.public.work_quota);
}

// The board click, field entry and the preview / confirm clicks each run as
// one in-page wait (batch 16), so the same assertions need fewer DOM round
// trips than locator-by-locator interaction.
let commitToken = 0;
async function uiPlayChecked(page, space, fields = []) {
  const previewWaiting = page.waitForResponse(response =>
    new URL(response.url()).pathname === "/api/preview"
    && response.request().method() === "POST");
  await page.waitForFunction(({space, fields}) => {
    const editor = document.querySelector("#editor");
    if (!editor.open) {
      const button = document.querySelector(`#actions button[data-space="${space}"]`);
      if (!button || button.disabled || button.offsetParent === null) return false;
      button.click();
      return false;
    }
    const preview = document.querySelector("#actionPreview");
    if (!preview || preview.disabled) return false;
    for (const [selector, value] of fields) {
      const element = document.querySelector(selector);
      if (!element) return false;
      if (element.value !== value) {
        element.value = value;
        element.dispatchEvent(new Event("input", {bubbles: true}));
        element.dispatchEvent(new Event("change", {bubbles: true}));
      }
    }
    preview.click();
    return true;
  }, {space, fields});
  const previewResponse = await previewWaiting;
  const previewText = await previewResponse.text();
  assert.ok(previewResponse.ok(), `preview ${space}: ${previewText}`);
  assert.deepEqual(JSON.parse(previewText), {legal: true}, `preview ${space} legal`);
  const [status, committedPayload] = await page.evaluate(() => [
    document.querySelector("#actionPreviewStatus").textContent,
    editorPayload(),
  ]);
  assert.match(status, /実行できます/);
  const waiting = page.waitForResponse(response =>
    new URL(response.url()).pathname === "/api/play"
    && response.request().method() === "POST");
  const token = ++commitToken;
  await page.waitForFunction(token => {
    if (window.__batch16Commit === token) return !busy;
    if (busy) return false;
    const confirm = document.querySelector("#confirm");
    if (!confirm || confirm.disabled) return false;
    window.__batch16Commit = token;
    confirm.click();
    return false;
  }, token);
  const response = await waiting;
  const text = await response.text();
  assert.ok(response.ok(), `play ${space}: ${text}`);
  assert.deepEqual(response.request().postDataJSON(), committedPayload,
    `commit payload for ${space} must match the previewed editor payload`);
  return {view: JSON.parse(text), payload: committedPayload};
}

function expectOffer(view, {cancellable}) {
  assert.equal(view.decision?.type, "c112_exchange");
  assert.equal(view.decision.source_card, CARD);
  assert.equal(view.decision.player, 0);
  assert.equal(view.decision.give, "food");
  assert.equal(view.decision.give_amount, 1);
  assert.equal(view.decision.receive, "grain");
  assert.equal(view.decision.receive_amount, 1);
  assert.equal(view.decision.cancellable, cancellable);
  return view.decision.decision_id;
}

async function checkSaveReplay(send, page, view) {
  const saved = (await send("/api/save", {})).save_text;
  assert.ok(saved, "/api/save must return a canonical save");
  // /api/load requires the save text with an application/json content type.
  const response = await page.request.post(h.endpoint("/api/load"), {
    headers: {"content-type": "application/json"},
    data: saved,
  });
  const text = await response.text();
  assert.ok(response.ok(), `/api/load: ${text}`);
  const loaded = JSON.parse(text);
  assert.deepEqual(loaded.public, view.public, "loaded public state matches");
  assert.equal((await send("/api/save", {})).save_text, saved,
    "save -> reload -> event replay is byte-identical");
}

test("C112: canonical Web purchase-before-sow, decline, zero food, negatives, final-worker harvest and replay", {
  timeout: 420000,
}, async t => {
  const {page, send, errors} = await h.openPage(t);
  const cardSet = await h.cardSetFor(send, 2, [CARD]);
  const startMcts = seed => send("/api/new", {
    players: 2, seed, budget: 1, ai: "mcts", extra: false, card_set: cardSet,
  });
  // Round 1 must reveal the plow-first path: after C112 is played the owner
  // plows a field on Farmland (a fresh farmyard has none, so Grain
  // Utilization cannot be legal yet), declines that purchase, and only then
  // finds Grain Utilization legal for the funded sow. The deterministic
  // default CPU takes Grain Utilization first, so use the existing /api/new
  // ai="mcts" option (budget 1) and require the CPU to leave Farmland and
  // Grain Utilization free at the right turns.
  let found = null;
  const samples = [];
  // Try the seed that produced the canonical path first; the full scan below
  // stays as the fallback when a rules or policy change moves the deal.
  const seedOrder = [18];
  for (let candidate = 1; candidate <= 200; candidate++) {
    if (candidate !== 18) seedOrder.push(candidate);
  }
  for (const seed of seedOrder) {
    let probe = await startMcts(seed);
    // Seat 0 must be the start player so the owner begins with 2 food (the
    // non-starting seat gets 3), which the zero-food negative below relies on.
    if (probe.public.start_player !== 0) continue;
    if (!probe.hand.includes(CARD) || !probe.legal.includes("lessons")) continue;
    probe = await h.play(send, "lessons", {PlayOccupation: {card_id: CARD}});
    if (samples.length < 8) {
      samples.push({seed, farmland: probe.legal.includes("farmland")});
    }
    // Soft-drive the full canonical path; any blocked step disqualifies the
    // seed so the UI replay below is fully deterministic.
    if (!probe.legal.includes("farmland")) continue;
    probe = await h.play(send, "farmland", {Plow: {cell: 1}});
    if (probe.decision?.type !== "c112_exchange") continue;
    probe = await send("/api/decision",
      {decision_id: probe.decision.decision_id, confirmed: false});
    if (!probe.legal.includes("grain_utilization")) continue;
    probe = await h.play(send, "grain_utilization",
      {Sow: {plantings: [{cell: 1, crop: "grain"}], bake: 0}});
    if (probe.decision?.type !== "c112_exchange") continue;
    probe = await send("/api/decision",
      {decision_id: probe.decision.decision_id, confirmed: true});
    if (!probe.legal.includes("farmland")) continue;
    probe = await h.play(send, "farmland", {Plow: {cell: 2}});
    if (probe.decision?.type !== "c112_exchange") continue;
    probe = await send("/api/decision",
      {decision_id: probe.decision.decision_id, confirmed: true});
    if (!probe.legal.includes("farmland")) continue;
    found = seed;
    break;
  }
  assert.ok(found !== null,
    `a legal deal yields the C112 plow-then-sow path: ${JSON.stringify(samples)}`);
  const seed = found;

  // --- Phase 1: Farmland plow decline, funded GrainUtilization sow,
  // accepted plow purchase, zero-food negative, Grain Seeds negative ---
  let view = await startMcts(seed);
  await h.syncPage(page);
  view = (await uiPlayChecked(page, "lessons",
    [["#occupation", CARD]])).view;
  assert.ok(h.player(view).played_cards.includes(CARD), "C112 played through Lessons");
  assert.equal(h.player(view).supply.food, 2);
  assert.equal(h.player(view).supply.grain, 0);
  assert.equal(view.decision, null);
  assert.ok(view.legal.includes("farmland"), "Farmland stays free for the plow");

  view = (await uiPlayChecked(page, "farmland",
    [["#cell", "1"]])).view;
  const id = expectOffer(view, {cancellable: false});
  assert.equal(view.public.workers_placed[0], 1,
    "only Lessons counts; the plow's worker is placed after the offer resolves");
  await page.locator("#notice").waitFor({state: "visible"});
  assert.equal(
    await page.locator("#notice").textContent(),
    "C112：食料1を払って麦1を得ますか？",
    "the notice names the card and both exchange terms",
  );
  await page.locator("#c112ExchangeAccept").waitFor({state: "visible"});
  await page.locator("#c112ExchangeDecline").waitFor({state: "visible"});

  const pausedSave = (await send("/api/save", {})).save_text;
  const bad = await page.request.post(h.endpoint("/api/decision"), {
    data: {decision_id: id + 999, confirmed: true},
  });
  assert.equal(bad.ok(), false, "a foreign/wrong decision id must be rejected");
  const badValue = await page.request.post(h.endpoint("/api/decision"), {
    data: {decision_id: id, confirmed: "yes"},
  });
  assert.equal(badValue.ok(), false, "a non-boolean confirmed value must be rejected");
  const extraKey = await page.request.post(h.endpoint("/api/decision"), {
    data: {decision_id: id, confirmed: true, extra: 1},
  });
  assert.equal(extraKey.ok(), false, "extra answer keys must be rejected");
  assert.equal((await send("/api/save", {})).save_text, pausedSave,
    "every rejected answer leaves the canonical state unchanged");

  view = (await h.uiDecision(page, () => page.locator("#c112ExchangeDecline").click())).view;
  assert.equal(view.decision, null);
  assert.equal(h.player(view).supply.food, 2, "declining the plow purchase pays nothing");
  assert.equal(h.player(view).supply.grain, 0);
  assert.deepEqual(h.player(view).farm[1].tile.Field, {crop: null, remaining: 0},
    "the declined plow still plows cell 1");
  assert.equal(view.public.round, 2);
  await checkSaveReplay(send, page, view);

  // Grain Utilization: with 0 grain and 1 food, buying the grain must happen
  // BEFORE the same action's sow consumes it.
  const sow = (await uiPlayChecked(page, "grain_utilization",
    [["#plants", "1:小麦"]])).view;
  const sowId = expectOffer(sow, {cancellable: false});
  assert.equal(sow.public.workers_placed[0], 0,
    "the sow offer opens before the worker is placed");
  const sowPausedSave = (await send("/api/save", {})).save_text;
  const declinedSow = await page.request.post(h.endpoint("/api/decision"), {
    data: {decision_id: sowId, confirmed: false},
  });
  assert.equal(declinedSow.ok(), false,
    "declining the purchase cannot complete a sow that needs the purchased grain");
  assert.equal((await send("/api/save", {})).save_text, sowPausedSave,
    "the failed decline leaves the canonical state unchanged");

  view = (await h.uiDecision(page, () => page.locator("#c112ExchangeAccept").click())).view;
  assert.equal(view.decision, null);
  assert.equal(h.player(view).supply.food, 1, "1 food paid");
  assert.equal(h.player(view).supply.grain, 0, "the purchased grain was sown by this same action");
  assert.deepEqual(h.player(view).farm[1].tile.Field, {crop: "grain", remaining: 3},
    "the purchased grain was sown on cell 1");
  assert.equal(view.public.workers_placed[0], 1);
  assert.equal(view.public.round, 2);
  await checkSaveReplay(send, page, view);

  // Second purchase spends the last food; the bought grain persists into the
  // next round because no harvest intervenes.
  view = (await uiPlayChecked(page, "farmland",
    [["#cell", "2"]])).view;
  expectOffer(view, {cancellable: false});
  view = (await h.uiDecision(page, () => page.locator("#c112ExchangeAccept").click())).view;
  assert.equal(h.player(view).supply.food, 0);
  assert.equal(h.player(view).supply.grain, 1);
  assert.deepEqual(h.player(view).farm[2].tile.Field, {crop: null, remaining: 0});
  assert.equal(view.public.round, 3);
  await checkSaveReplay(send, page, view);

  view = (await uiPlayChecked(page, "farmland",
    [["#cell", "3"]])).view;
  assert.equal(view.decision, null, "food 0 never offers the purchase");
  assert.equal(h.player(view).supply.food, 0);
  assert.equal(h.player(view).supply.grain, 1);
  await checkSaveReplay(send, page, view);

  // A similar grain-related space (Grain Seeds) is outside the printed three.
  // The CPU may have taken it on an intervening turn; the Rust Session test
  // owns the deterministic Grain Seeds negative for that case.
  if (view.legal.includes("grain_seeds")) {
    view = (await uiPlayChecked(page, "grain_seeds")).view;
    assert.equal(view.decision, null, "Grain Seeds does not trigger C112");
    assert.equal(h.player(view).supply.food, 0);
    assert.equal(h.player(view).supply.grain, 2);
  }

  // --- Phase 2: final worker of a harvest round (PostWorkSequence) ---
  // The 2p work quota is 2 workers per seat, so seat 0's second placement is
  // round-final only when the CPU seat opened the round; search for such a
  // seed, then replay the same deterministic walk before driving the offer
  // through the UI.
  const quiet = ["day_laborer", "grain_seeds", "forest", "clay_pit", "reed_bank", "fishing"];
  const walkToFinalWorker = async seed2 => {
    let walk = await startMcts(seed2);
    if (walk.public.start_player !== 1) return null;
    if (!walk.hand.includes(CARD) || !walk.legal.includes("lessons")) return null;
    walk = await h.play(send, "lessons", {PlayOccupation: {card_id: CARD}});
    if (walk.decision) return null;
    for (let guard = 0; guard < 60; guard++) {
      if (walk.harvest) {
        walk = await h.resolveHarvest(send, walk);
        continue;
      }
      if (walk.public.finished) return null;
      if (walk.public.round >= 4 && walk.public.active_player === 0 &&
          isFinalWorkerTurn(walk) && walk.legal.includes("farmland") &&
          h.player(walk).supply.food >= 1) {
        return walk;
      }
      const space = quiet.find(candidate => walk.legal.includes(candidate));
      if (!space) return null;
      walk = await h.play(send, space);
      if (walk.decision) return null;
    }
    return null;
  };
  // Prefer the seed that already reached the final-worker turn, then fall
  // back to the whole nearby range. The successful search walk is kept: it
  // ends in exactly the state the UI replay below continues from.
  const finalCandidates = [seed + 2];
  for (let candidate = seed; candidate <= seed + 80; candidate++) {
    if (candidate !== seed + 2) finalCandidates.push(candidate);
  }
  let walk = null;
  for (const candidate of finalCandidates) {
    walk = await walkToFinalWorker(candidate);
    if (walk) break;
  }
  assert.ok(walk,
    "a nearby seed reaches a seat-0 final-worker Farmland turn in a harvest round");
  const roundBefore = walk.public.round;
  await h.syncPage(page);

  view = (await uiPlayChecked(page, "farmland",
    [["#cell", "1"]])).view;
  const harvestId = expectOffer(view, {cancellable: true});
  const foodAtOffer = h.player(view).supply.food;
  const grainAtOffer = h.player(view).supply.grain;
  assert.equal(view.harvest, null,
    "the staged exchange renders alone; the harvest choices follow the answer");
  await page.locator("#c112ExchangeAccept").waitFor({state: "visible"});

  const declined = await page.request.post(h.endpoint("/api/decision"), {
    data: {decision_id: harvestId, confirmed: false},
  });
  assert.ok(declined.ok(), "declining the final-worker offer is legal on a plow");
  const declinedView = await declined.json();
  assert.equal(h.player(declinedView).supply.food, foodAtOffer, "decline pays nothing");
  assert.equal(h.player(declinedView).supply.grain, grainAtOffer, "decline grants nothing");
  assert.ok(declinedView.harvest, "harvest still follows after declining");
  view = await h.resolveHarvest(send, declinedView);
  assert.equal(view.public.round, roundBefore + 1);
  await checkSaveReplay(send, page, view);

  assert.deepEqual(errors, [], "no browser page errors");
});
