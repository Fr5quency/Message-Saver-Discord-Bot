'use strict';
const $ = id => document.getElementById(id);
const build=document.querySelector('.version').textContent.replace(/V$/,'');
const reloadKey='message-saver.reload';
let refreshing=false, automatic=false, disconnected=0;
let token = '', offset = 0, filters = {}, generation = 0, searchGeneration = 0, timer = null;
const notify = text => { $('notice').textContent = tr(text); };
async function api(path, options = {}) {
  const g = generation;
  const r = await fetch(path, {...options, cache:'no-store',redirect:'error', headers:{Authorization:`Bearer ${token}`, ...(options.headers || {})}});
  if (g !== generation) throw new Error('Session changed');
  if (r.status === 401) { lock(); throw new Error(location.protocol==='https:'?tr('Check your token and authenticator code or sign in again.'):'Invalid dashboard token'); }
  if (location.protocol==='https:' && path==='/api/stats' && !r.ok && !$('logout').hidden){
    lock();throw new Error(tr('Public connection ended. Check the current link on the host device.'));
  }
  if (path==='/api/stats' && r.ok && r.headers.has('x-ms-session'))token=r.headers.get('x-ms-session');
  if (!r.ok) throw new Error(await r.text() || `HTTP ${r.status}`);
  return r;
}
let paused=false, revision=null, original=null, reportData=null, previousBots=new Map(), seenVersion='';
let offeredVersion = '', preparing = false, connectedBots = '', missingNames = false;
function showUpdate(update) {
  const {version, state} = update || {};
  const visible = !!version && ['available', 'failed', 'preparing', 'installing'].includes(state);
  $('update').hidden = !visible;
  offeredVersion = visible ? version : '';
  preparing = state === 'preparing' || state === 'installing';
  if (!visible) return;
  $('updateActions').hidden = preparing;
  $('installUpdate').textContent=version==='2.4.1'?'Retry rollback':'Update';
  $('updateTitle').textContent = version==='2.4.1' && !preparing ? 'Recovery failed · retry 2.4.1V' : preparing ? 'Preparing Message Saver ' + version + 'V' : 'Message Saver ' + version + 'V is available';
  if(rtl){
    $('installUpdate').textContent=version==='2.4.1'?'إعادة محاولة الرجوع':'تحديث';
    $('updateTitle').textContent=preparing?'جارٍ تجهيز الإصدار '+version:version==='2.4.1'?'تعذر الرجوع إلى الإصدار السابق':'يتوفر الإصدار '+version;
    $('updateDetail').textContent=preparing?(automatic&&version!=='2.4.1'?'سيعود البوت إلى الوضع نفسه. اترك اللوحة مفتوحة لاستعادة الاتصال.':'سيغلق البوت بعد الحفظ. أعد تشغيله بعد التثبيت.') : state==='failed'?'فشل التحديث. تحقق من الشبكة والمساحة وأدوات البناء ثم أعد المحاولة.':'ستُحفظ الإعدادات والسجلات. يخفي التجاهل الإصدار حتى إعادة التشغيل.';
    return;
  }
  $('updateDetail').textContent = preparing
    ? automatic && version!=='2.4.1'
      ? 'The bot will restart in the same mode. Keep this tab open to reconnect automatically.'
      : 'The bot will finish saving and close when the update is ready. Start Message Saver again after installation.'
    : state === 'failed'
    ? 'Update failed. Your current version is running. Check your connection, free space and build tools, then retry.'
    : 'Keep your settings and logs. All bots in this session will close after setup. Ignore hides this version until restart.';
}
async function decideUpdate(action) {
  const g=generation, version=offeredVersion;
  if(!version || preparing)return;
  $('updateActions').hidden=true;
  try {
    const result=await (await api('/api/update',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify({action,version})})).json();
    if(g===generation)showUpdate(result);
  } catch(e) {
    if(g===generation){$('updateActions').hidden=false;report(e);}
  }
}
$('installUpdate').addEventListener('click',()=>decideUpdate('update'));
$('ignoreUpdate').addEventListener('click',()=>decideUpdate('ignore'));
function clearTicket(){
  try{sessionStorage.removeItem(reloadKey);}catch{}
}
function lock() {
  resetTools();clearTicket(); refreshing=false;automatic=false;disconnected=0;
  paused=false; revision=null; original=null; reportData=null; previousBots.clear(); seenVersion='';
  $('filters').reset(); $('config').value=''; $('saveConfig').disabled=true;
  ['notes','chart','storage','configNote','controlNote','versions','checkNote','backupState','feedStatus','reportNote'].forEach(k=>$(k).replaceChildren());
  switchView('archive'); feedLabel();
  showUpdate(null); connectedBots = ''; missingNames = false;
  generation++; searchGeneration++; token = ''; offset = 0; filters = {};
  clearInterval(timer); timer = null;
  $('workspace').hidden = true; $('login').hidden = false; $('logout').hidden = true;
  $('token').value = ''; $('messages').replaceChildren(); $('bots').replaceChildren();
  ['count','botCount','retention','channels'].forEach(id => $(id).textContent='—');
  ['q','guild','channel','bot','author'].forEach(id => $(id).value='');
  notify('Dashboard locked.');
}
function row(tbody, values, contentIndex = -1) {
  const tr = document.createElement('tr');
  values.forEach((value,i) => { const td=document.createElement('td'); if(value instanceof Node) td.append(value); else td.textContent=String(value); if(i===contentIndex) td.className='content'; tr.append(td); });
  tbody.append(tr);
}
function label(text, cls) {
  const span = document.createElement('span');
  span.className = cls;
  span.textContent = text;
  return span;
}
function identityCell(username, id) {
  const fragment = document.createDocumentFragment();
  fragment.append(label(username || tr('Username unavailable'), 'username'));
  if (id) fragment.append(label('ID: ' + id, 'identityId'));
  return fragment;
}
function locationCell(m) {
  const fragment = document.createDocumentFragment();
  const direct = m.guild === 'DM';
  fragment.append(label(direct ? tr('Direct messages') : m.guild_name || 'Unknown server','place'));
  if (!direct) fragment.append(document.createTextNode('ID: '+m.guild));
  fragment.append(label((direct ? '' : '#')+(m.channel_name || 'Unknown channel'),'place channel'));
  fragment.append(document.createTextNode('ID: '+m.channel));
  return fragment;
}
async function stats(code="") {
  const g=generation;
  const data=await (await api('/api/stats',code?{headers:{'X-MS-Code':code}}:{})).json();
  if(g!==generation)return;
  if(data.release?.current && data.release.current!==build){
    await reloadDashboard(g);
    return;
  }
  if(disconnected){disconnected=0;notify('');$('workspace').hidden=false;}
  showRemote(data.public_dashboard);showQuota(data.quota);
  $('diskWarning').hidden=!data.low_disk;
  automatic=!!data.release?.automatic;
  showUpdate(data.update);
  displayVersions(data.release);
  desktopAlerts(data);
  const b=data.backup;
  if(b)$('backupState').textContent=b.state+(b.interval?' · Every '+b.interval+' h · Keep '+b.keep+' · Last backup '+when(b.last):'');
  if(rtl&&b)$('backupState').textContent=tr(b.state)+(b.interval?' · كل '+b.interval+' ساعة · عدد النسخ '+b.keep+' · آخر نسخة '+when(b.last):'');
  const ready = data.bots.filter(b => b.id && b.state === 'Connected').map(b => b.id).join(',');
  if(!paused && !offset && ((revision!==null && revision!==data.revision) || (ready && ready!==connectedBots && missingNames))){
    messages(true).catch(e=>{revision=-1;report(e);});
  }
  revision=data.revision;
  connectedBots = ready;
  $('count').textContent=data.count; $('botCount').textContent=data.bots.length;
  $('retention').textContent=data.retention_days; $('channels').textContent=data.archive_all_servers ? tr('All servers') : rtl?data.channels+' قناة باشتراك':`${data.channels} opt-in channel${data.channels===1?'':'s'}`;
  $('bots').replaceChildren();
  data.bots.forEach(bot=>botRow(bot,data.time));
}
function params(paged=true) { return new URLSearchParams({...filters,...(paged?{offset:String(offset)}:{})}); }
async function messages(live=false) {
  const g=generation, s=++searchGeneration;
  const data=await (await api(`/api/messages?${params()}`)).json();
  if(g!==generation||s!==searchGeneration||(live&&paused))return;
  const top=$('stream').scrollTop, first=$('messages').firstElementChild;
  const anchor=live&&!$('follow').checked&&first?first.dataset.id:null;
  $('messages').replaceChildren();
  missingNames = data.rows.some(m => !m.author_name || !m.bot_name);
  data.rows.forEach(m=>{
    const date=new Date(m.created*1000).toISOString().slice(0,19).replace('T',' ');
    const time=label(date,'stamp');
    time.append(label('ID: '+(m.id||'—'),'identityId'));
    row($('messages'),[time,locationCell(m),identityCell(m.author_name,m.author),highlight(m.content,filters.exact||filters.q),identityCell(m.bot_name,m.bot)],3);
    if(m.attachments)$('messages').lastElementChild.cells[3].append(label(tr('Attachments')+' · '+m.attachments,'sub'));
    $('messages').lastElementChild.dataset.id=m.id;
  });
  const old=anchor&&Array.from($('messages').children).find(r=>r.dataset.id===anchor);
  $('stream').scrollTop=live&&!$('follow').checked ? top+(old?old.offsetTop-$('messages').firstElementChild.offsetTop:0) : 0;
  feedLabel();
  if(!data.rows.length)row($('messages'),[tr('No matching records'),'','','','']);
  $('page').textContent=`${tr('Page')} ${Math.floor(offset/50)+1}`;
  $('prev').disabled=offset===0; $('next').disabled=!data.more||offset>=100000;
}
// A refreshed page consumes a single-use 45-second code. Neither the
// dashboard token nor the in-memory session is written to web storage.
async function reloadDashboard(g){
  if(refreshing||g!==generation)return;
  refreshing=true;
  try{
    const code=await (await api('/api/reload',{method:'POST'})).json();
    if(g!==generation)return;
    try{sessionStorage.setItem(reloadKey,code);}catch{ /* reload locked if storage is disabled */ }
    location.reload();
  }catch(e){refreshing=false;throw e;}
}
const report=e=>{
  if(e.message==='Session changed')return;
  if(e instanceof TypeError && token && !$('logout').hidden && automatic){
    if(!disconnected)disconnected=Date.now();
    if(Date.now()-disconnected<90000){
      $('workspace').hidden=true;
      notify('Reconnecting to Message Saver…');
      return;
    }
    lock();notify('Connection lost. Sign in again when Message Saver is running.');
  }else if(preparing && e instanceof TypeError){
    lock();notify('The session closed during the update. Start Message Saver again and check its version.');
  }else if(location.protocol==='https:' && token && !$('logout').hidden && (e instanceof TypeError || e.message==='HTTP 403')){
    lock();notify(tr('Public connection ended. Check the current link on the host device.'));
  }else notify(e.message);
};
async function signIn(value,code=""){
  if(location.hostname!=='127.0.0.1'&&location.protocol!=='https:'){
    notify(tr('Open the HTTPS address before signing in.'));return;
  }
  const g=++generation;
  token=value;
  try {
    await stats(code);code="";
    if(g!==generation||refreshing)return;
    $('login').hidden=true;$('workspace').hidden=false;$('logout').hidden=false;notify('');
    clearInterval(timer);timer=setInterval(()=>stats().catch(report),5000);
    if(location.protocol==='https:'){
      $('liveStatus').textContent=tr('5s refresh');feedLabel();
    }else subscribe(g);
    await messages();
  }catch(e){
    if(g===generation && $('logout').hidden)token='';
    report(e);
  }
}
$('loginForm').addEventListener('submit',e=>{
  e.preventDefault();
  const value=$('token').value;$('token').value='';
  const code=$('loginCode').value;$('loginCode').value='';signIn(value,code);
});
// A locked tab may load new assets but must never start an authenticated session.
setInterval(async()=>{
  if(token||refreshing)return;
  try{
    const r=await fetch('/version',{cache:'no-store',redirect:'error'});
    const current=await r.text();
    if(!token&&r.ok&&/^\d+\.\d+\.\d+$/.test(current)&&current!==build)location.reload();
  }catch{/* The local service may be replacing its executable. */}
},5000);
$('logout').addEventListener('click',()=>{
  if(token)fetch('/api/security',{method:'POST',headers:{Authorization:'Bearer '+token,'Content-Type':'application/json'},body:JSON.stringify({action:'logout'}),redirect:'error',keepalive:true}).catch(()=>{});
  lock();
});
$('filters').addEventListener('submit',e=>{
  e.preventDefault();
  const f=Object.fromEntries(['q','guild','channel','bot','message','username'].map(k=>[k,$(k).value.trim()]));
  f.author=$('authorId').value.split(',').map(v=>v.trim()).filter(Boolean).join(',');
  for(const id of ['min','max','files','exact'])if($(id).value!=='')f[id]=$(id).value;
  if($('start').value) f.start=$('start').valueAsNumber/1000;
  if($('end').value) f.end=$('end').valueAsNumber/1000+86400;
  if(f.end && f.start>=f.end){notify('Choose an end date on or after the start date.');return;}
  notify(''); filters=f; offset=0; messages().catch(report);
});
$('clearFilters').addEventListener('click',()=>{ $('filters').reset(); filters={}; offset=0; messages().catch(report); });
$('prev').addEventListener('click',()=>{offset=Math.max(0,offset-50);messages().catch(report);});
$('next').addEventListener('click',()=>{offset+=50;messages().catch(report);});
async function download(format) {
  const g=generation; const blob=await (await api(`/api/export/${format}?${params(false)}`)).blob(); if(g!==generation)return;
  const url=URL.createObjectURL(blob); const a=document.createElement('a'); a.href=url; a.download=`archive.${format}`; a.click(); setTimeout(()=>URL.revokeObjectURL(url),1000);
}
['json','csv'].forEach(format=>$(format).addEventListener('click',()=>download(format).catch(report)));
$('purgeForm').addEventListener('submit',async e=>{
  e.preventDefault(); const author=$('author').value.trim(); if(!confirm(tr('Delete this author’s messages and stop saving their posts across all servers?')))return;
  try {const g=generation;const result=await (await api('/api/purge',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify({author})})).json();if(g!==generation)return; $('author').value=''; offset=0; notify(`Removed ${result.removed} records.`); await Promise.all([messages(),stats()]);}catch(e){report(e);}
});

const postJSON=(path,data)=>api(path,{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify(data)});
const when=t=>t?new Date(t*1000).toLocaleString():'—';
function feedLabel(){
  $('pause').textContent=tr(paused?'Resume live':'Pause live');
  $('pause').setAttribute('aria-pressed',String(paused));
  $('feedStatus').textContent=tr(paused?'Live view paused · Recording continues':offset?'Older messages · Return to page 1 for live updates':liveStream?'Live · Newest first':'Newest first · Checking every five seconds');
}
$('pause').onclick=()=>{
  paused=!paused;feedLabel();
  if(!paused){offset=0;messages().catch(report);}
};
function highlight(content,query){
  if(!query)return document.createTextNode(content);
  const fragment=document.createDocumentFragment();
  const pattern=new RegExp(query.replace(/[.*+?^$%{}()|[\]\\]/g,'\\$&'),'gi');
  let from=0;
  for(const match of content.matchAll(pattern)){
    const mark=document.createElement('mark');
    mark.textContent=match[0];fragment.append(content.slice(from,match.index),mark);
    from=match.index+match[0].length;
  }
  fragment.append(content.slice(from));return fragment;
}
function switchView(view){
  document.querySelectorAll('[data-view]').forEach(b=>b.setAttribute('aria-pressed',String(b.dataset.view===view)));
  document.querySelectorAll('.view').forEach(el=>el.hidden=el.id!==view);
  if(view==='explorer')loadTree().catch(report);
  if(view==='center')loadEvents().catch(report);
  if(view==='activity'){loadReport().catch(report);loadTrends().catch(report);}
  if(view==='security')loadSecurity().catch(report);else clearPairing();
  if(view==='connections'&&$('checks').childElementCount===0)diagnose().catch(report);
  if(view==='settings'&&original===null)loadConfig().catch(report);
}
document.querySelectorAll('[data-view]').forEach(b=>b.onclick=()=>switchView(b.dataset.view));
function uptime(seconds){
  const n=Math.max(0,seconds);
  return Math.floor(n/3600)+'h '+Math.floor(n%3600/60)+'m '+n%60+'s';
}
function botRow(b,time){
  const state=label(tr(b.state),'status'+(b.state==='Connected'?' online':''));
  const status=document.createDocumentFragment();status.append(state);
  if(b.since)status.append(label(uptime(time-b.since),'sub'));
  const notes=label(b.errors,'issues');
  if(b.last_error)notes.append(label('Last error · '+b.last_error,'sub'));
  for(const item of b.diagnostics||[])notes.append(label(item,'sub'));
  const actions=document.createElement('div');actions.className='actions';
  const stopped=b.state==='Stopped';
  for(const action of stopped?['start']:['restart','stop']){
    const btn=document.createElement('button');
    btn.textContent=tr(action[0].toUpperCase()+action.slice(1));
    btn.disabled=b.state==='Stopping';
    btn.onclick=async()=>{
      if(action!=='start'&&!confirm(rtl?btn.textContent+' البوت رقم '+b.slot+'؟ قد تفوتك رسائل أثناء انقطاع الاتصال.':btn.textContent+' bot #'+b.slot+'? Messages sent while disconnected may be missed.'))return;
      btn.disabled=true;
      const g=generation;
      try{
        await postJSON('/api/bot',{slot:b.slot,action});
        if(g!==generation)return;
        $('controlNote').textContent=rtl?'تم طلب '+btn.textContent+' البوت رقم '+b.slot:'Bot #'+b.slot+' · '+action+' requested';
        await stats();
      }catch(e){btn.disabled=false;report(e);}
    };
    actions.append(btn);
  }
  row($('bots'),[identityCell(b.name+' (#'+b.slot+')',b.id),status,b.latency_ms==null?'—':b.latency_ms+' ms',b.saved_this_run,b.reconnects||0,notes,actions]);
}
function displayVersions(r){
  if(!r)return;
  const d=r.details;
  $('versions').textContent=tr('Installed')+' '+r.current+' · '+tr('Latest')+' '+(d.latest||'—')+' · '+tr('Auto-update')+' '+tr(r.automatic?'On':'Off');
  $('notes').textContent=d.notes||tr('No changelog available.');
  $('checkNote').textContent=!r.installed?'Run the installed app to update.':d.checking?'Checking GitHub…':d.failed?'Check failed. Automatic checks will retry.':'Last checked '+when(d.checked);
  if(rtl)$('checkNote').textContent=!r.installed?'شغّل النسخة المثبّتة للتحديث.':d.checking?'جارٍ فحص GitHub…':d.failed?'تعذر الفحص. ستتم إعادة المحاولة تلقائياً.':'آخر فحص '+when(d.checked);
  $('check').disabled=!r.installed||d.checking||preparing;
  $('rollback').disabled=!r.installed||preparing;
}
$('check').onclick=async()=>{
  if(rtl)$('checkNote').textContent=!r.installed?'شغّل النسخة المثبّتة للتحديث.':d.checking?'جارٍ فحص GitHub…':d.failed?'تعذر الفحص. ستتم إعادة المحاولة تلقائياً.':'آخر فحص '+when(d.checked);
  $('check').disabled=true;
  try{const g=generation;const result=await (await postJSON('/api/check',{})).json();if(g===generation)displayVersions(result);}
  catch(e){$('check').disabled=false;report(e);}
};
$('rollback').onclick=async()=>{
  if(!confirm(rtl?'هل تريد الرجوع إلى 2.4.1V وإيقاف البوتات؟ احتفظ بنسخة احتياطية. سيُعطّل التحديث التلقائي.':'Reinstall 2.4.1V and close all bots? Keep a private backup first. Your current settings, archive and logs will stay in place. Automatic installation and public access will be turned off. Version 2.4.1 has no two-factor protection.'))return;
  try{const g=generation;const result=await (await postJSON('/api/update',{action:'rollback',version:'2.4.1'})).json();if(g===generation)showUpdate(result);}
  catch(e){report(e);}
};
async function loadConfig(){
  const g=generation;
  const result=await (await api('/api/settings')).json();
  if(g!==generation)return;
  showSettings(result.settings);original=result.text;$('config').value=original;$('saveConfig').disabled=false;
  $('configNote').textContent=tr('Editing config.toml · Public access changes within seconds');
}
$('reloadConfig').onclick=()=>{if(confirm(tr('Discard unsaved changes and reload config.toml?')))loadConfig().catch(report);};
$('saveConfig').onclick=async()=>{
  if(original===null||!confirm(tr('Save config.toml? Public access changes within seconds. After restart, retention and channel changes can delete archived messages or expand recording. Confirm that recording is authorized.')))return;
  const g=generation;
  $('saveConfig').disabled=true;
  try{
    const text=editorDirty?await preview():$('config').value;
    if(g!==generation)return;

    await postJSON('/api/settings',{original,text,confirmed:true});
    if(g===generation){await loadConfig();if(g!==generation)return;$('configNote').textContent=tr('Saved. Public access changes within seconds. Restart for other changes.');}
  }catch(e){if(g===generation)$('configNote').textContent=tr(e.message);}
  finally{if(g===generation)$('saveConfig').disabled=false;}
};
const formatBytes=n=>{
  if(n==null)return 'Unavailable';
  const units=['B','KiB','MiB','GiB','TiB'];let i=0;
  while(n>=1024&&i<4){n/=1024;i++;}
  return n.toFixed(i?1:0)+' '+units[i];
};
async function loadReport(){
  const g=generation;
  $('reportNote').textContent='Loading…';
  const r=await (await api('/api/insights')).json();
  if(g!==generation)return;
  reportData=r;drawChart();loadSizes(r.log_sizes).catch(report);
  $('storage').replaceChildren();
  for(const [key,title] of Object.entries({database:'Database',logs:'Protected logs',backups:'Backups',available:'Disk free',estimate:'More messages · est.'})){
    const item=document.createElement('div');
    item.append(label(tr(title),'sub'),label(key==='estimate'?(r.estimate?.toLocaleString()||'—'):formatBytes(r[key]),'value'));
    $('storage').append(item);
  }
}
function drawChart(){
  if(!reportData)return;
  const group=$('group').value,entries=reportData[group];
  $('chart').replaceChildren();
  $('reportNote').textContent=entries.length?entries.reduce((n,e)=>n+e[1],0).toLocaleString()+' messages · Active groups only':'No messages for this period.';
  if(rtl)$('reportNote').textContent=entries.length?entries.reduce((n,e)=>n+e[1],0).toLocaleString()+' رسالة · المجموعات النشطة فقط':'لا توجد رسائل خلال هذه الفترة.';
  const peak=entries.reduce((n,e)=>Math.max(n,e[1]),1);
  for(const [title,count] of entries){
    const bar=document.createElement('button');bar.className='chartbar';
    const meter=document.createElement('progress');meter.max=peak;meter.value=count;
    bar.append(label(title,'axis'),meter,label(count.toLocaleString(),'amount'));
    bar.onclick=()=>{
      $('filters').reset();filters={};
      if(group==='hour'||group==='day'){
        const start=Date.parse(title.replace(' ','T')+(group==='day'?'T00:00':'')+'Z')/1000;
        $('start').value=$('end').value=title.slice(0,10);
        filters={start,end:start+(group==='hour'?3600:86400)};
      }else{
        const field=group==='server'?'guild':'channel';
        const id=title.split(' · ').pop();
        filters[field]=$(field).value=id;
      }
      offset=0;switchView('archive'); messages().catch(report);
    };
    $('chart').append(bar);
  }
}
$('refreshReport').onclick=()=>loadReport().catch(report);
$('group').onchange=drawChart;
function preference(key,value){
  try{if(value===undefined)return localStorage.getItem('ms-'+key);localStorage.setItem('ms-'+key,value);}catch{}
}
function paint(){
  const root=document.documentElement;
  root.dataset.theme=$('theme').value;
  const accent=$('accent').value;
  root.style.setProperty('--accent',accent);
  const [r,g,b]=accent.slice(1).match(/../g).map(x=>parseInt(x,16)/255).map(v=>v<=0.04045?v/12.92:((v+0.055)/1.055)**2.4);
  root.style.setProperty('--on-accent',.2126*r+.7152*g+.0722*b>.179?'#080915':'#fff');
  preference('theme',$('theme').value);preference('accent',accent);
}
$('theme').value=preference('theme')||'dark';
$('accent').value=preference('accent')||'#c6afff';
$('theme').onchange=$('accent').oninput=paint;
$('resetAccent').onclick=()=>{$('accent').value='#c6afff';paint();};
paint();
function alertsEnabled(){return preference('alerts')==='on'&&'Notification' in window&&Notification.permission==='granted';}
function alertButton(){$('alerts').textContent=tr(alertsEnabled()?'Disable browser alerts':'Enable browser alerts');}
$('alerts').onclick=async()=>{
  try{
    const enable=!alertsEnabled();
    if(enable&&(!('Notification' in window)||await Notification.requestPermission()!=='granted'))throw Error('Allow notifications in browser settings or enable native alerts.');
    preference('alerts',enable?'on':'off');alertButton();$('alertNote').textContent='';
  }catch(e){$('alertNote').textContent=e.message;}
};
alertButton();
function desktopAlerts(data){
  const send=body=>{
    if(alertsEnabled())try{new Notification('Message Saver',{body});}catch{$('alertNote').textContent='Browser notifications unavailable. Try native alerts.';}
  };
  for(const b of data.bots){
    const prev=previousBots.get(b.slot);
    if(prev?.state==='Connected'&&b.state!=='Connected')send('Bot #'+b.slot+' disconnected');
    if(prev&&b.state==='Connected'&&(b.reconnects>prev.reconnects||(prev.state!=='Connected'&&b.reconnects>0)))send('Bot #'+b.slot+' reconnected');
    previousBots.set(b.slot,b);
  }
  if(data.update?.state==='available'&&data.update.version!==seenVersion){
    seenVersion=data.update.version;send('Message Saver '+seenVersion+'V is available');
  }
}

$('language').onclick=()=>{
  if(editorDirty || (original!==null&&$('config').value!==original)){
    if(!confirm(tr('Discard unsaved changes and reload config.toml?')))return;
  }
  preference('language',rtl?'en':'ar');
  if(token)reloadDashboard(generation).catch(report);else location.reload();
};
setupTools();
let handoff;
try{handoff=sessionStorage.getItem(reloadKey);}catch{}
clearTicket();
if(handoff)signIn(handoff);
handoff=null;
