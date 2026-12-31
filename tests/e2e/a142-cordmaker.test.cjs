"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {connectBrowser} = require("./support/browser.cjs");

const base = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";
const chrome = process.env.AGRICOLA_CHROME_BIN;

// A142 紐編み (Cord Maker): after any player takes 2+ reed from Reed Bank, the
// owner may either gain 1 grain or pay 2 food for 1 vegetable.
const a142 = {
  id: "A142",
  kind: "occupation",
  cost: [],
  points: 0,
  effects: [{OtherPlayerInterruptCard: {kind: "a142_cord_maker"}}],
};
const filler = (kind, i) => ({
  id: `FILL_A142_${kind}_${i}`, kind, cost: [], points: 0, effects: [],
});
const card_set = {
  definitions: [
    a142,
    ...Array.from({length: 14}, (_, i) => filler("occupation", i)),
    ...Array.from({length: 14}, (_, i) => filler("minor_improvement", i)),
  ],
};
const feed = {
  priorities: ["stored_food", "joinery", "pottery", "basketry", "vegetables", "grain", "sheep", "boar", "cattle"],
  preserve_pairs_first: false,
};
const safe = ["day_laborer", "fishing", "meeting_place", "grain_seeds", "farmland", "forest", "clay_pit", "copse", "grove", "hollow", "lessons", "major_improvement"];

test("A142: using Reed Bank with 2+ reed shows the owner's grain/vegetable choice", {
  timeout: 120000,
  todo: "A142 の効果選択は Web に選択 UI がなく、食料2以上あると自動で野菜交換（食料-2・野菜+1）してしまう（ChooseGain の Web 表示が未配線）",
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
  assert.ok(view.hand.includes("A142"), "seed 1 deals A142 to the human");
  assert.ok(view.legal.includes("lessons"));

  await page.goto(base);
  await page.waitForFunction(() => !!state && !busy);
  await openSpace("lessons");
  await page.locator("#occupation").selectOption("A142");
  const played = await uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  assert.ok(played.view.public.players[0].played_cards.includes("A142"));
  view = played.view;

  for (let guard = 0; guard < 200; guard++) {
    if (view.decision) throw new Error(`unexpected decision ${view.decision.type}`);
    if (view.harvest) {
      view = view.harvest.phase === "feeding"
        ? await api("/api/harvest", {feeding: feed})
        : await api("/api/harvest", {breeding: {births: []}});
      continue;
    }
    assert.equal(view.public.finished, false);
    const reed = view.public.accumulations.reed_bank || 0;
    if (view.legal.includes("reed_bank") && reed >= 2) break;
    const space = safe.find(id => view.legal.includes(id));
    assert.ok(space, `no safe space at round ${view.public.round}`);
    view = await api("/api/play", {space, detail: "None"});
  }
  const before = view.public.players[0];
  assert.ok((view.public.accumulations.reed_bank || 0) >= 2, "Reed Bank holds 2+ reed");

  await page.reload();
  await page.waitForFunction(() => !!state && !busy);
  await openSpace("reed_bank");
  const resolved = await uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(resolved.ok, true, resolved.text);
  const after = resolved.view.public.players[0];
  assert.ok(resolved.view.decision, `no choice offered for A142 (supply ${JSON.stringify(before.supply)} -> ${JSON.stringify(after.supply)})`);
  assert.deepEqual(errors, []);
});
