"use strict";

// D006 Petrified Wood (spec: data/bga-card-specs/D006.json):
//   no cost, prerequisite 2 occupations, 0 printed points; on play exchange
//   up to 3 wood for the same number of stone (owner's choice 0..3, including
//   declining with 0), then the card is not placed in front of the owner but
//   passes to the left neighbour's hand (seat + 1, clockwise next seat).
//
// The card and the two prerequisite occupations are dealt by the normal
// /api/new dealing route (support/web-card-batch dealWithCards replaces
// filler slots with the real D006 definition from the standard pool); the
// occupations are played through the Lessons UI and the wood is gathered
// through real forest/copse/grove placements. Nothing is injected into
// supplies, hands or played areas. D006 itself is played through the
// ordinary Meeting Place minor-improvement UI: the browser must present the
// 0..3 exchange choice and send PlayMinorChoice. Before the web fix the
// browser only offered PlayMinor for D006 (it was missing from
// explicitMinorPayments) and the engine rejected every normal-UI play with
// "card requires a choice".

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  BASE, drive, idleAction, leftNeighborHand, loadSaveText, owner,
  playOccupation, start, woodAction,
} = require("./support/verify-batch2.cjs");

const OCC_1 = "E2E_D006_OCC_1";
const OCC_2 = "E2E_D006_OCC_2";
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

// Play D006 through the ordinary browser form at Meeting Place and return
// the settled server view. Asserts the presented choice, the preview
// verdict (preview must not mutate the save) and the exact request detail
// the UI sends, so preview and settlement are pinned to the same action.
async function playD006ViaUi(ctx, option, space = "meeting_place") {
  const {page} = ctx;
  await ctx.reload();
  await ctx.openSpace(space);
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

test("D006 external verification: dealt, 2 occupations, wood exchange 0..3, pass left", {
  timeout: 240000,
}, async t => {
  const ctx = await start(t, {
    players: 2,
    cardIds: ["D006", OCC_1, OCC_2],
    definitions: {
      [OCC_1]: {id: OCC_1, kind: "occupation", cost: [], points: 0, effects: []},
      [OCC_2]: {id: OCC_2, kind: "occupation", cost: [], points: 0, effects: []},
    },
  });
  const {api, page, errors} = ctx;

  // Normal dealing: the real registry definition of D006 was dealt into the
  // human hand together with the two occupation cards.
  const dealt = ctx.view;
  assert.ok(dealt.hand.includes("D006"), "D006 is dealt to the human hand");
  assert.ok(dealt.hand.includes(OCC_1) && dealt.hand.includes(OCC_2),
    "both prerequisite occupations are dealt to the human hand");
  const d006 = dealt.card_definitions.find(card => card.id === "D006");
  assert.ok(d006, "D006 comes from the real card pool");
  const d006Effects = JSON.stringify(d006.effects);
  assert.match(d006Effects, /OnPlayExchangeUpTo/, "D006 definition exchanges wood for stone");
  assert.match(d006Effects, /PostPlayPassLeft/, "D006 definition passes left after play");
  assert.equal(d006.cost?.length ?? 0, 0, "D006 has no play cost");

  // Prerequisite negative: with 0 occupations played the owner cannot play
  // D006 at all, and the rejected attempt changes nothing.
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
    idleAvoidingWood);
  view = await playOccupation(ctx, OCC_1);
  assert.ok(owner(view).played_cards.includes(OCC_1), "first occupation is in play");

  view = await drive(api, view,
    v => v.legal.includes("lessons") && !v.decision && !v.harvest &&
      owner(v).supply.food >= 1,
    idleAvoidingWood);
  view = await playOccupation(ctx, OCC_2);
  assert.ok(bothOccupationsPlayed(view), "both occupations are in play (prerequisite met)");

  // Low-wood checkpoint: prerequisite met, at a real Meeting Place turn,
  // holding less wood than the maximum exchange.
  view = await drive(api, view,
    v => atMeetingPlace(v) && bothOccupationsPlayed(v),
    idleAvoidingWood);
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

  // D006-zero at the low-wood checkpoint: declining (0) exchanges nothing
  // but the card still leaves the owner and lands in the left neighbour's
  // hand instead of the owner's played area.
  await t.test("declining with 0 still passes D006 to the left neighbour", async () => {
    const loaded = await loadSaveText(ctx, lowCheckpoint);
    const before = owner(loaded);
    const afterView = await playD006ViaUi(ctx, 0);
    const after = owner(afterView);
    assert.equal(after.supply.wood, before.supply.wood, "0 exchange spends no wood");
    assert.equal(after.supply.stone, before.supply.stone, "0 exchange gains no stone");
    assert.equal(after.played_cards.includes("D006"), false,
      "D006 is not placed in front of the owner");
    assert.equal(afterView.hand.includes("D006"), false, "D006 leaves the owner's hand");
    const neighbourHand = await leftNeighborHand(ctx);
    assert.equal(neighbourHand.filter(id => id === "D006").length, 1,
      "the left neighbour (seat + 1) receives D006");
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
    });
  const highWood = owner(view).supply.wood;
  assert.ok(highWood >= 3, `high-wood checkpoint holds ${highWood} wood (>= 3)`);
  assert.ok(bothOccupationsPlayed(view), "prerequisite still met at the high-wood checkpoint");
  assert.ok(view.hand.includes("D006"), "D006 is still in the owner's hand");
  const highCheckpoint = await saveText(ctx);

  // Every exchange amount 0..3 through the owner's normal UI, each from the
  // same saved checkpoint: supplies move exactly by the chosen amount, the
  // card passes left, the normal turn resumes, and save -> load -> save
  // replays to the identical state.
  for (const option of [3, 2, 1, 0]) {
    await t.test(`exchange ${option} wood for ${option} stone`, async () => {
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
      const neighbourHand = await leftNeighborHand(ctx);
      assert.equal(neighbourHand.filter(id => id === "D006").length, 1,
        "the left neighbour (seat + 1) receives D006");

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
      const reloadedNeighbour = await leftNeighborHand(ctx);
      assert.equal(reloadedNeighbour.filter(id => id === "D006").length, 1,
        "D006 is still with the left neighbour after reload");
    });
  }

  assert.deepEqual(errors, []);
});

test("D006: legal family growth through the normal browser form preserves the optional exchange and pass-left", {
  timeout: 240000,
}, async t => {
  // Resources are earned by legally playing a setup occupation, then spent
  // on a real room. D006 itself is the unchanged registry card.
  const setup = {id: OCC_1, kind: "occupation", cost: [], points: 0, effects: [
    {OnPlayGain: {good: "wood", amount: 12}},
    {OnPlayGain: {good: "reed", amount: 4}},
    {OnPlayGain: {good: "food", amount: 25}},
  ]};
  const ctx = await start(t, {
    cardIds: ["D006", OCC_1, OCC_2],
    definitions: {
      [OCC_1]: setup,
      [OCC_2]: {id: OCC_2, kind: "occupation", cost: [], points: 0, effects: []},
    },
  });
  const {api, page, errors} = ctx;
  const rooms = v => owner(v).farm.filter(cell => cell.tile === "Room").length;
  let view = await drive(api, ctx.view, v => v.legal.includes("lessons"), idleAction);
  view = await playOccupation(ctx, OCC_1);
  view = await drive(api, view, v => v.legal.includes("lessons"), idleAction, 160);
  view = await playOccupation(ctx, OCC_2);
  assert.ok(bothOccupationsPlayed(view), "D006's two occupations are actually played");
  view = await drive(api, view, v => v.legal.includes("farm_expansion") &&
    (v.detail_hints?.farm_expansion?.room_cells ?? []).length > 0, idleAction, 160);
  const cell = view.detail_hints.farm_expansion.room_cells[0];
  const beforeBuild = owner(view);
  view = await api("/api/play", {
    space: "farm_expansion", detail: {Build: {rooms: [cell], stables: []}},
  });
  assert.equal(rooms(view), 3, "a paid third room provides legal family growth");
  assert.equal(owner(view).supply.wood, beforeBuild.supply.wood - 5);
  assert.equal(owner(view).supply.reed, beforeBuild.supply.reed - 2);
  const space = "family_growth_with_room";
  view = await drive(api, view, v => v.legal.includes(space) &&
    v.public.active_player === 0 && v.public.workers_placed[0] === 0 &&
    owner(v).supply.wood >= 3 && v.hand.includes("D006"), idleAction, 400);
  const checkpoint = await saveText(ctx);
  assert.equal(owner(view).family, 2);
  assert.equal(rooms(view), 3);

  // Missing choice and the out-of-range choice must roll back the growth
  // itself, not merely the payment; the saved state remains byte-identical.
  for (const detail of [{GrowWithMinor: {card_id: "D006"}}, {PlayMinorChoice: {card_id: "D006", option: 4}}]) {
    const rejected = await page.request.post(new URL("/api/play", BASE).href, {data: {space, detail}});
    assert.equal(rejected.ok(), false, await rejected.text());
    assert.equal(await saveText(ctx), checkpoint, "invalid D006 choice rolls back the whole growth action");
  }

  // Both affirmative exchange and decline go through the same explicit
  // minor editor, each from the same real, replayable pre-growth checkpoint.
  for (const option of [2, 0]) {
    await t.test("family growth with D006 exchange " + option, async () => {
      const restored = await loadSaveText(ctx, checkpoint);
      const before = owner(restored);
      const afterView = await playD006ViaUi(ctx, option, space);
      const after = owner(afterView);
      assert.equal(after.family, before.family + 1, "one family member grows first");
      assert.equal(rooms(afterView), 3, "growth does not add another room");
      assert.equal(after.supply.wood, before.supply.wood - option);
      assert.equal(after.supply.stone, before.supply.stone + option);
      assert.deepEqual({...after.supply, wood: before.supply.wood, stone: before.supply.stone}, before.supply);
      assert.equal(afterView.hand.includes("D006"), false);
      assert.equal(after.played_cards.includes("D006"), false);
      assert.equal((await leftNeighborHand(ctx)).filter(id => id === "D006").length, 1);
      assert.equal(afterView.decision, null);
      assert.equal(afterView.harvest, null, "first worker leaves a normal turn available");
      const saved = await saveText(ctx);
      const loaded = await loadSaveText(ctx, saved);
      assert.deepEqual(loaded.public, afterView.public);
      assert.equal(await saveText(ctx), saved, "family growth plus D006 replays exactly");
      assert.equal((await leftNeighborHand(ctx)).filter(id => id === "D006").length, 1);
    });
  }
  assert.deepEqual(errors, []);
});
