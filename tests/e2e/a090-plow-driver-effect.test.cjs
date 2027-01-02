"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {connectBrowser} = require("./support/browser.cjs");

const base = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";
const chrome = process.env.AGRICOLA_CHROME_BIN;

// A090 鋤職人 (Plow Driver): at each round start, while the owner lives in a
// stone house, the owner may pay 1 food to plow exactly 1 field. The card is
// pool-held (src/registry.rs), so the test uses the existing controlled
// `card_set` deal with the real definition and plays every turn legally.
const a090 = {
  id: "A090",
  kind: "occupation",
  cost: [],
  points: 0,
  effects: [{StartRoundPlowFieldIfHouse: {house: "stone", food_cost: 1, fields: 1}}],
};
const setup = {
  id: "E2E_SETUP_A090",
  kind: "occupation",
  cost: [],
  points: 0,
  effects: [
    {OnPlayGain: {good: "clay", amount: 2}},
    {OnPlayGain: {good: "reed", amount: 2}},
    {OnPlayGain: {good: "stone", amount: 3}},
    {OnPlayGain: {good: "food", amount: 30}},
  ],
};
const filler = (kind, i) => ({
  id: `E2E_A090_${kind}_${i}`, kind, cost: [], points: 0, effects: [],
});
const card_set = {
  definitions: [
    a090, setup,
    ...Array.from({length: 12}, (_, i) => filler("occupation", i)),
    ...Array.from({length: 14}, (_, i) => filler("minor_improvement", i)),
  ],
};
const feed = {
  priorities: ["stored_food", "joinery", "pottery", "basketry", "vegetables", "grain", "sheep", "boar", "cattle"],
  preserve_pairs_first: false,
  extra_crafting: [],
};
const renovate = {Renovate: {bonus_improvement: null, instant_bake: 0, pastures: []}};
const fields = view => view.public.players[0].farm.filter(cell =>
  cell.tile && typeof cell.tile === "object" && cell.tile.Field).length;

test("A090: legal renovation to stone house opens the paid plow choice, pays 1 food and plows the chosen cell", {
  timeout: 360000,
}, async t => {
  const browser = await connectBrowser({
    ...(chrome ? {executablePath: chrome} : {channel: "chrome"}), headless: true,
  });
  t.after(() => browser.close());
  const page = await browser.newPage({locale: "ja-JP", viewport: {width: 1280, height: 850}});
  page.setDefaultTimeout(12000);
  const errors = [];
  page.on("pageerror", error => errors.push(error.message));

  async function api(path, data = {}) {
    const response = await page.request.post(new URL(path, base).href, {data});
    const text = await response.text();
    assert.equal(response.ok(), true, `${path}: ${text}`);
    return JSON.parse(text);
  }
  async function uiPost(path, act) {
    const [response] = await Promise.all([
      page.waitForResponse(r => new URL(r.url()).pathname === path && r.request().method() === "POST"),
      act(),
    ]);
    const text = await response.text();
    assert.equal(response.ok(), true, `${path}: ${text}`);
    await page.waitForFunction(() => !busy);
    return JSON.parse(text);
  }
  async function finishHarvest(view) {
    for (let guard = 0; view.harvest && guard < 12; guard++) {
      view = view.harvest.phase === "feeding"
        ? await api("/api/harvest", {feeding: feed})
        : await api("/api/harvest", {breeding: {births: []}});
    }
    assert.ok(!view.harvest, "harvest phases finish");
    return view;
  }
  function safeAction(view) {
    const player = view.public.players[0];
    const has = id => view.legal.includes(id);
    if (player.supply.food < player.family * 2 + 1) {
      if (has("day_laborer")) return ["day_laborer", "None"];
      if (has("fishing")) return ["fishing", "None"];
    }
    const space = ["day_laborer", "fishing", "grain_seeds", "meeting_place",
      "clay_pit", "reed_bank", "forest", "copse", "grove", "hollow",
      "western_quarry", "eastern_quarry"].find(id => has(id));
    return space ? [space, "None"] : null;
  }
  // Advance legally until `done(view)`. When `checkRoundStart` is given it is
  // called with every newly opened round's view before any further action.
  async function driveUntil(view, done, checkRoundStart, maxSteps = 500) {
    let round = view.public.round;
    for (let step = 0; step < maxSteps; step++) {
      if (done(view)) return view;
      if (view.harvest) {
        view = await finishHarvest(view);
        if (view.public.round !== round) {
          round = view.public.round;
          if (checkRoundStart) checkRoundStart(view);
        }
        continue;
      }
      if (view.decision) {
        assert.fail(`unexpected decision ${view.decision.type} at round ${view.public.round}`);
      }
      assert.equal(view.public.finished, false, "game finished before reaching the requested state");
      const action = safeAction(view);
      assert.ok(action, `no legal action at round ${view.public.round}`);
      view = await api("/api/play", {space: action[0], detail: action[1]});
      if (view.public.round !== round) {
        round = view.public.round;
        if (checkRoundStart) checkRoundStart(view);
      }
    }
    assert.fail("did not reach the requested state within the step budget");
  }
  async function reloadView() {
    await page.goto(base);
    await page.waitForFunction(() => !!state && !busy);
  }
  async function saveLoad(view) {
    const raw = (await api("/api/save", {})).save_text;
    const response = await page.request.post(new URL("/api/load", base).href, {
      headers: {"content-type": "application/json"}, data: raw,
    });
    const text = await response.text();
    assert.equal(response.ok(), true, `/api/load: ${text}`);
    const loaded = JSON.parse(text);
    assert.deepEqual(loaded.public, view.public);
    assert.deepEqual(loaded.decision, view.decision);
    return {raw, loaded};
  }

  // Deal the controlled set and find a seed that puts both cards in the
  // human hand with seat 0 to act first.
  let view = null;
  for (let seed = 1; seed <= 96 && !view; seed++) {
    const trial = await api("/api/new", {players: 2, seed, budget: 1, card_set});
    if (trial.hand.includes("A090") && trial.hand.includes("E2E_SETUP_A090") &&
        trial.public.active_player === 0) {
      view = trial;
    }
  }
  assert.ok(view, "A090 and its setup card are dealt into the human hand");

  view = await driveUntil(view, v => !v.harvest && !v.decision && v.legal.includes("lessons") &&
    v.public.workers_placed[0] === 0);
  view = await api("/api/play", {space: "lessons", detail: {PlayOccupation: {card_id: "E2E_SETUP_A090"}}});
  assert.ok(view.public.players[0].played_cards.includes("E2E_SETUP_A090"));
  view = await finishHarvest(view);

  view = await driveUntil(view, v => !v.harvest && !v.decision && v.legal.includes("lessons") &&
    v.public.workers_placed[0] === 0, v => {
    assert.equal(v.decision, null, "wood house must not open A090");
  });
  view = await api("/api/play", {space: "lessons", detail: {PlayOccupation: {card_id: "A090"}}});
  assert.ok(view.public.players[0].played_cards.includes("A090"));
  view = await finishHarvest(view);

  // Wood house round starts: no A090 offer.
  view = await driveUntil(view, v => !v.harvest && !v.decision &&
    v.legal.includes("house_redevelopment") && v.public.workers_placed[0] === 0, v => {
    assert.equal(v.decision, null, "wood house round start must not offer A090");
  });
  assert.equal(view.public.players[0].house, "wood");
  view = await api("/api/play", {space: "house_redevelopment", detail: renovate});
  assert.equal(view.public.players[0].house, "clay", "legal renovation to clay house");

  // Clay house round starts: still no A090 offer.
  view = await driveUntil(view, v => !v.harvest && !v.decision &&
    v.legal.includes("house_redevelopment") && v.public.workers_placed[0] === 0, v => {
    assert.equal(v.decision, null, "clay house round start must not offer A090");
  });
  view = await api("/api/play", {space: "house_redevelopment", detail: renovate});
  assert.equal(view.public.players[0].house, "stone", "legal renovation to stone house");
  view = await finishHarvest(view);

  // The next round start in the stone house offers the owner's choice.
  const expectA090Offer = v => {
    assert.equal(v.public.players[0].house, "stone");
    assert.equal(v.decision?.type, "d091_plow", "stone-house round start opens A090");
    assert.equal(v.decision?.source_card, "A090");
  };
  view = await driveUntil(view, v => !!v.decision, expectA090Offer);
  const offer = view.decision;
  assert.equal(offer.type, "d091_plow");
  assert.equal(offer.source_card, "A090");
  assert.equal(offer.card_name, "鋤職人");
  assert.equal(offer.cost, 1);
  assert.ok(Array.isArray(offer.cells) && offer.cells.length > 0, "legal field cells are listed");
  const before = view.public.players[0];
  const otherBefore = view.public.players[1];
  assert.ok(before.supply.food >= 1);
  assert.equal(fields(view), 0, "no field is plowed before the owner answers");

  // The canonical Web view renders the offer and both answers.
  await reloadView();
  await page.waitForFunction(() => state?.decision?.type === "d091_plow" && !busy);
  assert.equal(await page.locator("#notice").textContent().then(t => /鋤職人/.test(t) && /食料1/.test(t)), true);
  for (const cell of offer.cells) {
    const button = page.locator("#actions").getByRole("button", {name: `マス${cell}を耕す`, exact: true});
    await button.waitFor({state: "visible"});
    assert.equal(await button.isVisible(), true);
  }
  const declineButton = page.locator("#actions").getByRole("button", {name: "辞退する", exact: true});
  await declineButton.waitFor({state: "visible"});
  assert.equal(await declineButton.isVisible(), true);

  // Save -> reload keeps the pending offer, and reloading the page renders it again.
  const saved = await saveLoad(view);
  await reloadView();
  await page.waitForFunction(() => state?.decision?.type === "d091_plow" && !busy);
  assert.equal(await page.locator("#notice").textContent().then(t => /鋤職人/.test(t)), true);

  // Invalid answers are rejected without changing the save.
  const badCell = Array.from({length: 15}, (_, cell) => cell).find(cell => !offer.cells.includes(cell));
  assert.ok(Number.isInteger(badCell), "a room/occupied cell exists");
  for (const body of [
    {decision_id: offer.decision_id + 1, d091_cell: offer.cells[0]},
    {decision_id: offer.decision_id, d091_cell: badCell},
    {decision_id: offer.decision_id, d091_cell: 99},
    {decision_id: offer.decision_id},
    {decision_id: offer.decision_id, d091_cell: "2"},
  ]) {
    const response = await page.request.post(new URL("/api/decision", base).href, {data: body});
    assert.equal(response.ok(), false, `invalid answer rejected: ${JSON.stringify(body)}`);
    assert.equal((await api("/api/save", {})).save_text, saved.raw,
      "rejected answer leaves the canonical save unchanged");
  }

  // Accept the chosen cell through the rendered button.
  const chosen = offer.cells[offer.cells.length - 1];
  const accepted = await uiPost("/api/decision", () =>
    page.locator("#actions").getByRole("button", {name: `マス${chosen}を耕す`, exact: true}).click());
  assert.ok(!accepted.decision, "the offer is consumed");
  assert.equal(accepted.public.players[0].supply.food, before.supply.food - 1, "1 food paid");
  assert.equal(fields(accepted), 1, "exactly 1 field added");
  assert.ok(accepted.public.players[0].farm[chosen].tile?.Field, "chosen cell is plowed");
  assert.equal(accepted.public.players[1].supply.food, otherBefore.supply.food, "other seat unchanged");
  assert.equal(accepted.public.players[1].farm.filter(cell => cell.tile?.Field).length, 0);
  const afterAccept = await saveLoad(accepted);

  // No second A090 offer in the same round; the next round start offers again.
  view = await driveUntil(accepted, v => !!v.decision || v.public.finished,
    expectA090Offer);
  assert.equal(view.public.finished, false);
  assert.equal(view.decision.type, "d091_plow");
  assert.equal(view.decision.source_card, "A090");
  const declined = view;
  const beforeDecline = declined.public.players[0];
  const fieldsBeforeDecline = fields(declined);
  await reloadView();
  await page.waitForFunction(() => state?.decision?.type === "d091_plow" && !busy);
  const refused = await uiPost("/api/decision", () =>
    page.locator("#actions").getByRole("button", {name: "辞退する", exact: true}).click());
  assert.ok(!refused.decision, "the declined offer is consumed");
  assert.equal(refused.public.players[0].supply.food, beforeDecline.supply.food, "decline pays nothing");
  assert.equal(fields(refused), fieldsBeforeDecline, "decline plows nothing");
  await saveLoad(refused);

  // A later round still offers after the decline.
  view = await driveUntil(refused, v => !!v.decision || v.public.finished,
    expectA090Offer);
  assert.equal(view.public.finished, false);
  assert.equal(view.decision.type, "d091_plow");
  assert.equal(view.decision.source_card, "A090");
  assert.ok(view.decision.cells.length > 0, "the recurring offer lists legal cells");
  assert.deepEqual(errors, []);
  // Keep the saved post-accept state referenced so its integrity hash is checked.
  const savedAfter = JSON.parse(afterAccept.raw);
  assert.ok(savedAfter.game.log.integrity_hash, "canonical save carries a log integrity hash");
});
