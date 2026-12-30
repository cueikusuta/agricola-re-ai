"use strict";
const assert=require("node:assert/strict");
const {test}=require("node:test");
const {chromium}=require("playwright-core");
const {BASE,advanceUntil,apiFor,dealWithCards,finishHarvestApi,idleAction,
 owner,openSpace,playOccupationWithUi,reload,setupOccupation,state,uiPost}=require("./support/card-batch1.cjs");
const id="D089",setup="E2E_SETUP_D089",url=r=>new URL(r,BASE).href;
const actor=v=>(v.harvest?.preview??v.public).players[0];
const stableCount=p=>p.farm.filter(c=>c.stable).length;
test("D089 Stablehand: actual fence action, optional free nondefault stable and refusal, replay",{
  timeout:360000,
},async t=>{
  const chrome=process.env.AGRICOLA_CHROME_BIN;
  const browser=await chromium.launch({...(chrome?{executablePath:chrome}:{channel:"chrome"}),headless:true});
  t.after(()=>browser.close());
  const page=await browser.newPage({locale:"ja-JP",viewport:{width:1280,height:850}});
  const errors=[];page.on("pageerror",e=>errors.push(e.message));
  await page.goto(BASE);await page.waitForFunction(()=>!!state&&!busy);
  const api=apiFor(page);
  const support=setupOccupation(setup,{wood:20,food:30});
  let view=(await dealWithCards(api,{players:2,cardIds:[id,setup],overrides:{[setup]:support}})).view;
  async function reach(space){
    view=await advanceUntil(api,view,v=>!v.harvest&&!v.decision&&v.legal.includes(space),idleAction);
  }
  for(const card of [setup,id]){
    await reach("lessons");await reload(page);
    view=(await playOccupationWithUi(page,card)).view;view=await finishHarvestApi(api,view);
  }
  await reach("fencing");
  const baseline=(await api("/api/save",{})).save_text;
  async function load(raw){
    const response=await page.request.post(url("/api/load"),{headers:{"content-type":"application/json"},data:raw});
    assert.ok(response.ok(),await response.text());
    view=await response.json();await reload(page);
    assert.deepEqual((await state(page)).public,view.public);
  }
  async function exercise(accept){
    await reach("fencing");
    const before=owner(view);
    const proposal=view.fence_hints.proposals.find(p=>p.kind==="new"&&p.cost_wood>0);
    assert.ok(proposal,"actual legal new fence proposal");
    await reload(page);await openSpace(page,"fencing");
    await page.locator("#pastures").fill(proposal.pastures.map(p=>p.join(",")).join(";"));
    const result=await uiPost(page,"/api/play",()=>page.locator("#confirm").click());
    const d=result.view.decision;
    assert.equal(d?.source_card,id);assert.equal(d.type,"build_stable");
    assert.equal(d.wood_cost,0);
    assert.ok(d.valid_sites.length>=2);
    const last=d.valid_sites.at(-1),first=d.valid_sites[0];
    const reply=await uiPost(page,"/api/decision",()=>page.locator(accept?"#buildStable_"+last:"#buildStableDecline").click());
    assert.equal(reply.payload.build_stable_site,accept?d.valid_sites.length-1:null);
    const p=actor(reply.view);
    assert.ok(p.fences.length>before.fences.length);
    assert.equal(p.supply.wood,before.supply.wood-proposal.cost_wood);
    assert.equal(stableCount(p),stableCount(before)+Number(accept));
    assert.equal(p.farm[last].stable,accept);
    assert.equal(p.farm[first].stable,false,"first site was never silently selected");
    view=await finishHarvestApi(api,reply.view);
    const raw=(await api("/api/save",{})).save_text,saved=JSON.parse(raw),snapshot=view.public;
    await load(raw);assert.deepEqual(view.public,snapshot);
    const again=JSON.parse((await api("/api/save",{})).save_text);
    assert.deepEqual(again.game.public,saved.game.public);
    assert.equal(again.game.log.integrity_hash,saved.game.log.integrity_hash);
  }
  await load(baseline);await exercise(false);
  await load(baseline);await exercise(true);
  await exercise(true);
  assert.deepEqual(errors,[]);
});
