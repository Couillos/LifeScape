// Errors front: every failure the daemon saw (task errors, nav dossiers,
// failed deals, brain abandons): filters, KPI tiles, hourly chart with one
// line per source, signature list (selecting one scopes the occurrences
// only), occurrence table, dossier viewer, ranked side lists. Read-only
// page, refreshed every 30 s. State lives in the query string
// (`/errors?hours=6&source=nav&signature=...`); an old `#hours=6` link is
// still read.
//
// Pure helpers (ErrorsPage.*) touch no DOM: `node errors.test.js`.
const ErrorsPage = (() => {
  'use strict';

  const SOURCES = ['task', 'nav', 'deal', 'brain'];
  const FILTER_KEYS = ['source', 'kind', 'account', 'script', 'zone', 'signature'];
  const HOURS = [1, 6, 24, 72];
  const SOURCE_COLORS = { task: '#ff6e6e', nav: '#4fc3f7', deal: '#ffb74d', brain: '#ce93d8' };

  function esc(text) {
    return String(text === null || text === undefined ? '' : text)
      .replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
  }

  // Query string: window + non-empty filters + extras. `skip` leaves keys
  // out (the summary ignores the selected signature).
  function queryString(state, extra, skip) {
    const parts = ['hours=' + encodeURIComponent(state.hours || 24)];
    for (const key of FILTER_KEYS) {
      if (state[key] && !(skip || []).includes(key)) parts.push(key + '=' + encodeURIComponent(state[key]));
    }
    for (const key in (extra || {})) parts.push(key + '=' + encodeURIComponent(extra[key]));
    return parts.join('&');
  }

  // State from `?hours=24&source=nav` (or an old `#...` hash): unknown keys
  // ignored, unknown window back to 24 h.
  function parseQuery(text) {
    const state = { hours: 24 };
    for (const key of FILTER_KEYS) state[key] = '';
    for (const pair of String(text || '').replace(/^[?#]/, '').split('&')) {
      if (!pair) continue;
      const cut = pair.indexOf('=');
      const key = cut < 0 ? pair : pair.slice(0, cut);
      let value = cut < 0 ? '' : pair.slice(cut + 1);
      try { value = decodeURIComponent(value.replace(/\+/g, ' ')); } catch (e) { /* keep raw */ }
      if (key === 'hours') {
        const hours = parseInt(value, 10);
        state.hours = HOURS.indexOf(hours) >= 0 ? hours : 24;
      } else if (FILTER_KEYS.indexOf(key) >= 0) {
        state[key] = value;
      }
    }
    return state;
  }

  function pct(rate) {
    if (rate === null || rate === undefined || !isFinite(rate)) return '-';
    return (Math.round(rate * 1000) / 10).toFixed(1) + '%';
  }

  // Trend against the previous window: signed percent, 'n/a' without one.
  function trendText(trend) {
    if (trend === null || trend === undefined || !isFinite(trend)) return 'n/a';
    return (trend > 0 ? '+' : '') + trend + '%';
  }

  // `3275, 3187` (+ ` · level 1` above ground), '-' without a position.
  function posText(pos) {
    if (!pos || pos.length !== 3) return '-';
    return pos[0] + ', ' + pos[1] + (pos[2] ? ' · level ' + pos[2] : '');
  }

  function spectateHref(account) {
    return '/#' + encodeURIComponent(account);
  }

  function lifeHref(account) {
    return '/life#' + encodeURIComponent(account);
  }

  function dossierHref(name) {
    return '/api/errors/dossier/' + encodeURIComponent(name);
  }

  // `fishing n4 · gather:fishing/shrimp` (method only when it says more).
  function taskText(row) {
    let text = row.script || '';
    if (row.node_id) text += (text ? ' ' : '') + row.node_id;
    if (row.method && row.method !== row.script) text += (text ? ' · ' : '') + row.method;
    return text;
  }

  // Hourly buckets to the 4-line chart model: slots, one series per source
  // (zero stays zero: an hour without errors is real), the total per slot
  // and the vertical maximum.
  function chartModel(hourly) {
    const buckets = hourly || [];
    const series = SOURCES.map((source) => ({
      name: source, color: SOURCE_COLORS[source],
      values: buckets.map((bucket) => bucket[source] || 0),
    }));
    const max = Math.max(0, ...series.map((line) => Math.max(0, ...line.values)));
    return { slots: buckets.map((bucket) => bucket.t), series, max,
      totals: buckets.map((bucket) => (bucket.total === undefined ? SOURCES.reduce((sum, s) => sum + (bucket[s] || 0), 0) : bucket.total)) };
  }

  // Round tick values for a 0..max axis, `count` intervals at most.
  function axisTicks(max, count) {
    const top = Math.max(1, max);
    const raw = Math.max(1, top / Math.max(1, count));
    const mag = Math.pow(10, Math.floor(Math.log10(raw)));
    let step = mag;
    for (const mult of [1, 2, 2.5, 5, 10]) {
      if (mult * mag >= raw) { step = mult * mag; break; }
    }
    const ticks = [];
    for (let value = 0; value < top + step - 1e-9; value += step) ticks.push(Math.round(value * 100) / 100);
    return ticks;
  }

  // Index of the slot under pixel `x` of a plot [left, left + width).
  function slotAt(x, left, width, count) {
    if (count <= 0 || !(width > 0)) return -1;
    const index = Math.floor(((x - left) / width) * count);
    return Math.min(count - 1, Math.max(0, index));
  }

  // `just now`, `12 min ago`, `3 h ago`, `2 d ago`.
  function ago(clock, now) {
    const span = Math.max(0, now - clock);
    if (span < 60) return 'just now';
    if (span < 3600) return Math.floor(span / 60) + ' min ago';
    if (span < 86400) return Math.floor(span / 3600) + ' h ago';
    return Math.floor(span / 86400) + ' d ago';
  }

  // Ranked side list rows: top `limit`, bar width in percent (2 minimum).
  function rankRows(rows, limit) {
    const list = (rows || []).slice(0, limit || 12);
    const most = Math.max(1, ...list.map((row) => row.count));
    return list.map((row) => ({ key: row.key, count: row.count, width: Math.max(2, Math.round(row.count / most * 100)) }));
  }

  // `nav/NoRoute` -> { source: 'nav', kind: 'NoRoute' }.
  function splitKind(key) {
    const cut = String(key).indexOf('/');
    return cut < 0 ? { source: '', kind: String(key) } : { source: key.slice(0, cut), kind: key.slice(cut + 1) };
  }

  // Readable label of an error kind; unknown kinds are shown as is.
  const KIND_LABELS = {
    Timeout: 'Timed out', StepRefused: 'Step refused', Unreachable: 'Unreachable', NoRoute: 'No route',
    DoorDidNotOpen: 'Door did not open', Interrupted: 'Interrupted', State: 'State', Failed: 'Failed',
    Usage: 'Usage', Blocked: 'Blocked', no_progress: 'No progress', exit: 'Exit',
    Io: 'Connection', Sdk: 'SDK (old)', RideDidNotMove: 'Ride did not move', RideWrongDestination: 'Ride landed elsewhere',
    mismatch: 'Items did not match', no_show: 'No-show', short: 'Short quantity', timeout: 'Deal timed out', daemon_restart: 'Daemon restart',
    abandoned: 'Abandoned', graph_stuck: 'Graph stuck', goal_stuck: 'Goal stuck', skill_banned: 'Skill banned',
    revive_cap: 'Revive cap', idle_bot: 'Idle bot', stranded: 'Stranded',
  };
  function kindLabel(kind) {
    const key = String(kind === undefined || kind === null ? '' : kind);
    return Object.prototype.hasOwnProperty.call(KIND_LABELS, key) ? KIND_LABELS[key] : key;
  }

  // Labelled fields of a dossier file (only those it has).
  function dossierFields(data) {
    const body = data || {};
    const err = body.error || {};
    const where = (point) => (point && point.x !== undefined
      ? point.x + ', ' + point.z + (point.level ? ' · level ' + point.level : '') : '');
    const fields = [
      ['Account', body.account], ['Type', err.kind], ['From', where(body.from)],
      ['To', where(body.dest)], ['Expected', err.expected], ['Observed', err.observed],
    ];
    return fields.filter((field) => field[1]);
  }

  // Active filters as [key, value] pairs (signature excluded: own chip).
  function activeFilters(state) {
    return FILTER_KEYS.filter((key) => key !== 'signature' && state[key]).map((key) => [key, state[key]]);
  }

  return { SOURCES, FILTER_KEYS, HOURS, SOURCE_COLORS, esc, queryString, parseQuery, parseHash: parseQuery, pct, trendText, posText, spectateHref, lifeHref, dossierHref, taskText, chartModel, axisTicks, slotAt, ago, rankRows, splitKind, kindLabel, KIND_LABELS, dossierFields, activeFilters };
})();

if (typeof module !== 'undefined' && module.exports) module.exports = ErrorsPage;

if (typeof document !== 'undefined') {
  const page = ErrorsPage;
  const esc = page.esc;
  const $ = (id) => document.getElementById(id);
  const sorter = (typeof TableSort !== 'undefined') ? TableSort : null;
  // Query string first, old `#hours=..` links as a fallback.
  let state = page.parseQuery(location.search || location.hash);
  let summary = null;
  let listed = null;
  let dossier = null; // { file, data, error }
  let hover = -1;
  let model = null;

  const FILTERS = [
    { key: 'source', label: 'Source', all: 'All sources', options: 'sources' },
    { key: 'kind', label: 'Type', all: 'All types', options: 'kinds' },
    { key: 'account', label: 'Account', all: 'All accounts', options: 'accounts' },
    { key: 'script', label: 'Task', all: 'All tasks', options: 'scripts' },
    { key: 'zone', label: 'Zone', all: 'All zones', options: 'zones' },
  ];
  const LABELS = { source: 'Source', kind: 'Type', account: 'Account', script: 'Task', zone: 'Zone' };

  const chip = (source) => '<span class="chip src-' + esc(source) + '">' + esc(source) + '</span>';
  const now = () => Math.floor(Date.now() / 1000);
  const pad2 = (n) => String(n).padStart(2, '0');
  const localTime = (clock) => {
    const date = new Date(clock * 1000);
    return pad2(date.getHours()) + ':' + pad2(date.getMinutes());
  };

  function render(id, columns, rows, options) {
    if (sorter) {
      sorter.render(id, columns, rows, options);
      return;
    }
    const head = '<tr>' + columns.map((c) => '<th class="' + (c.kind === 'num' ? '' : 'left') + '">' + esc(c.label) + '</th>').join('') + '</tr>';
    $(id).innerHTML = head + rows.map((row) => '<tr>' + columns.map((c) =>
      '<td class="' + (c.kind === 'num' ? '' : 'left') + '">' + (c.fmt ? c.fmt(row[c.key], row) : esc(row[c.key])) + '</td>').join('') + '</tr>').join('');
  }

  // ---- State, URL, data ---------------------------------------------------
  function writeUrl() {
    const query = page.queryString(state);
    const want = query === 'hours=24' ? location.pathname : location.pathname + '?' + query;
    if (location.pathname + location.search !== want || location.hash) history.replaceState(null, '', want);
  }

  function setFilter(changes) {
    Object.assign(state, changes);
    listed = null;
    writeUrl();
    renderControls();
    renderList();
    reload();
  }

  async function getJson(url) {
    const response = await fetch(url);
    return response.json();
  }

  function showError(text) {
    const box = $('errors');
    box.style.display = text ? 'block' : 'none';
    box.textContent = text || '';
  }

  let ticket = 0;
  async function reload() {
    const mine = ++ticket;
    const listQuery = page.queryString(state, { limit: 300 });
    const [sumResult, listResult] = await Promise.all([
      getJson('/api/errors/summary?' + page.queryString(state, null, ['signature'])).catch(() => null),
      getJson('/api/errors/list?' + listQuery).catch(() => null),
    ]);
    if (mine !== ticket) return;
    if (sumResult && sumResult.ok) {
      summary = sumResult;
      showError('');
      $('status').textContent = 'updated ' + localTime(now());
    } else {
      showError(sumResult ? 'error: ' + sumResult.error : 'Daemon unreachable, last frame kept.');
      $('status').textContent = '';
    }
    if (listResult && listResult.ok) listed = listResult;
    renderSummary();
    renderList();
  }

  // ---- Filters ------------------------------------------------------------
  function renderControls() {
    const options = (summary && summary.options) || {};
    let html = '<div class="field"><span class="label">Period</span><div class="seg" role="group" aria-label="Period">' +
      page.HOURS.map((hours) => '<button class="toggle" type="button" data-hours="' + hours + '" aria-pressed="' + (hours === state.hours) + '">' + hours + ' h</button>').join('') +
      '</div></div>';
    for (const spec of FILTERS) {
      const values = (options[spec.options] || []).slice();
      if (state[spec.key] && values.indexOf(state[spec.key]) < 0) values.unshift(state[spec.key]);
      html += '<label class="field"><span class="label">' + spec.label + '</span><select data-filter="' + spec.key + '"><option value="">' + spec.all + '</option>' +
        values.map((value) => '<option value="' + esc(value) + '"' + (value === state[spec.key] ? ' selected' : '') + '>' + esc(spec.key === 'kind' ? page.kindLabel(value) : value) + '</option>').join('') +
        '</select></label>';
    }
    const any = page.activeFilters(state).length > 0 || state.signature;
    if (any) html += '<button class="toggle" type="button" id="reset">Reset</button>';
    $('filters').innerHTML = html;
    for (const select of $('filters').querySelectorAll('select')) select.value = state[select.getAttribute('data-filter')];
    $('chips').innerHTML = page.activeFilters(state).map((pair) =>
      '<button class="toggle" type="button" data-unset="' + pair[0] + '" title="Remove this filter">' + LABELS[pair[0]] + ': <b>' + esc(pair[0] === 'kind' ? page.kindLabel(pair[1]) : pair[1]) + '</b> ×</button>').join('');
    $('selected').style.display = state.signature ? 'flex' : 'none';
    $('selsig').textContent = state.signature;
  }

  // ---- Tiles --------------------------------------------------------------
  function tile(value, label, cls) {
    return '<div class="tile"><div class="value' + (cls ? ' ' + cls : '') + '">' + esc(value) + '</div><div class="label">' + esc(label) + '</div></div>';
  }

  function renderTiles() {
    const kpis = (summary && summary.kpis) || {};
    const trend = kpis.trend_pct;
    const trendClass = trend > 0 ? 'up' : (trend < 0 ? 'down' : '');
    let html = tile(kpis.total || 0, 'errors (' + (summary ? summary.hours : state.hours) + ' h)') +
      tile(kpis.per_hour === undefined ? '-' : kpis.per_hour, 'errors / hour') +
      tile(page.trendText(trend), 'vs previous window (' + (kpis.previous_total || 0) + ')', trendClass) +
      tile(kpis.accounts || 0, 'accounts hit') +
      tile(kpis.signatures || 0, 'distinct signatures') +
      tile(page.pct(kpis.run_failure_rate), 'task failure rate (' + (kpis.runs_failed || 0) + '/' + (kpis.runs || 0) + ' runs)') +
      tile(page.pct(kpis.deal_failure_rate), 'deal failure rate (' + (kpis.deals_failed || 0) + '/' + ((kpis.deals_failed || 0) + (kpis.deals_settled || 0)) + ')');
    for (const source of page.SOURCES) html += tile(kpis[source] || 0, source + ' errors');
    $('tiles').innerHTML = html;
  }

  // ---- Chart: one line per source, legend, hover tooltip -------------------
  const PAD = { left: 48, right: 14, bottom: 24 };
  function drawChart() {
    const canvas = $('chart');
    const ctx = canvas.getContext('2d');
    const ratio = window.devicePixelRatio || 1;
    const width = Math.max(280, canvas.clientWidth || 720);
    const height = Math.max(120, canvas.clientHeight || 260);
    canvas.width = Math.round(width * ratio);
    canvas.height = Math.round(height * ratio);
    ctx.setTransform(ratio, 0, 0, ratio, 0, 0);
    ctx.fillStyle = '#111';
    ctx.fillRect(0, 0, width, height);
    ctx.font = '11px monospace';
    if (!model) return;

    // Legend (wraps), always visible.
    let lx = PAD.left, ly = 14, lines = 1;
    for (const line of model.series) {
      const need = 18 + 4 + ctx.measureText(line.name).width + 16;
      if (lx + need > width - PAD.right && lx > PAD.left) { lx = PAD.left; ly += 14; lines++; }
      ctx.fillStyle = line.color;
      ctx.fillRect(lx, ly - 7, 18, 2);
      ctx.fillStyle = '#ccc';
      ctx.fillText(line.name, lx + 22, ly - 3);
      lx += need;
    }
    const plot = { x: PAD.left, y: 8 + lines * 14 + 6, w: Math.max(10, width - PAD.left - PAD.right) };
    plot.h = Math.max(10, height - plot.y - PAD.bottom);
    const count = model.slots.length;
    if (!count) {
      ctx.fillStyle = '#888';
      ctx.fillText('No error in this window.', plot.x + 8, plot.y + 20);
      return;
    }
    const ticks = page.axisTicks(model.max, Math.max(1, Math.min(5, Math.floor(plot.h / 34))));
    const top = ticks[ticks.length - 1];
    const yOf = (value) => plot.y + plot.h - (value / top) * plot.h;
    const xOf = (i) => plot.x + plot.w * (i + 0.5) / count;
    ctx.strokeStyle = '#2a2a2a';
    ctx.fillStyle = '#888';
    ctx.textAlign = 'right';
    for (const tick of ticks) {
      const y = Math.round(yOf(tick)) + 0.5;
      ctx.beginPath(); ctx.moveTo(plot.x, y); ctx.lineTo(plot.x + plot.w, y); ctx.stroke();
      ctx.fillText(String(tick), plot.x - 6, y + 4);
    }
    ctx.textAlign = 'left';
    // Time axis: as many labels as fit.
    const span = count * 3600 > 86400;
    const label = (slot) => {
      const date = new Date(slot * 1000);
      const hour = pad2(date.getHours()) + ':' + pad2(date.getMinutes());
      return span ? pad2(date.getDate()) + '/' + pad2(date.getMonth() + 1) + ' ' + hour : hour;
    };
    ctx.font = '10px monospace';
    const labelW = ctx.measureText(label(model.slots[0])).width;
    const every = Math.max(1, Math.ceil(count / Math.max(1, Math.floor(plot.w / (labelW + 14)))));
    let lastRight = -Infinity;
    for (let i = 0; i < count; i += every) {
      const text = label(model.slots[i]);
      const w = ctx.measureText(text).width;
      const left = Math.min(Math.max(xOf(i) - w / 2, plot.x), plot.x + plot.w - w);
      if (left < lastRight + 8) continue;
      ctx.fillText(text, left, plot.y + plot.h + 14);
      lastRight = left + w;
    }
    ctx.font = '11px monospace';
    // Lines.
    ctx.lineWidth = 2;
    ctx.lineJoin = 'round';
    for (const line of model.series) {
      ctx.strokeStyle = line.color;
      ctx.beginPath();
      line.values.forEach((value, i) => (i ? ctx.lineTo(xOf(i), yOf(value)) : ctx.moveTo(xOf(i), yOf(value))));
      ctx.stroke();
      if (count === 1) { ctx.fillStyle = line.color; ctx.fillRect(xOf(0) - 2, yOf(line.values[0]) - 2, 4, 4); }
    }
    ctx.lineWidth = 1;
    canvas._geometry = plot;
    // Hover crosshair + tooltip.
    if (hover >= 0 && hover < count) {
      const x = xOf(hover);
      ctx.strokeStyle = '#777';
      ctx.setLineDash([4, 3]);
      ctx.beginPath(); ctx.moveTo(x, plot.y); ctx.lineTo(x, plot.y + plot.h); ctx.stroke();
      ctx.setLineDash([]);
      for (const line of model.series) {
        ctx.fillStyle = line.color;
        ctx.beginPath(); ctx.arc(x, yOf(line.values[hover]), 3, 0, Math.PI * 2); ctx.fill();
      }
      const date = new Date(model.slots[hover] * 1000);
      const stamp = pad2(date.getDate()) + '/' + pad2(date.getMonth() + 1) + ' ' + pad2(date.getHours()) + ':00';
      const rows = [{ text: stamp, color: '#eee' }, { text: 'total ' + model.totals[hover], color: '#ff0' }]
        .concat(model.series.map((line) => ({ text: line.name + ' ' + line.values[hover], color: line.color })));
      const boxW = Math.max(...rows.map((r) => ctx.measureText(r.text).width)) + 16;
      const boxH = rows.length * 14 + 10;
      let bx = x + 12;
      if (bx + boxW > plot.x + plot.w) bx = x - boxW - 12;
      bx = Math.max(plot.x, bx);
      const by = plot.y + 4;
      ctx.fillStyle = 'rgba(0,0,0,0.88)';
      ctx.strokeStyle = '#555';
      ctx.fillRect(bx, by, boxW, boxH);
      ctx.strokeRect(bx, by, boxW, boxH);
      rows.forEach((r, i) => { ctx.fillStyle = r.color; ctx.fillText(r.text, bx + 8, by + 16 + i * 14); });
    }
  }

  function renderChart() {
    model = page.chartModel((summary && summary.hourly) || []);
    $('charthint').textContent = model.slots.length ? '(one point per hour, one line per source)' : '';
    drawChart();
  }

  function hoverAt(event) {
    const canvas = $('chart');
    if (!model || !canvas._geometry) return;
    const rect = canvas.getBoundingClientRect();
    const point = event.touches && event.touches[0] ? event.touches[0] : event;
    const x = point.clientX - rect.left;
    const plot = canvas._geometry;
    const next = x < plot.x - 4 || x > plot.x + plot.w + 4 ? -1 : page.slotAt(x, plot.x, plot.w, model.slots.length);
    if (next !== hover) { hover = next; drawChart(); }
  }

  // ---- Tables -------------------------------------------------------------
  const GROUP_COLS = [
    { key: 'count', label: 'count', kind: 'num' },
    { key: 'share', label: 'share', kind: 'num', fmt: (v) => page.pct(v) },
    { key: 'source', label: 'source', kind: 'str', fmt: (v) => chip(v) },
    { key: 'kind', label: 'type', kind: 'str', fmt: (v) => esc(page.kindLabel(v)) },
    { key: 'signature', label: 'signature', kind: 'str', fmt: (v) => '<span class="sig" title="' + esc(v) + '">' + esc(v) + '</span>' },
    { key: 'accounts', label: 'accounts', kind: 'num', fmt: (v, row) => '<span title="' + esc((row.top_accounts || []).join(', ')) + '">' + esc(v) + '</span>' },
    { key: 'top_zone', label: 'top zone', kind: 'str' },
    { key: 'top_script', label: 'top task', kind: 'str' },
    { key: 'last_seen', label: 'last seen', kind: 'num', fmt: (v) => esc(page.ago(v, now())) },
  ];
  const SCRIPT_COLS = [
    { key: 'script', label: 'task', kind: 'str' },
    { key: 'runs', label: 'runs', kind: 'num' },
    { key: 'failed', label: 'failed', kind: 'num' },
    { key: 'blocked', label: 'blocked', kind: 'num' },
    { key: 'failure_rate', label: 'fail %', kind: 'num', fmt: (v) => page.pct(v) },
    { key: 'errors', label: 'errors', kind: 'num' },
  ];
  const ROW_COLS = [
    { key: 'time', label: 'time (UTC)', kind: 'str' },
    { key: 'account', label: 'account', kind: 'str', fmt: (v, row) => v
      ? esc(v) + ' <a href="' + page.spectateHref(v) + '" title="Spectate this bot">watch</a> <a href="' + page.lifeHref(v) + '" title="Life of this bot">life</a>' +
        (row.peer ? ' <span class="muted" title="Counterpart">↔ ' + esc(row.peer) + '</span>' : '')
      : '-' },
    { key: 'source', label: 'source', kind: 'str', fmt: (v) => chip(v) },
    { key: 'kind', label: 'type', kind: 'str', fmt: (v) => esc(page.kindLabel(v)) },
    { key: 'task', label: 'task', kind: 'str', fmt: (v, row) => '<span title="' + esc(row.args || '') + '">' + esc(v || '-') + '</span>' },
    { key: 'message', label: 'message', kind: 'str', fmt: (v, row) => '<span class="msg" title="' + esc(v + '\n\nsignature: ' + row.signature) + '">' + esc(v) +
      (row.detail && String(v).indexOf(row.detail) < 0 ? ' <span class="muted">' + esc(row.detail) + '</span>' : '') + '</span>' },
    { key: 'pos_text', label: 'position (x, z)', kind: 'str' },
    { key: 'zone', label: 'zone', kind: 'str' },
    { key: 'dossier', label: 'dossier', kind: 'str', fmt: (v) => v
      ? '<button class="toggle" type="button" data-dossier="' + esc(v) + '">open</button> <a href="' + page.dossierHref(v) + '" target="_blank" rel="noopener">json</a>'
      : '-' },
  ];

  function rankList(id, rows, key) {
    const list = page.rankRows(rows, 12);
    if (!list.length) { $(id).innerHTML = '<div class="muted">Nothing to show.</div>'; return; }
    $(id).innerHTML = '<ul class="rank">' + list.map((row) => {
      let on;
      let name = esc(row.key);
      if (key === 'kind') {
        const parts = page.splitKind(row.key);
        on = !!state.kind && state.source === parts.source && state.kind === parts.kind;
        name = chip(parts.source) + ' ' + esc(page.kindLabel(parts.kind));
      } else {
        on = state[key] === row.key;
      }
      return '<li><button type="button" data-rank="' + key + '" data-value="' + esc(row.key) + '" aria-pressed="' + on + '">' +
        '<span class="name" title="' + esc(row.key) + '">' + name + '</span><span class="n">' + esc(row.count) + '</span>' +
        '<span class="bar"><span style="width:' + row.width + '%"></span></span></button></li>';
    }).join('') + '</ul>';
  }

  function renderSummary() {
    renderControls();
    renderTiles();
    renderChart();
    if (!summary) return;
    renderGroups();
    rankList('kinds', summary.by_kind, 'kind');
    render('scripts', SCRIPT_COLS, summary.scripts || [], {
      rowAttrs: (row) => ({ 'data-pick': 'script', 'data-key': row.script, class: state.script === row.script ? 'cur' : '' }) });
    rankList('zones', summary.by_zone, 'zone');
    rankList('accounts', summary.by_account, 'account');
  }

  function renderGroups() {
    const groups = (summary && summary.groups) || [];
    render('groups', GROUP_COLS, groups, {
      rowAttrs: (row) => ({ 'data-pick': 'group', 'data-index': groups.indexOf(row),
        class: state.signature && row.signature === state.signature ? 'cur' : '' }),
    });
  }

  function renderList() {
    const rows = ((listed && listed.rows) || []).map((row) => Object.assign({}, row, { task: page.taskText(row), pos_text: page.posText(row.pos) }));
    render('rows', ROW_COLS, rows);
    $('listinfo').textContent = listed
      ? '(newest first, ' + rows.length + ' of ' + listed.total + (state.signature ? ', one signature' : '') + ')'
      : '(loading…)';
    $('selected').style.display = state.signature ? 'flex' : 'none';
    $('selsig').textContent = state.signature;
  }

  // ---- Dossier ------------------------------------------------------------
  function renderDossier() {
    $('dossier').style.display = dossier ? 'block' : 'none';
    if (!dossier) return;
    $('dossiertitle').textContent = 'Dossier ' + dossier.file;
    const body = $('dossierbody');
    if (dossier.error) { body.innerHTML = '<div class="down" style="color:#ff1744">' + esc(dossier.error) + '</div>'; return; }
    if (!dossier.data) { body.innerHTML = '<div class="muted">loading…</div>'; return; }
    body.innerHTML = '<dl>' + page.dossierFields(dossier.data).map((f) => '<dt>' + esc(f[0]) + '</dt><dd>' + esc(f[0] === 'Type' ? page.kindLabel(f[1]) : f[1]) + '</dd>').join('') + '</dl>' +
      '<h2>Raw content</h2><pre>' + esc(JSON.stringify(dossier.data, null, 2)) + '</pre>';
  }

  async function openDossier(file) {
    dossier = { file, data: null, error: null };
    renderDossier();
    $('dossier').scrollIntoView({ block: 'nearest' });
    try {
      const data = await getJson(page.dossierHref(file));
      if (!dossier || dossier.file !== file) return;
      if (data && data.ok === false) dossier.error = 'Dossier not found: ' + (data.error || file);
      else dossier.data = data;
    } catch (e) {
      if (!dossier || dossier.file !== file) return;
      dossier.error = 'Dossier not found: ' + file;
    }
    renderDossier();
  }

  // ---- Events -------------------------------------------------------------
  $('filters').addEventListener('click', (event) => {
    const button = event.target.closest('button');
    if (!button) return;
    if (button.id === 'reset') {
      const cleared = {};
      for (const key of page.FILTER_KEYS) cleared[key] = '';
      setFilter(cleared);
    } else if (button.hasAttribute('data-hours')) {
      setFilter({ hours: parseInt(button.getAttribute('data-hours'), 10) || 24 });
    }
  });
  $('filters').addEventListener('change', (event) => {
    const select = event.target.closest('select[data-filter]');
    if (select) setFilter({ [select.getAttribute('data-filter')]: select.value });
  });
  $('chips').addEventListener('click', (event) => {
    const button = event.target.closest('[data-unset]');
    if (button) setFilter({ [button.getAttribute('data-unset')]: '' });
  });
  $('clearsig').addEventListener('click', () => { setFilter({ signature: '' }); renderGroups(); });

  // A signature row scopes only the occurrences; other rows filter.
  document.addEventListener('click', (event) => {
    const dossierButton = event.target.closest('[data-dossier]');
    if (dossierButton) { openDossier(dossierButton.getAttribute('data-dossier')); return; }
    const rank = event.target.closest('button[data-rank]');
    if (rank) {
      const key = rank.getAttribute('data-rank');
      const value = rank.getAttribute('data-value');
      if (key === 'kind') {
        const parts = page.splitKind(value);
        const same = state.source === parts.source && state.kind === parts.kind;
        setFilter(same ? { source: '', kind: '' } : parts);
      } else {
        setFilter({ [key]: state[key] === value ? '' : value });
      }
      return;
    }
    if (event.target.closest('a') || event.target.closest('th') || event.target.closest('button')) return;
    const row = event.target.closest('tr[data-pick]');
    if (!row || !summary) return;
    if (row.getAttribute('data-pick') === 'group') {
      const group = (summary.groups || [])[parseInt(row.getAttribute('data-index'), 10)];
      if (!group) return;
      setFilter({ signature: state.signature === group.signature ? '' : group.signature });
      renderGroups();
      if (state.signature) $('selected').scrollIntoView({ behavior: 'smooth', block: 'start' });
    } else {
      const key = row.getAttribute('data-key');
      setFilter({ script: state.script === key ? '' : key });
    }
  });
  $('closedossier').addEventListener('click', () => { dossier = null; renderDossier(); });

  const chartEl = $('chart');
  chartEl.addEventListener('mousemove', hoverAt);
  chartEl.addEventListener('mouseleave', () => { hover = -1; drawChart(); });
  chartEl.addEventListener('touchstart', hoverAt, { passive: true });
  chartEl.addEventListener('touchmove', hoverAt, { passive: true });
  window.addEventListener('resize', () => drawChart());

  writeUrl();
  renderControls();
  renderTiles();
  reload();
  setInterval(reload, 30000);
}
