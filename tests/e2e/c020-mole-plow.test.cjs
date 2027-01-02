"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const {gunzipSync} = require("node:zlib");
const {test} = require("node:test");
const {connectBrowser} = require("./support/browser.cjs");

const origin = process.env.AGRICOLA_WEB_URL || "http://127.0.0.1:8787/";
const fixtures = JSON.parse(gunzipSync(fs.readFileSync(path.join(__dirname,"fixtures/c020-web-saves.json.gz"))));
const endpoint = route => new URL(route, origin).href;
const post = (page, route) => page.waitForResponse(r => r.url() === endpoint(route) && r.request().method() === "POST");
const fields = p => p.farm.flatMap((c,i) => c.tile?.Field ? [i] : []);
const frozen = v => ({public:v.public, hand:v.hand, history:v.last_actions});

async function send(page, route, data) {
  return page.request.post(endpoint(route), {data});
}

async function load(page, bytes) {
  await page.waitForFunction(() => state !== null && !busy);
  const loading = post(page, "/api/load");
  await page.locator("#loadGame").setInputFiles({name:"fixture.json",mimeType:"application/json",buffer:Buffer.from(bytes)});
  const r = await loading;
  assert.ok(r.ok(),await r.text());
  await page.waitForFunction(() => !busy);
  return r.json();
}

async function save(page) {
  const r = await send(page, "/api/save", {});
  assert.ok(r.ok(), await r.text());
  return (await r.json()).save_text;
}

async function clickInPage(page, selector) {
  await page.waitForFunction(selector => {
    const element = document.querySelector(selector);
    if (!element || element.disabled) return false;
    element.click();
    return true;
  }, selector);
}

async function clickButton(page, label) {
  await page.waitForFunction(label => {
    const button = [...document.querySelectorAll("#actions button")]
      .find(button => button.textContent.trim() === label);
    if (!button || button.disabled) return false;
    button.click();
    return true;
  }, label);
}

async function settle(page, reply) {
  const r = await reply;
  assert.ok(r.ok(), await r.text());
  await page.waitForFunction(() => !document.querySelector("#editor").open);
  return r.json();
}

async function submit(page, route) {
  const reply = post(page, route);
  await page.waitForFunction(() => {
    const editor = document.querySelector("#editor");
    const button = document.querySelector("#confirm");
    if (!editor.open || !button || button.disabled) return false;
    button.click();
    return true;
  });
  return settle(page, reply);
}

async function work(page, space, input) {
  const reply = post(page, "/api/play");
  await page.waitForFunction(({space, input}) => {
    const editor = document.querySelector("#editor");
    if (!editor.open) {
      const button = document.querySelector(`#actions button[data-space="${space}"]`);
      if (!button || button.disabled) return false;
      button.click();
      return false;
    }
    const field = document.querySelector("#" + input);
    const confirm = document.querySelector("#confirm");
    if (!field || !confirm || confirm.disabled) return false;
    field.value = "14";
    field.dispatchEvent(new Event("input", {bubbles: true}));
    field.dispatchEvent(new Event("change", {bubbles: true}));
    confirm.click();
    return true;
  }, {space, input});
  return settle(page, reply);
}

test("C020: the owner chooses the free extra field or declines", async t => {
  const browser = await connectBrowser();
  t.after(() => browser.close());
  const page = await browser.newPage();
  t.after(() => page.close());
  let booted = false;
  for(const [fixture,space,input,harvest] of [
    ["farmland","farmland","cell",true],
    ["cultivation","cultivation","plow",false],
    ["final","cultivation","plow",true],
  ]) for(const accept of [false,true]) await t.test(`${fixture} accept=${accept}`, async () => {
    {
      if(!booted){await page.goto(origin);booted=true;}
      const initial = await load(page,fixtures[fixture]), bytes = await save(page);
      const waiting = await work(page,space,input), oldId = waiting.decision.decision_id;
      assert.equal(waiting.decision.type,"additional_plow");
      assert.equal(waiting.decision.source_card,"C020");
      assert.equal(waiting.decision.food_cost,0);
      assert.equal(waiting.harvest,null);
      assert.deepEqual(frozen(waiting),frozen(initial));
      assert.deepEqual(await page.evaluate(() =>
        ["#saveGame","#quickSave"].map(s => document.querySelector(s).disabled)), [true,true]);
      const refused = await send(page,"/api/save",{});
      assert.equal(refused.ok(),false);
      assert.match((await refused.json()).error,/もぐら鋤/);
      assert.equal((await send(page,"/api/decision",{paid_plow:true,decision_id:oldId,cell:14})).ok(),false);
      assert.equal((await send(page,"/api/decision",{paid_plow:true,decision_id:oldId,cell:null,player:1})).ok(),false);
      const cancelled = post(page,"/api/decision");
      await clickInPage(page,"#cancelPaidPlow");
      assert.ok((await cancelled).ok());
      await page.waitForFunction(()=>!busy);
      assert.equal(await save(page),bytes);
      const retry = await work(page,space,input), id = retry.decision.decision_id;
      assert.notEqual(id,oldId);
      assert.equal((await send(page,"/api/decision",{paid_plow:true,decision_id:oldId,cell:null})).ok(),false);
      assert.deepEqual(frozen(await (await page.request.get(endpoint("/api/state"))).json()),frozen(initial));
      const cell = retry.decision.valid_sites.at(-1);
      assert.notEqual(cell,9); // choose a legal alternative to the old headless default
      await clickInPage(page,"#paidPlowDecision");
      await page.waitForFunction(value => {
        const element = document.querySelector("#paidPlowCell");
        if (!element || ![...element.options].some(option => option.value === value)) return false;
        element.value = value;
        element.dispatchEvent(new Event("input", {bubbles: true}));
        element.dispatchEvent(new Event("change", {bubbles: true}));
        return true;
      }, accept ? String(cell) : "decline");
      let done=await submit(page,"/api/decision");
      const expected = (accept ? [cell,14] : [14]).sort((a,b)=>a-b);
      assert.equal(done.decision,null);
      if(harvest){
        // In R9 the following CPU's final worker opens harvest only after
        // the human's confirmed field is committed. In R14 our own final
        // worker remains staged through feeding and breeding.
        const committed = fixture==="farmland" ? frozen(done) : frozen(initial);
        if(fixture==="farmland")assert.deepEqual(fields(done.public.players[0]),expected);
        for(const phase of ["feeding","breeding"]){
          assert.equal(done.harvest.phase,phase);
          assert.deepEqual(frozen(done),committed);
          assert.deepEqual(fields(done.harvest.preview.players[0]),expected);
          await clickButton(page,"収穫の詳細を指定");
          done=await submit(page,"/api/harvest");
        }
      }else{
        assert.equal(done.public.players[0].supply.food,initial.public.players[0].supply.food);
      }
      assert.deepEqual(fields(done.public.players[0]),expected);
      assert.equal(done.public.finished,fixture==="final");
      const result=await save(page);
      assert.deepEqual(frozen(await load(page,result)),frozen(done));
      assert.equal(await save(page),result);
    }
  });
});
