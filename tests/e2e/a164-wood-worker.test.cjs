"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {connectBrowser} = require("./support/browser.cjs");

const base = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";
const chrome = process.env.AGRICOLA_CHROME_BIN;
const woodSpaces = ["forest", "grove", "copse"];
// Taking the start marker first keeps a wood space free for the next round.
const idleSpaces = [
  "meeting_place", "day_laborer", "fishing", "traveling_players",
  "grain_seeds", "reed_bank", "clay_pit", "hollow",
];
const take = "木材1を羊1頭に交換する";
const decline = "辞退する";
const cancel = "この手を取り消す";

const owner = view => view.public.players[0];
const pile = (view, space) => view.public.accumulations[space] ?? 0;
// Two wood let A108 and A164 each return one.
const freeWood = view => woodSpaces.find(space => view.legal.includes(space) && pile(view, space) >= 2);
const idle = view => [idleSpaces.find(space => view.legal.includes(space))];
const occupation = card_id => ["lessons", {PlayOccupation: {card_id}}];
// With a second worker still to place, neither a round refill nor a harvest
// can follow the wood space, so the returned wood stays visible on it.
const ready = view => view.public.workers_placed[0] === 0 && Boolean(freeWood(view));

test("A164: the owner sees where the sheep goes before exchanging wood", {timeout: 120000}, async t => {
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
    name: "a164.json", mimeType: "application/json", buffer: Buffer.from(text),
  }));
  const press = name => uiPost("/api/decision", () =>
    page.locator("#actions").getByRole("button", {name, exact: true}).click());

  async function finishHarvest(view) {
    await page.reload();
    await page.waitForFunction(phase => state?.harvest?.phase === phase && !busy, view.harvest.phase);
    while (view.harvest) {
      await page.getByRole("button", {name: "収穫の詳細を指定", exact: true}).click();
      view = await uiPost("/api/harvest", () => page.locator("#confirm").click());
    }
    return view;
  }

  // Ordinary placements only: `choose` works towards `done`, and wood taken on
  // the way keeps all of its wood. Returns the save, or null if out of reach.
  async function reach(view, done, choose) {
    for (let step = 0; step < 30; step++) {
      if (view.harvest) {
        view = await finishHarvest(view);
      } else if (view.decision) {
        assert.equal(view.decision.type, "a164_exchange");
        view = await api("/api/decision", {decision_id: view.decision.decision_id, a164_exchange: false});
      } else if (ready(view) && done(owner(view))) {
        return save();
      } else {
        const [space, detail] = choose(view);
        if (!space) return null;
        view = await place(space, detail);
      }
    }
    return null;
  }

  async function prepare() {
    const home = await reach(await place(...occupation("A164")), () => true, idle);
    if (!home) return null;

    let view = await place(freeWood(await load(home)));
    assert.equal(view.decision.type, "a164_exchange");
    view = await api("/api/decision", {decision_id: view.decision.decision_id, a164_exchange: true});
    const full = await reach(view, player => player.pet === "sheep", idle);

    const both = full && await reach(await load(home), player => player.played_cards.includes("A108"), current =>
      current.legal.includes("lessons") ? occupation("A108") : idle(current));
    const stable = both && await reach(await load(home), player => player.farm.some(cell => cell.stable), current => {
      const cell = current.detail_hints.farm_expansion?.stable_cells?.[0];
      if (owner(current).supply.wood < 2) return [freeWood(current) ?? idle(current)[0]];
      return current.legal.includes("farm_expansion") && cell !== undefined
        ? ["farm_expansion", {Build: {rooms: [], stables: [cell]}}] : idle(current);
    });
    // Continue the same game: a pasture is preferred to the empty stable.
    const pasture = stable && await reach(await load(stable), player => player.pastures.length > 0, current => {
      if (owner(current).supply.wood < 4) return [freeWood(current) ?? idle(current)[0]];
      return current.legal.includes("fencing") ? ["fencing", {Fence: {pastures: [[2]]}}] : idle(current);
    });
    return pasture && {home, full, both, stable, pasture};
  }

  await page.goto(base);
  await page.waitForFunction(() => !!state && !busy);
  const standard = await api("/api/new", {players: 4, seed: 42, budget: 1, preset: "implemented"});
  const cards = ["A164", "A108"].map(id => standard.card_definitions.find(card => card.id === id));
  assert.ok(cards.every(Boolean), "A164 and A108 must come from the real four-player registry");
  const fillers = ["occupation", "minor_improvement"].flatMap(kind => Array.from({length: 28}, (_, index) => ({
    id: `A164_${kind}_${index}`, kind, cost: [], points: 0,
    effects: [{Prerequisite: {rule: {minimum_round: 14}}}],
  })));
  const deal = (seed, definitions) =>
    api("/api/new", {players: 4, seed, budget: 1, card_set: {definitions}});
  let saves = null;
  let winningSeed = 0;
  let seedsTried = 0;
  const scanStart = Date.now();
  for (let seed = 1; !saves && seed <= 16; seed++) {
    // A deal depends on card positions, not identities: replacing two of the
    // human's own fillers in place deals both real cards without a search.
    const {hand} = await deal(seed, fillers);
    const slots = hand.filter(id => id.startsWith("A164_occupation_")).slice(0, 2);
    const dealt = await deal(seed, fillers.map(card => cards[slots.indexOf(card.id)] ?? card));
    assert.ok(cards.every(card => dealt.hand.includes(card.id)));
    seedsTried++;
    saves = await prepare();
    if (saves) winningSeed = seed;
  }
  assert.ok(saves, "no ordinary game reached every A164 position");
  t.diagnostic(`A164 setup: seed=${winningSeed} seedsTried=${seedsTried} elapsedMs=${Date.now() - scanStart}`);

  async function useWood(text) {
    const before = await load(text);
    const space = freeWood(before);
    await page.locator(`#actions button[data-space="${space}"]`).click();
    const offered = await uiPost("/api/play", () => page.locator("#confirm").click());
    return {before, space, offered};
  }
  // The offer names the destination and lists exactly the three choices.
  async function assertOffer(offered, destination, takeLabel = take) {
    assert.equal(offered.decision.type, "a164_exchange");
    const notice = await page.locator("#notice").textContent();
    assert.match(notice, /^柴刈り：この場所に木材1を戻し、羊1頭を受け取りますか？/);
    assert.ok(notice.endsWith(destination), notice);
    assert.deepEqual(await page.locator("#actions button").allTextContents(), [takeLabel, decline, cancel]);
  }
  function assertWood({before, space}, after, returned) {
    assert.equal(after.decision, null);
    assert.equal(owner(after).supply.wood, owner(before).supply.wood + pile(before, space) - returned);
    assert.equal(pile(after, space), returned);
  }

  await t.test("cancel, decline or take the sheep home", async () => {
    let turn = await useWood(saves.home);
    await assertOffer(turn.offered, "羊は家に入ります。");
    const cancelled = await press(cancel);
    assert.equal(cancelled.decision, null);
    assert.deepEqual(cancelled.public, turn.before.public);

    turn = await useWood(saves.home);
    const declined = await press(decline);
    assertWood(turn, declined, 0);
    assert.equal(owner(declined).pet, null);

    turn = await useWood(saves.home);
    const exchanged = await press(take);
    assertWood(turn, exchanged, 1);
    assert.equal(owner(exchanged).pet, "sheep");
    const restored = await load(await save());
    assert.deepEqual(restored.public, exchanged.public);
    assert.deepEqual(restored.hand, exchanged.hand);
  });

  await t.test("warn that the sheep would be lost", async () => {
    const turn = await useWood(saves.full);
    const label = `${take}（羊は失われる）`;
    await assertOffer(turn.offered, "羊を置く場所がないため、交換しても羊は失われます。", label);
    const after = await press(label);
    assertWood(turn, after, 1);
    assert.equal(owner(after).pet, "sheep");
    assert.deepEqual(owner(after).pastures, []);
    assert.ok(owner(after).farm.every(cell => cell.stable_animal === null));
  });

  await t.test("name the stable that receives the sheep", async () => {
    const turn = await useWood(saves.stable);
    const cell = owner(turn.before).farm.findIndex(site => site.stable);
    await assertOffer(turn.offered, `羊は厩（マス${cell}）に入ります。`);
    const after = await press(take);
    assertWood(turn, after, 1);
    assert.equal(owner(after).farm[cell].stable_animal, "sheep");
    assert.equal(owner(after).pet, null);
  });

  await t.test("name the pasture that receives the sheep", async () => {
    const turn = await useWood(saves.pasture);
    const [{id}] = owner(turn.before).pastures;
    await assertOffer(turn.offered, `羊は牧場${id}に入ります。`);
    const after = await press(take);
    assertWood(turn, after, 1);
    const [pasture] = owner(after).pastures;
    assert.deepEqual([pasture.id, pasture.animal, pasture.quantity], [id, "sheep", 1]);
    assert.equal(owner(after).pet, null);
  });

  await t.test("resolve A108 and A164 in the chosen order", async () => {
    for (const first of ["A108", "A164"]) {
      const turn = await useWood(saves.both);
      assert.equal(turn.offered.decision.type, "a108_trigger_order");
      assert.deepEqual(turn.offered.decision.cards, ["A164", "A108"]);
      let view = await press(await page.evaluate(id => `${cardLabel(id)}から`, first));
      const steps = [["a108_exchange", "木材1を食料2に交換する"], ["a164_exchange", take]];
      for (const [type, label] of first === "A108" ? steps : steps.reverse()) {
        assert.equal(view.decision.type, type);
        view = await press(label);
      }
      assertWood(turn, view, 2);
      assert.equal(owner(view).supply.food, owner(turn.before).supply.food + 2);
      assert.equal(owner(view).pet, "sheep");
    }
  });

  assert.deepEqual(errors, []);
});
