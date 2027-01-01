"use strict";
const { test } = require("node:test");
const assert = require("node:assert/strict");
const {connectBrowser} = require("./support/browser.cjs");

const base = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";
const starter = "D097";
const harmless = [
  "day_laborer", "fishing", "traveling_players", "grain_seeds", "reed_bank",
  "clay_pit", "forest", "copse", "grove", "hollow", "resource_market",
];

test("D097: a legally dealt Begging Student can play or decline before manual harvest", async () => {
  const browser = await connectBrowser({ channel: "chrome", headless: true });
  try {
    const page = await browser.newPage({ locale: "ja-JP" });
    await page.goto(base);
    await page.waitForFunction(() => !!state && !document.querySelector("#new").disabled);
    async function api(path, data) {
      const response = await page.request.post(new URL(path, base).href, { data });
      assert.equal(response.ok(), true, await response.text());
      return response.json();
    }
    const standard = await api("/api/new", { players: 4, seed: 42, budget: 1, preset: "implemented" });
    const student = standard.card_definitions.find(card => card.id === starter);
    assert.ok(student, "D097 must come from the real four-player registry");
    const blocker = { Prerequisite: { rule: { minimum_round: 14 } } };
    function filler(kind, i) {
      return { id: `STUDENT_${kind}_${i}`, kind, cost: [], points: 0, effects: [blocker] };
    }
    const occupations = Array.from({ length: 27 }, (_, i) => filler("occupation", i));
    const minors = Array.from({ length: 28 }, (_, i) => filler("minor_improvement", i));
    const card_set = { definitions: [student, ...occupations, ...minors] };
    const reset = seed => api("/api/new", { players: 4, seed, budget: 1, card_set });
    let seed, view;
    for (let candidate = 1; candidate <= 32; candidate++) {
      const dealt = await reset(candidate);
      if (dealt.hand.includes(starter)) {
        seed = candidate;
        view = dealt;
        break;
      }
    }
    assert.ok(view, "could not find a deterministic ordinary D097 deal");
    const apprentice = occupations.find(card => view.hand.includes(card.id));
    assert.ok(apprentice, "human's dealt hand contains filler occupations");
    // Enable only one card that is already in seat 0's dealt hand. The reset
    // uses the same IDs, order and seed, so it does not change any dealt hand.
    // Other seats cannot occupy Lessons by playing one of these test fillers.
    apprentice.effects = [];
    view = await reset(seed);
    assert.ok(view.hand.includes(apprentice.id));
    assert.ok(view.hand.includes(starter));
    assert.ok(view.legal.includes("lessons"));
    const initialBegging = view.public.players[0].begging;
    view = await api("/api/play", {
      space: "lessons", detail: { PlayOccupation: { card_id: starter } },
    });
    assert.ok(view.public.players[0].played_cards.includes(starter));
    assert.equal(view.public.players[0].begging, initialBegging + 1);
    for (let steps = 0; steps < 12 && !view.decision; steps++) {
      assert.ok(view.public.round <= 4 && !view.harvest, "offer precedes first feeding");
      const space = harmless.find(id => view.legal.includes(id));
      assert.ok(space, `ordinary resource action unavailable at round ${view.public.round}`);
      view = await api("/api/play", { space, detail: "None" });
    }
    // A regular returning-home offer in rounds 1-3 would fail here.
    assert.equal(view.decision?.source_card, starter);
    assert.equal(view.public.round, 4);
    assert.equal(view.decision?.type, "night_school");
    assert.ok(view.decision.options.some(choice => choice.card_id === apprentice.id));

    const post = (r, path) => new URL(r.url()).pathname === path && r.request().method() === "POST";
    async function clickAndRead(path, click) {
      const [response] = await Promise.all([page.waitForResponse(r => post(r, path)), click()]);
      assert.equal(response.ok(), true, await response.text());
      return response.json();
    }
    const save = async () => Buffer.from((await clickAndRead("/api/save", () =>
      page.locator("#saveGame").click())).save_text);
    const load = buffer => clickAndRead("/api/load", () =>
      page.locator("#loadGame").setInputFiles({ name: "d097.json", mimeType: "application/json", buffer }));

    await page.reload();
    await page.waitForFunction(() => state?.decision?.type === "night_school");
    assert.match(await page.locator("#notice").textContent(), /無心する学生.*職業コストなし/);
    const waiting = await save();
    for (const accept of [true, false]) {
      const before = await load(waiting);
      assert.equal(before.decision.type, "night_school");
      assert.deepEqual(before.public.returning_home, view.public.returning_home);
      assert.equal(before.decision.source_card, starter);
      await page.waitForFunction(id => state?.decision?.decision_id === id, before.decision.decision_id);
      const answer = page.locator("#actions").getByRole("button", {
        name: accept ? apprentice.id : "辞退する", exact: true,
      });
      const feeding = await clickAndRead("/api/decision", () => answer.click());
      assert.equal(feeding.public.players[0].played_cards.includes(apprentice.id), accept);
      assert.equal(feeding.public.players[0].supply.food, before.public.players[0].supply.food);
      assert.equal(feeding.hand.includes(apprentice.id), !accept);
      assert.equal(feeding.public.players[0].begging, initialBegging + 1);
      assert.equal(feeding.harvest.phase, "feeding");
      assert.equal(feeding.decision, null, "feeding must not be covered by another decision");
      // The existing Web save policy rejects an intermediate feeding editor.
      const blockedSave = await page.request.post(new URL("/api/save", base).href, { data: {} });
      assert.equal(blockedSave.status(), 400);
      async function confirmHarvest() {
        await page.locator("#actions").getByRole("button", { name: "収穫の詳細を指定" }).click();
        return clickAndRead("/api/harvest", () => page.locator("#confirm").click());
      }
      const breeding = await confirmHarvest();
      assert.equal(breeding.harvest.phase, "breeding");
      assert.equal(breeding.decision, null, "breeding must not be covered by another decision");
      const next = await confirmHarvest();
      assert.equal(next.public.round, 5);
      assert.equal(next.harvest, null);
      const reloaded = await load(await save());
      assert.deepEqual(reloaded.public, next.public);
      assert.deepEqual(reloaded.hand, next.hand);
    }
  } finally {
    await browser.close();
  }
});
