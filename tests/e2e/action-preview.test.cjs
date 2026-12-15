"use strict";
const {test} = require("node:test");
const assert = require("node:assert/strict");
const {chromium} = require("playwright-core");

const baseUrl = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";
const chromeBin = process.env.AGRICOLA_CHROME_BIN;

function responseFor(page, path) {
  return page.waitForResponse(response =>
    new URL(response.url()).pathname === path && response.request().method() === "POST");
}

async function savedGame(page) {
  const response = await page.request.post(new URL("api/save", baseUrl).href, {data: {}});
  assert.equal(response.ok(), true);
  return (await response.json()).save_text;
}

async function setup(browser, viewport = {width: 1280, height: 800}) {
  const page = await browser.newPage({viewport, locale: "ja-JP"});
  await page.goto(baseUrl);
  await page.locator("#players").selectOption("2");
  await page.locator("#cards").selectOption("none");
  await page.locator("#seed").fill("42");
  const changed = responseFor(page, "/api/new");
  await page.locator("#new").click();
  assert.equal((await changed).ok(), true);
  await page.waitForFunction(() => state?.seed === 42 && !document.querySelector("#new").disabled);
  return page;
}

async function preview(page, legal) {
  const checked = responseFor(page, "/api/preview");
  await page.getByRole("button", {name: "実行可否を確認"}).click();
  const response = await checked;
  assert.equal(response.ok(), true);
  assert.deepEqual(await response.json(), {legal}, "preview returns no state, error details or card data");
  const expected = legal ? "実行できます。まだ確定していません。" : "現在の入力では実行できません。";
  await page.waitForFunction(text =>
    document.querySelector("#actionPreviewStatus").textContent === text, expected);
}

test("Issue #109: optional action previews do not commit work or free actions", async t => {
  const browser = await chromium.launch({
    ...(chromeBin ? {executablePath: chromeBin} : {channel: "chrome"}),
    headless: true,
  });
  t.after(() => browser.close());

  await t.test("work: validate manual farm cells, clear stale hints, cancel, then confirm normally", async () => {
    const page = await setup(browser);
    try {
      const before = await savedGame(page);
      const open = page.locator('#actions button[data-space="farmland"]');
      await open.click();
      await page.locator("#cell").fill("0");
      await preview(page, false);
      assert.equal(await savedGame(page), before);
      await page.locator("#cell").fill("2");
      assert.equal(await page.locator("#actionPreviewStatus").textContent(), "");
      await preview(page, true);
      assert.equal(await savedGame(page), before);

      await page.locator("#cancel").click();
      await page.locator("#editor").waitFor({state: "hidden"});
      assert.equal(await savedGame(page), before);
      await open.click();
      assert.equal(await page.locator("#actionPreviewStatus").textContent(), "");
      await page.locator("#cell").fill("2");
      const committed = responseFor(page, "/api/play");
      await page.locator("#confirm").click();
      assert.equal((await committed).ok(), true);
      await page.locator("#editor").waitFor({state: "hidden"});

      const after = JSON.parse(await savedGame(page)).game;
      const old = JSON.parse(before).game;
      assert.ok(after.log.events.length > old.log.events.length);
      assert.match(JSON.stringify(after.public.players[0].farm[2].tile), /field/i);
      assert.equal(after.log.events[old.log.events.length].kind, "work");
    } finally {
      await page.close();
    }
  });

  await t.test("free: confirm is distinct from preview and cancellation on mobile", async () => {
    const page = await setup(browser, {width: 390, height: 844});
    try {
      const before = await savedGame(page);
      async function discardInput(quantity) {
        await page.locator("#free").click();
        await page.locator("#freeKind").selectOption("DiscardGood");
        await page.locator("#good").selectOption("food");
        await page.locator("#quantity").fill(String(quantity));
      }

      await discardInput(999);
      await preview(page, false);
      await page.locator("#quantity").fill("1");
      await preview(page, true);
      assert.equal(await savedGame(page), before);
      assert.equal(await page.locator("#editor").evaluate(el => el.scrollWidth <= el.clientWidth + 1), true);
      const contrast = await page.locator("#actionPreviewStatus").evaluate(el => {
        const luminance = color => color.match(/\d+/g).slice(0, 3).map(c => {
          const x = Number(c) / 255;
          return x <= 0.04045 ? x / 12.92 : ((x + 0.055) / 1.055) ** 2.4;
        }).reduce((sum, channel, i) => sum + channel * [0.2126, 0.7152, 0.0722][i], 0);
        const text = luminance(getComputedStyle(el).color);
        const background = luminance(getComputedStyle(el.closest("#editorFooter")).backgroundColor);
        return (Math.max(text, background) + 0.05) / (Math.min(text, background) + 0.05);
      });
      assert.ok(contrast >= 4.5, "preview result must remain readable on the dark footer");
      await page.keyboard.press("Escape");
      await page.locator("#editor").waitFor({state: "hidden"});
      assert.equal(await savedGame(page), before);

      await discardInput(1);
      assert.equal(await page.locator("#actionPreviewStatus").textContent(), "");
      await preview(page, true);
      const committed = responseFor(page, "/api/free");
      await page.locator("#confirm").click();
      assert.equal((await committed).ok(), true);
      await page.locator("#editor").waitFor({state: "hidden"});
      const after = JSON.parse(await savedGame(page)).game;
      const old = JSON.parse(before).game;
      assert.equal(after.public.players[0].supply.food, old.public.players[0].supply.food - 1);
      assert.equal(after.log.events.length, old.log.events.length + 1);
      assert.equal(after.log.events.at(-1).kind, "free");
    } finally {
      await page.close();
    }
  });
});
