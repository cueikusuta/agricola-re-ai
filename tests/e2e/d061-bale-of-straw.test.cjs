"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {BASE, driveUntil, finishHarvest, setupOccupation, start} =
  require("./support/verify-batch7.cjs");

const CARD = "D061";
const setup = "E2E_SETUP_D061";
const owner = v => v.public.players[0];
const quiet = v => {
  const space = ["reed_bank", "clay_pit", "forest", "grain_seeds", "western_quarry", "eastern_quarry"]
    .find(id => v.legal.includes(id));
  return space ? [space, "None"] : null;
};
const ready = (v, space) => v.public.active_player === 0 && v.public.workers_placed[0] === 0 &&
  v.legal.includes(space) && !v.decision && !v.harvest;
const fieldCrop = (p, cell) => p.farm[cell].tile.Field?.crop;
const countGrain = p => p.farm.filter(c => c.tile.Field?.crop === "grain" && c.tile.Field.remaining > 0).length;
const uiTime = {total: 0, parts: {}};
const timed = async (name, fn) => { const t0 = Date.now(); try { return await fn(); } finally { const ms = Date.now() - t0; uiTime.total += ms; uiTime.parts[name] = (uiTime.parts[name] ?? 0) + ms; } };

async function show(page, view) {
  await page.evaluate(next => {
    const editor = document.querySelector("#editor");
    if (editor && editor.open) editor.close();
    state = next;
    busy = false;
    selectedSpace = null;
    mode = null;
    actionPage = 0;
    render();
  }, view);
}

async function uiPlay(page, view, space, fields = {}, readSelector = null) {
  const waiting = page.waitForResponse(r =>
    new URL(r.url()).pathname === "/api/play" && r.request().method() === "POST");
  const read = await page.waitForFunction(([view, space, fields, readSelector]) => {
    const editor = document.querySelector("#editor");
    if (editor && editor.open) editor.close();
    state = view;
    busy = false;
    selectedSpace = null;
    mode = null;
    actionPage = 0;
    render();
    if (!document.querySelector("#editor")?.open) {
      const tile = document.querySelector(`#actions button[data-space="${space}"]`);
      if (!tile) {
        const next = [...document.querySelectorAll("#actionNav button")]
          .find(button => button.textContent.trim() === "次へ");
        if (!next || next.disabled) throw new Error(`${space} is not offered`);
        next.click();
        return false;
      }
      if (tile.disabled) return false;
      tile.scrollIntoView({block: "center", inline: "center"});
      tile.click();
      return false;
    }
    for (const [selector, value] of Object.entries(fields)) {
      const control = document.querySelector(selector);
      if (!control || control.disabled) return false;
      control.value = value;
      control.dispatchEvent(new Event("input", {bubbles: true}));
      control.dispatchEvent(new Event("change", {bubbles: true}));
    }
    const text = readSelector ? document.querySelector(readSelector)?.textContent ?? null : null;
    const confirm = document.querySelector("#confirm");
    if (!confirm || confirm.disabled) return false;
    confirm.click();
    return {text};
  }, [view, space, fields, readSelector]);
  const response = await waiting;
  const text = await response.text();
  assert.ok(response.ok(), `${space}: ${text.slice(0, 500)}`);
  const played = JSON.parse(text);
  await page.waitForFunction(() => !busy);
  return {view: played, read: read.text};
}

async function confirmHarvest(page, view) {
  const waiting = page.waitForResponse(r =>
    r.request().method() === "POST" && new URL(r.url()).pathname === "/api/harvest");
  await page.waitForFunction(next => {
    const editor = document.querySelector("#editor");
    if (editor && editor.open) editor.close();
    state = next;
    busy = false;
    selectedSpace = null;
    mode = null;
    actionPage = 0;
    render();
    const button = [...document.querySelectorAll("#actions button")]
      .find(candidate => candidate.textContent.trim() === "収穫の詳細を指定");
    if (!button || button.disabled) return false;
    button.click();
    if (!document.querySelector("#editor")?.open) return false;
    const confirm = document.querySelector("#confirm");
    if (!confirm || confirm.disabled) return false;
    confirm.click();
    return true;
  }, view);
  const response = await waiting;
  const text = await response.text();
  return {ok: response.ok(), status: response.status(), text, view: response.ok() ? JSON.parse(text) : null};
}

async function saveAndReload(ctx, check) {
  const saved = await ctx.api("/api/save", {});
  assert.equal(typeof saved.save_text, "string");
  const response = await ctx.page.request.post(new URL("/api/load", BASE).href, {
    headers: {"content-type": "application/json"},
    data: saved.save_text,
  });
  const text = await response.text();
  assert.equal(response.ok(), true, `/api/load: ${text.slice(0, 400)}`);
  const loaded = JSON.parse(text);
  await show(ctx.page, loaded);
  if (check) check(loaded);
  return loaded;
}

for (const [positive, cardField] of [[true, false], [false, false], [true, true], [false, true]]) {
  test("D061: real Web " + (cardField
    ? (positive ? "two farm grain fields and a planted D025 field grant two food" : "two farm grain fields and an empty D025 field grant zero")
    : (positive ? "three grain fields grants two food" : "two grain and one vegetable field grants zero")) +
    " before feeding, ordinary harvest and replay", {timeout: 360000}, async t => {
    // Only supply setup; every farm field and the optional card slot use actual UI.
    const ctx = await start(t, {players: 2, cardIds: [CARD, setup, ...(cardField ? ["D025"] : [])],
      definitions: {[setup]: setupOccupation(setup, {food: 30, grain: 3, vegetable: 1})}});
    let view = await driveUntil(ctx.api, ctx.view, v => ready(v, "lessons"), quiet);
    view = (await timed("playOcc", () => uiPlay(ctx.page, view, "lessons", {"#occupation": setup}))).view;
    view = await driveUntil(ctx.api, view, v => ready(v, "meeting_place"), quiet);
    const beforePlay = {...owner(view).supply};
    const meetingFood = view.public.accumulations.meeting_place ?? 0;
    view = (await timed("playMinor", () => uiPlay(ctx.page, view, "meeting_place", {"#minor": CARD}))).view;
    assert.ok(owner(view).played_cards.includes(CARD));
    assert.equal(owner(view).supply.food, beforePlay.food + meetingFood, "no immediate card food");
    assert.equal(countGrain(owner(view)), 0);

    // D025 is the production deal projection; only its existing standard
    // field role is used here. Its other roles and pool/eligibility rulings
    // are independent and deliberately not changed.
    if (cardField) {
      view = await driveUntil(ctx.api, view, v => ready(v, "meeting_place") && v.hand.includes("D025"), quiet);
      view = (await timed("playMinor", () => uiPlay(ctx.page, view, "meeting_place", {"#minor": "D025"}))).view;
      assert.ok(owner(view).played_cards.includes("D025"));
      assert.equal(owner(view).card_fields.length, 1);
      assert.equal(owner(view).card_fields[0].spec.card_id, "D025");
      assert.equal(owner(view).card_fields[0].spec.counts_as_fields, 1);
      assert.deepEqual(owner(view).card_fields[0].slots, [null]);
    }
    const fieldCount = cardField ? 2 : 3;
    const cells = [];
    for (let i = 0; i < fieldCount; i++) {
      view = await driveUntil(ctx.api, view, v => ready(v, "farmland") &&
        (v.detail_hints?.farmland?.plow_cells ?? []).length > 0, quiet);
      const cell = view.detail_hints.farmland.plow_cells[0];
      assert.ok(!cells.includes(cell));
      const plowed = await timed("post", () => uiPlay(ctx.page, view, "farmland", {"#cell": String(cell)}));
      view = plowed.view;
      assert.ok(owner(view).farm[cell].tile.Field);
      cells.push(cell);
    }
    assert.equal(cells.length, fieldCount);
    view = await driveUntil(ctx.api, view, v => ready(v, "grain_utilization"), quiet);
    const grainBefore = owner(view).supply.grain;
    const vegBefore = owner(view).supply.vegetable;
    const cardCell = cardField
      ? view.detail_hints.grain_utilization.sow_d025_fields?.[0]
      : null;
    if (cardField) {
      assert.ok(Number.isInteger(cardCell) && cardCell >= 15, "the legal sow hint includes the real D025 card slot");
    }
    const plants = cells.map((cell, i) => cell + ":" +
      (!cardField && !positive && i === 2 ? "野菜" : "小麦"));
    if (cardField && positive) plants.push(cardCell + ":小麦");
    const sown = await timed("post", () => uiPlay(ctx.page, view, "grain_utilization",
      {"#plants": plants.join(",")}, cardField ? "#detailHint" : null));
    if (cardField) {
      assert.match(sown.read,
        new RegExp("魔女の踊り場（小麦/野菜）: " + cardCell), "the real editor labels the card slot as crop, not wood");
    }
    view = sown.view;
    const farmGrain = !cardField && positive ? 3 : 2;
    assert.equal(countGrain(owner(view)), farmGrain);
    if (!cardField) assert.equal(fieldCrop(owner(view), cells[2]), positive ? "grain" : "vegetable");
    if (cardField) {
      assert.deepEqual(owner(view).card_fields[0].slots,
        positive ? [{crop: "grain", remaining: 3}] : [null], "actual card-field sow or deliberate empty control");
    }
    assert.equal(owner(view).supply.grain, grainBefore - (positive ? 3 : 2));
    assert.equal(owner(view).supply.vegetable, vegBefore - (!cardField && !positive ? 1 : 0));

    // Next harvest from ordinary non-food actions; preview shows the actual
    // pre-feeding food gain, not a later guessed public delta.
    let finalStepBefore = null;
    let finalStepOffset = null;
    for (let i = 0; i < 120 && !view.harvest; i++) {
      assert.equal(view.decision, null);
      assert.equal(view.public.finished, false);
      const action = quiet(view);
      assert.ok(action);
      finalStepBefore = view.public;
      finalStepOffset = JSON.parse((await ctx.api("/api/save", {})).save_text).game.log.events.length;
      view = await ctx.api("/api/play", {space: action[0], detail: action[1]});
    }
    assert.equal(view.harvest?.phase, "feeding");
    assert.ok(finalStepBefore && Number.isInteger(finalStepOffset));
    assert.equal(countGrain(owner(view)), farmGrain);
    if (cardField) assert.deepEqual(owner(view).card_fields[0].slots,
      positive ? [{crop: "grain", remaining: 3}] : [null]);
    const preview = view.harvest.preview.players[0];
    if (cardField) assert.deepEqual(preview.card_fields[0].slots,
      positive ? [{crop: "grain", remaining: 2}] : [null], "field harvest removes exactly one card-field grain");
    const expected = positive ? 2 : 0;
    assert.equal(preview.supply.food - owner(view).supply.food, expected,
      "D061 counts standing grain fields at start of harvest, not vegetables");
    // A last CPU placement can be included only in the harvest preview.
    // Independently account for the board reward from the recorded Work
    // below, rather than interpreting every CPU food increase as D061.
    const cpuBefore = finalStepBefore.players[1].supply.food;
    const cpuPreview = view.harvest.preview.players[1].supply.food;
    assert.ok(!view.harvest.preview.players[1].played_cards.includes(CARD));
    const owed = preview.family * 2;
    assert.ok(preview.supply.food >= owed);
    const fed = await timed("harvestUi", () => confirmHarvest(ctx.page, view));
    assert.equal(fed.ok, true, fed.text);
    const completed = await finishHarvest(ctx.api, fed.view);
    assert.equal(completed.harvest ?? null, null);
    assert.equal(owner(completed).supply.food, preview.supply.food - owed,
      "received food is available for this same harvest's feeding");
    const raw = JSON.parse((await ctx.api("/api/save", {})).save_text);
    assert.ok(raw.game.log.integrity_hash);
    const works = raw.game.log.events.slice(finalStepOffset)
      .filter(event => event.kind === "work");
    const remaining = finalStepBefore.work_quota.reduce((a, b) => a+b, 0)
      - finalStepBefore.workers_placed.reduce((a, b) => a+b, 0);
    assert.ok(remaining > 0 && works.length >= remaining, "all last-round placements are in the canonical log");
    const finalWorks = works.slice(0, remaining);
    let cpuBoardFood = 0;
    // In this controlled two-player deal the opponent has no playable
    // card effects. Only the listed ordinary food actions affect its stock.
    for (const event of finalWorks.filter(event => event.player === 1)) {
      const space = event.payload.Work.action.space;
      if (space === "fishing" || space === "meeting_place") {
        cpuBoardFood += finalStepBefore.accumulations[space] ?? 0;
      } else if (space === "day_laborer") {
        cpuBoardFood += 2;
      } else {
        assert.ok(["forest", "clay_pit", "reed_bank", "grain_seeds", "western_quarry", "eastern_quarry",
          "farmland", "grain_utilization", "farm_expansion", "fencing", "major_improvement",
          "family_growth_with_room", "vegetable_seeds", "house_redevelopment", "farm_redevelopment"].includes(space),
          "unexpected CPU final action: " + space);
      }
    }
    assert.equal(cpuPreview - cpuBefore, cpuBoardFood,
      "only independently recorded ordinary board food reaches the other seat; no D061 food");
    await timed("saveReload", () => saveAndReload(ctx, loaded => assert.deepEqual(loaded.public, completed.public)));
    const after = JSON.parse((await ctx.api("/api/save", {})).save_text);
    assert.equal(after.game.log.integrity_hash, raw.game.log.integrity_hash);
    t.diagnostic("UI_TIMING D061 " + JSON.stringify(uiTime));
    assert.deepEqual(ctx.errors, []);
  });
}
