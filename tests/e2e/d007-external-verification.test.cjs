"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs");
const {test} = require("node:test");
const {
  driveUntil, idle, playOccupation, setupOccupation, start,
} = require("./support/verify-batch12.cjs");

const summaryPath = process.env.GITHUB_STEP_SUMMARY;
function diag(line) {
  if (summaryPath) {
    try {
      fs.appendFileSync(summaryPath, `D007_E2E_DIAG ${line}\n`);
    } catch {}
  }
}
diag("module_loaded");

// D007 三つ又の矛 (Trident): cost 1 wood, printed points 0. Playing it in round
// 3/6/9/12 grants 3/4/5/6 food immediately; afterwards the card passes to the
// left neighbour's hand (canonical clockwise seat `(owner + 1) % players`)
// instead of staying in the owner's played area.
//
// Every case starts from a legal seeded Web deal: the real D007 definition
// from the registry plus a legal setup occupation that grants the wood/food
// baseline. All rounds are reached through ordinary legal Web actions (no
// direct resource/hand injection), and the payoff is triggered through the
// browser UI's minor-improvement play form.

const SETUP_ID = "E2E_SETUP_D007";
const SETUP = setupOccupation(SETUP_ID, {wood: 10, food: 30});
const NO_FOOD_SPACES = ["clay_pit", "reed_bank", "hollow", "resource_market", "copse", "grove", "forest"];

function committed(view) {
  return {
    round: view.public.round,
    board: view.public,
    hand: view.hand,
    decision: view.decision,
    harvest: view.harvest,
    last_actions: view.last_actions,
  };
}

async function stateView(page) {
  const response = await page.request.get(new URL("/api/state", page.url()).href);
  assert.equal(response.ok(), true, await response.text());
  return response.json();
}

async function saveText(ctx) {
  const saved = await ctx.api("/api/save", {});
  assert.equal(typeof saved.save_text, "string");
  return saved.save_text;
}

async function loadUi(ctx, text) {
  const waiting = ctx.page.waitForResponse(response =>
    new URL(response.url()).pathname === "/api/load" && response.request().method() === "POST");
  await ctx.page.locator("#loadGame").setInputFiles({
    name: "d007-verification-save.json",
    mimeType: "application/json",
    buffer: Buffer.from(text),
  });
  const response = await waiting;
  assert.equal(response.ok(), true, await response.text());
  await ctx.page.waitForFunction(() => typeof state !== "undefined" && !busy);
  return response.json();
}

async function playD007Ui(ctx, view) {
  const space = view.legal.includes("meeting_place")
    ? "meeting_place"
    : "major_improvement";
  assert.ok(
    space === "meeting_place" || view.legal.includes("major_improvement"),
    "D007 needs a legal minor-improvement play space",
  );
  await ctx.reload();
  await ctx.openSpace(space);
  if (space === "major_improvement") {
    await ctx.page.locator("#buyKind").selectOption("minor");
  }
  await ctx.page.locator("#minor").selectOption("D007");
  const previewWaiting = ctx.page.waitForResponse(response =>
    new URL(response.url()).pathname === "/api/preview" && response.request().method() === "POST");
  await ctx.page.locator("#actionPreview").click();
  const previewResponse = await previewWaiting;
  assert.equal(previewResponse.ok(), true, await previewResponse.text());
  assert.deepEqual(await previewResponse.json(), {legal: true},
    "UI preview accepts the legal D007 play");
  const before = await saveText(ctx);
  const played = await ctx.uiPost("/api/play", () => ctx.page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  await ctx.page.waitForFunction(() => !busy);
  assert.notEqual(await saveText(ctx), before, "committing changed the game state");
  return {space, view: played.view};
}

function d007PlayEvents(save) {
  return save.game.log.events.filter(event =>
    event.kind === "work" &&
    event.payload?.Work?.action?.detail?.PlayMinor?.card_id === "D007");
}

async function runCase(t, {round, food, players, strictLeft}) {
  const ctx = await start(t, {
    players,
    cardIds: ["D007", SETUP_ID],
    definitions: {[SETUP_ID]: SETUP},
  });
  const {api, errors, page} = ctx;
  await playOccupation(ctx, SETUP_ID);
  const view = await driveUntil(api, ctx.view, v =>
    v.public.round === round &&
    v.public.active_player === 0 &&
    v.public.workers_placed[0] === 0 &&
    !v.decision && !v.harvest &&
    (v.legal.includes("meeting_place") || v.legal.includes("major_improvement")),
  idle, 800);

  assert.equal(view.public.round, round, "reached the requested round legally");
  assert.ok(view.hand.includes("D007"), "D007 is in the human hand before the play");
  const before = view.public.players[0];

  const {space, view: after} = await playD007Ui(ctx, view);
  assert.ok(space === "meeting_place" || space === "major_improvement");
  const owner = after.public.players[0];
  assert.equal(
    owner.supply.food, before.supply.food + food,
    `round ${round} must grant exactly ${food} food once`,
  );
  assert.equal(owner.supply.wood, before.supply.wood - 1, "wood 1 is paid");
  assert.equal(owner.card_points, before.card_points, "printed points are 0");
  assert.equal(after.decision, null, "D007 is an automatic effect with no choice");
  assert.equal(after.hand.includes("D007"), false, "D007 leaves the owner's hand");
  assert.equal(owner.played_cards.includes("D007"), false, "D007 is not left in played area");

  // Invalid input: once the card has passed left, replaying it from the same
  // hand must be rejected without mutating the saved state.
  const saveBeforeReject = await saveText(ctx);
  const replay = await page.request.post(new URL("/api/play", page.url()).href, {
    data: {space: "meeting_place", detail: {PlayMinor: {card_id: "D007"}}},
  });
  assert.equal(replay.ok(), false, "D007 cannot be played again by the former owner");
  assert.equal(await saveText(ctx), saveBeforeReject, "the rejected play leaves state unchanged");

  const save = JSON.parse(await saveText(ctx));
  const ourPlays = d007PlayEvents(save).filter(event => event.player === 0);
  assert.equal(ourPlays.length, 1, "player 0 played D007 exactly once");
  const aiReplays = d007PlayEvents(save).filter(event => event.player !== 0).length;
  if (strictLeft) {
    assert.equal(aiReplays, 0, "the receiving neighbour does not replay D007 in this round");
  }
  const leftHand = save.game.cards.hands[1] || [];
  const rightHand = save.game.cards.hands[players - 1] || [];
  if (aiReplays === 0) {
    assert.equal(leftHand.includes("D007"), true, "D007 reaches the left neighbour's hand");
    if (players >= 3) {
      assert.equal(rightHand.includes("D007"), false, "D007 does not go right");
    }
  } else {
    assert.equal(
      save.game.cards.hands[0].includes("D007"), false,
      "D007 stays away from the former owner's hand",
    );
    assert.ok(
      save.game.cards.hands.some((hand, seat) => seat > 0 && hand.includes("D007")),
      "D007 is held by a neighbour",
    );
  }
  assert.equal(
    save.game.public.players.some(p => p.played_cards.includes("D007")), false,
    "D007 never remains in a played area",
  );

  // Save -> browser load -> event-log replay produces identical state.
  const text = await saveText(ctx);
  const savedView = await stateView(page);
  const loaded = await loadUi(ctx, text);
  assert.deepEqual(committed(loaded), committed(savedView), "replayed view matches the saved view");
  assert.equal(await saveText(ctx), text, "save/reload/replay is byte-identical");
  // The follow-up can enter harvest (R4/R9), where saving is disabled.
  // No repeat trigger from a subsequent ordinary non-food action (only when a
  // worker remains, so the round-13 harvest cannot change food in between).
  const nextView = await stateView(page);
  const followSpace = round < 13 &&
    nextView.public.workers_placed[0] < nextView.public.players[0].family
    ? NO_FOOD_SPACES.find(id => nextView.legal.includes(id))
    : null;
  if (followSpace) {
    const follow = await api("/api/play", {space: followSpace, detail: "None"});
    assert.equal(follow.public.players[0].supply.food, owner.supply.food,
      "no second food grant after D007");
  }

  assert.deepEqual(errors, []);
}

const CASES = [
  {round: 3, food: 3, players: 3, strictLeft: true},
  {round: 6, food: 4, players: 3, strictLeft: true},
  {round: 9, food: 5, players: 3, strictLeft: false},
  {round: 12, food: 6, players: 3, strictLeft: false},
  {round: 2, food: 0, players: 2, strictLeft: true},
  {round: 4, food: 0, players: 2, strictLeft: true},
  {round: 13, food: 0, players: 2, strictLeft: true},
];

for (const entry of CASES) {
  test(`D007: round ${entry.round} (${entry.players}p) grants ${entry.food} food and passes left`, {
    timeout: 180000,
  }, async t => {
    diag(`R${entry.round}_start`);
    try {
      await runCase(t, entry);
      diag(`R${entry.round}_pass`);
    } catch (error) {
      diag(`R${entry.round}_FAIL ${String(error).replace(/\s+/g, " ").slice(0, 1200)}`);
      throw error;
    }
  });
}
