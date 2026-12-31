"use strict";
// D046 Pellet Press: the decline path and the reed-zero refusal, which the
// existing d046-pellet-press.test.cjs does not cover. Both use the normal Web
// game path (dealt hand, minor played through the UI, ordinary worker
// placements, harvest via the API) and compare the owner's and the other
// seat's state against the printed text: pay 1 reed once per round to
// schedule 1 food on each of the next four round spaces, and receive it at the
// start of those rounds.
const assert = require("node:assert/strict");
const {test} = require("node:test");
const {connectBrowser} = require("./support/browser.cjs");
const {BASE, advanceUntil, apiFor, dealWithCards, finishHarvestApi, idleAction,
  owner, playMinorWithUi, playOccupationWithUi, reload, setupOccupation, state, uiPost}
  = require("./support/card-batch1.cjs");

const id = "D046", url = r => new URL(r, BASE).href;
const actor = v => (v.harvest?.preview ?? v.public).players[0];
const offers = v => v.free_action_hints?.future_round_placements ?? [];
const option = v => offers(v).findIndex(a => a.CardAnytime?.card_id === id);
const deliveries = p => Object.entries(p.round_space_deliveries ?? {}).flatMap(([round, entries]) =>
  entries.filter(x => x.card_id === id).flatMap(x => {
    assert.equal(x.payload.good.good, "food");
    return Array(x.payload.good.amount).fill(Number(round));
  })).sort((a, b) => a - b);
const quiet = v => idleAction(v, ["day_laborer", "fishing", "meeting_place", "traveling_players", "reed_bank"]);

// Plays one occupation per seat so the owner (seat 0) starts with the reed and
// food the test needs, then reaches the first round that has a free meeting
// place for the minor. Shared by both cases.
async function setup(t, page, api, reedStart) {
  const a = "E2E_SETUP_D046_A", b = "E2E_SETUP_D046_B";
  let view = (await dealWithCards(api, {players: 2, cardIds: [id, a, b], overrides: {
    [a]: setupOccupation(a, {clay: 2, reed: reedStart, food: 30}),
    [b]: setupOccupation(b, {})}})).view;
  const reach = async space => {
    view = await advanceUntil(api, view, v => !v.harvest && !v.decision && v.legal.includes(space), quiet);
  };
  for (const c of [a, b]) {
    await reach("lessons");
    await reload(page);
    view = (await playOccupationWithUi(page, c)).view;
    view = await finishHarvestApi(api, view);
  }
  await reach("meeting_place");
  await reload(page);
  view = (await playMinorWithUi(page, id)).view;
  assert.ok(actor(view).played_cards.includes(id));
  view = await finishHarvestApi(api, view);
  assert.deepEqual(deliveries(owner(view)), []);
  return view;
}

// Ends the current round with ordinary placements and harvest, without
// touching the card, and returns the view at the start of the next round.
async function endRound(api, view) {
  const round = view.public.round;
  for (let i = 0; i < 30 && view.public.round === round; i++) {
    if (view.harvest) view = await finishHarvestApi(api, view);
    else {
      const a = quiet(view);
      assert.ok(a, "no legal idle placement");
      view = await api("/api/play", {space: a[0], detail: a[1]});
    }
  }
  assert.equal(view.public.round, round + 1);
  return view;
}

test("D046 decline: skipping the optional payment leaves reed, food and the reservation schedule unchanged", {
  timeout: 360000,
}, async t => {
  const browser = await connectBrowser();
  t.after(() => browser.close());
  const page = await browser.newPage({locale: "ja-JP", viewport: {width: 1280, height: 850}});
  const errors = [];
  page.on("pageerror", e => errors.push(e.message));
  await page.goto(BASE);
  await page.waitForFunction(() => !!state && !busy);
  const api = apiFor(page);
  let view = await setup(t, page, api, 4);

  // The offer is shown in the first round where the owner has reed and the
  // card's window is open; the owner declines by simply not using it.
  view = await advanceUntil(api, view, v => !v.harvest && !v.decision && option(v) >= 0, quiet);
  assert.ok(view.public.round <= 9);
  const declinedRound = view.public.round;
  const reedBefore = owner(view).supply.reed;
  view = await endRound(api, view);
  assert.equal(view.public.round, declinedRound + 1);
  // Declining spends nothing and creates no reservation, for the owner or any other seat.
  assert.equal(owner(view).supply.reed, reedBefore);
  assert.deepEqual(deliveries(owner(view)), []);
  assert.equal(view.public.players.slice(1).some(p => deliveries(p).length), false);
  // The unused use is not consumed: the offer is still available next round.
  assert.ok(option(view) >= 0, "offer must remain after a declined round");
  assert.deepEqual(errors, []);
});

test("D046 reed zero: after the last reed is paid the card offers nothing and a direct payment is refused", {
  timeout: 360000,
}, async t => {
  const browser = await connectBrowser();
  t.after(() => browser.close());
  const page = await browser.newPage({locale: "ja-JP", viewport: {width: 1280, height: 850}});
  const errors = [];
  page.on("pageerror", e => errors.push(e.message));
  await page.goto(BASE);
  await page.waitForFunction(() => !!state && !busy);
  const api = apiFor(page);
  let view = await setup(t, page, api, 1);

  view = await advanceUntil(api, view, v => !v.harvest && !v.decision && option(v) >= 0, quiet);
  const action = offers(view)[option(view)];
  const payRound = view.public.round;
  await reload(page);
  await page.locator("#free").click();
  await page.locator("#freeKind").selectOption("future-round:" + option(view));
  const result = await uiPost(page, "/api/free", () => page.locator("#confirm").click());
  assert.deepEqual(result.payload.action, action);
  view = result.view;
  assert.equal(owner(view).supply.reed, 0);
  const scheduled = [];
  for (let j = 1; j <= 4 && payRound + j <= 14; j++) scheduled.push(payRound + j);
  assert.deepEqual(deliveries(owner(view)), scheduled.filter(r => r > view.public.round));

  // Reed is zero: no offer in this round, and a forged direct request is refused.
  assert.equal(option(view), -1);
  const refused = await page.request.post(url("/api/free"), {data: {action}});
  assert.ok(!refused.ok(), "payment with zero reed must be refused");
  assert.equal(owner(view).supply.reed, 0);

  // Next round: still zero reed, so still no offer, and the schedule is unchanged.
  view = await advanceUntil(api, view, v => !v.harvest && !v.decision && v.public.round > payRound, quiet);
  assert.equal(owner(view).supply.reed, 0);
  assert.equal(option(view), -1);
  assert.deepEqual(deliveries(owner(view)), scheduled.filter(r => r > view.public.round));
  assert.deepEqual(errors, []);
});
