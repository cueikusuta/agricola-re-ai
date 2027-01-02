"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {BASE, driveUntil, finishHarvest, playMinor, playOccupation, saveReload, setupOccupation, start} =
  require("./support/verify-batch7.cjs");

// Real registry E043 納屋の猫 (Barn Cats), normally dealt in an isolated hand.
// The setup occupation supplies only wood for real Farm Expansion stables and
// food for ordinary harvest feeding; all checks run through live engine/Web routes.
const CARD = "E043";
const owner = v => v.public.players[0];
const quietSpaces = [
  "reed_bank", "clay_pit", "hollow", "grain_seeds", "western_quarry",
  "eastern_quarry", "copse", "grove", "forest",
];
const quiet = v => {
  const id = quietSpaces.find(s => v.legal.includes(s));
  return id ? [id, "None"] : null;
};
const ready = (v, space) => v.legal.includes(space) && v.public.workers_placed[0] === 0 &&
  v.public.active_player === 0 && !v.harvest && !v.decision;
const uiTime = {total: 0, parts: {}};
const timed = async (name, fn) => { const t0 = Date.now(); try { return await fn(); } finally { const ms = Date.now() - t0; uiTime.total += ms; uiTime.parts[name] = (uiTime.parts[name] ?? 0) + ms; } };

function markers(v, rounds) {
  const records = Object.entries(owner(v).round_space_deliveries ?? {})
    .flatMap(([round, entries]) => entries.filter(x => x.card_id === CARD)
      .map(x => ({round: Number(round), payload: x.payload})))
    .sort((a, b) => a.round - b.round);
  assert.deepEqual(records, rounds.map(round => ({round, payload: {good: {good: "food", amount: 1}}})));
  assert.equal(v.public.players.slice(1).some(p => Object.values(p.round_space_deliveries ?? {})
    .flat().some(x => x.card_id === CARD)), false, "only the owner holds E043 markers");
}

async function replay(ctx, view, expected) {
  const raw = (await ctx.api("/api/save", {})).save_text;
  const before = JSON.parse(raw);
  assert.ok(before.game.log.integrity_hash);
  const restored = await timed("saveReload", () => saveReload(ctx, loaded => {
    assert.deepEqual(loaded.public, view.public);
    markers(loaded, expected);
  }));
  const after = JSON.parse((await ctx.api("/api/save", {})).save_text);
  assert.equal(after.game.log.integrity_hash, before.game.log.integrity_hash);
  return restored;
}

async function collectRound(ctx, view, round, due) {
  const beforeFood = owner(view).supply.food;
  const startRound = view.public.round;
  let feeding = 0;
  assert.equal(round, startRound + 1);
  for (let i = 0; i < 30 && view.public.round === startRound; i++) {
    assert.equal(view.decision, null);
    if (view.harvest) {
      const preview = view.harvest.preview.players[0];
      assert.equal(preview.supply.food, beforeFood, "no unrelated food effect before harvest");
      feeding = preview.family * 2;
      assert.ok(beforeFood >= feeding, "stored food covers ordinary feeding");
      view = await finishHarvest(ctx.api, view);
    } else {
      const action = quiet(view);
      assert.ok(action, "non-food legal action");
      view = await ctx.api("/api/play", {space: action[0], detail: action[1]});
    }
  }
  assert.equal(view.public.round, round);
  assert.equal(owner(view).supply.food, beforeFood - feeding + (due ? 1 : 0),
    `round ${round} food delta net ordinary feeding`);
  return view;
}

async function runScenario(t, {stables, late = false, checkZeroPrereq = false}) {
  const setup = `E2E_SETUP_E043_${stables}${late ? "_LATE" : ""}`;
  const definitions = {[setup]: setupOccupation(setup, {wood: stables * 2, food: 30})};
  const ctx = await start(t, {players: 2, cardIds: [CARD, setup], definitions});
  let view = await driveUntil(ctx.api, ctx.view, v => ready(v, "lessons"), quiet);
  view = await timed("playOcc", () => playOccupation(ctx, setup));

  if (checkZeroPrereq) {
    view = await driveUntil(ctx.api, view, v => ready(v, "meeting_place"), quiet);
    assert.equal(owner(view).farm.filter(cell => cell.stable).length, 0);
    const snapshot = view.public;
    const denied = await ctx.page.request.post(new URL("/api/play", BASE).href, {
      data: {space: "meeting_place", detail: {PlayMinor: {card_id: CARD}}},
    });
    assert.equal(denied.ok(), false, "0 stables cannot satisfy E043 prerequisite");
    await timed("reload", () => ctx.reload());
    view = await timed("eval", () => ctx.page.evaluate(() => state));
    assert.deepEqual(view.public, snapshot, "prerequisite rejection is atomic");
  }

  // Build empty stables via the real browser farm_expansion form.
  view = await driveUntil(ctx.api, view, v =>
    ready(v, "farm_expansion") &&
    (v.detail_hints?.farm_expansion?.stable_cells ?? []).length >= stables, quiet);
  const stableCells = view.detail_hints.farm_expansion.stable_cells.slice(0, stables);
  assert.equal(stableCells.length, stables);
  const woodBeforeBuild = owner(view).supply.wood;
  await timed("reload", () => ctx.reload());
  await timed("open", () => ctx.openSpace("farm_expansion"));
  await timed("fill", () => ctx.page.locator("#rooms").fill(""));
  await timed("fill", () => ctx.page.locator("#stables").fill(stableCells.join(",")));
  const built = await timed("post", () => ctx.uiPost("/api/play", () => ctx.page.locator("#confirm").click()));
  assert.equal(built.ok, true, built.text);
  view = built.view;
  assert.equal(owner(view).supply.wood, woodBeforeBuild - stables * 2, "each built stable costs 2 wood");
  assert.equal(owner(view).farm.filter(cell => cell.stable).length, stables);

  const minRound = late ? 12 : 1;
  view = await driveUntil(ctx.api, view, v => ready(v, "meeting_place") && v.public.round >= minRound,
    v => late && (v.public.round === 11 || v.public.round === 12) && v.legal.includes("meeting_place")
      ? ["meeting_place", "None"]
      : quiet(v));
  const playRound = view.public.round;
  if (late) assert.ok(playRound >= 12 && playRound <= 14, "late play tests R14 truncation");
  else assert.ok(playRound <= 14 - (stables + 1), "early play leaves room for every marker");
  const foodBefore = owner(view).supply.food;
  const woodBefore = owner(view).supply.wood;
  const meetingFood = view.public.accumulations.meeting_place ?? 0;
  assert.ok(view.hand.includes(CARD));

  view = await timed("playMinor", () => playMinor(ctx, CARD));
  assert.equal(view.public.round, playRound);
  assert.ok(owner(view).played_cards.includes(CARD));
  assert.equal(view.hand.includes(CARD), false);
  assert.equal(owner(view).supply.wood, woodBefore, "E043 has no resource cost");
  assert.equal(owner(view).supply.food, foodBefore + meetingFood, "no immediate E043 food");

  const span = stables + 1;
  const expected = [];
  for (let offset = 1; offset <= span; offset++) {
    const r = playRound + offset;
    if (r <= 14) expected.push(r);
  }
  if (late) assert.ok(expected.length < span, "markers past round 14 are dropped");
  markers(view, expected);
  view = await replay(ctx, view, expected);

  for (let i = 0; i < expected.length; i++) {
    view = await collectRound(ctx, view, expected[i], true);
    markers(view, expected.slice(i + 1));
    if (i === 0) view = await replay(ctx, view, expected.slice(i + 1));
  }
  if (view.public.round < 14) {
    view = await collectRound(ctx, view, view.public.round + 1, false);
    markers(view, []);
  }
  await replay(ctx, view, []);
  t.diagnostic("UI_TIMING E043 " + JSON.stringify(uiTime));
  assert.deepEqual(ctx.errors, []);
}

for (const [stables, checkZeroPrereq] of [[1, true], [2, false], [3, false], [4, false]]) {
  test(`E043: ${stables} built empty stable(s) schedule ${stables + 1} food markers, receipt & canonical replay`, {
    timeout: 300000,
  }, t => runScenario(t, {stables, checkZeroPrereq}));
}

test("E043: 4 stables played late truncates food markers at round 14, canonical replay", {
  timeout: 300000,
}, t => runScenario(t, {stables: 4, late: true}));
