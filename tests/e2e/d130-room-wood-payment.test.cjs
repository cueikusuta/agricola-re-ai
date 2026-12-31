"use strict";
const assert = require("node:assert/strict");
const {test} = require("node:test");
const {connectBrowser} = require("./support/browser.cjs");
const {resetSession} = require("./support/session.cjs");
const origin = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";

test("D130 wood-only room decision requires explicit B145 payment and keeps decline", async t => {
    await resetSession();
    const bin = process.env.AGRICOLA_CHROME_BIN;
    const browser = await connectBrowser(bin ? {executablePath:bin} : {channel:"chrome"});
    t.after(() => browser.close());
    const page = await browser.newPage({locale:"ja-JP", viewport:{width:440,height:780}});
    await page.goto(origin);
    await page.waitForFunction(() => state !== null && !busy);
    // Exercise the shipped browser editor and encoder with the precise
    // decision shape independently checked by the genuine dealt Rust Web
    // API test. The browser state below is a DOM fixture, not a legal save.
    await page.evaluate(() => {
        const owner=state.public.players[0];
        owner.house="wood";
        owner.supply.wood=9;
        owner.supply.reed=0;
        owner.played_cards=["D130","B145"];
        Object.assign(owner.farm[0],{tile:"Room",stable:false});
        Object.assign(owner.farm[1],{tile:"Empty",stable:false});
        state.decision={
            type:"build_rooms",player:0,source_card:"D130",decision_id:7130,
            valid_sites:[1],default_sites:[],reed_discount_per_room:0,
            payment:{material:"wood",amount:5,reed:2,wood:1,ordinary:false}
        };
        openBuildRooms();
    });
    const site=page.locator('#fields [data-site="1"]');
    assert.equal(await site.isDisabled(),true);
    assert.equal(await page.getByRole("button",{name:"通常の支払いで最大数を選ぶ"}).isDisabled(),true);
    assert.equal(await page.locator('#artistTender option[value="reed"]').count(),0);
    assert.deepEqual(await page.evaluate(()=>editorPayload()),{sites:[],decision_id:7130});
    await page.locator("#artistTender").selectOption("wood");
    assert.equal(await site.isEnabled(),true);
    await site.click();
    assert.deepEqual(await page.evaluate(()=>editorPayload()),{
        sites:[1],decision_id:7130,wood_sites:[1]
    });
    assert.match(await page.locator("#fields .pickerPreview").textContent(),/残り：木 3、葦 0/);
    await site.click();
    assert.deepEqual(await page.evaluate(()=>editorPayload()),{sites:[],decision_id:7130});
    await page.locator("#cancel").click();
});
