// baseline round-trip measurement marker
"use strict";

// M11 / Issue #104 (with #155): the draft foundation exercised through the
// rendered Japanese UI only.
//
// Scope of this file:
//   * the implemented ("verified basic") pool is used with explicit ruleset
//     parameters, and modes it cannot supply are refused rather than padded;
//   * every pick is made with the rendered `#draftOffered` buttons and
//     `#draftConfirm`, then the game is started from the draft hand;
//   * a mid-draft reload restores the same phase, offers, picks and observation
//     history;
//   * all three draft AI baselines are selectable and reported;
//   * the observation payload the browser receives contains no other seat's
//     hand, packet or draft seed.
//
// `state.draft` is read only to detect phases and to inspect what the server
// sent the browser. No game or draft mutation is made through `fetch`.
const { test } = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const {connectBrowser} = require("./support/browser.cjs");
const {resetSession} = require("./support/session.cjs");

const baseUrl = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";

async function startDraft(page, options) {
  await page.goto(baseUrl);
  // A matching status line may belong to the previous session. The server may
  // already be holding a completed draft with the same mode; do not count that
  // stale DOM as proof that the new POST has finished and been rendered.
  const responsePromise = page.waitForResponse(response =>
    new URL(response.url()).pathname === "/api/draft/new"
      && response.request().method() === "POST", { timeout: 15000 });
  await page.waitForFunction(options => {
    const field = selector => document.querySelector(selector);
    if (!field("#draftNew").onclick) return false;
    field("#draftMode").value = options.mode;
    field("#draftPlayers").value = String(options.players);
    field("#draftSeed").value = String(options.seed);
    field("#draftDirOcc").value = options.dirOcc;
    field("#draftDirMinor").value = options.dirMinor;
    field("#draftOccFirst").checked = options.occFirst;
    field("#draftPool").value = options.pool;
    field("#draftAi").value = options.ai;
    field("#draftNew").click();
    return true;
  }, {
    mode: options.mode,
    players: options.players || 2,
    seed: options.seed,
    dirOcc: options.dirOcc || "right",
    dirMinor: options.dirMinor || "right",
    occFirst: options.occFirst !== false,
    pool: options.pool || "implemented",
    ai: options.ai || "card_value"
  });
  const response = await responsePromise;
  if (options.expectError) {
    assert.equal(response.ok(), false, "the unsupported mode is rejected");
    // A refused draft leaves the previous session untouched; the reason is
    // reported through the alert/notice line, not the draft status line.
    await page.waitForFunction(pattern => {
      const text = (document.querySelector("#notice")?.textContent || "") + " "
        + (document.querySelector("#alert")?.textContent || "");
      return new RegExp(pattern).test(text);
    }, options.errorPattern, { timeout: 15000 });
    return;
  }
  assert.equal(response.ok(), true, "the draft/new request succeeded");
  await page.waitForFunction(expected => {
    const d = state?.draft;
    return !busy && d?.mode === expected.mode
      && d.ai === expected.ai
      && d.pool_kind === expected.pool
      && d.player_count === expected.players
      && d.direction_occupation === expected.dirOcc
      && d.direction_minor === expected.dirMinor
      && d.occupation_phase_first === expected.occFirst
      && (document.querySelector("#draftStatus")?.textContent || "").includes("方式 " + expected.mode);
  }, {
    mode: options.mode,
    ai: options.ai || "card_value",
    pool: options.pool || "implemented",
    players: options.players || 2,
    dirOcc: options.dirOcc || "right",
    dirMinor: options.dirMinor || "right",
    occFirst: options.occFirst !== false
  }, { timeout: 15000 });
}

async function draftView(page) {
  return page.evaluate(() => state.draft);
}

async function clickInPage(page, selector) {
  await page.waitForFunction(selector => {
    const element = document.querySelector(selector);
    if (!element || element.disabled) return false;
    element.click();
    return true;
  }, selector);
}

async function textIn(page, selector) {
  return page.evaluate(selector => document.querySelector(selector).innerText, selector);
}

// Pick the round's cards with the rendered buttons and confirm, then wait for
// the status line to move on. Returns true when the draft is already complete.
async function takeOneRound(page) {
  const before = await page.evaluate(() => {
    const draft = state && state.draft;
    if (!draft || draft.complete) return { done: true };
    const required = draft.active_kind
      ? [draft.active_kind]
      : ["occupation", "minor_improvement"];
    for (const kind of required) {
      const domKind = kind === "minor_improvement" ? "minor" : kind;
      const button = document.querySelector(
        `#draftOffered button[data-kind="${domKind}"]:not([disabled])`);
      if (!button) return { error: "候補がありません: " + kind };
      button.click();
    }
    const status = document.querySelector("#draftStatus").innerText;
    document.querySelector("#draftConfirm").click();
    return { status };
  });
  if (before.error) throw new Error(before.error);
  if (before.done) return true;
  await page.waitForFunction(previous =>
    (document.querySelector("#draftStatus")?.textContent || "") !== previous, before.status);
  return false;
}

async function finishDraft(page, guard = 40) {
  for (let step = 0; step < guard; step++) {
    if (await takeOneRound(page)) return draftView(page);
  }
  throw new Error("draft did not finish within " + guard + " UI rounds");
}

// Click one ordinary resource space and submit its detail dialog.
async function takeSimpleAction(page) {
  const simple = ["森林", "粘土坑", "葦", "漁", "日雇い", "穀物", "野菜", "採石場", "林", "林地", "粘土の採取"];
  await page.waitForFunction(() => Boolean(document.querySelector("#actions button")),
    null, { timeout: 20000 });
  for (const name of simple) {
    const opened = await page.evaluate(name => {
      const button = [...document.querySelectorAll("#actions button")]
        .find(button => button.textContent.includes(name));
      if (!button || button.disabled) return false;
      button.click();
      return true;
    }, name);
    if (!opened) continue;
    const response = page.waitForResponse(response =>
      new URL(response.url()).pathname === "/api/play"
        && response.request().method() === "POST", { timeout: 15000 });
    await page.waitForFunction(() => {
      const editor = document.querySelector("#editor");
      const confirm = document.querySelector("#confirm");
      if (!editor.open || !confirm || confirm.disabled) return false;
      confirm.click();
      return true;
    });
    if ((await response).ok()) {
      await page.waitForFunction(() => !document.querySelector("#editor").open,
        null, { timeout: 15000 });
      return name;
    }
    await page.evaluate(() => document.querySelector("#cancel")?.click());
    await page.waitForFunction(() => !document.querySelector("#editor").open).catch(() => {});
  }
  return null;
}

/// All object keys in a JSON value, so a leaked field can be detected by name
/// instead of by a fragile substring search.
function collectKeys(value, into = new Set()) {
  if (Array.isArray(value)) {
    for (const item of value) collectKeys(item, into);
  } else if (value && typeof value === "object") {
    for (const [key, item] of Object.entries(value)) {
      into.add(key);
      collectKeys(item, into);
    }
  }
  return [...into];
}

test("Issue #104: verified draft pool and draft-to-game path in the browser", async (t) => {
  await resetSession();
  const browser = await connectBrowser({ channel: "chrome", headless: true });
  t.after(() => browser.close());
  const page = await browser.newPage({ viewport: { width: 1280, height: 800 }, locale: "ja-JP" });
  const browserErrors = [];
  page.on("pageerror", error => browserErrors.push(error.message));

  async function scenario(name, run) {
    await t.test(name, async () => {
      try {
        await run();
      } catch (error) {
        fs.mkdirSync("artifacts", { recursive: true });
        const safe = name.replace(/[^A-Za-z0-9_-]/g, "_");
        await page.screenshot({ path: "artifacts/draft-verified-" + safe + ".png", fullPage: true })
          .catch(() => {});
        fs.writeFileSync("artifacts/draft-verified-" + safe + "-error.txt",
          String(error.stack || error) + "\nBrowser errors: " + browserErrors.join("\n"));
        throw error;
      }
    });
  }

  await scenario("verified_pool_7_7_all_picks_then_game_start", async () => {
    await startDraft(page, { mode: "draft_7_7", seed: 606, ai: "card_value" });
    const status = await textIn(page, "#draftStatus");
    assert.match(status, /実装済みカード/);
    // The explicitly chosen conventions must be visible to the player.
    assert.match(status, /人数 2人/);
    assert.match(status, /受渡 職業:右へ 小進歩:右へ/);
    assert.match(status, /初回スタート/);
    assert.match(status, /順序:職業→小進歩/);
    assert.match(status, /implemented-clockwise-v1/);

    const completed = await finishDraft(page);
    assert.equal(completed.complete, true);
    assert.equal(completed.own_final_hands.occupations.length, 7);
    assert.equal(completed.own_final_hands.minors.length, 7);
    assert.match(await textIn(page, "#draftStatus"), /完了/);

    // Observation history: what this seat saw, picked and passed stays visible.
    await clickInPage(page, "#draftLog details summary");
    const history = await page.evaluate(() =>
      [...document.querySelectorAll("#draftHistoryEntries li")].map(li => li.textContent));
    assert.ok(history.some(line => line.includes("見た束")), "seen packets are recorded");
    assert.ok(history.some(line => line.includes("自分の選択")), "own picks are recorded");
    assert.ok(history.some(line => line.includes("渡した束")), "passed packets are recorded");
    assert.ok(history.length >= 14, "every round contributes to the history");

    await clickInPage(page, "#draftStartGame");
    await page.waitForFunction(() => Boolean(state && state.draft && state.draft.game_started),
      null, { timeout: 20000 });
    assert.equal(await page.evaluate(() => state.public.start_player), completed.start_player);
    assert.match(await textIn(page, "#turn"), /ラウンド 1\/14・1Pの手番/);

    const hand = await page.evaluate(() => [...state.hand].sort());
    const drafted = [...completed.own_final_hands.occupations,
      ...completed.own_final_hands.minors].sort();
    assert.deepEqual(hand, drafted, "the game hand is exactly the drafted 7 + 7");

    // The opponent's drafted cards stay private after the game starts.
    await page.evaluate(() => document.querySelectorAll("#tabs button")[1].click());
    assert.equal((await textIn(page, "#hand")).trim(), "手札: 非公開");
    await page.evaluate(() => document.querySelectorAll("#tabs button")[0].click());

    const before = await page.evaluate(() => state.public.workers_placed[0]);
    const acted = await takeSimpleAction(page);
    assert.ok(acted, "a board action is accepted after a verified draft");
    const after = await page.evaluate(() => state.public.workers_placed[0]);
    assert.ok(after > before, "the human worker was placed through the UI");
  });

  await scenario("shared_pool_starts_both_draft_formats_at_four_seats", async () => {
    for (const mode of ["draft_7_7", "draft_10_7_simultaneous"]) {
      await startDraft(page, {mode, players:4, seed:607, pool:"implemented"});
      const view = await draftView(page);
      assert.equal(view.player_count, 4);
      assert.equal(view.mode, mode);
      assert.equal(view.pool_kind, "implemented");
    }
  });

  await scenario("clockwise_direction_and_phase_order_are_reported", async () => {
    await startDraft(page, {
      mode: "draft_7_7", seed: 609, dirOcc: "right", dirMinor: "right",
      occFirst: false, pool: "test_fixture", ai: "synergy"
    });
    const status = await textIn(page, "#draftStatus");
    assert.match(status, /受渡 職業:右へ 小進歩:右へ/);
    assert.match(status, /順序:小進歩→職業/);
    assert.match(status, /CPU:synergy/);
    // The first phase follows the explicit order, not a hard-coded default.
    assert.equal((await draftView(page)).active_kind, "minor_improvement",
      "the explicit minor-first order is the one being drafted");
  });

  await scenario("mid_draft_reload_restores_phase_offers_and_history", async () => {
    await startDraft(page, { mode: "draft_7_7", seed: 610, pool: "test_fixture", ai: "random" });
    for (let round = 0; round < 4; round++) await takeOneRound(page);
    const before = await draftView(page);
    assert.equal(before.complete, false);
    assert.ok(before.history.length >= 4, "several observation events already recorded");

    await page.reload();
    await page.waitForFunction(expected =>
      Boolean(state && state.draft) && state.draft.request_token === expected, before.request_token);
    const after = await draftView(page);
    // The whole public observation must survive the reload unchanged.
    assert.equal(after.request_token, before.request_token);
    assert.equal(after.start_player, before.start_player);
    assert.equal(after.phase, before.phase);
    assert.equal(after.round, before.round);
    assert.equal(after.active_kind, before.active_kind);
    assert.deepEqual(after.own_picked, before.own_picked);
    assert.deepEqual(after.offered_occupation, before.offered_occupation);
    assert.deepEqual(after.offered_minor, before.offered_minor);
    assert.deepEqual(after.history, before.history);
    assert.deepEqual(after.hand_counts, before.hand_counts);

    const completed = await finishDraft(page);
    assert.equal(completed.complete, true);
    assert.equal(completed.own_final_hands.occupations.length, 7);
    assert.equal(completed.own_final_hands.minors.length, 7);
  });

  await scenario("every_draft_ai_baseline_runs_and_observation_hides_private_data", async () => {
    for (const ai of ["random", "card_value", "synergy"]) {
      await startDraft(page, { mode: "deal_7", seed: 611, pool: "test_fixture", ai });
      await page.waitForFunction(() => Boolean(state && state.draft && state.draft.complete));
      const view = await draftView(page);
      assert.equal(view.ai, ai, "the chosen draft baseline is the one in use");
      assert.equal(view.own_final_hands.occupations.length, 7);
      assert.equal(view.hand_counts.length, 2, "one public count per seat");

      const keys = collectKeys(view);
      for (const forbidden of ["seed", "packets", "discarded_private", "private_seed",
        "hidden_round_deck", "hands", "final_hands"]) {
        assert.ok(!keys.includes(forbidden),
          "the browser observation must not expose " + forbidden);
      }
      const serialized = JSON.stringify(view);
      const otherSeatCards = serialized.match(/"(FIX|A|B|C|D|E)[A-Z0-9-]+"/g) || [];
      assert.ok(otherSeatCards.length > 0, "the viewer's own cards are still visible");
    }
  });

  assert.deepEqual(browserErrors, [], "no uncaught JavaScript exceptions");
});
