"use strict";
const {test}=require("node:test");
const assert=require("node:assert/strict");
const {chromium}=require("playwright-core");
const origin=process.env.AGRICOLA_WEB_URL||"http://127.0.0.1:8787/";
test("stable extras are emitted by the actual optional action editor",async t=>{
 const bin=process.env.AGRICOLA_CHROME_BIN;
 const browser=await chromium.launch(bin?{executablePath:bin}:{channel:"chrome"});
 t.after(()=>browser.close());
 const page=await browser.newPage({viewport:{width:390,height:844}});
 await page.goto(origin);
 await page.waitForFunction(()=>state!==null&&!busy);
 await page.locator("#free").click();
 await page.locator("#freeKind").selectOption("RearrangeAnimals");
 await page.locator("#arrStables").fill("3:羊");
 await page.locator("#arrPet").selectOption("sheep");
 await page.locator("#arrStableExtras").fill("3:1");
 const payload=await page.evaluate(()=>editorPayload());
 assert.deepEqual(payload.action.RearrangeAnimals,{
  pasture:[],stables:[[3,"sheep"]],stable_extras:[[3,1]],pet:"sheep"
 });
 await page.locator("#arrStableExtras").fill("");
 const old=await page.evaluate(()=>editorPayload());
 assert.deepEqual(old.action.RearrangeAnimals.stable_extras,[]);
 await page.locator("#arrStableExtras").fill("3:-1");
 await assert.rejects(page.evaluate(()=>editorPayload()),/追加頭数/);
 await page.locator("#cancel").click();
});
