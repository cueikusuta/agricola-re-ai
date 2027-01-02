"use strict";

// D006 Petrified Wood (spec: data/bga-card-specs/D006.json), 3-player
// pass-left direction check.
//
// tests/e2e/d006-external-verification.test.cjs already verifies the full
// D006 contract in 2-player games (deal, 2-occupation prerequisite, wood
// 0..3 exchange through the ordinary Meeting Place UI, insufficient-wood /
// over-maximum rejections with unchanged save, 0-decline still passing the
// card left, normal-turn resumption and save/load replay). In a 2-player
// game the left neighbour (seat + 1) and the right neighbour (seat - 1) are
// the same seat, so those tests cannot distinguish the pass direction. This
// companion test closes exactly that gap through the same normal dealing
// route and the same browser UI: in a 3-player game D006 must land in
// seat 1's hand (left, seat + 1) and must NOT land in seat 2's hand (right).
//
// Nothing is injected into supplies, hands or played areas: the card and
// the two prerequisite occupations are dealt by the normal /api/new dealing
// route, the occupations are played through the Lessons UI, the wood is
// gathered through real forest/copse/grove placements, and D006 itself is
// played through the ordinary Meeting Place minor-improvement UI
// (PlayMinorChoice). The right-neighbour hand is read from the same save
// file the existing leftNeighborHand helper uses (hands[2], read-only).

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  BASE, drive, idleAction, leftNeighborHand, loadSaveText, owner,
  playOccupation, readSave, start, woodAction,
} = require("./support/verify-batch2.cjs");

const OCC_1 = "E2E_D006_3P_OCC_1";
const OCC_2 = "E2E_D006_3P_OCC_2";
// The payment select prepends the "choose a material" placeholder, exactly
// like the other explicit minor payments (A004/B044).
const PAYMENT_LABELS = ["資材を選ぶ", "木0（交換なし）", "木1→石1", "木2→石2", "木3→石3"];
const WOOD_SPACES = ["forest", "copse", "grove"];

const idleAvoidingWood = view =>
  idleAction(view, WOOD_SPACES) || woodAction(view);

function bothOccupationsPlayed(view) {
  const played = owner(view).played_cards;
  return played.includes(OCC_1) && played.includes(OCC_2);
}

function atMeetingPlace(view) {
  return !view.decision && !view.harvest && view.legal.includes("meeting_place");
}

async function saveText(ctx) {
  return (await ctx.api("/api/save", {})).save_text;
}

// Seat 2 is the right neighbour of seat 0 in a 3-player game. The shared
// leftNeighborHand helper hard-codes hands[1]; read hands[2] from the same
// save (read-only) so the direction assertion can exclude it.
async function rightNeighborHand(ctx) {
  const save = await readSave(ctx);
  assert.equal(save.game.cards.hands.length, 3, "3-player game has three hands");
  return save.game.cards.hands[2];
}

async function assertD006PassedLeftNotRight(ctx, why) {
  const leftHand = await leftNeighborHand(ctx);
  assert.equal(leftHand.filter(id => id === "D006").length, 1,
    `left neighbour (seat + 1) receives D006 (${why})`);
  const rightHand = await rightNeighborHand(ctx);
  assert.equal(rightHand.filter(id => id === "D006").length, 0,
    `right neighbour (seat 2) does not receive D006 (${why})`);
}

// Play D006 through the ordinary browser form at Meeting Place and return
// the settled server view. Asserts the presented choice and the exact
// request detail the UI sends, so preview and settlement stay pinned.
async function playD006ViaUi(ctx, option) {
  const {page} = ctx;
  await ctx.reload();
  await ctx.openSpace("meeting_place");
  await page.locator("#minor").selectOption("D006");
  const payment = page.locator("#coopPayment");
  await payment.waitFor({state: "visible"});
  assert.deepEqual(await payment.locator("option").allTextContents(), PAYMENT_LABELS,
    "the owner is offered every exchange amount 0..3");
  await payment.selectOption(String(option));

  const checkpointBeforePreview = await saveText(ctx);
  const [previewResponse] = await Promise.all([
    page.waitForResponse(r =>
      new URL(r.url()).pathname === "/api/preview" && r.request().method() === "POST"),
    page.locator("#actionPreview").click(),
  ]);
  assert.equal(previewResponse.ok(), true, await previewResponse.text());
  assert.deepEqual(await previewResponse.json(), {legal: true},
    `preview accepts exchanging ${option} wood`);
  assert.equal(await saveText(ctx), checkpointBeforePreview, "preview is read-only");

  const [request, response] = await Promise.all([
    page.waitForRequest(r =>
      new URL(r.url()).pathname === "/api/play" && r.method() === "POST"),
    page.waitForResponse(r =>
      new URL(r.url()).pathname === "/api/play" && r.request().method() === "POST"),
    page.locator("#confirm").click(),
  ]);
  const text = await response.text();
  assert.equal(response.ok(), true, text);
  assert.deepEqual(request.postDataJSON().detail,
    {PlayMinorChoice: {card_id: "D006", option}},
    "the normal UI sends the chosen exchange amount as PlayMinorChoice");
  await page.waitForFunction(() => !busy);
  return JSON.parse(text);
}

// Fire one raw /api/play attempt (no UI) and assert rejection + unchanged save.
async function assertPlayRejected(ctx, checkpoint, detail, why) {
  const response = await ctx.page.request.post(new URL("/api/play", BASE).href, {
    data: {space: "meeting_place", detail},
  });
  assert.equal(response.ok(), false, `rejected: ${why}`);
  assert.equal(await saveText(ctx), checkpoint, `state unchanged after rejection (${why})`);
}

test("D006 3p: exchange passes to the left neighbour (seat + 1), not the right", {
  timeout: 300000,
}, async t => {
  const ctx = await start(t, {
    players: 3,
    cardIds: ["D006", OCC_1, OCC_2],
    definitions: {
      [OCC_1]: {id: OCC_1, kind: "occupation", cost: [], points: 0, effects: []},
      [OCC_2]: {id: OCC_2, kind: "occupation", cost: [], points: 0, effects: []},
    },
  });
  const {api, page, errors} = ctx;

  // Normal 3-player dealing: the real registry definition of D006 was dealt
  // to the human (seat 0) together with the two occupation cards.
  const dealt = ctx.view;
  assert.equal(dealt.public.players.length, 3, "3-player game dealt");
  assert.ok(dealt.hand.includes("D006"), "D006 is dealt to the human hand");
  assert.ok(dealt.hand.includes(OCC_1) && dealt.hand.includes(OCC_2),
    "both prerequisite occupations are dealt to the human hand");
  const d006 = dealt.card_definitions.find(card => card.id === "D006");
  assert.ok(d006, "D006 comes from the real card pool");
  assert.match(JSON.stringify(d006.effects), /OnPlayExchangeUpTo/,
    "D006 definition exchanges wood for stone");
  assert.match(JSON.stringify(d006.effects), /PostPlayPassLeft/,
    "D006 definition passes left after play");
  assert.equal(d006.cost?.length ?? 0, 0, "D006 has no play cost");

  // Prerequisite negative: with 0 occupations played the owner cannot play
  // D006, and the rejected attempt changes nothing.
  const initialCheckpoint = await saveText(ctx);
  await assertPlayRejected(ctx, initialCheckpoint,
    {PlayMinorChoice: {card_id: "D006", option: 0}},
    "occupation prerequisite (2 occupations) unmet");

  // Play the two dealt occupations for real through the Lessons UI. The
  // second occupation carries the Lessons fee, so wait until 1 food is held.
  // Wood spaces are avoided in this phase so the low-wood checkpoint below
  // stays below the exchange maximum.
  let view = await drive(api, dealt,
    v => v.legal.includes("lessons") && !v.decision && !v.harvest,
    idleAvoidingWood, 200);
  view = await playOccupation(ctx, OCC_1);
  assert.ok(owner(view).played_cards.includes(OCC_1), "first occupation is in play");

  view = await drive(api, view,
    v => v.legal.includes("lessons") && !v.decision && !v.harvest &&
      owner(v).supply.food >= 1,
    idleAvoidingWood, 200);
  view = await playOccupation(ctx, OCC_2);
  assert.ok(bothOccupationsPlayed(view), "both occupations are in play (prerequisite met)");

  // Low-wood checkpoint: prerequisite met, at a real Meeting Place turn,
  // holding less wood than the maximum exchange.
  view = await drive(api, view,
    v => atMeetingPlace(v) && bothOccupationsPlayed(v),
    idleAvoidingWood, 200);
  const lowWood = owner(view).supply.wood;
  assert.ok(lowWood < 3, `low-wood checkpoint holds ${lowWood} wood (< 3)`);
  assert.ok(view.hand.includes("D006"), "D006 is still in the owner's hand");
  const lowCheckpoint = await saveText(ctx);

  // Insufficient wood negative through the ordinary UI: choosing more wood
  // than held is presented, submitted, rejected by the engine, and leaves
  // the saved state byte-identical.
  await t.test("choosing more wood than held is rejected and changes nothing", async () => {
    await loadSaveText(ctx, lowCheckpoint);
    await ctx.reload();
    await ctx.openSpace("meeting_place");
    await page.locator("#minor").selectOption("D006");
    const payment = page.locator("#coopPayment");
    await payment.waitFor({state: "visible"});
    assert.deepEqual(await payment.locator("option").allTextContents(), PAYMENT_LABELS);
    await payment.selectOption(String(lowWood + 1));
    const [response] = await Promise.all([
      page.waitForResponse(r =>
        new URL(r.url()).pathname === "/api/play" && r.request().method() === "POST"),
      page.locator("#confirm").click(),
    ]);
    const text = await response.text();
    assert.equal(response.ok(), false, `exchange of ${lowWood + 1} with ${lowWood} wood: ${text}`);
    await page.waitForFunction(() => !busy);
    assert.equal(await saveText(ctx), lowCheckpoint, "state unchanged after the invalid choice");
  });

  // Option 4 (above the printed maximum) is rejected the same way.
  await t.test("choosing 4 (above the maximum of 3) is rejected and changes nothing", async () => {
    await loadSaveText(ctx, lowCheckpoint);
    await assertPlayRejected(ctx, lowCheckpoint,
      {PlayMinorChoice: {card_id: "D006", option: 4}},
      "exchange above the printed maximum of 3");
  });

  // Gather wood for real (forest/copse/grove placements through the normal
  // play route) until at least 3 wood is held at a Meeting Place turn.
  view = await loadSaveText(ctx, lowCheckpoint);
  view = await drive(api, view,
    v => atMeetingPlace(v) && owner(v).supply.wood >= 3,
    v => {
      const me = owner(v);
      if (v.public.round === 4 && me.supply.food < 2 && v.legal.includes("day_laborer")) {
        return ["day_laborer", "None"];
      }
      return woodAction(v) ?? idleAction(v, WOOD_SPACES);
    }, 300);
  const highWood = owner(view).supply.wood;
  assert.ok(highWood >= 3, `high-wood checkpoint holds ${highWood} wood (>= 3)`);
  assert.ok(bothOccupationsPlayed(view), "prerequisite still met at the high-wood checkpoint");
  assert.ok(view.hand.includes("D006"), "D006 is still in the owner's hand");
  const highCheckpoint = await saveText(ctx);

  // Direction proof at the maximum exchange, and the 0-decline, each from
  // the same saved checkpoint through the owner's normal UI: supplies move
  // exactly by the chosen amount, the card goes to seat + 1 only, normal
  // play resumes, and save -> load -> save replays to the identical state.
  for (const option of [3, 0]) {
    await t.test(`exchange ${option}: D006 goes to seat + 1, never seat 2`, async () => {
      const loaded = await loadSaveText(ctx, highCheckpoint);
      const before = owner(loaded);
      assert.equal(before.supply.wood, highWood, "checkpoint restored exactly");
      const afterView = await playD006ViaUi(ctx, option);
      const after = owner(afterView);

      assert.equal(after.supply.wood, before.supply.wood - option, "wood decreases by the choice");
      assert.equal(after.supply.stone, before.supply.stone + option, "stone increases by the choice");
      assert.deepEqual({...after.supply, wood: before.supply.wood, stone: before.supply.stone},
        before.supply, "no other supply changes (no cost beyond the exchange)");
      assert.equal(after.played_cards.includes("D006"), false,
        "D006 is not placed in front of the owner");
      assert.equal(afterView.hand.includes("D006"), false, "D006 leaves the owner's hand");
      await assertD006PassedLeftNotRight(ctx, `exchange ${option}`);

      // Normal play resumed: no pending decision is left behind and the
      // game is live at the next human turn (or harvest) after CPU moves.
      assert.equal(afterView.decision, null, "no decision is left pending");
      assert.equal(afterView.public.finished, false, "the game continues");
      assert.ok(afterView.harvest || (afterView.legal && afterView.legal.length > 0),
        "the next human turn (or harvest) is reachable");

      // Save -> load -> save is byte-identical and the public state matches
      // the settled view (save/restore + event replay).
      const saved = await saveText(ctx);
      const reloaded = await loadSaveText(ctx, saved);
      assert.deepEqual(reloaded.public, afterView.public, "reloaded public state matches settlement");
      assert.deepEqual(reloaded.hand, afterView.hand, "reloaded hand matches settlement");
      assert.equal(await saveText(ctx), saved, "save -> load -> save replays exactly");
      await assertD006PassedLeftNotRight(ctx, `exchange ${option}, after reload`);
    });
  }

  assert.deepEqual(errors, []);
});
