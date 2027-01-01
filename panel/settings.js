// Local draft only. The offline panel never starts a client or sends settings.
(() => {
  const language = document.getElementById('lang');
  const get = id => document.getElementById(id);
  const form = get('clients');
  const strings = {
    en: {
      lab: 'Coverage lab', title: 'Client settings', draft: 'Local draft',
      note: 'Choose which clients can run synthetic demos. Providers and models are fixed for these tests. Changes do not apply automatically or protect live traffic.',
      routes: 'Client routes', count: 'enabled for demos', on: 'Enabled', off: 'Disabled',
      planned: 'Unavailable', unavailable: 'No demo adapter yet. Not included in the export.',
      provider: 'Provider', model: 'Model', timeout: 'Timeout (5–45 s)',
      reset: 'Restore defaults', download: 'Export routes.json',
      restored: 'Draft reset. Previously exported files are unchanged.',
      exported: 'Download requested. The file is not applied automatically.',
      run: 'Run a local route self-test', instructions: 'Save routes.json in the project root, then run this command there. Only synthetic data goes to a local test server.',
      none: 'All demo routes are disabled. Enable a client to see its command.',
      error: 'The client catalog is unavailable. Export is disabled.',
      noStorage: 'Browser storage is unavailable. This draft lasts only until reload.'
    },
    de: {
      lab: 'Abdeckung testen', title: 'Client-Einstellungen', draft: 'Lokaler Entwurf',
      note: 'Wählen Sie die Clients für synthetische Demos aus. Anbieter und Modelle sind für diese Tests festgelegt. Änderungen werden nicht automatisch übernommen und schützen keinen Live-Datenverkehr.',
      routes: 'Client-Routen', count: 'für Demos aktiviert', on: 'Aktiviert', off: 'Deaktiviert',
      planned: 'Nicht verfügbar', unavailable: 'Noch kein Demo-Adapter. Nicht im Export enthalten.',
      provider: 'Anbieter', model: 'Modell', timeout: 'Zeitlimit (5–45 s)',
      reset: 'Standard wiederherstellen', download: 'routes.json exportieren',
      restored: 'Entwurf zurückgesetzt. Bereits exportierte Dateien bleiben unverändert.',
      exported: 'Download angefordert. Die Datei wird nicht automatisch angewendet.',
      run: 'Lokalen Routenselbsttest starten', instructions: 'Speichern Sie routes.json im Projektstamm und führen Sie dort diesen Befehl aus. Nur synthetische Daten gehen an einen lokalen Testserver.',
      none: 'Alle Demo-Routen sind deaktiviert. Aktivieren Sie einen Client, um den Befehl zu sehen.',
      error: 'Der Client-Katalog ist nicht verfügbar. Kein Export möglich.',
      noStorage: 'Browserspeicher nicht verfügbar. Der Entwurf bleibt nur bis zum Neuladen erhalten.'
    }
  };
  const labels = () => strings[language.value];
  const storageKey = 'egressloom.routes.v1';
  const catalog = Object.entries(window.EGRESSLOOM_CATALOG || {});
  const rows = new Map();
  let saved = {};
  try { saved = JSON.parse(localStorage.getItem(storageKey)) || {}; } catch {}

  function element(tag, text = '') {
    const node = document.createElement(tag);
    node.textContent = text;
    return node;
  }

  for (const [id, spec] of catalog) {
    const row = element('div');
    row.className = 'route';
    const label = element('label');
    label.className = 'client';
    const toggle = element('input');
    toggle.type = 'checkbox';
    toggle.id = 'client-' + id;
    toggle.setAttribute('aria-label', spec.label);
    const name = element('span', spec.label);
    const state = element('small');
    name.append(state);
    label.append(toggle, name);
    row.append(label);
    get('client-list').append(row);
    if (spec.available !== true) {
      row.classList.add('unavailable');
      toggle.disabled = true;
      const reason = element('small');
      row.append(reason);
      rows.set(id, {toggle, state, reason});
      continue;
    }
    const previous = saved[id];
    toggle.checked = previous?.enabled !== false;
    const provider = element('small');
    const model = element('small');
    for (const [heading, value] of [[provider, spec.provider], [model, spec.model]]) {
      const field = element('div');
      field.append(heading, element('code', value));
      row.append(field);
    }
    const timeoutLabel = element('label');
    timeoutLabel.className = 'timeout';
    const caption = element('small');
    const timeout = element('input');
    Object.assign(timeout, {type: 'number', id: 'timeout-' + id, min: 5, max: 45, step: 1, required: true});
    const seconds = previous?.timeout_seconds;
    timeout.value = Number.isInteger(seconds) && seconds >= 5 && seconds <= 45 ? seconds : 30;
    timeoutLabel.append(caption, timeout);
    row.append(timeoutLabel);
    rows.set(id, {spec, toggle, state, provider, model, caption, timeout});
  }

  function draft() {
    const routes = {};
    for (const [id, row] of rows) {
      if (!row.spec) continue;
      routes[id] = {
        enabled: row.toggle.checked, provider: row.spec.provider, model: row.spec.model,
        timeout_seconds: row.timeout.valueAsNumber
      };
    }
    return {schema: 1, routes};
  }

  function update() {
    const t = labels();
    const routes = draft().routes;
    const active = Object.keys(routes).filter(id => routes[id].enabled);
    const total = Object.keys(routes).length;
    for (const [id, row] of rows) {
      row.state.textContent = !row.spec ? t.planned : row.toggle.checked ? t.on : t.off;
      if (!row.spec) {
        row.reason.textContent = t.unavailable;
        continue;
      }
      row.provider.textContent = t.provider;
      row.model.textContent = t.model;
      row.caption.textContent = t.timeout;
      row.timeout.setAttribute('aria-label', row.spec.label + ' · ' + t.timeout);
    }
    get('route-count').textContent = active.length + ' / ' + total + ' ' + t.count;
    get('client-reset').disabled = get('client-export').disabled = !total;
    get('demo-help').textContent = !total ? t.error : active.length ? t.instructions : t.none;
    const client = active.includes('claude') ? 'claude' : active[0];
    get('demo-command').textContent = client ? 'make self-test CLIENT=' + client + ' SETTINGS=routes.json' : '';
    get('client-feedback').textContent = '';
  }

  function localize() {
    const t = labels();
    for (const [id, key] of Object.entries({
      'lab-link': 'lab', 'clients-link': 'title', 'client-title': 'title',
      'draft-tag': 'draft', 'client-note': 'note', 'route-title': 'routes',
      'client-reset': 'reset', 'client-export': 'download', 'demo-title': 'run'
    })) get(id).textContent = t[key];
    update();
  }

  function store() {
    update();
    if (form.querySelector(':invalid')) return;
    try { localStorage.setItem(storageKey, JSON.stringify(draft().routes)); }
    catch { get('client-feedback').textContent = labels().noStorage; }
  }

  function navigate() {
    const clients = location.hash === '#clients';
    form.hidden = !clients;
    get('coverage').hidden = clients;
    get(clients ? 'clients-link' : 'lab-link').setAttribute('aria-current', 'page');
    get(clients ? 'lab-link' : 'clients-link').removeAttribute('aria-current');
  }

  form.addEventListener('input', store);
  get('client-reset').onclick = () => {
    for (const row of rows.values()) {
      if (!row.spec) continue;
      row.toggle.checked = true;
      row.timeout.value = 30;
    }
    store();
    if (!get('client-feedback').textContent) get('client-feedback').textContent = labels().restored;
  };
  form.addEventListener('submit', event => {
    event.preventDefault();
    if (!form.reportValidity() || get('client-export').disabled) return;
    const blob = new Blob([JSON.stringify(draft(), null, 2) + '\n'], {type: 'application/json'});
    const link = element('a');
    link.href = URL.createObjectURL(blob);
    link.download = 'routes.json';
    link.click();
    setTimeout(() => URL.revokeObjectURL(link.href), 1000);
    get('client-feedback').textContent = labels().exported;
  });

  language.addEventListener('change', localize);
  window.addEventListener('hashchange', navigate);
  localize();
  navigate();
})();
