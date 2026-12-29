'use strict';
const $ = id => document.getElementById(id);
let token = '', offset = 0, filters = {}, generation = 0, searchGeneration = 0, timer = null;
const notify = text => { $('notice').textContent = text; };
async function api(path, options = {}) {
  const g = generation;
  const r = await fetch(path, {...options, cache:'no-store', headers:{Authorization:`Bearer ${token}`, ...(options.headers || {})}});
  if (g !== generation) throw new Error('Session changed');
  if (r.status === 401) { lock(); throw new Error('Invalid dashboard token'); }
  if (!r.ok) throw new Error(await r.text() || `HTTP ${r.status}`);
  return r;
}
let offeredVersion = '', preparing = false, connectedBots = '', missingNames = false;
function showUpdate(update) {
  const {version, state} = update || {};
  const visible = !!version && ['available', 'failed', 'preparing', 'installing'].includes(state);
  $('update').hidden = !visible;
  offeredVersion = visible ? version : '';
  preparing = state === 'preparing' || state === 'installing';
  if (!visible) return;
  $('updateActions').hidden = preparing;
  $('updateTitle').textContent = preparing ? 'Preparing Message Saver ' + version + 'V' : 'Message Saver ' + version + 'V is available';
  $('updateDetail').textContent = preparing
    ? 'The bot will finish saving and close when the update is ready. Start Message Saver again after installation.'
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
function lock() {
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
  fragment.append(label(username || 'Username unavailable', 'username'));
  if (id) fragment.append(label('ID: ' + id, 'identityId'));
  return fragment;
}
function locationCell(m) {
  const fragment = document.createDocumentFragment();
  const direct = m.guild === 'DM';
  fragment.append(label(direct ? 'Direct messages' : m.guild_name || 'Unknown server','place'));
  if (!direct) fragment.append(document.createTextNode('ID: '+m.guild));
  fragment.append(label((direct ? '' : '#')+(m.channel_name || 'Unknown channel'),'place channel'));
  fragment.append(document.createTextNode('ID: '+m.channel));
  return fragment;
}
async function stats() {
  const g=generation;
  const data=await (await api('/api/stats')).json();
  if(g!==generation)return;
  showUpdate(data.update);
  const ready = data.bots.filter(b => b.id && b.state === 'Connected').map(b => b.id).join(',');
  if (ready && ready !== connectedBots && missingNames) messages().catch(report);
  connectedBots = ready;
  $('count').textContent=data.count; $('botCount').textContent=data.bots.length;
  $('retention').textContent=data.retention_days; $('channels').textContent=data.archive_all_servers ? 'All servers' : `${data.channels} opt-in channel${data.channels===1?'':'s'}`;
  $('bots').replaceChildren();
  data.bots.forEach(b=>row($('bots'),[identityCell(`${b.name} (#${b.slot})`,b.id),label(b.state,'status'+(b.state==='Connected'?' online':'')),b.saved_this_run,b.errors]));
}
function params(paged=true) { return new URLSearchParams({...filters,...(paged?{offset:String(offset)}:{})}); }
async function messages() {
  const g=generation, s=++searchGeneration;
  const data=await (await api(`/api/messages?${params()}`)).json();
  if(g!==generation||s!==searchGeneration)return;
  $('messages').replaceChildren();
  missingNames = data.rows.some(m => !m.author_name || !m.bot_name);
  data.rows.forEach(m=>row($('messages'),[new Date(m.created*1000).toISOString().slice(0,19).replace('T',' '),locationCell(m),identityCell(m.author_name,m.author),m.content,identityCell(m.bot_name,m.bot)],3));
  if(!data.rows.length)row($('messages'),['No matching records','','','','']);
  $('page').textContent=`Page ${Math.floor(offset/50)+1}`;
  $('prev').disabled=offset===0; $('next').disabled=!data.more||offset>=100000;
}
const report=e=>{
  if(e.message==='Session changed')return;
  if(preparing && e instanceof TypeError) {
    lock();
    notify('The session closed during the update. Start Message Saver again and check its version.');
  } else notify(e.message);
};
$('loginForm').addEventListener('submit',async e=>{
  e.preventDefault(); generation++; token=$('token').value; $('token').value='';
  try { await stats(); $('login').hidden=true; $('workspace').hidden=false; $('logout').hidden=false; notify(''); clearInterval(timer); timer=setInterval(()=>stats().catch(report),5000); await messages(); }
  catch(e){report(e);}
});
$('logout').addEventListener('click',lock);
$('filters').addEventListener('submit',e=>{e.preventDefault(); filters=Object.fromEntries(['q','guild','channel','bot'].map(k=>[k,$(k).value.trim()])); offset=0; messages().catch(report);});
$('clearFilters').addEventListener('click',()=>{ $('filters').reset(); filters={}; offset=0; messages().catch(report); });
$('prev').addEventListener('click',()=>{offset=Math.max(0,offset-50);messages().catch(report);});
$('next').addEventListener('click',()=>{offset+=50;messages().catch(report);});
async function download(format) {
  const g=generation; const blob=await (await api(`/api/export/${format}?${params(false)}`)).blob(); if(g!==generation)return;
  const url=URL.createObjectURL(blob); const a=document.createElement('a'); a.href=url; a.download=`archive.${format}`; a.click(); setTimeout(()=>URL.revokeObjectURL(url),1000);
}
['json','csv'].forEach(format=>$(format).addEventListener('click',()=>download(format).catch(report)));
$('purgeForm').addEventListener('submit',async e=>{
  e.preventDefault(); const author=$('author').value.trim(); if(!confirm('Delete this author’s messages and stop saving their posts across all servers?'))return;
  try {const g=generation;const result=await (await api('/api/purge',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify({author})})).json();if(g!==generation)return; $('author').value=''; offset=0; notify(`Removed ${result.removed} records.`); await Promise.all([messages(),stats()]);}catch(e){report(e);}
});
