"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {connectBrowser} = require("./support/browser.cjs");

const base = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";
const chrome = process.env.AGRICOLA_CHROME_BIN;

// B149 屋外飼育人 (Open Air Farmer): on play remove 3 stables from the farm,
// pay 2 wood, and build one pasture covering exactly 2 farm spaces.
const b149 = {id: "B149", kind: "occupation", cost: [], points: 0, effects: ["OpenAirFarmer"]};
const filler = (kind, i) => ({
  id: `FILL_B149_${kind}_${i}`, kind, cost: [], points: 0, effects: [],
});
const card_set = {
  definitions: [
    b149,
    ...Array.from({length: 28}, (_, i) => filler("occupation", i)),
    ...Array.from({length: 28}, (_, i) => filler("minor_improvement", i)),
  ],
};
const feed = {
  priorities: ["stored_food", "joinery", "pottery", "basketry", "vegetables", "grain", "sheep", "boar", "cattle"],
  preserve_pairs_first: false,
};
const woodSpaces = ["forest", "copse", "grove"];
const gather = [...woodSpaces, "day_laborer", "fishing", "clay_pit", "reed_bank", "meeting_place", "grain_seeds", "farmland", "lessons", "hollow", "major_improvement"];
const idle = ["day_laborer", "fishing", "clay_pit", "reed_bank", "meeting_place", "grain_seeds", "farmland", "lessons", "forest", "copse", "grove", "hollow", "major_improvement"];

test("B149: playing it in the browser removes 3 stables, pays 2 wood and builds a 2-space pasture", {timeout: 120000}, async t => {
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
  assert.ok(view.hand.includes("B149"), "seed 1 deals B149 to the human");
  for (let guard = 0; guard < 300; guard++) {
    if (view.decision) throw new Error(`unexpected decision ${view.decision.type}`);
    if (view.harvest) {
      view = view.harvest.phase === "feeding"
        ? await api("/api/harvest", {feeding: feed})
        : await api("/api/harvest", {breeding: {births: []}});
      continue;
    }
    assert.equal(view.public.finished, false, "game should not finish before B149 is playable");
    const player = view.public.players[0];
    const stables = player.farm.filter(cell => cell.stable).length;
    if (stables >= 3 && player.supply.wood >= 2 && view.legal.includes("lessons")) break;
    let space = null;
    let detail = "None";
    if (stables < 3 && player.supply.wood >= 6 && view.legal.includes("farm_expansion")) {
      const cells = view.detail_hints?.farm_expansion?.stable_cells || [];
      if (cells.length >= 3) {
        space = "farm_expansion";
        detail = {Build: {rooms: [], stables: cells.slice(0, 3)}};
      }
    }
    if (!space) space = (stables < 3 ? gather : idle).find(id => view.legal.includes(id));
    assert.ok(space, `no legal space at round ${view.public.round}`);
    view = await api("/api/play", {space, detail});
  }
  const before = view.public.players[0];
  assert.equal(before.farm.filter(cell => cell.stable).length, 3);
  assert.ok(before.supply.wood >= 2);

  await page.goto(base);
  await page.waitForFunction(() => !!state && !busy);
  await openSpace("lessons");
  await page.locator("#occupation").selectOption("B149");
  const played = await uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  const after = played.view.public.players[0];
  assert.ok(after.played_cards.includes("B149"));
  assert.equal(after.farm.filter(cell => cell.stable).length, 0, "3 stables returned to the supply");
  assert.equal(after.supply.wood, before.supply.wood - 2, "exactly 2 wood paid");
  assert.equal(after.pastures.length, 1, "one new pasture");
  assert.equal(after.pastures[0].cells.length, 2, "the pasture covers exactly two spaces");
  assert.equal(after.pastures[0].animal, null);
  assert.deepEqual(errors, []);
});
