const copy = {
  en: ['Coverage lab','Synthetic test cases only. These switches do not filter live traffic.',
    'General','Countries','Industries','Enable all','Disable all','positive cases passed',
    'negative cases flagged','Restore defaults','Local preview · no telemetry','off','Language','Offline CLI','Lab only'],
  de: ['Abdeckung testen','Nur synthetische Testfälle. Diese Schalter filtern keinen Live-Datenverkehr.',
    'Allgemein','Länder','Branchen','Alle aktivieren','Alle deaktivieren','positive Fälle bestanden',
    'negative Fälle gemeldet','Standard wiederherstellen','Lokale Vorschau · keine Telemetrie','aus','Sprache','Offline-CLI','Nur Labor']
};
const byId = id => document.getElementById(id);
let settings = {};
try { settings = JSON.parse(localStorage.getItem('egressloom.v1')) || {}; } catch {}
const enabled = new Set(results.filter(r => !(settings.disabled || []).includes(r.id)).map(r => r.id));
const lang = byId('lang');
lang.value = settings.language === 'de' ? 'de' : 'en';
function render() {
  const language = lang.value, t = copy[language];
  document.documentElement.lang = language;
  lang.setAttribute('aria-label', t[12]);
  const sum = (rows, key) => rows.reduce((v,r) => v + r[key],0);
  const hits = rows => sum(rows.filter(r => enabled.has(r.id)), 'hits');
  const percent = rows => (hits(rows)/sum(rows,'total')).toLocaleString(language,{style:'percent',maximumFractionDigits:1});
  byId('title').textContent = t[0];
  byId('note').textContent = t[1];
  byId('score').textContent = percent(results);
  byId('counts').textContent = hits(results)+' / '+sum(results,'total')+' '+t[7];
  byId('bar').max = sum(results,'total');
  byId('bar').value = hits(results);
  byId('bar').setAttribute('aria-label',t[7]);
  byId('quality').textContent = sum(results.filter(r=>enabled.has(r.id)),'alarms')+' / '+sum(results,'negative')+' '+t[8];
  byId('reset').textContent=t[9];
  byId('status').textContent=t[10];
  const main=document.querySelector('main');
  main.replaceChildren();
  ['base','country','industry'].forEach((group,i)=>{
    const rows=results.filter(r=>r.group===group);
    if (!rows.length) return;
    const section=document.createElement('section');
    section.innerHTML='<div class="row"><h2></h2><button></button></div>';
    section.querySelector('h2').textContent=t[i+2]+' · '+percent(rows);
    const button=section.querySelector('button'), all=rows.every(r=>enabled.has(r.id));
    button.textContent=all?t[6]:t[5];
    button.id='toggle-'+group;
    button.onclick=()=>{ for(const r of rows) all?enabled.delete(r.id):enabled.add(r.id); render(); };
    for(const r of rows){
      const row=document.createElement('div');
      row.className='row';
      row.innerHTML='<label><input type="checkbox"></label><small></small>';
      const input=row.querySelector('input');
      input.id='pack-'+r.id;
      input.checked=enabled.has(r.id);
      input.onchange=()=>{input.checked?enabled.add(r.id):enabled.delete(r.id); render();};
      row.querySelector('label').append(r[language]+' · '+t[r.offline?13:14]);
      row.querySelector('small').textContent=(input.checked?percent([r]):t[11])+' · '+hits([r])+'/'+r.total+(input.checked?' · '+r.alarms+'/'+r.negative+' '+t[8]:'');
      section.append(row);
    }
    main.append(section);
  });
  try {localStorage.setItem('egressloom.v1',JSON.stringify({language,disabled:results.filter(r=>!enabled.has(r.id)).map(r=>r.id)}));}catch{}
}
lang.onchange=render;
byId('reset').onclick=()=>{results.forEach(r=>enabled.add(r.id));render();};
render();
