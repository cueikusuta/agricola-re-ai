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

const assert = require("node:assert/strict");
const {test} = require("node:test");
const h = require("./card-batch3-helpers.cjs");

const CARD = "C112";

async function uiPlayChecked(page, space, prepare) {
  const button = await h.visibleActionButton(page, space);
  await button.click();
  await page.locator("#editor").waitFor({state: "visible"});
  if (prepare) await prepare(page);
  const previewWaiting = page.waitForResponse(response =>
    new URL(response.url()).pathname === "/api/preview"
    && response.request().method() === "POST");
  await page.locator("#actionPreview").click();
  const previewResponse = await previewWaiting;
  const previewText = await previewResponse.text();
  assert.ok(previewResponse.ok(), `preview ${space}: ${previewText}`);
  assert.deepEqual(JSON.parse(previewText), {legal: true}, `preview ${space} legal`);
  assert.match(await page.locator("#actionPreviewStatus").textContent(), /実行できます/);
  const committedPayload = await page.evaluate(() => editorPayload());
  const waiting = page.waitForResponse(response =>
    new URL(response.url()).pathname === "/api/play"
    && response.request().method() === "POST");
  await page.locator("#confirm").click();
  const response = await waiting;
  const text = await response.text();
  assert.ok(response.ok(), `play ${space}: ${text}`);
  assert.deepEqual(response.request().postDataJSON(), committedPayload,
    `commit payload for ${space} must match the previewed editor payload`);
  const view = JSON.parse(text);
  await page.waitForFunction(() => !busy);
  return {view, payload: committedPayload};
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

async function checkSaveReplay(send, view) {
  const saved = (await send("/api/save", {})).save_text;
  assert.ok(saved, "/api/save must return a canonical save");
  const response = await send("/api/load", saved);
  assert.deepEqual(response.public, view.public, "loaded public state matches");
  assert.equal((await send("/api/save", {})).save_text, saved,
    "save -> reload -> event replay is byte-identical");
}

test("C112: canonical Web purchase-before-sow, decline, zero food, negatives, final-worker harvest and replay", {
  timeout: 180000,
}, async t => {
  const {page, send, errors} = await h.openPage(t);
  const cardSet = await h.cardSetFor(send, 2, [CARD]);
  // Round 1 must reveal GrainUtilization and the CPU seat must leave it free
  // after C112 is played, so the purchased grain can be sown in the same
  // action without direct resource injection. GrainUtilization is not a legal
  // space before C112 exists (the owner has no grain to sow), so the reveal
  // can only be judged after the purchase card is in play. The deterministic
  // default CPU takes GrainUtilization first, so use the existing /api/new
  // ai="mcts" option (budget 1) to find a legal opponent play that leaves it
  // free.
  const startMcts = seed => send("/api/new", {
    players: 2, seed, budget: 1, ai: "mcts", extra: false, card_set: cardSet,
  });
  let found = null;
  const samples = [];
  for (let seed = 1; seed <= 200; seed++) {
    const view = await startMcts(seed);
    if (!view.hand.includes(CARD) || !view.legal.includes("lessons")) continue;
    const afterPlay = await h.play(send, "lessons", {PlayOccupation: {card_id: CARD}});
    if (samples.length < 8) {
      samples.push({seed, legal: afterPlay.legal, decision: afterPlay.decision?.type ?? null});
    }
    if (afterPlay.legal.includes("grain_utilization")) {
      found = {seed};
      break;
    }
  }
  assert.ok(found,
    `a legal deal gives C112 and leaves GrainUtilization available: ${JSON.stringify(samples)}`);
  const {seed} = found;

  // --- Phase 1: GrainUtilization purchase -> sow, negatives, zero food ---
  let view = await startMcts(seed);
  await h.syncPage(page);
  view = (await uiPlayChecked(page, "lessons",
    p => p.locator("#occupation").selectOption(CARD))).view;
  assert.ok(h.player(view).played_cards.includes(CARD), "C112 played through Lessons");
  assert.equal(h.player(view).supply.food, 2);
  assert.equal(h.player(view).supply.grain, 0);
  assert.equal(view.decision, null);
  assert.ok(view.legal.includes("grain_utilization"), "GrainUtilization stays free");

  const sow = (await uiPlayChecked(page, "grain_utilization",
    p => p.locator("#plants").fill("1:小麦"))).view;
  const id = expectOffer(sow, {cancellable: false});
  assert.equal(sow.public.workers_placed[0], 0,
    "the offer opens before the worker is placed and before the action resolves");
  await page.locator("#notice").waitFor({state: "visible"});
  assert.match(await page.locator("#notice").textContent(), /脱穀者/);
  assert.match(await page.locator("#notice").textContent(), /食料1/);
  assert.match(await page.locator("#notice").textContent(), /小麦1/);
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
  const declinedSow = await page.request.post(h.endpoint("/api/decision"), {
    data: {decision_id: id, confirmed: false},
  });
  assert.equal(declinedSow.ok(), false,
    "declining the purchase cannot complete a sow that needs the purchased grain");
  assert.equal((await send("/api/save", {})).save_text, pausedSave,
    "every rejected answer leaves the canonical state unchanged");

  view = (await h.uiDecision(page, () => page.locator("#c112ExchangeAccept").click())).view;
  assert.equal(view.decision, null);
  assert.equal(h.player(view).supply.food, 1, "1 food paid");
  assert.equal(h.player(view).supply.grain, 0, "the purchased grain was sown by this same action");
  assert.deepEqual(h.player(view).farm[1].tile.Field, {crop: "grain", remaining: 3},
    "the purchased grain was sown on cell 1");
  assert.equal(view.public.workers_placed[0], 1);
  assert.equal(view.public.round, 2);
  await checkSaveReplay(send, view);

  // Second purchase spends the last food; the next qualifying space must not
  // pause the game when food is 0.
  view = (await uiPlayChecked(page, "farmland")).view;
  expectOffer(view, {cancellable: false});
  assert.equal(h.player(view).supply.food, 1);
  assert.equal(h.player(view).supply.grain, 1);
  view = (await h.uiDecision(page, () => page.locator("#c112ExchangeAccept").click())).view;
  assert.equal(h.player(view).supply.food, 0);
  assert.equal(h.player(view).supply.grain, 1);
  assert.equal(view.public.round, 3);
  await checkSaveReplay(send, view);

  view = (await uiPlayChecked(page, "farmland")).view;
  assert.equal(view.decision, null, "food 0 never offers the purchase");
  assert.equal(h.player(view).supply.food, 0);
  assert.equal(h.player(view).supply.grain, 1);
  await checkSaveReplay(send, view);

  // A similar grain-related space (Grain Seeds) is outside the printed three.
  view = (await uiPlayChecked(page, "grain_seeds")).view;
  assert.equal(view.decision, null, "Grain Seeds does not trigger C112");
  assert.equal(h.player(view).supply.food, 0);
  assert.equal(h.player(view).supply.grain, 2);

  // --- Phase 2: final worker of a harvest round (PostWorkSequence) ---
  view = await h.startGame(send, 2, cardSet, seed);
  view = await h.play(send, "lessons", {PlayOccupation: {card_id: CARD}});
  assert.ok(h.player(view).played_cards.includes(CARD));
  const quiet = ["day_laborer", "grain_seeds", "forest", "clay_pit", "reed_bank", "fishing", "meeting_place"];
  for (let guard = 0; guard < 40
    && !(view.public.round === 4 && view.public.active_player === 0); guard++) {
    const space = quiet.find(candidate => view.legal.includes(candidate));
    assert.ok(space, "a quiet legal space exists to reach round 4");
    view = await h.play(send, space);
    assert.equal(view.decision, null, "quiet spaces never trigger C112");
    if (view.harvest) view = await h.resolveHarvest(send, view);
  }
  assert.equal(view.public.round, 4);
  assert.equal(view.public.active_player, 0);
  assert.ok(h.player(view).supply.food >= 1);
  assert.equal(view.harvest, null);
  await h.syncPage(page);

  view = (await uiPlayChecked(page, "farmland")).view;
  const harvestId = expectOffer(view, {cancellable: true});
  const foodAtOffer = h.player(view).supply.food;
  const grainAtOffer = h.player(view).supply.grain;
  assert.ok(view.harvest, "the final-worker offer is staged before the harvest");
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
  assert.equal(view.public.round, 5);
  await checkSaveReplay(send, view);

  assert.deepEqual(errors, [], "no browser page errors");
});
