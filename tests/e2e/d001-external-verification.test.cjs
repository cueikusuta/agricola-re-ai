"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs");
const {test} = require("node:test");
const {driveUntil, start} = require("./support/verify-batch12.cjs");
const {finishHarvestApi, owner} = require("./support/verify-batch2.cjs");

const summaryPath = process.env.GITHUB_STEP_SUMMARY;
function diag(line) {
  if (summaryPath) {
    try {
      fs.appendFileSync(summaryPath, `D001_E2E_DIAG ${line}\n`);
    } catch {}
  }
}
diag("module_loaded");

// D001 ジグザグ鍬 (Zigzag Harrow): minor improvement, cost 1 wood, printed
// points 0, prerequisite 3 fields arranged in an L-shape (L-tromino). On play,
// optionally plows 1 empty cell completing a 4-field S/Z zigzag tetromino,
// then passes to the left neighbour's hand (canonical clockwise seat
// `(owner + 1) % players`) instead of remaining in the owner's played area.
//
// Recorded main-branch limitations (not masked here):
// - The optional zigzag choice is offered as a `farmland_plow` pending
//   decision; the owner picks one offered candidate or declines, and the
//   card passes left only when that decision resolves. Non-worker granted
//   plays keep the deterministic first-candidate default.
// - P2/P3 edge case: `apply_d001_zigzag_plow_at` does not call
//   `take_clay_from_cells` (unlike `engine::plow_at`).
// - Spec unresolved edge case (`data/bga-card-specs/D001.json`): whether 4+
//   existing fields allow subset vs isolated L-tromino/S-Z detection. Every
//   case below uses exact 3-field setups so legality is independent of that
//   unresolved question.
//
// Every case deals the real D001 registry definition with NO synthetic setup
// occupation (`definitions: {}`). All wood and fields are obtained through
// ordinary legal Web actions, and D001 plays/previews run through the browser
// UI minor-improvement form.

const HARVEST_ROUNDS = new Set([4, 7, 9, 11, 13, 14]);
const WOOD_SPACES = ["forest", "copse", "grove"];
const SAFE_IDLE_WITH_WOOD = [
  "fishing", "day_laborer", "clay_pit", "reed_bank", "grain_seeds",
  "traveling_players", "hollow", "resource_market", "western_quarry", "eastern_quarry",
];
const SAFE_IDLE_NO_WOOD = [
  "fishing", "day_laborer", "clay_pit", "reed_bank", "grain_seeds",
  "traveling_players", "hollow", "western_quarry", "eastern_quarry",
];
const NO_FIELD_FOLLOW_SPACES = [
  "clay_pit", "reed_bank", "hollow", "day_laborer", "fishing",
  "grain_seeds", "traveling_players", "western_quarry", "eastern_quarry",
];
const ZIGZAG_PATTERNS = new Set([
  "0,0|0,1|1,1|1,2", // horizontal Z
  "0,1|0,2|1,0|1,1", // horizontal S
  "0,0|1,0|1,1|2,1", // vertical S
  "0,1|1,0|1,1|2,0", // vertical Z
]);

function isFieldTile(tile) {
  return Boolean(tile && typeof tile === "object" && Object.hasOwn(tile, "Field"));
}

function fieldCells(player) {
  const out = [];
  for (let i = 0; i < player.farm.length; i += 1) {
    if (isFieldTile(player.farm[i].tile)) out.push(i);
  }
  return out;
}

function isZigzagTetromino(cells) {
  if (cells.length !== 4 || new Set(cells).size !== 4) return false;
  const coords = cells.map(i => [Math.floor(i / 5), i % 5]);
  const minR = Math.min(...coords.map(([r]) => r));
  const minC = Math.min(...coords.map(([, c]) => c));
  const key = coords
    .map(([r, c]) => [r - minR, c - minC])
    .sort((a, b) => a[0] - b[0] || a[1] - b[1])
    .map(([r, c]) => `${r},${c}`)
    .join("|");
  return ZIGZAG_PATTERNS.has(key);
}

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

function isSafeNonHarvestPlayTurn(view) {
  return (
    view.public.active_player === 0 &&
    !view.decision &&
    !view.harvest &&
    view.public.round < 14 &&
    !(HARVEST_ROUNDS.has(view.public.round) &&
      view.public.workers_placed[0] + 1 >= view.public.players[0].family) &&
    (view.legal.includes("meeting_place") || view.legal.includes("major_improvement"))
  );
}

function chooseSetupAction(cells, {needWood}) {
  return view => {
    const me = owner(view);
    const have = new Set(fieldCells(me));
    const remaining = cells.filter(cell => !have.has(cell));
    if (needWood && me.supply.wood < 1) {
      const wood = WOOD_SPACES.find(id => view.legal.includes(id));
      if (wood) return [wood, "None"];
    }
    if (remaining.length > 0 && view.legal.includes("farmland")) {
      const next = remaining[0];
      const allowed = view.detail_hints?.farmland?.plow_cells ?? [];
      if (allowed.includes(next)) return ["farmland", {Plow: {cell: next}}];
    }
    if (remaining.length > 0 && view.legal.includes("meeting_place")) {
      // Grab/keep first player so Farmland is available on turn 1 of next round.
      return ["meeting_place", "None"];
    }
    const idleList = needWood ? SAFE_IDLE_WITH_WOOD : SAFE_IDLE_NO_WOOD;
    const idleSpace = idleList.find(id => view.legal.includes(id));
    if (idleSpace) return [idleSpace, "None"];
    if (view.legal.includes("meeting_place")) return ["meeting_place", "None"];
    return null;
  };
}

function setupDone(cells, {needWood}) {
  return view => {
    const me = owner(view);
    const have = fieldCells(me);
    const layoutReady = have.length === cells.length && cells.every(cell => have.includes(cell));
    const woodReady = needWood ? me.supply.wood >= 1 : me.supply.wood === 0;
    return layoutReady && woodReady && isSafeNonHarvestPlayTurn(view);
  };
}

function minorPlaySpace(view) {
  if (view.legal.includes("meeting_place")) return "meeting_place";
  if (view.legal.includes("major_improvement")) return "major_improvement";
  throw new Error("D001 needs a legal minor-improvement play space");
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
    name: "d001-verification-save.json",
    mimeType: "application/json",
    buffer: Buffer.from(text),
  });
  const response = await waiting;
  assert.equal(response.ok(), true, await response.text());
  await ctx.page.waitForFunction(() => typeof state !== "undefined" && !busy);
  return response.json();
}

async function openMinorAndPreviewD001(ctx, space) {
  await ctx.reload();
  await ctx.openSpace(space);
  if (space === "major_improvement") {
    await ctx.page.locator("#buyKind").selectOption("minor");
  }
  await ctx.page.locator("#minor").selectOption("D001");
  const previewWaiting = ctx.page.waitForResponse(response =>
    new URL(response.url()).pathname === "/api/preview" && response.request().method() === "POST");
  await ctx.page.locator("#actionPreview").click();
  const previewResponse = await previewWaiting;
  assert.equal(previewResponse.ok(), true, await previewResponse.text());
  return previewResponse.json();
}

async function playD001Ui(ctx, view) {
  const space = minorPlaySpace(view);
  assert.equal(
    (view.detail_hints?.[space]?.minors ?? []).includes("D001"), true,
    "detail_hints lists D001 when prerequisite and wood cost are met",
  );
  const preview = await openMinorAndPreviewD001(ctx, space);
  assert.deepEqual(preview, {legal: true}, "UI preview accepts the legal D001 play");
  await ctx.page.waitForFunction(() =>
    document.querySelector("#actionPreviewStatus")?.textContent.includes("実行できます"));
  const before = await saveText(ctx);
  const played = await ctx.uiPost("/api/play", () => ctx.page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  await ctx.page.waitForFunction(() => !busy);
  // With a payable completion the play pauses on the owner's farmland_plow
  // decision and the save is blocked until it resolves; with none offered
  // the play completes (and passes left) immediately.
  if (!played.view.decision) {
    assert.notEqual(await saveText(ctx), before, "committing D001 changed the game state");
  }
  return {space, view: played.view, beforeSave: before};
}

async function answerD001Decision(ctx, decision, cell) {
  const {page} = ctx;
  await page.waitForFunction(
    expectedId => typeof state !== "undefined" && state?.decision?.decision_id === expectedId && !busy,
    decision.decision_id,
  );
  if (cell === null) {
    const decline = page.locator("#actions button", {hasText: "辞退する"});
    await decline.waitFor({state: "visible"});
    return ctx.uiPost("/api/decision", () => decline.click());
  }
  const button = page.locator("#actions").getByRole("button", {
    name: `マス${cell}に畑`,
    exact: true,
  });
  await button.waitFor({state: "visible"});
  return ctx.uiPost("/api/decision", () => button.click());
}

async function assertD001Rejected(ctx, view, label) {
  const space = minorPlaySpace(view);
  assert.equal(
    (view.detail_hints?.[space]?.minors ?? []).includes("D001"), false,
    `${label}: detail_hints excludes illegal D001`,
  );
  const beforeSave = await saveText(ctx);
  const preview = await openMinorAndPreviewD001(ctx, space);
  assert.deepEqual(preview, {legal: false}, `${label}: UI preview rejects illegal D001`);
  await ctx.page.waitForFunction(() =>
    document.querySelector("#actionPreviewStatus")?.textContent.includes("実行できません"));
  await ctx.page.locator("#cancel").click();
  await ctx.page.locator("#editor").waitFor({state: "hidden"});
  assert.equal(await saveText(ctx), beforeSave, `${label}: preview + cancel leaves save unchanged`);

  const response = await ctx.page.request.post(new URL("/api/play", ctx.page.url()).href, {
    data: {space, detail: {PlayMinor: {card_id: "D001"}}},
  });
  assert.equal(response.ok(), false, `${label}: direct /api/play rejects illegal D001`);
  assert.equal(await saveText(ctx), beforeSave, `${label}: rejected play leaves save byte-identical`);
  const after = await stateView(ctx.page);
  assert.ok(after.hand.includes("D001"), `${label}: D001 remains in owner's hand`);
  assert.equal(
    owner(after).played_cards.includes("D001"), false,
    `${label}: D001 is not placed in played_cards`,
  );
  assert.deepEqual(
    fieldCells(owner(after)), fieldCells(owner(view)),
    `${label}: rejected play leaves farm fields unchanged`,
  );
  assert.equal(
    owner(after).supply.wood, owner(view).supply.wood,
    `${label}: rejected play does not charge wood`,
  );
}

function d001PlayEvents(save) {
  return save.game.log.events.filter(event =>
    event.kind === "work" &&
    event.payload?.Work?.action?.detail?.PlayMinor?.card_id === "D001");
}

async function assertSaveLoadReplay(ctx, expectedView) {
  const text = await saveText(ctx);
  const savedView = await stateView(ctx.page);
  assert.deepEqual(committed(savedView), committed(expectedView), "state matches post-play view");
  const loaded = await loadUi(ctx, text);
  assert.deepEqual(committed(loaded), committed(savedView), "replayed view matches saved view");
  assert.equal(await saveText(ctx), text, "save/reload/replay is byte-identical");
  return JSON.parse(text);
}

async function runPositiveCase(t, {players, plowOrder, expectedCandidates}) {
  const ctx = await start(t, {players, cardIds: ["D001"], definitions: {}});
  const {api, errors, page} = ctx;

  // Verify the 2-field negative boundary along the way in the horizontal-Z case.
  let view = ctx.view;
  if (plowOrder.length === 3 && plowOrder[0] === 1 && plowOrder[1] === 2 && plowOrder[2] === 7) {
    view = await driveUntil(
      api, view, setupDone([1, 2], {needWood: true}), chooseSetupAction([1, 2], {needWood: true}), 200,
    );
    await assertD001Rejected(ctx, view, "2 fields only");
    view = await stateView(page);
  }

  view = await driveUntil(
    api, view, setupDone(plowOrder, {needWood: true}), chooseSetupAction(plowOrder, {needWood: true}), 200,
  );
  assert.ok(view.hand.includes("D001"), "D001 is in seat 0 hand before play");
  const before = owner(view);
  const beforeFields = fieldCells(before);
  assert.equal(beforeFields.length, 3, "setup built exact 3-field L-shape");
  assert.equal(before.farm[0].tile, "Room", "starting room 0 preserved");
  assert.equal(before.farm[5].tile, "Room", "starting room 5 preserved");

  const {space, view: playedView, beforeSave} = await playD001Ui(ctx, view);
  assert.ok(space === "meeting_place" || space === "major_improvement");
  assert.equal(playedView.harvest, null, "avoided harvest boundary so save/replay runs immediately");
  let after = playedView;
  if (expectedCandidates.length > 0) {
    // The owner is offered exactly the legal zigzag completions. Pick the
    // last one so the two-candidate case proves the choice is the owner's,
    // not the historical lowest-index auto-plow. An unoffered cell is
    // rejected without consuming the offer.
    assert.equal(after.decision?.type, "farmland_plow", "D001 presents the owner's zigzag choice");
    assert.equal(after.decision?.source_card, "D001");
    assert.deepEqual(after.decision?.valid_sites, expectedCandidates);
    assert.equal(after.decision?.amount, 1);
    const invalid = await page.request.post(new URL("/api/decision", page.url()).href, {
      data: {decision_id: after.decision.decision_id, cell: 0},
    });
    assert.equal(invalid.ok(), false, "an unoffered zigzag cell is rejected");
    const stillPending = await stateView(page);
    assert.equal(
      stillPending.decision?.decision_id, after.decision.decision_id,
      "the rejected cell leaves the D001 offer open",
    );
    const chosen = expectedCandidates[expectedCandidates.length - 1];
    const resolved = await answerD001Decision(ctx, after.decision, chosen);
    assert.equal(resolved.ok, true, resolved.text);
    after = resolved.view;
    assert.notEqual(await saveText(ctx), beforeSave, "resolving D001 changed the game state");
  }
  assert.equal(after.decision, null, "D001 decision is fully resolved");
  const meAfter = owner(after);
  const afterFields = fieldCells(meAfter);
  const added = afterFields.filter(cell => !beforeFields.includes(cell));

  assert.equal(meAfter.supply.wood, before.supply.wood - 1, "wood 1 is paid");
  assert.equal(meAfter.card_points, before.card_points, "printed points are 0");
  assert.equal(after.hand.includes("D001"), false, "D001 leaves seat 0 hand");
  assert.equal(meAfter.played_cards.includes("D001"), false, "D001 does not stay in played area");
  assert.equal(meAfter.farm[0].tile, "Room", "starting room 0 unchanged");
  assert.equal(meAfter.farm[5].tile, "Room", "starting room 5 unchanged");

  if (expectedCandidates.length === 0) {
    assert.deepEqual(added, [], "no field plowed when no valid zigzag completion exists");
    assert.equal(afterFields.length, 3, "field count stays 3");
  } else {
    assert.equal(added.length, 1, "exactly 1 field plowed to complete a zigzag");
    assert.ok(
      expectedCandidates.includes(added[0]),
      `plowed cell ${added[0]} must be in legal zigzag candidates ${JSON.stringify(expectedCandidates)}`,
    );
    assert.equal(
      isZigzagTetromino(afterFields), true,
      `resulting 4 fields ${JSON.stringify(afterFields)} form a valid S/Z tetromino`,
    );
  }

  // Former owner cannot replay D001 after it has passed left.
  const saveBeforeReplay = await saveText(ctx);
  const replay = await page.request.post(new URL("/api/play", page.url()).href, {
    data: {space: "meeting_place", detail: {PlayMinor: {card_id: "D001"}}},
  });
  assert.equal(replay.ok(), false, "former owner cannot replay D001");
  assert.equal(await saveText(ctx), saveBeforeReplay, "rejected replay leaves save unchanged");

  // Save -> browser load -> event-log replay must be byte-identical.
  const save = await assertSaveLoadReplay(ctx, after);
  const ourPlays = d001PlayEvents(save).filter(event => event.player === 0);
  assert.equal(ourPlays.length, 1, "seat 0 played D001 exactly once");
  const aiReplays = d001PlayEvents(save).filter(event => event.player !== 0).length;
  assert.equal(aiReplays, 0, "receiving neighbour does not replay D001 during setup rounds");
  assert.equal(save.game.cards.hands[0].includes("D001"), false, "D001 absent from seat 0 hand");
  assert.equal(save.game.cards.hands[1].includes("D001"), true, "D001 passes to left neighbour (seat 1)");
  if (players >= 3) {
    assert.equal(save.game.cards.hands[2].includes("D001"), false, "D001 does not pass right (seat 2)");
  }
  assert.equal(
    save.game.public.players.some(p => p.played_cards.includes("D001")), false,
    "D001 never remains in any played area",
  );

  // Follow-up non-field action causes no second plow or duplicate D001 transfer.
  let nextView = await stateView(page);
  if (nextView.harvest) nextView = await finishHarvestApi(api, nextView);
  const followSpace = nextView.public.active_player === 0 &&
    !nextView.decision &&
    nextView.public.workers_placed[0] < nextView.public.players[0].family
    ? NO_FIELD_FOLLOW_SPACES.find(id => nextView.legal.includes(id))
    : null;
  if (followSpace) {
    const follow = await api("/api/play", {space: followSpace, detail: "None"});
    assert.deepEqual(
      fieldCells(owner(follow)), afterFields,
      "no second zigzag plow on subsequent ordinary action",
    );
    assert.equal(follow.hand.includes("D001"), false, "D001 does not return to seat 0");
  }

  assert.deepEqual(errors, []);
}

const POSITIVE_CASES = [
  {
    name: "3p horizontal Z unique completion [1,2,7] -> 8 (plus 2-field rejection)",
    players: 3,
    plowOrder: [1, 2, 7],
    expectedCandidates: [8],
  },
  {
    name: "3p horizontal S unique completion [2,3,7] -> 6",
    players: 3,
    plowOrder: [2, 3, 7],
    expectedCandidates: [6],
  },
  {
    name: "3p vertical S unique completion [1,6,7] -> 12",
    players: 3,
    plowOrder: [1, 6, 7],
    expectedCandidates: [12],
  },
  {
    name: "2p vertical Z unique completion [4,9,8] -> 13",
    players: 2,
    plowOrder: [4, 9, 8],
    expectedCandidates: [13],
  },
  {
    name: "3p room-blocked L-shape [1,2,6] -> 0 completions, still legal and passes left",
    players: 3,
    plowOrder: [1, 2, 6],
    expectedCandidates: [],
  },
  {
    name: "3p two-candidate L-shape [2,7,8] -> one of [1,13] completes S/Z",
    players: 3,
    plowOrder: [2, 7, 8],
    expectedCandidates: [1, 13],
  },
];

for (const entry of POSITIVE_CASES) {
  test(`D001 positive: ${entry.name}`, {timeout: 180000}, async t => {
    diag(`POS_start ${entry.name}`);
    try {
      await runPositiveCase(t, entry);
      diag(`POS_pass ${entry.name}`);
    } catch (error) {
      diag(`POS_FAIL ${entry.name} ${String(error).replace(/\s+/g, " ").slice(0, 1200)}`);
      throw error;
    }
  });
}

test("D001 negative: 0 fields and horizontal straight 3 fields [1,2,3] rejected", {
  timeout: 180000,
}, async t => {
  diag("NEG_straight_h_start");
  const ctx = await start(t, {players: 3, cardIds: ["D001"], definitions: {}});
  const {api, errors} = ctx;
  let view = await driveUntil(
    api, ctx.view, setupDone([], {needWood: true}), chooseSetupAction([], {needWood: true}), 200,
  );
  await assertD001Rejected(ctx, view, "0 fields with wood");

  view = await driveUntil(
    api, await stateView(ctx.page),
    setupDone([1, 2, 3], {needWood: true}),
    chooseSetupAction([1, 2, 3], {needWood: true}),
    200,
  );
  await assertD001Rejected(ctx, view, "horizontal straight 3 fields [1,2,3]");
  assert.deepEqual(errors, []);
  diag("NEG_straight_h_pass");
});

test("D001 negative: vertical straight 3 fields [2,7,12] rejected", {
  timeout: 180000,
}, async t => {
  diag("NEG_straight_v_start");
  const ctx = await start(t, {players: 2, cardIds: ["D001"], definitions: {}});
  const {api, errors} = ctx;
  const view = await driveUntil(
    api, ctx.view,
    setupDone([2, 7, 12], {needWood: true}),
    chooseSetupAction([2, 7, 12], {needWood: true}),
    200,
  );
  await assertD001Rejected(ctx, view, "vertical straight 3 fields [2,7,12]");
  assert.deepEqual(errors, []);
  diag("NEG_straight_v_pass");
});

test("D001 negative: L-shape [1,2,7] with 0 wood rejected", {
  timeout: 180000,
}, async t => {
  diag("NEG_no_wood_start");
  const ctx = await start(t, {players: 2, cardIds: ["D001"], definitions: {}});
  const {api, errors} = ctx;
  const view = await driveUntil(
    api, ctx.view,
    setupDone([1, 2, 7], {needWood: false}),
    chooseSetupAction([1, 2, 7], {needWood: false}),
    200,
  );
  await assertD001Rejected(ctx, view, "L-shape [1,2,7] without wood");
  assert.deepEqual(errors, []);
  diag("NEG_no_wood_pass");
});

test("D001 optional decision: owner can decline the zigzag plow", {
  timeout: 180000,
}, async t => {
  diag("DECLINE_start");
  // 3 players so the left-pass recipient (seat 1) is distinguishable from
  // the right neighbour (seat 2).
  const ctx = await start(t, {players: 3, cardIds: ["D001"], definitions: {}});
  const {api, errors, page} = ctx;
  let view = await driveUntil(
    api, ctx.view, setupDone([1, 2, 7], {needWood: true}),
    chooseSetupAction([1, 2, 7], {needWood: true}), 200,
  );
  const before = owner(view);
  assert.deepEqual(fieldCells(before), [1, 2, 7]);

  const {view: playedView} = await playD001Ui(ctx, view);
  assert.equal(playedView.decision?.type, "farmland_plow");
  assert.equal(playedView.decision?.source_card, "D001");
  assert.deepEqual(playedView.decision?.valid_sites, [8]);

  // An unoffered cell is rejected and the offer stays open.
  const invalid = await page.request.post(new URL("/api/decision", page.url()).href, {
    data: {decision_id: playedView.decision.decision_id, cell: 0},
  });
  assert.equal(invalid.ok(), false, "an unoffered zigzag cell is rejected");
  assert.equal(
    (await stateView(page)).decision?.decision_id,
    playedView.decision.decision_id,
    "the rejected cell leaves the D001 offer open",
  );

  const resolved = await answerD001Decision(ctx, playedView.decision, null);
  assert.equal(resolved.ok, true, resolved.text);
  const after = resolved.view;
  assert.equal(after.decision, null);
  const meAfter = owner(after);
  assert.deepEqual(fieldCells(meAfter), [1, 2, 7], "declining plows no field");
  assert.equal(meAfter.supply.wood, before.supply.wood - 1, "only the printed wood cost is paid");
  assert.equal(after.hand.includes("D001"), false, "D001 leaves seat 0 hand");
  assert.equal(meAfter.played_cards.includes("D001"), false, "D001 does not stay in played area");

  const save = await assertSaveLoadReplay(ctx, after);
  assert.equal(save.game.cards.hands[1].includes("D001"), true, "declined D001 still passes left");
  assert.equal(save.game.cards.hands[2].includes("D001"), false, "D001 does not pass right");
  assert.equal(
    save.game.public.players.some(p => p.played_cards.includes("D001")), false,
    "D001 never remains in any played area",
  );
  assert.deepEqual(errors, []);
  diag("DECLINE_pass");
});
