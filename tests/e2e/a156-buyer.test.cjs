"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {connectBrowser} = require("./support/browser.cjs");

const base = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";
const chrome = process.env.AGRICOLA_CHROME_BIN;

// A156 買い付け人 (Buyer): when another player uses Reed Bank, a Quarry, Sheep
// Market or Pig Market, the owner may pay that player 1 food to take 1 of the
// same item from the common stock.
const a156 = {
  id: "A156",
  kind: "occupation",
  cost: [],
  points: 0,
  effects: [{OtherPlayerInterruptCard: {kind: "a156_buyer"}}],
};
const filler = (kind, i) => ({
  id: `FILL_A156_${kind}_${i}`, kind, cost: [], points: 0, effects: [],
});
const card_set = {
  definitions: [
    a156,
    ...Array.from({length: 28}, (_, i) => filler("occupation", i)),
    ...Array.from({length: 28}, (_, i) => filler("minor_improvement", i)),
  ],
};
const feed = {
  priorities: ["stored_food", "joinery", "pottery", "basketry", "vegetables", "grain", "sheep", "boar", "cattle"],
  preserve_pairs_first: false,
};
const eligible = new Set(["reed_bank", "western_quarry", "eastern_quarry", "sheep_market", "pig_market"]);
const safe = ["day_laborer", "fishing", "meeting_place", "grain_seeds", "farmland", "forest", "clay_pit", "copse", "grove", "hollow", "lessons", "major_improvement"];

test("A156: another player's eligible accumulation use offers the browser buyer choice", {
  timeout: 120000,
  todo: "A156 の a156_buyer 決定は LiveWebRoundBoundary の適用中に既定の辞退で自動解決され、CPU が対象スペースを使っても Web に選択が表示されない",
}, async t => {
  const browser = await connectBrowser({
    ...(chrome ? {executablePath: chrome} : {channel: "chrome"}), headless: true,
  });
  t.after(() => browser.close());
  const page = await browser.newPage({locale: "ja-JP", viewport: {width: 1280, height: 850}});
  page.setDefaultTimeout(12000);
  const errors = [];
  page.on("pageerror", error => errors.push(error.message));

  async function api(path, data) {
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
    return {ok: response.ok(), status: response.status(), text, view: response.ok() ? JSON.parse(text) : null};
  }
  async function openSpace(space) {
    const tile = page.locator(`#actions button[data-space="${space}"]`);
    for (let i = 0; i < 12 && !await tile.isVisible(); i++) {
      const next = page.locator("#actionNav").getByRole("button", {name: "次へ", exact: true});
      await next.click();
    }
    assert.equal(await tile.isVisible(), true, `${space} should be offered`);
    await tile.click();
  }

  let view = await api("/api/new", {players: 4, seed: 1, budget: 1, card_set});
  assert.ok(view.hand.includes("A156"), "seed 1 deals A156 to the human");
  assert.ok(view.legal.includes("lessons"));

  await page.goto(base);
  await page.waitForFunction(() => !!state && !busy);
  await openSpace("lessons");
  await page.locator("#occupation").selectOption("A156");
  const played = await uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  assert.ok(played.view.public.players[0].played_cards.includes("A156"));
  view = played.view;

  let trigger = null;
  for (let guard = 0; guard < 150 && !trigger; guard++) {
    if (view.decision) {
      trigger = {decision: view.decision, round: view.public.round};
      break;
    }
    if (view.harvest) {
      view = view.harvest.phase === "feeding"
        ? await api("/api/harvest", {feeding: feed})
        : await api("/api/harvest", {breeding: {births: []}});
      continue;
    }
    assert.equal(view.public.finished, false, "game finished before an eligible CPU space was used");
    const space = safe.find(id => view.legal.includes(id));
    assert.ok(space, `no safe human space at round ${view.public.round}`);
    const next = await api("/api/play", {space, detail: "None"});
    const otherUse = (next.last_actions || [])
      .find(action => action.player !== 0 && eligible.has(action.space));
    if (otherUse && next.decision) {
      assert.equal(next.decision.type, "a156_buyer");
      assert.ok(next.decision.decision_id);
      trigger = {decision: next.decision, round: view.public.round, space: otherUse.space};
    } else if (otherUse) {
      trigger = {decision: next.decision, round: view.public.round, space: otherUse.space, missing: true};
    }
    view = next;
  }
  assert.ok(trigger, "another player should use an eligible accumulation space");
  assert.equal(trigger.decision?.type, "a156_buyer",
    `no buyer offer after another player used ${trigger.space} at round ${trigger.round} (decision=${JSON.stringify(trigger.decision)})`);
  assert.deepEqual(errors, []);
});
