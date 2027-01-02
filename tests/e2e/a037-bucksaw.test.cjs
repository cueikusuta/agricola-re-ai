"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {connectBrowser} = require("./support/browser.cjs");

const base = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";
const chrome = process.env.AGRICOLA_CHROME_BIN;

// A037 大枠のこぎり (Bucksaw): after each renovation, the owner may pay 1 wood
// for 1 grain and 1 bonus point.
const a037 = {
  id: "A037",
  kind: "minor_improvement",
  cost: [["wood", 1]],
  points: 0,
  effects: [{
    AfterRenovationOptionalExchange: {
      give: "wood", give_amount: 1, receive: "grain", receive_amount: 1, bonus_points: 1,
    },
  }],
};
const filler = (kind, i) => ({
  id: `FILL_A037_${kind}_${i}`, kind, cost: [], points: 0, effects: [],
});
const card_set = {
  definitions: [
    a037,
    ...Array.from({length: 14}, (_, i) => filler("occupation", i)),
    ...Array.from({length: 13}, (_, i) => filler("minor_improvement", i)),
  ],
};
const feed = {
  priorities: ["stored_food", "joinery", "pottery", "basketry", "vegetables", "grain", "sheep", "boar", "cattle"],
  preserve_pairs_first: false,
};
const prefer = [
  "clay_pit", "reed_bank", "forest", "day_laborer", "fishing", "meeting_place",
  "grain_seeds", "farmland", "lessons", "sheep_market", "copse", "grove", "hollow",
];

test("A037: a renovation offers the paid exchange in the browser and pays it", {timeout: 120000}, async t => {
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
      assert.equal(await next.isEnabled(), true, `${space} should be reachable in the action pager`);
      await next.click();
    }
    assert.equal(await tile.isVisible(), true, `${space} should be offered`);
    await tile.click();
  }

  let view = await api("/api/new", {players: 2, seed: 1, budget: 1, card_set});
  assert.ok(view.hand.includes("A037"), "seed 1 deals A037 to the human");
  view = await api("/api/play", {space: "forest", detail: "None"});
  assert.ok(view.public.players[0].supply.wood >= 1);

  await page.goto(base);
  await page.waitForFunction(() => !!state && !busy);
  await openSpace("meeting_place");
  await page.locator("#minor").selectOption("A037");
  const played = await uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  assert.ok(played.view.public.players[0].played_cards.includes("A037"));
  view = played.view;

  for (let guard = 0; guard < 300; guard++) {
    if (view.decision) throw new Error(`unexpected decision ${view.decision.type}`);
    if (view.harvest) {
      view = view.harvest.phase === "feeding"
        ? await api("/api/harvest", {feeding: feed})
        : await api("/api/harvest", {breeding: {births: []}});
      continue;
    }
    assert.equal(view.public.finished, false, "game should not finish before the renovation");
    const player = view.public.players[0];
    if (view.public.round >= 6 && view.legal.includes("house_redevelopment") &&
        player.supply.clay >= 2 && player.supply.reed >= 1 && player.supply.wood >= 1) {
      break;
    }
    const space = prefer.find(id => view.legal.includes(id) && id !== "house_redevelopment");
    assert.ok(space, `no ordinary space available at round ${view.public.round}: ${view.legal}`);
    view = await api("/api/play", {space, detail: "None"});
  }
  const before = view.public.players[0];
  assert.ok(view.legal.includes("house_redevelopment"), "renovation space is available");
  assert.ok(before.played_cards.includes("A037"));

  await page.reload();
  await page.waitForFunction(() => !!state && !busy);
  await openSpace("house_redevelopment");
  const tender = page.locator("#renovationTender");
  if (await tender.count() && await tender.isVisible() && !await tender.inputValue()) {
    await tender.selectOption("reed");
  }
  const renovation = await uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(renovation.ok, true, renovation.text);
  assert.equal(renovation.view.decision?.type, "a037_renovation_exchange");
  assert.equal(renovation.view.decision.source_card, "A037");
  await page.waitForFunction(() => state?.decision?.type === "a037_renovation_exchange" && !busy);
  assert.match(await page.locator("#notice").textContent(), /木材1.*小麦1.*ボーナス点1/);

  const accepted = await uiPost("/api/decision", () =>
    page.getByRole("button", {name: "交換する", exact: true}).click());
  assert.equal(accepted.ok, true, accepted.text);
  assert.equal(accepted.view.decision, null);
  const after = accepted.view.public.players[0];
  assert.equal(after.house, "clay", "the renovation itself still happens");
  assert.equal(after.supply.wood, before.supply.wood - 1);
  assert.equal(after.supply.grain, before.supply.grain + 1);
  assert.equal((after.bonus_points || 0), (before.bonus_points || 0) + 1);
  assert.deepEqual(errors, []);
});
