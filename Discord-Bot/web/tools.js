'use strict';
// A stream carries only revision numbers. Fetch visible records using the same
// authenticated query and pagination as an explicit search.
let controller, retryStream, pendingFeed, liveStream=false, editorDirty=false;
function stopStream(){
  clearTimeout(retryStream);clearTimeout(pendingFeed);pendingFeed=null;controller?.abort();liveStream=false;
}
async function subscribe(g){
  stopStream();
  controller=new AbortController();
  try{
    const r=await api('/api/stream',{signal:controller.signal});
    if(!r.headers.get('content-type')?.startsWith('text/event-stream'))throw Error('stream');
    const reader=r.body.pipeThrough(new TextDecoderStream()).getReader();
    let buf='';
    liveStream=true;$('liveStatus').textContent=tr('Live');feedLabel();
    while(g===generation){
      const {done,value}=await reader.read();
      if(done||g!==generation)break;
      const lines=(buf+value).split('\n');buf=lines.pop();
      for(const line of lines){
        if(!line.startsWith('data:'))continue;
        const v=Number(line.slice(5));
        if(v===revision||!Number.isFinite(v))continue;
        revision=v;
        if(!pendingFeed)pendingFeed=setTimeout(()=>{
          pendingFeed=null;
          if(g===generation&&!paused&&!offset)messages(true).catch(report);
        },90);
      }
    }
  }catch{/* Network or proxy interrupted the stream. Stats still checks revisions. */}
  if(g!==generation)return;
  liveStream=false;$('liveStatus').textContent=tr('5s refresh');feedLabel();
  retryStream=setTimeout(()=>subscribe(g),8000);
}

function resetTools(){
  resetRecovery();
  showRemote(null);clearPairing();showQuota(null);
  for(const id of ['devices','audit','probe','securityMode','services','factorState','securityNote','trends','trendDetail'])$(id).replaceChildren();
  $('loginCode').value='';
  stopStream();pendingFeed=null;
  for(const id of ['events','checks','tree','profiles','serverSizes'])$(id).replaceChildren();
  $('visual').reset();$('visual').hidden=true;$('raw').open=false;$('diskWarning').hidden=true;
  $('liveStatus').textContent=tr('Connecting');editorDirty=false;
}
function line(parent,title,detail){
  const item=document.createElement('div');item.className='entry';
  item.append(label(title,'entryName'),label(detail,'entryInfo'));parent.append(item);return item;
}
function groups(rows){
  const result=new Map();
  for(const r of rows){
    if(!result.has(r.guild))result.set(r.guild,{name:r.guild==='DM'?tr('Direct messages'):r.server,channels:[],bytes:0,count:0});
    const entry=result.get(r.guild);entry.channels.push(r);entry.bytes+=r.bytes;entry.count+=r.count;
  }
  return result;
}
async function loadTree(){
  const g=generation, rows=await (await api('/api/explorer')).json();
  if(g!==generation)return;
  const el=$('tree');el.replaceChildren();
  if(!rows.length)el.textContent=tr('No matching records');
  for(const [id,server] of groups(rows)){
    const folder=document.createElement('details'),heading=document.createElement('summary');
    heading.textContent=server.name+'  ·  '+id+'  /  '+server.count.toLocaleString();
    folder.append(heading);
    for(const ch of server.channels){
      const b=document.createElement('button');b.type='button';
      b.append(label('# '+ch.name+' ('+ch.channel+')','entryName'),label(ch.count.toLocaleString(),'entryInfo'));
      b.onclick=()=>{
        $('filters').reset();$('guild').value=id;$('channel').value=ch.channel;
        switchView('archive');$('filters').requestSubmit();
      };
      folder.append(b);
    }
    el.append(folder);
  }
}
async function loadSizes(logs){
  const g=generation, rows=await (await api('/api/explorer')).json();
  if(g!==generation)return;
  const el=$('serverSizes');el.replaceChildren();
  for(const [id,s] of groups(rows))line(el,s.name+' · '+id,tr('Text')+' · '+formatBytes(s.bytes));
  for(const [name,n] of Object.entries(logs||{}))line(el,name,tr('Protected logs')+' · '+formatBytes(n));
  if(!el.childElementCount)el.textContent=tr('No matching records');
}
async function loadEvents(){
  const g=generation, data=await (await api('/api/events')).json();
  if(g!==generation)return;
  const type=$('eventType').value,el=$('events');el.replaceChildren();
  for(const e of data){
    const group=e.version?'updates':e.kind.startsWith('Backup')?'backups':'bots';
    if(type!=='all'&&type!==group)continue;
    const item=line(el,tr(e.kind)+' '+(e.version?e.version+'V':e.detail),when(e.time));
    if(e.version&&e.detail){
      const notes=document.createElement('details'),summary=document.createElement('summary'),pre=document.createElement('pre');
      summary.textContent=tr('Changelog');pre.textContent=e.detail;notes.append(summary,pre);item.append(notes);
    }
  }
  if(!el.childElementCount)el.textContent=tr('No events yet');
}
async function diagnose(){
  const g=generation, el=$('checks');el.textContent=tr('Checking…');
  const r=await (await api('/api/diagnostics')).json();
  if(g!==generation)return;
  el.replaceChildren();
  const check=(title,ok,why)=>line(el,tr(title),tr(ok?'Passed':why)).classList.toggle('warning',!ok);
  check('SQLite database',r.database,'Check database integrity and permissions');
  check('Configuration',r.config,'Review config.toml and bot slots');
  check('Disk free',r.available!=null&&r.available>=r.threshold*1048576,'Check free space');
  line(el,tr('Backups'),tr(r.backup));
  if(r.tunnel)check('HTTPS connection',!['invalid','termux','retry'].includes(r.tunnel.state)&&r.tunnel.failures<3,'Check network, DNS, HTTPS proxy or cloudflared.');
  if(r.factor==='Invalid')check('Two-factor authentication',false,'Check the Base32 secret on the host.');
  if(r.quota?.blocked)check('Archive limit',false,'Increase the archive limit or free space.');
  for(const b of r.slots){
    const details=[b.error,...b.notes].filter(Boolean).map(tr);
    line(el,'#'+b.slot+' · '+tr(b.state),details.join(' · ')||tr('No cached warnings'));
  }
}
const numbers=['archive_limit_mb','port','retention_days','terminal_lock_minutes','low_disk_mb'];
const flags=['Enforce-Public-dashboard','auto-update','archive_all_servers','save_dms'];
const optional=['desktop_notifications','backups'];
function profile(p){
  const box=document.createElement('fieldset');
  const field=(key,title,type,v)=>{
    const wrap=document.createElement('label'),input=document.createElement('input');
    wrap.textContent=tr(title);input.type=type;input.name=key;
    if(type==='checkbox'){wrap.className='check';input.checked=v;}
    else{
      input.value=v;
      if(type==='number'){input.required=true;input.min=1;input.max=key==='slot'?Number($('botCount').textContent):30;}
    }
    wrap.append(input);box.append(wrap);
  };
  field('slot','Bot slot','number',p.slot);field('days','Retention days','number',p.retention_days);
  field('ids','Allowed channel IDs','text',p.channels.join(', '));
  field('record','Record messages','checkbox',p.record);field('dm','Allow DM opt-in','checkbox',p.save_dms);
  const remove=document.createElement('button');remove.textContent=tr('Remove');remove.type='button';
  remove.onclick=()=>{box.remove();dirty();};box.append(remove);$('profiles').append(box);
}
function showSettings(cfg){
  $('profiles').replaceChildren();$('visual').hidden=!cfg;$('raw').open=!cfg;
  $('config').disabled=false;editorDirty=false;
  if(!cfg)return;
  for(const id of numbers)$(id).value=cfg[id];
  for(const id of flags)$(id).checked=cfg[id];
  for(const id of optional)$(id).value=cfg[id]??'';
  $('channelList').value=cfg.channels.map(c=>c.guild+', '+c.channel).join('\n');
  cfg.profiles.forEach(profile);
}
function dirty(){
  editorDirty=true;$('config').disabled=true;$('raw').open=false;
  $('configNote').textContent=tr('Visual changes pending. Save or reload before editing TOML.');
}
async function preview(){
  if(!$('visual').reportValidity())throw Error(tr('Review the highlighted fields.'));
  const settings={};
  for(const id of numbers)settings[id]=$(id).valueAsNumber;
  for(const id of flags)settings[id]=$(id).checked;
  for(const id of optional)settings[id]=$(id).value===''?null:$(id).value==='true';
  settings.channels=$('channelList').value.split('\n').filter(s=>s.trim()).map(s=>{
    const ids=s.split(',').map(x=>x.trim());
    if(ids.length!==2)throw Error(tr('Use one server and channel pair per line.'));
    return {guild:ids[0],channel:ids[1]};
  });
  settings.profiles=Array.from($('profiles').children,box=>{
    const f=box.elements;
    return {slot:f.slot.valueAsNumber,retention_days:f.days.valueAsNumber,channels:f.ids.value.split(',').map(s=>s.trim()).filter(Boolean),record:f.record.checked,save_dms:f.dm.checked};
  });
  return (await (await postJSON('/api/preview',{original,settings})).json()).text;
}
function showRemote(remote){
  const link=$('remoteLink'),button=$('copyRemote');
  const valid=remote?.url?.startsWith('https://');
  $('remote').hidden=!remote;
  link.hidden=button.hidden=!valid;
  if(link.value!==(valid?remote.url:''))link.value=valid?remote.url:'';
  const messages={
    named:['Named tunnel','Your permanent HTTPS address is connected.'],
    maintenance:['Maintenance','Remote connections are paused. Resume from Security on this device.'],
    lockdown:['Lockdown','Remote connections are paused. Resume from Security on this device.'],
    quick:['HTTPS active','Temporary Cloudflare link. Copy it before leaving. It may change after a restart. Keep your token private.'],
    fixed:['HTTPS proxy','Use your configured HTTPS address. Check it from another device before leaving.'],
    starting:['Connecting','Preparing the HTTPS tunnel. Your local dashboard is available.'],
    retry:['Local only','The tunnel is unavailable. Retrying automatically. Check your connection and firewall.'],
    invalid:['Local only','Check PUBLIC_DASHBOARD_URL in .env and restart. Use an HTTPS domain without a path.'],
    termux:['Local only','Install cloudflared with pkg install cloudflared and check your network. Retrying automatically.'],
    local:['Local only','Public access is off. You can change it in Settings.']
  };
  const [state,hint]=messages[remote?.state]||messages.local;
  $('remoteState').textContent=remote?tr(state):'';
  if(remote?.failures>=3)$('remoteState').textContent=tr('HTTPS check failed');
  $('remoteState').classList.toggle('online',!!valid);
  $('remoteHint').textContent=remote?tr(hint):'';
}
function setupTools(){
  setupSecurity();
  if(location.protocol==='https:'){
    $('loginLocation').textContent=tr('PUBLIC DASHBOARD · HTTPS');
    document.querySelector('footer').textContent='Message Saver  /  '+build+'V  ·  '+tr('Public dashboard');
  }
  $('copyRemote').onclick=async()=>{
    const field=$('remoteLink');
    if(!field.value)return;
    try{await navigator.clipboard.writeText(field.value);notify(tr('HTTPS link copied.'));}
    catch{field.focus();field.select();notify(tr('Copy the selected link.'));}
  };
  $('visual').oninput=dirty;$('visual').onchange=dirty;$('visual').onsubmit=e=>e.preventDefault();
  $('config').oninput=()=>{$('visual').hidden=true;};
  $('addProfile').onclick=()=>{
    const used=Array.from($('profiles').children,b=>b.elements.slot.valueAsNumber);
    let slot=1;while(used.includes(slot))slot++;
    if(slot>Number($('botCount').textContent)){notify(tr('Every bot already has a profile.'));return;}
    profile({slot,retention_days:$('retention_days').value,channels:[],record:true,save_dms:false});dirty();
  };
  $('refreshTree').onclick=()=>loadTree().catch(report);
  $('diagnose').onclick=()=>diagnose().catch(report);
  $('eventType').onchange=$('refreshEvents').onclick=()=>loadEvents().catch(report);
  $('historyBtn').onclick=()=>{$('eventType').value='updates';switchView('center');};
  if('serviceWorker' in navigator)navigator.serviceWorker.register('/sw.js').catch(()=>{});
  window.addEventListener('beforeinstallprompt',e=>{
    e.preventDefault();$('install').hidden=false;
    $('install').onclick=async()=>{$('install').hidden=true;await e.prompt();};
  });
}

function clearPairing(){
  $('secret').value='';$('verifyCode').value='';$('setupFactor').hidden=true;
  clearTimeout(clearPairing.expiry);
}
function showQuota(q){
  $('limitWarning').hidden=true;$('limitWarning').textContent='';$('budget').textContent='';
  if(!q)return;
  $('budget').textContent=tr('Active database and protected logs')+' · '+formatBytes(q.used)+' / '+(q.limit?formatBytes(q.limit):tr('Unlimited'));
  if(q.limit&&(q.blocked||q.used>=.9*q.limit)){
    $('limitWarning').hidden=false;
    $('limitWarning').textContent=tr(q.blocked?'Archive limit reached. New writes over the limit are skipped.':'Archive nearly full')+' · '+$('budget').textContent;
  }
}
async function loadSecurity(){
  const g=generation,r=await (await api('/api/security')).json();
  if(g!==generation||$('security').hidden)return;
  const {tunnel:t}=r;
  $('factorState').textContent=tr(r.factor);
  $('factorState').classList.toggle('online',r.factor==='On');
  $('pair').hidden=r.public||r.factor!=='Off'||!$('setupFactor').hidden;
  $('testPush').hidden=r.public||!r.push;
  $('securityMode').textContent=tr(r.pause==='lockdown'?'Lockdown':r.pause?'Maintenance':t.url?'HTTPS active':'Local only');
  $('probe').textContent=tr('Last HTTPS check')+' · '+(t.checked?when(t.checked)+' · '+tr(t.failures?'Failed':'Passed'):'—');
  $('maintenance').textContent=tr(r.pause?'Resume public access':'Start maintenance');
  $('maintenance').onclick=()=>act(r.pause?'resume':'maintenance');
  $('maintenance').disabled=r.public&&!!r.pause;
  $('services').replaceChildren();
  line($('services'),tr('Desktop sign-in'),tr(r.startup?'On':'Off'));
  line($('services'),'Pushover',tr(r.push?'On':'Off'));
  const devices=$('devices');devices.replaceChildren();
  for(const [type,rows] of [['Local',r.local],['Remote',r.remote]]){
    for(const d of rows.sort((a,b)=>b.last-a.last)){
      const me=d.id===r.current;
      const item=line(devices,tr(type)+' · '+d.label+(me?' · '+tr('This session'):''),d.ip);
      item.append(label(tr('Signed in')+' '+when(d.started)+' · '+tr('Last active')+' '+when(d.last),'entryInfo'));
      if(!me&&(!r.public||type==='Remote')){
        const b=document.createElement('button');b.textContent=tr('Revoke');
        b.onclick=()=>act('revoke',d.id);item.append(b);
      }
    }
  }
  $('audit').replaceChildren();
  for(const e of r.events)line($('audit'),tr(e.kind)+' · '+e.detail,when(e.time)).classList.toggle('warning',['Failed sign-in','Login throttled','Emergency lockdown'].includes(e.kind));
  if(!r.events.length)$('audit').textContent=tr('No events yet');
}
async function act(action,id){
  const g=generation;
  const prompts={lockdown:'Sign out all devices and disable public access until you reopen it locally?',maintenance:'Disconnect remote devices and pause public access?',resume:'Allow public access again if enabled in config.toml?',revoke:'Sign this session out?'};
  if(prompts[action]&&!confirm(tr(prompts[action])))return;
  try{
    const code=$('verifyCode').value;$('verifyCode').value='';
    const r=await (await postJSON('/api/security',{action,id,code:action==='verify'?code:undefined})).json();
    if(g!==generation)return;
    if(action==='lockdown'||(action==='maintenance'&&location.protocol==='https:')){lock();return;}
    if($('security').hidden)return;
    if(action==='pair'){
      clearPairing();$('secret').value=r.key;$('setupFactor').hidden=false;$('pair').hidden=true;
      clearPairing.expiry=setTimeout(()=>{clearPairing();loadSecurity().catch(report);},300000);
    }else clearPairing();
    $('securityNote').textContent=tr(action==='verify'?'Enabled. Use the next code for remote sign-in.':action==='test'?'Test alert queued.':action==='pair'?'Keep the setup key private.':'Done');
    await loadSecurity();await stats();
  }catch(e){if(g===generation)$('securityNote').textContent=e.message;}
}
function setupSecurity(){
  setupRecovery();
  if(location.protocol==='https:'){
    fetch('/login-options',{cache:'no-store',redirect:'error'}).then(r=>r.json()).then(data=>{
      $('codeField').hidden=!data.authenticator;
    }).catch(()=>notify('Refresh the page to check login options.'));
  }
  $('refreshSecurity').onclick=()=>loadSecurity().catch(report);
  $('pair').onclick=()=>act('pair');
  $('setupFactor').onsubmit=e=>{e.preventDefault();act('verify');};
  $('cancelPair').onclick=()=>{clearPairing();loadSecurity().catch(report);};
  $('testPush').onclick=()=>act('test');
  $('lockdown').onclick=()=>act('lockdown');
  $('period').onchange=$('reloadTrends').onclick=()=>loadTrends().catch(report);
}
async function loadTrends(){
  const g=generation,points=await (await api('/api/performance')).json();
  if(g!==generation)return;
  const box=$('trends'),n=Number($('period').value),last=Math.floor(Date.now()/86400000);
  box.replaceChildren();$('trendDetail').textContent='';
  const days=Array.from({length:n},(_,i)=>last-n+1+i);
  const plots=[
    ['Uptime',p=>p.samples?100*p.online/p.samples:null,x=>x.toFixed(1)+'%',100],
    ['Latency',p=>p.measured?p.delay/p.measured:null,x=>Math.round(x)+' ms'],
    ['Errors',p=>p.errors,String],
    ['Storage',p=>p.storage,formatBytes]
  ];
  for(const [name,read,fmt,scale] of plots){
    const v=days.map(day=>{const p=points.find(x=>x.day===day);return p?read(p):null;});
    const max=scale||Math.max(1,...v);
    const card=document.createElement('article'), bars=document.createElement('div');
    bars.className='trendbars';bars.dir='ltr';
    card.append(label(tr(name),'entryInfo'),label(v.at(-1)==null?'—':fmt(v.at(-1)),'trendValue'),bars);
    v.forEach((x,i)=>{
      const day=new Date(days[i]*86400000).toISOString().slice(0,10);
      const b=document.createElement('button');b.type='button';
      b.title=day+' · '+tr(name)+' · '+(x==null?'—':fmt(x));b.setAttribute('aria-label',b.title);
      b.onclick=b.onfocus=()=>{$('trendDetail').textContent=b.title;};
      const mark=document.createElement('span');mark.style.height=(x==null?2:Math.max(4,x/max*100))+'%';
      if(x==null)mark.className='gap';b.append(mark);bars.append(b);
    });
    box.append(card);
  }
}

// Keep proofs and reminders out of URLs, browser storage and the archive.
let recoveryRun=0,requestId='',method='',hideTimer;
function hideReminder(){
  clearTimeout(hideTimer);
  $('reminderToken').textContent='';
  if($('reminder').open)$('reminder').close();
}
function resetRecovery(){
  recoveryRun++;requestId=method='';
  hideReminder();
  $('recoveryForm').reset();
  $('recovery').hidden=$('recoveryForm').hidden=$('useTerminal').hidden=$('useAuth').hidden=true;
  $('forgotDashboard').hidden=$('loginForm').hidden=false;
  $('recoveryNote').textContent='';
}
async function recover(action){
  const run=++recoveryRun;
  const data={action,id:requestId,code:$('recoveryCode').value};
  $('recoveryCode').value='';
  try{
    const response=await fetch('/recovery',{method:'POST',redirect:'error',cache:'no-store',
      mode:'same-origin',referrerPolicy:'same-origin',headers:{'Content-Type':'application/json','X-MS-Recovery':'1'},body:JSON.stringify(data)});
    data.code='';
    if(run!==recoveryRun)return;
    if(!response.ok){
      $('recoveryNote').textContent=tr(response.status===429?'Please wait before trying again. Five failed attempts pause recovery for five minutes.':
        response.status===401?'Invalid or expired code. Use a fresh code.':'Recovery unavailable. Check the running bot or use your private .env file.');
      return;
    }
    const answer=await response.json();
    if(run!==recoveryRun||document.hidden)return;
    if(action==='options'){
      $('useAuth').hidden=!answer.authenticator;
      $('useTerminal').hidden=!answer.terminal;
      $('recoveryNote').textContent=tr(answer.authenticator||answer.terminal?'Choose a recovery method.':'Recovery unavailable. Check the running bot or use your private .env file.');
    }else if(action==='request'){
      requestId=answer.id;
      promptCode('terminal',answer.locked?'Type code in the locked terminal and confirm your terminal token. Enter the eight digits here within 90 seconds.':'Enter the eight digits shown in the bot terminal within 90 seconds.');
    }else{
      $('reminderToken').textContent=answer.token;
      answer.token='';
      $('reminder').showModal();
      hideTimer=setTimeout(hideReminder,30000);
      $('recovery').hidden=true;
      requestId=method='';
      await signIn(answer.session);
      if($('logout').hidden)resetRecovery();
    }
  }catch{
    if(run===recoveryRun)$('recoveryNote').textContent=tr('Recovery unavailable. Check the running bot or use your private .env file.');
  }
}
function promptCode(choice,message){
  recoveryRun++;
  method=choice;
  const size=choice==='terminal'?8:6;
  $('recoveryNote').textContent=tr(message);
  $('recoveryForm').hidden=false;
  const input=$('recoveryCode');
  input.value='';input.maxLength=size;input.pattern='[0-9]{'+size+'}';input.focus();
}
function setupRecovery(){
  $('forgotDashboard').onclick=()=>{
    if(location.protocol!=='http:'||location.hostname!=='127.0.0.1'){
      notify('Open the local dashboard on the device running Message Saver to recover your token.');
      return;
    }
    notify('');$('loginForm').reset();
    $('loginForm').hidden=$('forgotDashboard').hidden=true;
    $('recovery').hidden=false;
    recover('options');
  };
  $('backLogin').onclick=()=>{resetRecovery();$('token').focus();};
  $('useAuth').onclick=()=>promptCode('authenticator','Enter the current six digits from Google Authenticator.');
  $('useTerminal').onclick=()=>recover('request');
  $('recoveryForm').onsubmit=e=>{e.preventDefault();if(method)recover(method);};
  $('hideReminder').onclick=hideReminder;
  $('reminder').oncancel=hideReminder;
  $('reminder').onkeydown=e=>{if(e.key==='Enter'){e.preventDefault();hideReminder();}};
  window.addEventListener('pagehide',resetRecovery);
  document.addEventListener('visibilitychange',()=>{if(document.hidden)hideReminder();});
}
