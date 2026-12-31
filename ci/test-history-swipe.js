// Bài thử quyết định cử chỉ, chạy bằng Node không cần CEF.
// Chạy đúng script được nhúng vào renderer, dùng đồng hồ và DOM giả nhỏ.
'use strict';
const assert = require('node:assert/strict');
const vm = require('node:vm');
const fs = require('node:fs');
const path = require('node:path');
const code = fs.readFileSync(path.join(__dirname, '../assets/history-swipe.js'), 'utf8');
class Element {
  constructor({tag='div', editable=false, width=500, scrollWidth=width, overflow='visible', overscroll='auto'}={}) {
    Object.assign(this,{tag,isContentEditable:editable,clientWidth:width,scrollWidth,overflowX:overflow,overscrollBehaviorX:overscroll});
  }
  matches(selector) { return selector.split(',').includes(this.tag); }
}
function fixture() {
  const root=new Element({tag:'html'}), neutral=new Element();
  const events=new Map(), docEvents=new Map(), timers=new Map(), seen=[];
  let n=0;
  const document={scrollingElement:root,visibilityState:'visible',addEventListener:(k,v)=>docEvents.set(k,v)};
  const location={href:'https://example.test/a'};
  vm.runInNewContext(code,{Element,document,location,Number,Math,
    send:(kind,value)=>seen.push([kind,value]),getComputedStyle:e=>e,
    addEventListener:(k,v)=>events.set(k,v),setTimeout:(fn,ms)=>{assert.equal(ms,180); timers.set(++n,fn);return n},
    clearTimeout:id=>timers.delete(id)});
  const fire=(dx,dy=0,props={})=>{
    const el=props.target||neutral;
    const e={isTrusted:true,deltaX:dx,deltaY:dy,deltaMode:0,ctrlKey:false,shiftKey:false,
      altKey:false,metaKey:false,buttons:0,target:el,defaultPrevented:false,
      composedPath:()=>[el,root],...props};
    events.get('wheel')(e);return e;
  };
  const burst=(dx,dy=0,props={})=>{for(let i=0;i<8;i++)fire(dx,dy,props)};
  const finish=()=>{assert.ok(timers.size<=1);const fs=[...timers.values()];timers.clear();fs.forEach(f=>f())};
  return {root,neutral,events,docEvents,document,location,fire,burst,finish,seen,timers};
}
let total=0;
function check(name, run, expected=[]) {
  const f=fixture();run(f);f.finish();assert.deepEqual(f.seen,expected,name);assert.equal(f.timers.size,0);total++;console.log('OK',name);
}
const back=[['history-swipe','back']],forward=[['history-swipe','forward']];
check('negative trackpad motion = back',f=>f.burst(-24),back);
check('positive trackpad motion = forward',f=>f.burst(24),forward);
check('vertical wheel fast path',f=>{f.burst(0,40);assert.equal(f.timers.size,0)});
check('diagonal scroll',f=>f.burst(30,20));
check('line-mode wheel',f=>f.burst(-25,0,{deltaMode:1}));
check('modified mouse wheel',f=>f.burst(-25,0,{shiftKey:true}));
check('pinch gesture',f=>f.burst(-25,0,{ctrlKey:true}));
check('synthetic dispatch cannot navigate',f=>f.burst(-30,0,{isTrusted:false}));
check('momentum alone cannot navigate on new page',f=>f.burst(-30,0,{momentum:true}));
check('zero-delta end does not cancel',f=>{f.burst(-25);f.fire(0,0)},back);
check('single large mouse wheel cannot navigate',f=>f.fire(-220));
check('repeated coarse mouse wheel cannot navigate',f=>f.burst(-120));
check('small distance cannot navigate',f=>f.burst(-6));
check('reversed movement cancels',f=>{f.burst(-24);f.fire(25)});
check('vertical interruption cancels',f=>{f.burst(-24);f.fire(0,40)});
check('nested scrollable carousel at edge',f=>f.burst(-24,0,{target:new Element({width:100,scrollWidth:700,overflow:'auto'})}));
check('wide root page',f=>{f.root.scrollWidth=900;f.burst(-24)});
check('overscroll contain',f=>{f.root.overscrollBehaviorX='contain';f.burst(-24)});
check('canvas / custom map',f=>f.burst(-24,0,{target:new Element({tag:'canvas'})}));
check('input control',f=>f.burst(-24,0,{target:new Element({tag:'input'})}));
check('contenteditable',f=>f.burst(-24,0,{target:new Element({editable:true})}));
check('site claims earlier event',f=>{const e=f.fire(-25);e.defaultPrevented=true;f.burst(-25)});
check('site claims last event',f=>{f.burst(-25);f.fire(-25).defaultPrevented=true});
check('navigation before idle cancels',f=>{f.burst(-25);f.location.href='https://example.test/b'});
check('tab hidden cancels',f=>{f.burst(-25);f.document.visibilityState='hidden';f.docEvents.get('visibilitychange')()});
check('window focus lost cancels',f=>{f.burst(-25);f.events.get('blur')()});
check('user clicks cancels',f=>{f.burst(-25);f.events.get('pointerdown')()});
check('one action for long single burst',f=>{for(let i=0;i<200;i++)f.fire(-20);assert.equal(f.timers.size,1)},back);
console.log(total+' history swipe tests passed');
