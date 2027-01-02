"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {applyView, client, openBrowser} = require("./optional-choice-helpers.cjs");

// A094 怠惰な種まき (Lazy Sowman): the pool-held state pinned by
// a094-lazy-sowman.test.cjs stays untouched. This file reaches A094 through
// the existing test-only `/api/new` `card_set` deal channel (no state, resource,
// pending or hash injection) and plays legal turns on the canonical Web path.
//
// Regression covered here: declining the board's unconditional Sow via typed
// source baking (`Detail::BakeWithSources`, the Web editor's bake-only route
// for registered ovens) must still owe A094's immediate follow-up placement.

const a094 = {
  id: "A094",
  kind: "occupation",
  cost: [],
  points: 0,
  effects: [],
};
const filler = (kind, index) => ({
  id: `FILL_A094_${kind}_${index}`,
  kind,
  cost: [],
  points: 0,
  effects: [],
});
const card_set = {
  definitions: [
    a094,
    ...Array.from({length: 14}, (_, i) => filler("occupation", i)),
    ...Array.from({length: 14}, (_, i) => filler("minor_improvement", i)),
  ],
};
const feed = {
  priorities: ["stored_food", "joinery", "pottery", "basketry", "vegetables", "grain", "sheep", "boar", "cattle"],
  preserve_pairs_first: false,
};
const majorBake = {
  BakeWithSources: {
    baking: [{source: {major: "fireplace2"}, grain: 1}],
  },
};
const safeNoneSpaces = ["forest", "clay_pit", "reed_bank", "fishing", "grain_seeds", "day_laborer"];
// Spaces whose Web editor submits Detail::None verbatim (no extra form fields).
const uiNoneSpaces = ["forest", "clay_pit", "reed_bank", "fishing", "grain_seeds", "meeting_place"];

for (const minorMode of [false, true]) test("A094: " + (minorMode ? "actual minor-only bake editor" : "Web typed-source major bake-only") + " Sow decline keeps the turn for an occupied-space follow-up", {
  timeout: 240000,
}, async t => {
  const {page} = await openBrowser(t);
  const ui = client(page);
  let deal = card_set;
  if (minorMode) {
    const standard = await ui.api("/api/new", {players: 2, seed: 1, budget: 1, preset: "implemented"});
    const oven = standard.card_definitions.find(card => card.id === "E064");
    assert.ok(oven, "real registered minor oven");
    deal = {definitions: [...card_set.definitions, oven]};
  }
  const typedBake = minorMode ? {BakeWithSources: {baking: [{source: {minor: "simple_oven"}, grain: 1}]}} : majorBake;
  const postRaw = async (path, data) => {
    const response = await page.request.post(new URL(path, page.url()).href, {data});
    const text = await response.text();
    return {ok: response.ok(), status: response.status(), text, view: response.ok() ? JSON.parse(text) : null};
  };

  // Set up a legal deal where the human plays A094 and has two actual placements left.
  // Playing E064 at Meeting Place can make the human start every subsequent
  // round, so also grow a third person through normal rooms and family growth.
  // This avoids a circular requirement that the CPU already placed while
  // the human still has both of their original workers unused.
  // The seed search only calls /api/new; every later state comes from legal
  // Web work actions.
  let view = null;
  let setupSeed = null;
  let lastTrace = "";
  // Seed 5 already yields A094 + fireplace2 + grain with Grain Utilization
  // available for the major-only route; the full 1..300 scan stays as a fallback.
  const hintedSeeds = minorMode ? [] : [5];
  const seeds = [...hintedSeeds, ...Array.from({length: 300}, (_, i) => i + 1).filter(seed => !hintedSeeds.includes(seed))];
  for (const seed of seeds) {
    if (view) break;
    let candidate = await ui.api("/api/new", {
      players: 2, seed, budget: 1, extra: false, card_set: deal,
    });
    if (!candidate.hand.includes("A094") || (minorMode && !candidate.hand.includes("E064"))) continue;
    for (let step = 0; step < (minorMode ? 64 : 30); step++) {
      if (candidate.harvest) {
        candidate = await ui.api("/api/harvest",
          candidate.harvest.phase === "feeding" ? {feeding: feed} : {breeding: {births: []}});
        continue;
      }
      if (candidate.decision) {
        if (minorMode && candidate.decision.type === "registered_bake_grant" && candidate.decision.source_card === "E064") {
          candidate = await ui.api("/api/decision", {decision_id: candidate.decision.decision_id, baking_sources: null});
          continue;
        }
        break;
      }
      const me = candidate.public.players[0];
      const clay = me.supply.clay ?? 0;
      const grain = me.supply.grain ?? 0;
      const hasOven = minorMode ? me.played_cards.includes("E064") : me.improvements.includes("fireplace2");
      const played = me.played_cards.includes("A094");
      const rooms = me.farm.filter(cell => cell.tile === "Room").length;
      const roomCell = candidate.detail_hints?.farm_expansion?.room_cells?.[0];
      const quota = candidate.public.work_quota[0];
      lastTrace = `seed=${seed} step=${step} round=${candidate.public.round} revealed=${candidate.public.revealed.join(",")} ` +
        `played=${played} oven=${hasOven} clay=${clay} grain=${grain} rooms=${rooms} wood=${me.supply.wood ?? 0} reed=${me.supply.reed ?? 0} ` +
        `quota=${candidate.public.work_quota[0]} placed=${candidate.public.workers_placed[0]} legal=${candidate.legal.join(",")}`;
      if (played && hasOven && grain >= 1
        && candidate.legal.includes("grain_utilization")
        && candidate.public.work_quota[0] - (candidate.public.workers_placed[0] ?? 0) >= 2
        && (candidate.public.workers_placed[1] ?? 0) > 0) {
        view = candidate;
        setupSeed = seed;
        break;
      }
      let action;
      if (candidate.legal.includes("lessons") && candidate.hand.includes("A094")) {
        action = {space: "lessons", detail: {PlayOccupation: {card_id: "A094"}}};
      } else if (candidate.legal.includes("grain_seeds") && grain < 1) {
        action = {space: "grain_seeds", detail: "None"};
      } else if (candidate.legal.includes("clay_pit") && clay < 2) {
        action = {space: "clay_pit", detail: "None"};
      } else if (minorMode && !hasOven && clay >= 2 && ["meeting_place", "major_improvement"].some(id => candidate.legal.includes(id))) {
        action = {space: candidate.legal.includes("major_improvement") ? "major_improvement" : "meeting_place", detail: {PlayMinor: {card_id: "E064"}}};
      } else if (!minorMode && candidate.legal.includes("major_improvement") && !hasOven && clay >= 2) {
        action = {
          space: "major_improvement",
          detail: {BuyWithMode: {improvement: "fireplace2", instant_baking: [], mode: "Pay"}},
        };
      } else if (minorMode && hasOven && quota < 3 && rooms >= 3 && candidate.legal.includes("family_growth_with_room")) {
        action = {space: "family_growth_with_room", detail: "None"};
      } else if (minorMode && hasOven && rooms < 3 && candidate.legal.includes("farm_expansion") && roomCell != null
          && (me.supply.wood ?? 0) >= 5 && (me.supply.reed ?? 0) >= 2) {
        action = {space: "farm_expansion", detail: {Build: {rooms: [roomCell], stables: []}}};
      } else if (minorMode && hasOven && rooms < 3 && (me.supply.wood ?? 0) < 5 && candidate.legal.includes("forest")) {
        action = {space: "forest", detail: "None"};
      } else if (minorMode && hasOven && rooms < 3 && (me.supply.reed ?? 0) < 2 && candidate.legal.includes("reed_bank")) {
        action = {space: "reed_bank", detail: "None"};
      } else {
        const space = safeNoneSpaces.find(id => candidate.legal.includes(id));
        if (!space) break;
        action = {space, detail: "None"};
      }
      candidate = await ui.api("/api/play", action);
    }
  }
  assert.ok(view, `a legal seed reaches A094 + oven + grain with Grain Utilization available (${lastTrace})`);
  assert.ok(view.public.players[0].played_cards.includes("A094"));
  if (minorMode) {
    assert.ok(view.public.players[0].played_cards.includes("E064"));
    assert.deepEqual(view.public.players[0].improvements, [], "minor-only");
  } else assert.ok(view.public.players[0].improvements.includes("fireplace2"));

  const before = view;
  let declined;
  if (!minorMode) {
    const preview = await postRaw("/api/preview", {kind: "work", space: "grain_utilization", detail: typedBake});
    assert.equal(preview.ok, true, preview.text);
    assert.equal(preview.view.legal, true);
    declined = await ui.api("/api/play", {space: "grain_utilization", detail: typedBake});
  } else {
  // Previous regression used the typed BakeWithSources API directly.
  // Exercise the actual ordinary Grain Utilization form now, including
  // its source checkbox/quantity and preview payload.
  await applyView(page, before);
  await ui.openSpace("grain_utilization");
  await page.locator("#typedBakingMode").selectOption("sources");
  const sources = before.baking_source_hints;
  assert.ok(Array.isArray(sources));
  const ovenIndex = sources.findIndex(s => s.source.minor === "simple_oven");
  assert.ok(ovenIndex >= 0, "actual owned Simple Oven source is rendered");
  await page.locator("#typedBake"+ovenIndex).fill("1");
  const beforeBakeSave = (await ui.api("/api/save", {})).save_text;
  const [previewResponse] = await Promise.all([
    page.waitForResponse(r => new URL(r.url()).pathname === "/api/preview"
      && r.request().method() === "POST"),
    page.locator("#actionPreview").click(),
  ]);
  assert.equal(previewResponse.ok(), true);
  const previewRequest = previewResponse.request().postDataJSON();
  assert.equal(previewRequest.kind, "work");
  assert.equal(previewRequest.space, "grain_utilization");
  assert.deepEqual(previewRequest.detail, typedBake);
  assert.equal((await previewResponse.json()).legal, true, "preview accepts the typed bake-only Sow decline");
  await page.waitForFunction(() => document.querySelector("#actionPreviewStatus").textContent
    === "実行できます。まだ確定していません。");
  assert.equal((await ui.api("/api/save", {})).save_text, beforeBakeSave, "preview is read-only");

  // The owner's explicit cancellation is not a Sow decline and must
  // neither consume a person nor open the additional placement.
  await page.locator("#cancel").click();
  assert.equal((await ui.api("/api/save", {})).save_text, beforeBakeSave);
  await ui.openSpace("grain_utilization");
  await page.locator("#typedBakingMode").selectOption("sources");
  await page.locator("#typedBake"+ovenIndex).fill("1");
  const [bakeResponse] = await Promise.all([
    page.waitForResponse(r => new URL(r.url()).pathname === "/api/play"
      && r.request().method() === "POST"),
    page.locator("#confirm").click(),
  ]);
  const bakePayload = bakeResponse.request().postDataJSON();
  assert.equal(bakePayload.space, "grain_utilization");
  assert.deepEqual(bakePayload.detail, typedBake);
  assert.equal(bakeResponse.ok(), true, await bakeResponse.text());
  declined = await bakeResponse.json();
  }
  assert.equal(declined.public.active_player, 0, "the owner keeps the turn for the follow-up");
  assert.equal(declined.public.a094_followup_stage?.[0], 2,
    "A094 follow-up placement stage is open");
  assert.equal(declined.decision, null, "no pending decision replaces the immediate placement");
  assert.equal(declined.public.players[0].supply.grain, before.public.players[0].supply.grain - 1);
  assert.equal(declined.public.players[0].supply.food, before.public.players[0].supply.food + (minorMode ? 3 : 2));
  assert.deepEqual(declined.public.players[1], before.public.players[1],
    "no CPU action or compensation is interleaved");

  const occupiedLegal = uiNoneSpaces.find(space =>
    declined.legal.includes(space) && (declined.public.space_occupants?.[space] ?? 0) > 0);
  assert.ok(occupiedLegal,
    `at least one occupied legal space is offered (seed ${setupSeed}, ` +
    `legal=${declined.legal.join(",")}, occupants=${JSON.stringify(declined.public.space_occupants)})`);
  assert.ok(!declined.legal.includes("meeting_place") ||
    (declined.public.space_occupants?.meeting_place ?? 0) === 0,
    "occupied Meeting Place is never offered");
  const meetingOccupied = (declined.public.space_occupants?.meeting_place ?? 0) > 0;
  if (meetingOccupied) {
    const rejected = await postRaw("/api/play", {space: "meeting_place", detail: "None"});
    assert.equal(rejected.ok, false, "occupied Meeting Place is rejected");
  }

  // Canonical browser view and confirmation of the follow-up placement.
  await applyView(page, declined);
  const tile = page.locator(`#actions button[data-space="${occupiedLegal}"]`);
  for (let i = 0; i < 12 && !await tile.isVisible(); i++) {
    await page.locator("#actionNav").getByRole("button", {name: "次へ", exact: true}).click();
  }
  assert.equal(await tile.isVisible(), true, `${occupiedLegal} is rendered as an available action`);
  const followPreview = await postRaw("/api/preview", {
    kind: "work", space: occupiedLegal, detail: "None",
  });
  assert.equal(followPreview.ok, true, followPreview.text);
  assert.equal(followPreview.view.legal, true, "follow-up preview matches the legal commit");

  const beforeFollowSave = (await ui.api("/api/save", {})).save_text;
  const beforeFollowEvents = JSON.parse(beforeFollowSave).game.log.events;
  const [response] = await Promise.all([
    page.waitForResponse(r => new URL(r.url()).pathname === "/api/play" && r.request().method() === "POST"),
    (async () => {
      await tile.click();
      await page.locator("#confirm").click();
    })(),
  ]);
  const text = await response.text();
  assert.equal(response.ok(), true, text);
  const after = JSON.parse(text);
  const followPayload = response.request().postDataJSON();
  assert.equal(followPayload.space, occupiedLegal, "the real editor submitted the selected occupied action");
  assert.equal(followPayload.detail, "None");
  const projected = after.public.round === declined.public.round ? after.public : (after.harvest?.preview ?? after.public);
  if (projected.round === declined.public.round) {
    assert.equal(projected.space_occupants?.[occupiedLegal],
      (declined.public.space_occupants?.[occupiedLegal] ?? 0) + 1,
      "the follow-up person stands on the occupied space");
    assert.equal(projected.workers_placed[0], declined.public.workers_placed[0] + 1);
  } else {
    // The CPU may finish its last turn after the owner's final follow-up.
    // Returning home then clears the board/worker counters. Prove the exact
    // final work from the canonical log rather than requiring stale occupants.
    assert.equal(after.public.round, declined.public.round + 1);

  }
  assert.ok(!after.public.a094_followup_stage || after.public.a094_followup_stage[0] !== 2,
    "the A094 follow-up stage is cleared");

  // If the follow-up placement consumed the round's last person, finish the
  // canonical harvest/feeding/breeding form before the save gate.
  let finalView = after;
  for (let guard = 0; guard < 4 && finalView.harvest; guard++) {
    finalView = await ui.api("/api/harvest",
      finalView.harvest.phase === "feeding" ? {feeding: feed} : {breeding: {births: []}});
  }
  assert.equal(finalView.harvest, null, "harvest completed before save");

  // Canonical save -> reload -> event replay check (import_save verifies every
  // event hash through Game::load_json).
  const saved = await ui.api("/api/save", {});
  assert.equal(typeof saved.save_text, "string");
  const committedFollow = JSON.parse(saved.save_text).game.log.events;
  assert.deepEqual(committedFollow.slice(0, beforeFollowEvents.length), beforeFollowEvents,
    "the accepted follow-up preserves the canonical prefix");
  const works = committedFollow.slice(beforeFollowEvents.length).filter(event => event.kind === "work");
  assert.ok(works.length >= 1, "the follow-up is recorded as real work");
  assert.equal(works[0].player, 0);
  assert.equal(works[0].payload.Work.action.space, occupiedLegal);
  if (projected.round !== declined.public.round) {
    const remaining = declined.public.work_quota.reduce((a, b) => a+b, 0)
      - declined.public.workers_placed.reduce((a, b) => a+b, 0);
    assert.equal(declined.public.work_quota[0] - declined.public.workers_placed[0], 1);
    assert.ok(works.length >= remaining, "all original placements completed before return home");
    assert.equal(works.slice(0, remaining).filter(event => event.player === 0).length, 1,
      "the owner placed exactly one final follow-up");
  }
  const loadResponse = await page.request.post(new URL("/api/load", page.url()).href, {
    headers: {"content-type": "application/json"},
    data: saved.save_text,
  });
  const loadText = await loadResponse.text();
  assert.equal(loadResponse.ok(), true, loadText);
  const reloaded = JSON.parse(loadText);
  assert.equal(JSON.stringify(reloaded.public), JSON.stringify(finalView.public),
    "save/reload/event replay reproduces the exact public state");
  assert.equal((await ui.api("/api/save", {})).save_text, saved.save_text, "canonical re-save matches");
});
