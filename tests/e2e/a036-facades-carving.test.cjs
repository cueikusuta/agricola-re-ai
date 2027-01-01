"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {connectBrowser} = require("./support/browser.cjs");

const base = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";
const chrome = process.env.AGRICOLA_CHROME_BIN;

// A036 ファサード彫刻 (Facades Carving): on play, optionally exchange any
// number of food for 1 point each, capped at completed harvests.
const a036 = {
  id: "A036",
  kind: "minor_improvement",
  cost: [["clay", 2]],
  points: 0,
  effects: [{
    OnPlayExchange: {
      give: [{good: "food"}],
      receive: ["points"],
      give_is_cost: false,
      optional: true,
      cap: null,
    },
  }],
};
const filler = (kind, i) => ({
  id: `FILL_A036_${kind}_${i}`, kind, cost: [], points: 0, effects: [],
});
const card_set = {
  definitions: [
    a036,
    ...Array.from({length: 14}, (_, i) => filler("occupation", i)),
    ...Array.from({length: 13}, (_, i) => filler("minor_improvement", i)),
  ],
};
const feed = {
  priorities: ["stored_food", "joinery", "pottery", "basketry", "vegetables", "grain", "sheep", "boar", "cattle"],
  preserve_pairs_first: false,
};
const prefer = ["clay_pit", "day_laborer", "fishing", "reed_bank", "forest", "copse", "grove", "hollow", "lessons", "major_improvement"];

test("A036: playing it through the Web applies the capped food-for-points exchange", {
  timeout: 120000,
  todo: "A036 は交換の得点を card_points に加算し、検証が印刷点0との不一致（actor card_points inconsistent with played_cards delta）で /api/play を 400 拒否する",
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

  let view = await api("/api/new", {players: 2, seed: 1, budget: 1, card_set});
  assert.ok(view.hand.includes("A036"), "seed 1 deals A036 to the human");
  for (let guard = 0; guard < 300; guard++) {
    if (view.decision) throw new Error(`unexpected decision ${view.decision.type}`);
    if (view.harvest) {
      view = view.harvest.phase === "feeding"
        ? await api("/api/harvest", {feeding: feed})
        : await api("/api/harvest", {breeding: {births: []}});
      continue;
    }
    assert.equal(view.public.finished, false);
    const player = view.public.players[0];
    if (view.public.round >= 5 && player.supply.clay >= 2 && player.supply.food >= 1 &&
        view.legal.includes("meeting_place")) {
      break;
    }
    const space = prefer.find(id => view.legal.includes(id) && id !== "meeting_place");
    assert.ok(space, `no legal space at round ${view.public.round}`);
    view = await api("/api/play", {space, detail: "None"});
  }
  const before = view.public.players[0];
  assert.equal(before.supply.clay >= 2, true);
  assert.ok(before.supply.food >= 1, "at least one completed harvest allows one exchange");

  await page.goto(base);
  await page.waitForFunction(() => !!state && !busy);
  await openSpace("meeting_place");
  await page.locator("#minor").selectOption("A036");
  const played = await uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, `playing A036 was rejected: ${played.text}`);
  const after = played.view.public.players[0];
  assert.equal(after.supply.clay, before.supply.clay - 2);
  assert.equal(after.supply.food, before.supply.food - 1, "one completed harvest caps the exchange at 1");
  assert.equal((after.bonus_points || 0), (before.bonus_points || 0) + 1);
  assert.deepEqual(errors, []);
});
