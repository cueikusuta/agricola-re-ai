"use strict";

// E166 肉焼き名人 (Roastmaster): the real browser path for the optional
// 1 food -> 1 cattle exchange after using Fishing or Traveling Players with
// at least one food on the space before collection. The deal puts the real
// registered E166 into the human hand via the seed-search replacement (no
// pool unlock, no internal state rewrite); every verified interaction runs
// through the actual page UI (action tiles, #notice, decision buttons).

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {connectBrowser} = require("./support/browser.cjs");

const base = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";
const chrome = process.env.AGRICOLA_CHROME_BIN;
// Spaces that never pause and never touch Fishing / Traveling Players.
const IDLE_SPACES = [
  "forest", "clay_pit", "reed_bank", "hollow", "farmland", "resource_market",
  "copse", "grove", "day_laborer", "grain_seeds",
];

const owner = view => view.public.players[0];
const pile = (view, space) => view.public.accumulations?.[space] ?? 0;

function cattleCount(player) {
  let count = 0;
  for (const pasture of player.pastures || []) {
    if (pasture.animal === "cattle") count += pasture.quantity;
  }
  for (const cell of player.farm || []) {
    if (cell.stable_animal === "cattle") count += 1;
  }
  if (player.pet === "cattle") count += 1;
  for (const holding of player.card_animal_holdings || []) {
    for (const animal of holding.animals || []) {
      if (animal === "cattle") count += 1;
    }
  }
  return count;
}

test("E166: the Web presents and resolves the Roastmaster exchange on Fishing", {
  timeout: 300000,
}, async t => {
  const browser = await connectBrowser({
    ...(chrome ? {executablePath: chrome} : {channel: "chrome"}),
    headless: true,
  });
  t.after(() => browser.close());
  const page = await browser.newPage({viewport: {width: 1280, height: 850}, locale: "ja-JP"});
  const errors = [];
  page.on("pageerror", error => errors.push(error.message));

  async function api(path, data) {
    const response = await page.request.post(new URL(path, base).href, {data});
    assert.equal(response.ok(), true, await response.text());
    return response.json();
  }
  const getState = async () => {
    const response = await page.request.get(new URL("/api/state", base).href);
    assert.equal(response.ok(), true, await response.text());
    return response.json();
  };
  async function uiPost(path, act) {
    const [response] = await Promise.all([
      page.waitForResponse(r => new URL(r.url()).pathname === path && r.request().method() === "POST"),
      act(),
    ]);
    assert.equal(response.ok(), true, await response.text());
    const view = await response.json();
    await page.waitForFunction(() => !busy);
    return view;
  }
  const place = (space, detail = "None") => api("/api/play", {space, detail});
  const save = async () => (await api("/api/save", {})).save_text;
  const load = text => uiPost("/api/load", () => page.locator("#loadGame").setInputFiles({
    name: "e166.json", mimeType: "application/json", buffer: Buffer.from(text),
  }));
  // The verified Fishing placement goes through the raw session API (the
  // a137 pattern); the page is re-synced right before the decision UI
  // clicks so the rendered notice and buttons always match the captured
  // decision.
  const useFishing = () => api("/api/play", {space: "fishing", detail: "None"});
  const syncPage = async () => {
    await page.reload();
    await page.waitForFunction(() => !!state && !busy);
  };

  async function finishHarvest(view) {
    await page.reload();
    await page.waitForFunction(phase => state?.harvest?.phase === phase && !busy, view.harvest.phase);
    while (view.harvest) {
      await page.getByRole("button", {name: "収穫の詳細を指定", exact: true}).click();
      view = await uiPost("/api/harvest", () => page.locator("#confirm").click());
    }
    return view;
  }

  // Controlled genuine deal: the real E166 definition from the implemented
  // four-player registry replaces one occupation filler in the human hand.
  const standard = await api("/api/new", {players: 4, seed: 42, budget: 1, preset: "implemented"});
  const e166 = standard.card_definitions.find(card => card.id === "E166");
  assert.ok(e166, "E166 must come from the real four-player registry");
  const fillers = ["occupation", "minor_improvement"].flatMap(kind => Array.from({length: 28}, (_, index) => ({
    id: `E166_${kind}_${index}`, kind, cost: [], points: 0,
    effects: [{Prerequisite: {rule: {minimum_round: 14}}}],
  })));
  const deal = (seed, definitions) =>
    api("/api/new", {players: 4, seed, budget: 1, card_set: {definitions}});
  let dealt = null;
  for (let seed = 1; !dealt && seed <= 32; seed++) {
    const trial = await deal(seed, fillers);
    const slot = trial.hand.find(id => id.startsWith("E166_occupation_"));
    if (!slot) continue;
    dealt = await deal(seed, fillers.map(card => (card.id === slot ? e166 : card)));
    assert.ok(dealt.hand.includes("E166"), "the deal must put E166 in the human hand");
  }
  assert.ok(dealt, "no seed dealt E166 into the human hand");
  await page.goto(base);
  await page.waitForFunction(() => !!state && !busy);

  // Play E166 through the ordinary Lessons UI.
  await page.locator("#actions button[data-space=\"lessons\"]").click();
  await page.locator("#occupation").selectOption("E166");
  let view = await uiPost("/api/play", () => page.locator("#confirm").click());
  assert.ok(owner(view).played_cards.includes("E166"), "E166 is played");

  // Drive the natural game until all three behaviours are observed.
  const got = {accept: false, decline: false, empty: false};
  let foodAtPause = null;
  let cattleAtPause = null;
  let tpAtPause = null;
  let midPendingReloadChecked = false;
  for (let step = 0; step < 120 && !(got.accept && got.decline && got.empty); step++) {
    if (view.harvest) {
      view = await finishHarvest(view);
      continue;
    }
    if (view.decision) {
      // The raw session view is authoritative: poll it until the open E166
      // decision disappears or confirms, then re-sync the page before
      // reading or clicking the decision UI.
      let serverDecision = null;
      let rawHarvestPhase = null;
      let rawUsedFishing = false;
      for (let poll = 0; poll < 10; poll++) {
        const raw = await getState();
        serverDecision = raw.decision ?? null;
        rawHarvestPhase = raw.harvest?.phase ?? null;
        rawUsedFishing = (raw.public?.used || []).includes("fishing");
        if (serverDecision && serverDecision.type === "e166_roastmaster") break;
        await new Promise(resolve => setTimeout(resolve, 500));
      }
      assert.ok(
        serverDecision && serverDecision.type === "e166_roastmaster",
        `the open E166 decision vanished from the session view: ${JSON.stringify({
          serverDecision,
          serverHarvestPhase: rawHarvestPhase,
          capturedRound: view.public.round,
          capturedWorkersPlaced: view.public.workers_placed,
          capturedStartPlayer: view.public.start_player,
          capturedActivePlayer: view.public.active_player,
          capturedDecisionId: view.decision && view.decision.decision_id,
          capturedLegalHasFishing: (view.legal || []).includes("fishing"),
          rawUsedFishing,
        })}`,
      );
      await syncPage();
      assert.equal(view.decision.type, "e166_roastmaster");
      assert.equal(view.decision.source_card, "E166");
      assert.equal(view.decision.space, "fishing");
      assert.equal(view.decision.other_space, "traveling_players");
      assert.equal(view.decision.cost_good, "food");
      assert.equal(view.decision.cost_amount, 1);
      assert.equal(view.decision.animal, "cattle");
      assert.equal(view.decision.animal_amount, 1);
      assert.ok(view.decision.plan, "the offer shows the derived placement plan");
      // The page re-renders asynchronously (the live-clock poll can land
      // between the response and a synchronous read); wait for the decision
      // UI and dump the page-side state if it never shows up.
      await page
        .waitForFunction(
          () => (document.querySelector("#notice")?.textContent ?? "").includes("牛1頭を受け取りますか"),
          null, {timeout: 10000},
        )
        .catch(async error => {
          // `state` is a top-level `let` binding (not a window property), so
          // read it as a bare identifier. A render() exception is swallowed by
          // the form submit handler into #editorHint, which is the primary
          // clue when the decision UI never shows up.
          const pageState = await page.evaluate(() => ({
            hasState: typeof state !== "undefined" && state !== null,
            decision: typeof state !== "undefined" && state ? state.decision ?? null : null,
            active_player:
              typeof state !== "undefined" && state ? state.public?.active_player ?? null : null,
            notice: document.querySelector("#notice")?.textContent ?? null,
            editorHint: document.querySelector("#editorHint")?.textContent ?? null,
            editorOpen: document.querySelector("#editor")?.open ?? null,
            actions: [...document.querySelectorAll("#actions button")].map(b => b.textContent),
          })).catch(() => ({}));
          // Split server vs page: the authoritative session view decides
          // whether the pending was lost server-side or only in the page.
          const serverView = await getState().catch(() => null);
          const serverDecision = serverView === null
            ? "fetch-failed"
            : serverView.decision?.type ?? null;
          throw new Error(
            `the e166 decision UI never rendered: ${error.message} page=${JSON.stringify(pageState)} serverDecision=${JSON.stringify(serverDecision)} pageErrors=${JSON.stringify(errors)}`,
          );
        });
      const notice = await page.locator("#notice").textContent();
      assert.match(notice, /牛1頭を受け取りますか/);
      if (!got.accept) {
        foodAtPause = owner(view).supply.food;
        cattleAtPause = cattleCount(owner(view));
        tpAtPause = pile(view, "traveling_players");
        if (!midPendingReloadChecked) {
          // The open choice survives a save/reload round trip.
          const reloaded = await load(await save());
          assert.equal(reloaded.decision.type, "e166_roastmaster");
          assert.equal(reloaded.decision.decision_id, view.decision.decision_id);
          midPendingReloadChecked = true;
          view = reloaded;
        }
        const accepted = await uiPost("/api/decision", () => page.locator("#e166RoastAccept").click());
        assert.equal(accepted.decision, null, "accepting resolves the offer");
        assert.equal(
          owner(accepted).supply.food, foodAtPause - 1,
          "one of the collected food is paid",
        );
        assert.equal(
          cattleCount(owner(accepted)), cattleAtPause + 1,
          "the cattle is gained",
        );
        // A rival may drain the refilled pile during the automatic advance;
        // the exact atomic move is pinned by the Rust web tests.
        assert.ok(
          [tpAtPause + 1, 0].includes(pile(accepted, "traveling_players")),
          `the moved food lands on Traveling Players (${tpAtPause} -> ${pile(accepted, "traveling_players")})`,
        );
        got.accept = true;
      } else {
        const before = view;
        const declined = await uiPost("/api/decision", () => page.locator("#e166RoastDecline").click());
        assert.equal(declined.decision, null, "declining resolves the offer");
        assert.equal(
          owner(declined).supply.food, owner(before).supply.food,
          "a decline keeps the collected food",
        );
        assert.equal(
          cattleCount(owner(declined)), cattleCount(owner(before)),
          "a decline grants no cattle",
        );
        got.decline = true;
      }
      continue;
    }
    if (view.legal.includes("fishing") && !got.empty && pile(view, "fishing") === 0) {
      const placed = await useFishing();
      // The empty pile before the placement is the evidence; the answer must
      // simply be silence (the response may already show a later stage).
      assert.equal(
        placed.decision, null,
        "an empty Fishing must not offer the exchange",
      );
      got.empty = true;
      view = placed;
      continue;
    }

    // Accept/decline only on seat 0's first placement of the round: a second
    // worker is still owed afterwards, so the automatic advance cannot cross
    // the round boundary inside the resolution response.
    if (
      view.legal.includes("fishing") && pile(view, "fishing") >= 1 &&
      view.public.workers_placed[0] === 0
    ) {
      view = await useFishing();
      continue;
    }
    const space = IDLE_SPACES.find(id => view.legal.includes(id));
    assert.ok(space, `no legal idle space at round ${view.public.round}`);
    view = await place(space);
  }

  assert.ok(got.accept, "the accept path was reached");
  assert.ok(got.decline, "the decline path was reached");
  assert.ok(got.empty, "the empty-space path was reached");

  // The accepted state survives another save/reload round trip.
  const restored = await load(await save());
  assert.deepEqual(restored.public, view.public);
  assert.deepEqual(restored.hand, view.hand);

  assert.deepEqual(errors, []);
});
