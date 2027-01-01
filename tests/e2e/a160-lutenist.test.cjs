"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {connectBrowser} = require("./support/browser.cjs");

const base = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";
const chrome = process.env.AGRICOLA_CHROME_BIN;

// A160 リュート奏者 (Lutenist): when another player uses Traveling Players,
// gain 1 food and 1 wood, then optionally pay 2 food for 1 vegetable.
const a160 = {
  id: "A160",
  kind: "occupation",
  cost: [],
  points: 0,
  effects: [{OtherPlayerInterruptCard: {kind: "a160_lute_player"}}],
};
const filler = (kind, i) => ({
  id: `FILL_A160_${kind}_${i}`, kind, cost: [], points: 0, effects: [],
});
const card_set = {
  definitions: [
    a160,
    ...Array.from({length: 28}, (_, i) => filler("occupation", i)),
    ...Array.from({length: 28}, (_, i) => filler("minor_improvement", i)),
  ],
};
const feed = {
  priorities: ["stored_food", "joinery", "pottery", "basketry", "vegetables", "grain", "sheep", "boar", "cattle"],
  preserve_pairs_first: false,
};
const neutral = ["clay_pit", "reed_bank", "farmland", "meeting_place", "grain_seeds"];
const fallback = ["fishing", "day_laborer"];
const neutralSpaces = new Set(neutral);

test("A160: another player's Traveling Players pays the owner food and wood", {timeout: 120000}, async t => {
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
  assert.ok(view.hand.includes("A160"), "seed 1 deals A160 to the human");
  assert.ok(view.legal.includes("lessons"));

  await page.goto(base);
  await page.waitForFunction(() => !!state && !busy);
  await openSpace("lessons");
  await page.locator("#occupation").selectOption("A160");
  const played = await uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  assert.ok(played.view.public.players[0].played_cards.includes("A160"));
  view = played.view;

  let triggered = null;
  for (let guard = 0; guard < 200 && !triggered; guard++) {
    if (view.decision) throw new Error(`unexpected decision ${view.decision.type}`);
    if (view.harvest) {
      view = view.harvest.phase === "feeding"
        ? await api("/api/harvest", {feeding: feed})
        : await api("/api/harvest", {breeding: {births: []}});
      continue;
    }
    assert.equal(view.public.finished, false, "game finished before another player used Traveling Players");
    const space = neutral.find(id => view.legal.includes(id))
      || fallback.find(id => view.legal.includes(id));
    assert.ok(space, `no legal ordinary space at round ${view.public.round}`);
    const before = structuredClone(view.public.players[0].supply);
    const round = view.public.round;
    const next = await api("/api/play", {space, detail: "None"});
    const actions = next.last_actions || [];
    const travelers = actions.filter(a => a.space === "traveling_players" && a.player !== 0);
    if (travelers.length) {
      assert.ok(neutralSpaces.has(space), `human action ${space} must not alter food/wood/vegetable`);
      triggered = {round, space, before, after: next.public.players[0].supply, by: travelers[0].player};
    }
    view = next;
  }
  assert.ok(triggered, "another player should use Traveling Players within the game");

  // Implementation policy: mandatory 1 food + 1 wood, then buys 1 vegetable for
  // 2 food whenever the owner can afford it after the gain.
  let expectedFood = triggered.before.food + 1;
  let expectedVegetable = triggered.before.vegetable;
  if (expectedFood >= 2) {
    expectedFood -= 2;
    expectedVegetable += 1;
  }
  assert.equal(triggered.after.food, expectedFood, `round ${triggered.round} food`);
  assert.equal(triggered.after.wood, triggered.before.wood + 1, `round ${triggered.round} wood`);
  assert.equal(triggered.after.vegetable, expectedVegetable, `round ${triggered.round} vegetable`);

  await page.reload();
  await page.waitForFunction(() => !!state && !busy);
  assert.ok(await page.evaluate(() => state.public.players[0].played_cards.includes("A160")));
  assert.deepEqual(errors, []);
});
