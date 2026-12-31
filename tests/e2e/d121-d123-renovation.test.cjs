"use strict";
const assert=require("node:assert/strict");
const {test}=require("node:test");
const {connectBrowser}=require("./support/browser.cjs");
const {BASE,advanceUntil,apiFor,dealWithCards,finishHarvestApi,idleAction,
  owner,openSpace,placeWithUi,playOccupationWithUi,reload,setupOccupation,state,uiPost}=require("./support/card-batch1.cjs");
const url=route=>new URL(route,BASE).href;
const actor=v=>(v.harvest?.preview??v.public).players[0];
const neighbours=cell=>[cell%5>0?cell-1:null,cell%5<4?cell+1:null,cell>=5?cell-5:null,cell<10?cell+5:null]
  .filter(cell=>cell!==null);
const IDLE=["day_laborer","fishing","traveling_players","meeting_place"];

async function scenario(t,id,gains={wood:15,clay:15,reed:10,food:30}){
  const chrome=process.env.AGRICOLA_CHROME_BIN;
  const browser=await connectBrowser({...(chrome?{executablePath:chrome}:{channel:"chrome"}),headless:true});
  t.after(()=>browser.close());
  const page=await browser.newPage({locale:"ja-JP",viewport:{width:1280,height:850}});
  const errors=[];page.on("pageerror",error=>errors.push(error.message));
  await page.goto(BASE);await page.waitForFunction(()=>!!state&&!busy);
  const api=apiFor(page),setup="E2E_SETUP_"+id;
  const support=setupOccupation(setup,gains);
  let view=(await dealWithCards(api,{players:2,cardIds:[id,setup],overrides:{[setup]:support}})).view;
  const quiet=(avoid=[])=>v=>idleAction(v,[...IDLE,...avoid]);
  async function reach(space,avoid=[]){
    view=await advanceUntil(api,view,v=>!v.harvest&&!v.decision&&v.legal.includes(space),quiet(avoid));
  }
  async function occ(card){
    await reach("lessons");await reload(page);
    view=(await playOccupationWithUi(page,card)).view;
    assert.ok(actor(view).played_cards.includes(card));
    view=await finishHarvestApi(api,view);
  }
  async function replay(){
    const raw=(await api("/api/save",{})).save_text;
    const saved=JSON.parse(raw);
    const response=await page.request.post(url("/api/load"),{headers:{"content-type":"application/json"},data:raw});
    assert.ok(response.ok(),await response.text());
    assert.deepEqual((await response.json()).public,view.public);
    const again=JSON.parse((await api("/api/save",{})).save_text);
    assert.deepEqual(again.game.public,saved.game.public);
    assert.equal(again.game.log.integrity_hash,saved.game.log.integrity_hash);
    await reload(page);assert.deepEqual((await state(page)).public,view.public);
  }
  // Preview and settlement come from the same engine quote: check the hint
  // before opening the form and the printed price on the form itself.
  function checkQuote(space,quote){
    const hint=view.detail_hints?.[space]?.payment;
    assert.ok(hint,space+" must quote a price");
    assert.deepEqual([hint.material,hint.amount,hint.reed],
      [quote.material,quote.amount,quote.reed],space+" quote");
  }
  function checkSupply(actual,prior,deltas,context){
    for(const [good,delta] of Object.entries(deltas)){
      assert.equal(actual[good],prior[good]+delta,good+" paid for "+context);
    }
  }
  async function renovateTo({from,house,deltas,label,quote}){
    await reach("house_redevelopment");
    const before=owner(view);
    const prior={...before.supply};
    assert.equal(String(before.house).toLowerCase(),from);
    if(quote)checkQuote("house_redevelopment",quote);
    await reload(page);await openSpace(page,"house_redevelopment");
    await page.locator("#buy").selectOption("");
    if(label){
      const options=await page.locator("#renovationTender").locator("option").allTextContents();
      assert.ok(options.includes(label),"renovation tender shows "+label+": "+options.join("|"));
    }
    const result=await uiPost(page,"/api/play",()=>page.locator("#confirm").click());
    assert.equal(result.payload.space,"house_redevelopment");
    const p=actor(result.view);
    assert.equal(String(p.house).toLowerCase(),house);
    checkSupply(p.supply,prior,deltas,"the renovation");
    view=await finishHarvestApi(api,result.view);await replay();
  }
  async function buildBundle(rooms,stables,deltas,{quote,label}={}){
    await reach("farm_expansion");
    const before=owner(view);
    const prior={...before.supply};
    const legal=view.detail_hints.farm_expansion.room_cells;
    for(const cell of rooms)assert.ok(legal.includes(cell),"room cell "+cell+" is offered");
    if(quote)checkQuote("farm_expansion",quote);
    await reload(page);await openSpace(page,"farm_expansion");
    if(rooms.length)await page.locator("#rooms").fill(rooms.join(","));
    if(stables.length)await page.locator("#stables").fill(stables.join(","));
    if(label){
      for(const cell of rooms){
        const options=await page.locator("#roomTender"+cell).locator("option").allTextContents();
        assert.ok(options.includes(label),"room "+cell+" shows "+label+": "+options.join("|"));
      }
    }
    const result=await uiPost(page,"/api/play",()=>page.locator("#confirm").click());
    assert.equal(result.payload.space,"farm_expansion");
    const p=actor(result.view);
    checkSupply(p.supply,prior,deltas,"the build");
    for(const cell of rooms)assert.equal(p.farm[cell].tile,"Room");
    for(const cell of stables)assert.equal(p.farm[cell].stable,true);
    view=await finishHarvestApi(api,result.view);await replay();
  }
  const firstRoom=()=>view.detail_hints.farm_expansion.room_cells[0];
  const secondRoom=()=>{
    const farm=owner(view).farm,first=firstRoom();
    const second=neighbours(first).find(cell=>farm[cell].tile==="Empty"&&!farm[cell].stable);
    assert.ok(Number.isInteger(second),"a second room cell borders "+first);
    return second;
  };
  const nextStable=rooms=>{
    const cell=view.detail_hints.farm_expansion.stable_cells.find(cell=>!rooms.includes(cell));
    assert.ok(Number.isInteger(cell),"a stable cell is offered");
    return cell;
  };
  await occ(setup);await occ(id);
  return{renovateTo,buildBundle,firstRoom,secondRoom,nextStable,reach,api,page,occ,replay,
    get view(){return view;},set view(next){view=next;},get errors(){return errors;}};
}

test("D121 Clay Plasterer: one-clay renovation and three-clay rooms with canonical replay",
  {timeout:480000},async t=>{
  const ctx=await scenario(t,"D121",{wood:30,clay:30,reed:20,stone:20,food:40});
  // Control: D121 is in play, yet a wooden room keeps the printed price
  // (5 wood + 2 reed) instead of the clay bundle.
  await ctx.buildBundle([ctx.firstRoom()],[],{wood:-5,reed:-2},
    {quote:{material:"wood",amount:5,reed:2},label:"通常：木5＋葦2"});
  // Wooden house -> clay: exactly 1 clay + 1 reed for any room count.
  await ctx.renovateTo({from:"wood",house:"clay",deltas:{clay:-1,reed:-1},
    label:"通常：粘土1＋葦1",quote:{material:"clay",amount:1,reed:1}});
  // Two clay rooms in one action pay the bundle per room: 6 clay + 4 reed.
  await ctx.buildBundle([ctx.firstRoom(),ctx.secondRoom()],[],{clay:-6,reed:-4},
    {quote:{material:"clay",amount:3,reed:2},label:"通常：粘土3＋葦2"});
  // A room and a stable in the same action keep independent prices: the room
  // pays 3 clay + 2 reed, the stable its printed 2 wood.
  {
    const rooms=[ctx.firstRoom()];
    await ctx.buildBundle(rooms,[ctx.nextStable(rooms)],{clay:-3,reed:-2,wood:-2},
      {quote:{material:"clay",amount:3,reed:2},label:"通常：粘土3＋葦2"});
  }
  // Clay -> stone stays untouched by D121: one stone per room plus 1 reed.
  const rooms=ctx.view.public.players[0].farm.filter(cell=>cell.tile==="Room").length;
  assert.equal(rooms,6,"three build actions added four rooms to the starting two");
  await ctx.renovateTo({from:"clay",house:"stone",deltas:{stone:-rooms,reed:-1},
    label:"通常：石"+rooms+"＋葦1",quote:{material:"stone",amount:rooms,reed:1}});
  assert.deepEqual(ctx.errors,[]);
});

test("D121 Clay Plasterer: one clay without a reed is refused, one reed from the board is enough",
  {timeout:300000},async t=>{
  const ctx=await scenario(t,"D121",{wood:15,clay:1,reed:0,food:30});
  const {api,page}=ctx;
  // Keep the owner's clay at the single starting clay while waiting.
  const avoid=["clay_pit","hollow","reed_bank"];
  const quiet=v=>idleAction(v,[...IDLE,...avoid]);
  let view=await advanceUntil(api,ctx.view,
    v=>!v.harvest&&!v.decision&&v.public.active_player===0
      &&(v.public.revealed||[]).includes("house_redevelopment"),quiet,400);
  assert.equal(view.public.players[0].supply.clay,1,"the owner still holds one clay");
  assert.equal(view.public.players[0].supply.reed,0,"the owner holds no reed");
  assert.ok(!view.legal.includes("house_redevelopment"),
    "D121's 1 clay + 1 reed renovation is illegal without the reed");
  const before=await api("/api/save",{});
  const refused=await page.request.post(url("/api/play"),
    {data:{space:"house_redevelopment",detail:{Renovate:{bonus_improvement:null,instant_bake:0,pastures:[]}}}});
  assert.equal(refused.ok(),false,"the engine refuses the unaffordable renovation");
  assert.equal((await api("/api/save",{})).save_text,before.save_text,"the refusal changes nothing");
  // Reed Bank is an ordinary board space: take one reed, then renovate.
  view=await advanceUntil(api,view,
    v=>!v.harvest&&!v.decision&&v.public.active_player===0&&v.legal.includes("reed_bank"),
    quiet,400);
  await reload(page);
  const gained=(await placeWithUi(page,"reed_bank")).view;
  const reed=gained.public.players[0].supply.reed;
  assert.ok(reed>0,"the reed bank supplies the missing reed");
  ctx.view=gained;
  const ready=await advanceUntil(api,gained,
    v=>!v.harvest&&!v.decision&&v.legal.includes("house_redevelopment"),quiet,400);
  assert.equal(ready.public.players[0].supply.clay,1,"still exactly one clay");
  await reload(page);await openSpace(page,"house_redevelopment");
  await page.locator("#buy").selectOption("");
  const result=await uiPost(page,"/api/play",()=>page.locator("#confirm").click());
  const after=actor(result.view);
  assert.equal(String(after.house).toLowerCase(),"clay","the renovated house is clay");
  assert.equal(after.supply.clay,0,"exactly one clay is paid");
  assert.equal(after.supply.reed,reed-1,"exactly one reed is paid");
  assert.deepEqual(ctx.errors,[]);
});

test("D123 Renovation Preparer: actual wood room +2 clay, clay room +2 stone and replay",{timeout:360000},async t=>{
  const ctx=await scenario(t,"D123");
  await ctx.buildBundle([ctx.firstRoom()],[],{wood:-5,reed:-2,clay:2});
  await ctx.renovateTo({from:"wood",house:"clay",deltas:{clay:-3,reed:-1}});
  await ctx.buildBundle([ctx.firstRoom()],[],{clay:-5,reed:-2,stone:2});
  assert.deepEqual(ctx.errors,[]);
});
