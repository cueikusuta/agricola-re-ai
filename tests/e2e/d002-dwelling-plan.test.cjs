
"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const {test} = require("node:test");
const {gunzipSync} = require("node:zlib");
const {connectBrowser} = require("./support/browser.cjs");

const baseUrl = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";
const chromeBin = process.env.AGRICOLA_CHROME_BIN;
const CARD = "D002";
// Legal 7+7 deals and ordinary work, based on tests/d002_dwelling_plan.rs:
// 3p R2 before Meeting Place, 2p R4 at the final worker, 2p R1 without
// building resources, 4p A149 with earned supplies, and a genuine D144+B112
// follow-up at the R4 action card (Major Improvement) in R5.
// Keep full save strings for exact replay.
const fixtures = JSON.parse(gunzipSync(fs.readFileSync(
  path.join(__dirname, "fixtures", "d002-web-saves.json.gz"),
)));

function posted(page, endpoint) {
  return page.waitForResponse(r =>
    new URL(r.url()).pathname === endpoint && r.request().method() === "POST");
}

async function confirm(page, endpoint) {
  const sent = posted(page, endpoint);
  await page.evaluate(() => document.querySelector("#confirm").click());
  const response = await sent;
  assert.equal(response.ok(), true, await response.text());
  await page.waitForFunction(() => !document.querySelector("#editor").open);
  return response.json();
}

async function load(page, save) {
  await page.waitForFunction(() => state !== null && !busy);
  const sent = posted(page, "/api/load");
  await page.locator("#loadGame").setInputFiles({
    name: "dwelling-plan-test-save.json",
    mimeType: "application/json",
    buffer: Buffer.from(save),
  });
  const response = await sent;
  assert.equal(response.ok(), true, await response.text());
  await page.waitForFunction(() =>
    document.querySelector("#saveStatus").textContent.startsWith("読み込みました"));
  return response.json();
}

async function view(page) {
  const response = await page.request.get(new URL("/api/state", baseUrl).href);
  assert.equal(response.ok(), true);
  return response.json();
}

function post(page, pathname, data) {
  return page.request.post(new URL(pathname, baseUrl).href, {data});
}

async function save(page) {
  const response = await post(page, "/api/save", {});
  assert.equal(response.ok(), true, await response.text());
  return (await response.json()).save_text;
}

async function assertSaveBlocked(page) {
  await page.waitForFunction(() =>
    document.querySelector("#saveGame").disabled && document.querySelector("#quickSave").disabled);
  const response = await post(page, "/api/save", {});
  assert.equal(response.ok(), false);
  const body = await response.json();
  assert.match(body.error, /住居計画.*確定してから保存/);
  assert.equal(Object.hasOwn(body, "save_text"), false);
}

async function cancelDwellingPlan(page, original, originalSave) {
  const sent = posted(page, "/api/decision");
  await page.waitForFunction(() => {
    const button = document.querySelector("#cancelDwellingPlan");
    if (!button) return false;
    button.click();
    return true;
  });
  assert.equal((await sent).ok(), true);
  await page.waitForFunction(() => state?.decision === null && !busy);
  assert.deepEqual(await view(page), original);
  assert.equal(await save(page), originalSave);
}

function committed(v) {
  return {board: v.public, hand: v.hand, history: v.last_actions};
}

async function openWork(page, space) {
  await page.waitForFunction(space => {
    const tile = document.querySelector('#actions button[data-space="' + space + '"]');
    if (!tile) return false;
    tile.click();
    return true;
  }, space);
}

async function clickButton(page, text) {
  await page.waitForFunction(label => {
    const button = [...document.querySelectorAll("#actions button")]
      .find(button => button.textContent.trim() === label);
    if (!button) return false;
    button.click();
    return true;
  }, text);
}

async function openDwellingPlanPlay(page) {
  await page.waitForFunction(card => {
    const tile = document.querySelector('#actions button[data-space="meeting_place"]');
    if (!tile) return false;
    tile.click();
    const select = document.querySelector("#minor");
    if (!select || ![...select.options].some(option => option.value === card)) {
      throw new Error(card + " is not offered");
    }
    select.value = card;
    select.dispatchEvent(new Event("change", {bubbles: true}));
    return true;
  }, CARD);
}

async function preview(page, before) {
  const sent = posted(page, "/api/preview");
  await page.evaluate(() => document.querySelector("#actionPreview").click());
  assert.deepEqual(await (await sent).json(), {legal: true});
  assert.deepEqual(await view(page), before);
}

function assertOffer(paused) {
  assert.ok(Number.isSafeInteger(paused.decision.decision_id));
  assert.deepEqual(paused.decision, {
    type: "dwelling_plan_renovation",
    source_card: CARD,
    player: 0,
    decision_id: paused.decision.decision_id,
  });
  assert.equal(paused.harvest, null);
  assert.equal(paused.cancel_dwelling_plan_id, paused.decision.decision_id);
  assert.equal(Object.hasOwn(paused, "hands"), false);
}

async function choose(page, confirmed) {
  const sent = posted(page, "/api/decision");
  await page.waitForFunction(choice => {
    const decision = document.querySelector("#dwellingPlanDecision");
    if (!decision) return false;
    decision.click();
    document.querySelector("#dwellingPlanChoice").value = choice;
    document.querySelector("#confirm").click();
    return true;
  }, confirmed ? "renovate" : "decline");
  const response = await sent;
  assert.equal(response.ok(), true, await response.text());
  await page.waitForFunction(() => !document.querySelector("#editor").open);
  return response.json();
}

function assertHouse(afterPlayer, beforePlayer, confirmed) {
  assert.equal(afterPlayer.house, confirmed ? "clay" : "wood");
  assert.equal(afterPlayer.supply.clay, beforePlayer.supply.clay - (confirmed ? 2 : 0));
  assert.equal(afterPlayer.supply.reed, beforePlayer.supply.reed - (confirmed ? 1 : 0));
}

function assertPassed(text, confirmed) {
  const {game} = JSON.parse(text);
  assert.deepEqual(game.cards.hands.map(hand => hand.includes(CARD)),
    game.config.players === 3 ? [false, true, false] : [false, true]);
  assert.equal(game.public.players.some(p => p.played_cards.includes(CARD)), false);
  const resolutions = game.log.events.filter(event =>
    event.kind === "pending_resolution" && event.player === 0
    && /renovate/i.test(JSON.stringify(event.payload)));
  assert.equal(resolutions.length, confirmed === undefined ? 0 : 1);
  if (confirmed !== undefined) {
    assert.match(JSON.stringify(resolutions[0].payload), new RegExp('"confirmed":' + confirmed));
  }
}

test("Issue #109: D002 Web renovation is explicit, transactional and replayable", async t => {
  const browser = await connectBrowser({
    ...(chromeBin ? {executablePath: chromeBin} : {channel: "chrome"}),
    headless: true,
  });
  t.after(() => browser.close());
  let sharedPage = null;
  async function openPage() {
    if (!sharedPage) {
      sharedPage = await browser.newPage({locale: "ja-JP"});
      await sharedPage.goto(baseUrl);
    }
    return sharedPage;
  }
  t.after(() => sharedPage?.close());

  for (const confirmed of [true, false]) {
    await t.test(confirmed ? "通常手の改築" : "通常手の辞退", async () => {
      const page = await openPage();
      const original = await load(page, fixtures.ordinary);
      assert.equal(original.public.players.length, 3);
      const beforeSave = await save(page);
      await openDwellingPlanPlay(page);
      await preview(page, original);
      await page.evaluate(() => document.querySelector("#cancel").click());
      assert.equal(await save(page), beforeSave);
      await openDwellingPlanPlay(page);
      const paused = await confirm(page, "/api/play");
      assertOffer(paused);
      assert.deepEqual(committed(paused), committed(original));
      assert.ok(paused.hand.includes(CARD));
      await assertSaveBlocked(page);

      const id = paused.decision.decision_id;
      for (const payload of [{decision_id: id + 1, confirmed}, {decision_id: id}, {decision_id: id, confirmed: "true"}]) {
        assert.equal((await post(page, "/api/decision", payload)).ok(), false);
        assert.deepEqual(await view(page), paused);
      }
      const hint = await page.waitForFunction(() => {
        const decision = document.querySelector("#dwellingPlanDecision");
        if (!decision) return false;
        decision.click();
        document.querySelector("#confirm").click();
        return {text: document.querySelector("#editorHint").textContent};
      }).then(handle => handle.jsonValue()).then(result => result.text);
      assert.match(hint, /選んでください/);
      await page.keyboard.press("Escape");
      await page.reload();
      await assertSaveBlocked(page);
      assert.deepEqual(await view(page), paused);

      const after = await choose(page, confirmed);
      assert.equal(after.decision, null);
      assertHouse(after.public.players[0], original.public.players[0], confirmed);
      const enabled = await page.evaluate(() => ({
        save: !document.querySelector("#saveGame").disabled,
        quick: !document.querySelector("#quickSave").disabled,
      }));
      assert.equal(enabled.save, true);
      assert.equal(enabled.quick, true);
      const final = await save(page);
      assertPassed(final, confirmed);
      assert.equal((await post(page, "/api/decision", {decision_id: id, confirmed})).ok(), false);
      assert.equal(await save(page), final);

      const download = page.waitForEvent("download");
      await page.locator("#saveGame").click();
      const stream = await (await download).createReadStream();
      const chunks = [];
      for await (const chunk of stream) chunks.push(chunk);
      const downloaded = Buffer.concat(chunks).toString("utf8");
      assert.equal(downloaded, final);
      assert.deepEqual(committed(await load(page, downloaded)), committed(after));
    });
  }

  for (const confirmed of [true, false]) {
    await t.test(confirmed ? "収穫前の最後の手で改築" : "収穫前の最後の手で辞退", async () => {
      const page = await openPage();
      const original = await load(page, fixtures.lastWorker);
      assert.equal(original.public.round, 4);
      const originalSave = await save(page);
      await openDwellingPlanPlay(page);
      await preview(page, original);
      const paused = await confirm(page, "/api/play");
      assertOffer(paused);
      assert.deepEqual(committed(paused), committed(original));
      await assertSaveBlocked(page);
      assert.equal((await post(page, "/api/harvest", {feeding: {}})).ok(), false);
      assert.equal((await post(page, "/api/decision", {decision_id: paused.decision.decision_id, confirmed: null})).ok(), false);
      await page.waitForFunction(() => {
        const decision = document.querySelector("#dwellingPlanDecision");
        if (!decision) return false;
        decision.click();
        document.querySelector("#cancel").click();
        return true;
      });
      assert.deepEqual(await view(page), paused);

      const feeding = await choose(page, confirmed);
      assert.equal(feeding.harvest.phase, "feeding");
      assert.deepEqual(committed(feeding), committed(original));
      assertHouse(feeding.harvest.preview.players[0], original.public.players[0], confirmed);
      assert.equal((await post(page, "/api/decision", {decision_id: paused.decision.decision_id, confirmed})).ok(), false);
      assert.deepEqual(await view(page), feeding);

      const harvest = () => clickButton(page, "収穫の詳細を指定");
      const retry = async () => {
        await openDwellingPlanPlay(page);
        assertOffer(await confirm(page, "/api/play"));
        const restarted = await choose(page, confirmed);
        assert.equal(restarted.harvest.phase, "feeding");
        assertHouse(restarted.harvest.preview.players[0], original.public.players[0], confirmed);
      };
      if (confirmed) {
        await cancelDwellingPlan(page, original, originalSave);
        await retry();
      }
      await harvest();
      let breeding = await confirm(page, "/api/harvest");
      if (!confirmed) {
        await cancelDwellingPlan(page, original, originalSave);
        await retry();
        await harvest();
        breeding = await confirm(page, "/api/harvest");
      }
      assert.equal(breeding.harvest.phase, "breeding");
      assert.deepEqual(committed(breeding), committed(original));
      assertHouse(breeding.harvest.preview.players[0], original.public.players[0], confirmed);
      await harvest();
      await page.keyboard.press("Escape");
      assert.deepEqual(await view(page), breeding);
      await harvest();
      const done = await confirm(page, "/api/harvest");
      assert.equal(done.public.round, 5);
      assert.equal(done.harvest, null);
      assert.equal(done.decision, null);
      assertHouse(done.public.players[0], original.public.players[0], confirmed);

      const final = await save(page);
      assertPassed(final, confirmed);
      assert.equal((await post(page, "/api/decision", {decision_id: paused.decision.decision_id, confirmed})).ok(), false);
      assert.equal(await save(page), final);
      assert.deepEqual(committed(await load(page, final)), committed(done));
    });
  }

  await t.test("効果順の選択を要するD144＋B112は手を確定せず、元に戻せる", async () => {
    const page = await openPage();
    const original = await load(page, fixtures.followUp);
    assert.equal(original.public.round, 5);
    assert.equal(original.public.revealed[3], "major_improvement");
    assert.ok(["D144", "B112"].every(card => original.public.players[0].played_cards.includes(card)));
    const originalSave = await save(page);
    const start = async () => {
      await page.waitForFunction(card => {
        const tile = document.querySelector('#actions button[data-space="major_improvement"]');
        if (!tile) return false;
        tile.click();
        const kind = document.querySelector("#buyKind");
        kind.value = "minor";
        kind.dispatchEvent(new Event("change", {bubbles: true}));
        const select = document.querySelector("#minor");
        if (!select || ![...select.options].some(option => option.value === card)) {
          throw new Error(card + " is not offered");
        }
        select.value = card;
        select.dispatchEvent(new Event("change", {bubbles: true}));
        return true;
      }, CARD);
      const paused = await confirm(page, "/api/play");
      assertOffer(paused);
      assert.deepEqual(committed(paused), committed(original));
      return paused;
    };
    const cancel = () => cancelDwellingPlan(page, original, originalSave);
    const paused = await start();
    for (const selection of ["renovate", "decline"]) {
      const sent = posted(page, "/api/decision");
      await page.waitForFunction(choice => {
        const decision = document.querySelector("#dwellingPlanDecision");
        if (!decision) return false;
        decision.click();
        document.querySelector("#dwellingPlanChoice").value = choice;
        document.querySelector("#confirm").click();
        return true;
      }, selection);
      assert.equal((await sent).ok(), false);
      const hint = await page.waitForFunction(() => {
        const text = document.querySelector("#editorHint").textContent;
        return text.includes("この手を取り消せます") ? text : false;
      }).then(handle => handle.jsonValue());
      assert.match(hint, /効果順の選択にはまだ対応していません/);
      await page.keyboard.press("Escape");
      assert.deepEqual(await view(page), paused);
    }
    await cancel();
    const next = await start();
    assert.notEqual(next.decision.decision_id, paused.decision.decision_id);
    for (const rejected of [{confirmed: true}, {cancel: true}]) {
      assert.equal((await post(page, "/api/decision", {
        decision_id: paused.decision.decision_id, ...rejected,
      })).ok(), false);
      assert.deepEqual(await view(page), next);
    }
    await cancel();
    const reloaded = await load(page, originalSave);
    assert.deepEqual(await view(page), reloaded);
    await openWork(page, "forest");
    const after = await confirm(page, "/api/play");
    assert.equal(after.decision, null);
    assert.ok(after.hand.includes(CARD));
    assert.ok(after.public.used_by_player[0].includes("forest"));
  });

  await t.test("A149は従来の部屋選択を使い、通常どおり建築", async () => {
    const page = await openPage();
    const original = await load(page, fixtures.a149);
    assert.equal(original.public.players.length, 4);
    const old = original.public.players[0];
    assert.ok(old.played_cards.includes("A149"));
    await openWork(page, "traveling_players");
    await preview(page, original);
    const paused = await confirm(page, "/api/play");
    assert.equal(paused.decision.type, "build_rooms");
    assert.equal(paused.decision.source_card, "A149");
    assert.equal(paused.decision.default_sites.length, 1);
    await page.waitForFunction(() => {
      const find = label => [...document.querySelectorAll("button")]
        .find(button => button.textContent.trim() === label);
      const open = find("塗装美術家：部屋を建てる");
      if (!open) return false;
      open.click();
      const pick = find("提示された最大数を選ぶ");
      if (!pick) throw new Error("missing default sites button");
      pick.click();
      return true;
    });
    const done = await confirm(page, "/api/decision");
    assert.equal(done.decision, null);
    const player = done.public.players[0];
    assert.equal(player.farm[paused.decision.default_sites[0]].tile, "Room");
    assert.equal(player.supply.wood, old.supply.wood - 5);
    assert.equal(player.supply.reed, old.supply.reed - 1);
    assert.deepEqual(committed(await load(page, await save(page))), committed(done));
  });

  await t.test("資材不足時は改築を出さず、通常どおりカードを渡す", async () => {
    const page = await openPage();
    await load(page, fixtures.unaffordable);
    await openDwellingPlanPlay(page);
    const done = await confirm(page, "/api/play");
    assert.equal(done.decision, null);
    assert.equal(done.public.players[0].house, "wood");
    assertPassed(await save(page), undefined);
  });
});
