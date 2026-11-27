// XP page (2026-11-22, redone 2026-11-27). The daemon computes a snapshot
// every 30 min (like hiscores, `xp_service`); this page only reads
// `/api/xp` (cached bytes). Every rate is a ratio of sums (sum of XP /
// sum of work ticks), never a mean of rates.
//
// One period (24 h, 7 days, whole history) drives the whole page except
// "Best methods" (always 24 h). The per-skill trend is drawn as small
// multiples (one small chart per skill) rather than 15 lines on one plot.
// URL state: ?period=7d|all &mode=efficiency &skill=mining (shareable).
//
// Pure helpers (XpPage.*) touch no DOM: `node xp.test.js`.
const XpPage = (() => {
  'use strict';

  const RATE_LABEL = 'XP / 6000 ticks';
  const MODES = [
    {
      key: 'fleet_rate',
      label: 'Contribution to the fleet',
      help: 'XP the skill brings to the fleet per 6000 ticks of work of the whole fleet.',
    },
    {
      key: 'efficiency',
      label: 'Skill efficiency',
      help: 'XP gained per 6000 ticks spent working on this skill.',
    },
  ];
  const PERIOD_LABELS = { '24h': '24 h', '7d': '7 days', all: 'Whole history' };
  const PERIOD_TEXT = { '24h': 'over 24 h', '7d': 'over 7 days', all: 'over the whole history' };
  const PERIOD_KEYS = ['24h', '7d', 'all'];

  function esc(text) {
    return String(text === null || text === undefined ? '' : text)
      .replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
  }

  const missing = (value) => value === null || value === undefined || !isFinite(value);

  function formatNumber(value) {
    if (missing(value)) return '-';
    const digits = String(Math.floor(Math.abs(value)));
    let out = '';
    for (let index = 0; index < digits.length; index++) {
      if (index > 0 && (digits.length - index) % 3 === 0) out += ',';
      out += digits[index];
    }
    return (value < 0 ? '-' : '') + out;
  }

  // Rates are per 6000 ticks: 9312.4 -> "9,312", 42.37 -> "42.4"; null -> "-".
  function formatRate(value) {
    if (missing(value)) return '-';
    if (Math.abs(value) >= 100) return formatNumber(Math.round(value));
    return value.toFixed(1);
  }

  // Axis labels stay narrow: 4000000 -> "4 M", 250000 -> "250 k".
  function formatAxis(value) {
    if (missing(value)) return '-';
    if (value === 0) return '0';
    const size = Math.abs(value);
    if (size >= 1e6) return (value / 1e6).toFixed(size % 1e6 === 0 ? 0 : 1) + ' M';
    if (size >= 1e4) return formatNumber(Math.round(value / 1e3)) + ' k';
    return formatRate(value);
  }

  function formatShare(value) {
    if (missing(value)) return '-';
    const percent = value * 100;
    return (percent >= 10 ? percent.toFixed(0) : percent.toFixed(1)) + ' %';
  }

  // 380 -> "+380 %", -12.5 -> "-12.5 %", null -> "-".
  function formatChange(value) {
    if (missing(value)) return '-';
    const text = Math.abs(value) >= 100 ? String(Math.round(value)) : value.toFixed(1);
    return (value > 0 ? '+' : '') + text + ' %';
  }

  function changeClass(value) {
    if (missing(value) || Math.abs(value) < 1) return '';
    return value > 0 ? 'up' : 'down';
  }

  function span(seconds) {
    const value = Math.max(0, Math.round(seconds));
    if (value < 60) return value + ' s';
    if (value < 3600) return Math.round(value / 60) + ' min';
    return Math.floor(value / 3600) + ' h ' + String(Math.floor((value % 3600) / 60)).padStart(2, '0');
  }

  // Width of one time bucket in words: 3600 -> "1 hour", 21600 -> "6 hours", 86400 -> "1 day".
  function bucketText(seconds) {
    if (!seconds) return '';
    if (seconds % 86400 === 0) return seconds / 86400 + (seconds === 86400 ? ' day' : ' days');
    if (seconds % 3600 === 0) return seconds / 3600 + (seconds === 3600 ? ' hour' : ' hours');
    return Math.round(seconds / 60) + ' min';
  }

  function freshness(snapshot, nowSeconds) {
    if (!snapshot || !snapshot.generated_at) return '';
    let text = 'updated ' + span(nowSeconds - snapshot.generated_at) + ' ago';
    if (snapshot.next_at) {
      const left = snapshot.next_at - nowSeconds;
      text += left > 0 ? ' · next update in ' + span(left) : ' · next update imminent';
    }
    return text;
  }

  function mode(key) {
    return MODES.find((entry) => entry.key === key) || MODES[0];
  }

  // Page state from the query string; unknown values fall back to defaults.
  function readQuery(search) {
    const params = new URLSearchParams(search || '');
    const period = params.get('period');
    return {
      period: PERIOD_KEYS.includes(period) ? period : '24h',
      mode: params.get('mode') === 'efficiency' ? 'efficiency' : 'fleet_rate',
      skill: params.get('skill') || null,
    };
  }

  // Query string of a state; defaults are left out ("" when all default).
  function writeQuery(state) {
    const params = new URLSearchParams();
    if (state.period && state.period !== '24h') params.set('period', state.period);
    if (state.mode === 'efficiency') params.set('mode', 'efficiency');
    if (state.skill) params.set('skill', state.skill);
    const text = params.toString();
    return text ? '?' + text : '';
  }

  // Data of one timeframe: "24h" = last 24 hourly slots of the week
  // series, "7d" = the 7 day hourly series, "all" = the whole-history series
  // (bucket width chosen by the daemon). Same shape for the three.
  function chartView(snapshot, periodKey) {
    const week = {
      bucket_seconds: snapshot.bucket_seconds, slots: snapshot.slots || [], fleet_ticks: snapshot.fleet_ticks || [],
      fleet_xp: snapshot.fleet_xp || [], fleet_rate: snapshot.fleet_rate || [], series: snapshot.series || {},
    };
    if (periodKey === 'all') return snapshot.history_chart || { bucket_seconds: week.bucket_seconds, slots: [], fleet_ticks: [], fleet_xp: [], fleet_rate: [], series: {} };
    if (periodKey !== '24h') return week;
    const count = 24;
    const tail = (list) => list.slice(Math.max(0, list.length - count));
    const series = {};
    for (const skill of Object.keys(week.series)) {
      series[skill] = {};
      for (const key of Object.keys(week.series[skill])) series[skill][key] = tail(week.series[skill][key]);
    }
    return {
      bucket_seconds: week.bucket_seconds, slots: tail(week.slots), fleet_ticks: tail(week.fleet_ticks),
      fleet_xp: tail(week.fleet_xp), fleet_rate: tail(week.fleet_rate), series,
    };
  }

  // The two fleet lines: raw XP per bucket, XP per 6000 fleet ticks.
  function fleetLines(view) {
    return {
      xp: [{ skill: 'Fleet XP', color: '#ff0', values: view.fleet_xp || [] }],
      rate: [{ skill: RATE_LABEL, color: '#04A800', values: view.fleet_rate || [] }],
    };
  }

  // The single line of one skill's small chart.
  function skillLine(view, skill, modeKey) {
    return [{ skill, color: '#04A800', values: ((view.series || {})[skill] || {})[modeKey] || [] }];
  }

  // Index of the slot still being filled when the snapshot was taken
  // (its line segment is drawn dashed), -1 when the last slot is closed.
  function liveIndex(view, generatedAt) {
    const slots = (view && view.slots) || [];
    if (!slots.length || !generatedAt) return -1;
    const last = slots.length - 1;
    return slots[last] + (view.bucket_seconds || 0) > generatedAt ? last : -1;
  }

  // Top of the value scale over the lines (0 when nothing is drawn).
  function chartMax(lines) {
    let max = 0;
    for (const line of lines) {
      for (const value of line.values) if (value !== null && value !== undefined && value > max) max = value;
    }
    return max;
  }

  // Slot nearest to a pixel x in a plot starting at `plotX`, `plotW` wide.
  function slotAt(x, plotX, plotW, slotCount) {
    if (slotCount <= 0) return -1;
    const ratio = (x - plotX) / plotW;
    return Math.max(0, Math.min(slotCount - 1, Math.round(ratio * (slotCount - 1))));
  }

  // Tooltip lines of one slot, highest value first, gaps skipped.
  function tooltipLines(view, lines, slot, label) {
    const rows = lines
      .map((line) => ({ skill: line.skill, color: line.color, value: line.values[slot] }))
      .filter((row) => row.value !== null && row.value !== undefined)
      .sort((left, right) => right.value - left.value);
    const out = [{ text: label + ' · ' + formatNumber((view.fleet_ticks || [])[slot]) + ' work ticks', color: '#eee' }];
    for (const row of rows) out.push({ text: row.skill + ' ' + formatRate(row.value), color: row.color });
    return out;
  }

  // Table rows for one period, ordered by XP per hour (biggest first).
  // `method_rate` carries the best method's rate so that column sorts.
  function skillRows(snapshot, periodKey) {
    return (snapshot.table || [])
      .map((entry) => {
        const row = Object.assign({ skill: entry.skill }, (entry.periods || {})[periodKey] || {});
        row.method_rate = row.best_method ? row.best_method.xp_rate : null;
        return row;
      })
      .sort((left, right) => (right.xp_per_hour || 0) - (left.xp_per_hour || 0) || left.skill.localeCompare(right.skill));
  }

  function methodText(best) {
    if (!best) return '-';
    return best.method + ' · ' + formatRate(best.xp_rate) + ' · ' + formatNumber(best.ticks) + ' ticks · ' + best.runs + (best.runs === 1 ? ' run' : ' runs');
  }

  return {
    MODES, RATE_LABEL, PERIOD_LABELS, PERIOD_TEXT, PERIOD_KEYS, esc, formatNumber, formatRate, formatAxis, formatShare, formatChange,
    changeClass, span, bucketText, freshness, mode, readQuery, writeQuery, chartView, fleetLines, skillLine, liveIndex, chartMax,
    slotAt, tooltipLines, skillRows, methodText,
  };
})();

if (typeof module !== 'undefined' && module.exports) module.exports = XpPage;

if (typeof document !== 'undefined') {
  const page = XpPage;
  const Icons = typeof LifeIcons !== 'undefined' ? LifeIcons : { skill: () => '' };
  const byId = (id) => document.getElementById(id);
  const state = page.readQuery(location.search);
  let snapshot = null;
  let loadError = '';

  const FULL_PAD = { left: 56, right: 14, top: 10, bottom: 22 };
  const MINI_PAD = { left: 38, right: 6, top: 6, bottom: 15 };

  // Canvas height for its width: fleet charts 160-240 px, small charts 84 px.
  const fullHeight = (width) => Math.round(Math.max(160, Math.min(240, width * 0.38)));
  const miniHeight = () => 84;

  // One canvas: `lines` over the slots of `view`, a crosshair and tooltip
  // when `hoverSlot >= 0`, the slot still being filled drawn dashed.
  function drawPlot(chart, hoverSlot) {
    const canvas = chart.canvas;
    const view = snapshot ? page.chartView(snapshot, state.period) : null;
    const lines = view ? chart.lines(view) : [];
    const mini = !!chart.mini;
    const pad = mini ? MINI_PAD : FULL_PAD;
    const context = canvas.getContext('2d');
    const ratio = window.devicePixelRatio || 1;
    const width = Math.max(mini ? 120 : 280, canvas.clientWidth || 600);
    const height = (mini ? miniHeight : fullHeight)(width);
    canvas.width = Math.round(width * ratio);
    canvas.height = Math.round(height * ratio);
    canvas.style.height = height + 'px';
    context.setTransform(ratio, 0, 0, ratio, 0, 0);
    context.fillStyle = '#111';
    context.fillRect(0, 0, width, height);
    context.font = (mini ? '10px' : '11px') + ' monospace';
    const slots = (view && view.slots) || [];
    const plotW = width - pad.left - pad.right, plotH = height - pad.top - pad.bottom;
    const max = page.chartMax(lines);
    if (!slots.length || max <= 0) {
      context.fillStyle = '#555';
      context.textAlign = 'center';
      context.fillText(snapshot ? 'no data' : 'loading…', width / 2, height / 2 + 4);
      return;
    }
    const ticks = mini ? LifeChart.niceTicks(0, max, 1) : LifeChart.niceTicks(0, max, LifeChart.tickCount(plotH, 40, 6));
    const top = ticks[ticks.length - 1] || 1;
    const xOf = (index) => pad.left + (slots.length > 1 ? (index / (slots.length - 1)) * plotW : plotW / 2);
    const yOf = (value) => pad.top + plotH - (value / top) * plotH;
    context.strokeStyle = '#2a2a2a';
    context.fillStyle = '#888';
    context.textAlign = 'right';
    for (const tick of mini ? [0, top] : ticks) {
      const y = yOf(tick);
      context.beginPath(); context.moveTo(pad.left, y); context.lineTo(pad.left + plotW, y); context.stroke();
      context.fillText(page.formatAxis(tick), pad.left - 5, y + (mini && tick === top ? 8 : 4));
    }
    if (mini) {
      context.textAlign = 'left';
      context.fillText(LifeChart.axisLabel(slots[0], view.bucket_seconds, slots.length), pad.left, height - 4);
      context.textAlign = 'right';
      context.fillText(LifeChart.axisLabel(slots[slots.length - 1], view.bucket_seconds, slots.length), pad.left + plotW, height - 4);
    } else {
      context.textAlign = 'center';
      const every = LifeChart.labelEvery(slots.length, plotW, slots.length * view.bucket_seconds > 86400 ? 80 : 40);
      for (let index = 0; index < slots.length; index += every) {
        context.fillText(LifeChart.axisLabel(slots[index], view.bucket_seconds, slots.length), xOf(index), height - 7);
      }
    }
    const live = page.liveIndex(view, snapshot.generated_at);
    context.lineWidth = mini ? 1.5 : 2;
    for (const line of lines) {
      context.strokeStyle = line.color;
      let previous = -1;
      line.values.forEach((value, index) => {
        if (value === null || value === undefined) { previous = -1; return; }
        if (previous >= 0) {
          context.setLineDash(index === live ? [4, 3] : []);
          context.beginPath();
          context.moveTo(xOf(previous), yOf(line.values[previous]));
          context.lineTo(xOf(index), yOf(value));
          context.stroke();
        } else if (index === line.values.length - 1 || line.values[index + 1] === null || line.values[index + 1] === undefined) {
          context.fillStyle = line.color; // lone point between two gaps
          context.fillRect(xOf(index) - 1.5, yOf(value) - 1.5, 3, 3);
        }
        previous = index;
      });
      context.setLineDash([]);
    }
    if (hoverSlot >= 0) drawTip(context, view, lines, hoverSlot, live, { xOf, yOf, pad, plotH, width, mini });
  }

  function drawTip(context, view, lines, slot, live, geometry) {
    const x = geometry.xOf(slot);
    context.strokeStyle = '#666';
    context.lineWidth = 1;
    context.beginPath(); context.moveTo(x, geometry.pad.top); context.lineTo(x, geometry.pad.top + geometry.plotH); context.stroke();
    for (const line of lines) {
      const value = line.values[slot];
      if (value === null || value === undefined) continue;
      context.fillStyle = line.color;
      context.beginPath(); context.arc(x, geometry.yOf(value), 3, 0, Math.PI * 2); context.fill();
    }
    const label = LifeChart.periodLabel(view.slots[slot], view.bucket_seconds) + (slot === live ? ' (in progress)' : '');
    let rows = page.tooltipLines(view, lines, slot, label);
    if (geometry.mini) rows = [{ text: label, color: '#eee' }].concat(rows.slice(1).map((row) => ({ text: page.formatRate(lines[0].values[slot]), color: row.color })));
    const lineH = geometry.mini ? 12 : 14;
    const boxW = Math.min(geometry.width - 4, Math.max(...rows.map((row) => context.measureText(row.text).width)) + 12);
    const boxH = rows.length * lineH + 6;
    let boxX = x + 10 + boxW > geometry.width ? x - 10 - boxW : x + 10;
    boxX = Math.max(2, boxX);
    context.fillStyle = 'rgba(0,0,0,0.88)';
    context.fillRect(boxX, geometry.pad.top, boxW, boxH);
    context.strokeStyle = '#555';
    context.strokeRect(boxX, geometry.pad.top, boxW, boxH);
    context.textAlign = 'left';
    rows.forEach((row, index) => { context.fillStyle = row.color; context.fillText(row.text, boxX + 6, geometry.pad.top + lineH - 1 + index * lineH); });
  }

  // Every chart of the page: the two fleet charts, then one per skill.
  const charts = [
    { canvas: byId('fleetxp'), lines: (view) => page.fleetLines(view).xp },
    { canvas: byId('fleetrate'), lines: (view) => page.fleetLines(view).rate },
  ];
  const minis = new Map(); // skill -> {chart, box}
  let miniKey = '';

  function bindHover(chart) {
    const canvas = chart.canvas;
    const pad = chart.mini ? MINI_PAD : FULL_PAD;
    const hover = (event) => {
      if (!snapshot) return;
      const rect = canvas.getBoundingClientRect();
      const point = event.touches ? event.touches[0] : event;
      const view = page.chartView(snapshot, state.period);
      drawPlot(chart, page.slotAt(point.clientX - rect.left, pad.left, rect.width - pad.left - pad.right, (view.slots || []).length));
    };
    canvas.addEventListener('mousemove', hover);
    canvas.addEventListener('touchstart', hover, { passive: true });
    canvas.addEventListener('touchmove', hover, { passive: true });
    canvas.addEventListener('mouseleave', () => drawPlot(chart, -1));
    canvas.addEventListener('touchend', () => drawPlot(chart, -1));
  }
  charts.forEach(bindHover);

  function drawAll() {
    for (const chart of charts) drawPlot(chart, -1);
  }

  // Small multiples: built once per skill list, values refreshed in place.
  function buildMinis() {
    const skills = snapshot.skills || [];
    if (miniKey === skills.join(',')) return;
    miniKey = skills.join(',');
    for (const skill of minis.keys()) {
      const index = charts.indexOf(minis.get(skill).chart);
      if (index >= 0) charts.splice(index, 1);
    }
    minis.clear();
    byId('minis').innerHTML = skills.map((skill) =>
      '<button type="button" class="mini" data-skill="' + page.esc(skill) + '" aria-pressed="false">'
      + '<span class="mini-head">' + Icons.skill(skill) + page.esc(skill) + '</span>'
      + '<span class="mini-value"><b></b><span class="muted">' + page.RATE_LABEL + '</span><span class="mini-flag"></span></span>'
      + '<canvas class="plot" aria-label="' + page.esc(skill) + ' ' + page.RATE_LABEL + '"></canvas></button>').join('');
    for (const box of byId('minis').querySelectorAll('.mini')) {
      const skill = box.dataset.skill;
      const chart = { canvas: box.querySelector('canvas'), mini: true, lines: (view) => page.skillLine(view, skill, state.mode) };
      charts.push(chart);
      bindHover(chart);
      minis.set(skill, { chart, box });
    }
  }

  function renderMinis() {
    buildMinis();
    const stats = new Map((snapshot.table || []).map((entry) => [entry.skill, (entry.periods || {})[state.period] || {}]));
    for (const [skill, mini] of minis) {
      const row = stats.get(skill) || {};
      mini.box.querySelector('.mini-value b').textContent = page.formatRate(row[state.mode]);
      mini.box.querySelector('.mini-flag').textContent = row.idle ? 'barely active' : '';
      mini.box.setAttribute('aria-pressed', skill === state.skill ? 'true' : 'false');
    }
  }

  function toggles(attribute, entries, current) {
    return entries.map(([key, label]) =>
      '<button class="toggle" data-' + attribute + '="' + key + '" aria-pressed="' + (key === current) + '">' + page.esc(label) + '</button>').join('');
  }

  function renderControls() {
    const periods = snapshot && snapshot.periods ? snapshot.periods.map((period) => period.key) : page.PERIOD_KEYS;
    byId('periods').innerHTML = toggles('period', periods.map((key) => [key, page.PERIOD_LABELS[key] || key]), state.period);
    byId('modes').innerHTML = toggles('mode', page.MODES.map((entry) => [entry.key, entry.label]), state.mode);
    byId('modehelp').textContent = page.mode(state.mode).help;
  }

  function renderCards() {
    const fleet = (snapshot.fleet || {})[state.period] || {};
    const when = page.PERIOD_TEXT[state.period];
    const card = (value, label, hint) => '<div class="card"><b>' + page.esc(value) + '</b>' + page.esc(label) + (hint ? ' <span>' + page.esc(hint) + '</span>' : '') + '</div>';
    byId('cards').innerHTML = card(page.formatNumber(fleet.xp), 'XP gained', when)
      + card(page.formatRate(fleet.xp_rate), page.RATE_LABEL, 'whole fleet')
      + card(page.formatNumber(fleet.work_ticks), 'Work ticks', when)
      + card(page.formatNumber(fleet.bots), 'Bots', 'that worked');
    const view = page.chartView(snapshot, state.period);
    byId('bucket').textContent = view.bucket_seconds ? 'per ' + page.bucketText(view.bucket_seconds) : '';
  }

  const SKILL_COLUMNS = () => {
    const idleShare = Math.round((snapshot.idle_share || 0.01) * 100);
    const columns = [
      { key: 'skill', label: 'Skill', kind: 'str', fmt: (value, row) => Icons.skill(value) + page.esc(value) + (row.idle ? '<span class="tag" title="Under ' + idleShare + ' % of the fleet work time">barely active</span>' : '') },
      { key: 'xp', label: 'XP gained', kind: 'num', fmt: (value) => page.formatNumber(value) },
      { key: 'efficiency', label: 'Efficiency', kind: 'num', fmt: (value) => page.formatRate(value) },
      { key: 'fleet_rate', label: 'Fleet contribution', kind: 'num', fmt: (value) => page.formatRate(value) },
      { key: 'xp_per_hour', label: 'XP / h', kind: 'num', fmt: (value) => page.formatNumber(value) },
      { key: 'share', label: 'Share of work time', kind: 'num', fmt: (value) => page.formatShare(value) },
      { key: 'bots', label: 'Bots', kind: 'num', fmt: (value) => page.formatNumber(value) },
    ];
    if (state.period !== 'all') {
      columns.push({ key: 'change_percent', label: 'Change vs previous', kind: 'num', fmt: (value) => '<span class="' + page.changeClass(value) + '">' + page.formatChange(value) + '</span>' });
    }
    columns.push({ key: 'method_rate', label: 'Best method (XP / 6000 ticks, sample)', kind: 'num', fmt: (value, row) => '<span style="float:left">' + page.esc(page.methodText(row.best_method)) + '</span>' });
    return columns;
  };

  function renderSkills() {
    const rows = page.skillRows(snapshot, state.period);
    const columns = SKILL_COLUMNS();
    const draw = () => TableSort.render('skills', columns, rows, {
      rowAttrs: (row) => ({
        'data-skill': row.skill,
        class: [row.idle ? 'idle' : '', row.skill === state.skill ? 'picked' : ''].join(' ').trim(),
      }),
    });
    draw();
    const idle = rows.filter((row) => row.idle).length;
    byId('skillshint').textContent = page.PERIOD_TEXT[state.period] + ' · click a row or a chart to highlight a skill'
      + (idle ? ' · red: under ' + Math.round((snapshot.idle_share || 0.01) * 100) + ' % of the fleet work time' : '');
  }

  const METHOD_COLUMNS = [
    { key: 'skill', label: 'Skill', kind: 'str', fmt: (value) => Icons.skill(value) + page.esc(value) },
    { key: 'method', label: 'Method', kind: 'str' },
    { key: 'xp_rate', label: page.RATE_LABEL, kind: 'num', fmt: (value) => page.formatRate(value) },
    { key: 'ticks', label: 'Work ticks', kind: 'num', fmt: (value) => page.formatNumber(value) },
    { key: 'runs', label: 'Runs', kind: 'num', fmt: (value) => page.formatNumber(value) },
    { key: 'bots', label: 'Bots', kind: 'num', fmt: (value) => page.formatNumber(value) },
  ];

  function renderMethods() {
    TableSort.render('methods', METHOD_COLUMNS, snapshot.top_methods || []);
    byId('methodnote').textContent = 'Planner methods with at least ' + page.formatNumber(snapshot.min_method_ticks)
      + ' work ticks over 24 h, ranked by ' + page.RATE_LABEL + '.';
  }

  function renderStatus() {
    const status = byId('status');
    if (!snapshot) { status.textContent = loadError || 'loading…'; return; }
    status.textContent = '· ' + page.freshness(snapshot, Date.now() / 1000);
  }

  function render() {
    renderStatus();
    renderControls();
    if (snapshot) {
      renderCards();
      renderMinis();
      renderSkills();
      renderMethods();
    }
    drawAll();
  }

  function syncUrl() {
    history.replaceState(null, '', location.pathname + page.writeQuery(state));
  }

  function pickSkill(skill) {
    state.skill = state.skill === skill ? null : skill;
    syncUrl();
    for (const [name, mini] of minis) mini.box.setAttribute('aria-pressed', name === state.skill ? 'true' : 'false');
    for (const row of byId('skills').querySelectorAll('tr[data-skill]')) row.classList.toggle('picked', row.dataset.skill === state.skill);
  }

  async function reload() {
    try {
      const response = await fetch('/api/xp', { cache: 'no-store' });
      const body = await response.json();
      if (body.ok === false) throw new Error(body.error || 'snapshot unavailable');
      snapshot = body;
      loadError = '';
      byId('errors').style.display = 'none';
    } catch (error) {
      loadError = 'xp unreachable: ' + error;
      byId('errors').style.display = 'block';
      byId('errors').textContent = loadError;
    }
    render();
  }

  // Sort state of the skills table: XP per hour, biggest first.
  TableSort._state.skills = { key: 'xp_per_hour', dir: -1 };
  TableSort._state.methods = { key: 'xp_rate', dir: -1 };

  document.addEventListener('click', (event) => {
    const button = event.target.closest('button.toggle');
    if (button) {
      if (button.dataset.period) state.period = button.dataset.period;
      else if (button.dataset.mode) state.mode = button.dataset.mode;
      else return;
      syncUrl();
      render();
      return;
    }
    const mini = event.target.closest('.mini');
    if (mini) { pickSkill(mini.dataset.skill); return; }
    const row = event.target.closest('#skills tr[data-skill]');
    if (row) pickSkill(row.dataset.skill);
  });
  let resizeTimer = 0;
  window.addEventListener('resize', () => { clearTimeout(resizeTimer); resizeTimer = setTimeout(drawAll, 100); });

  render();
  reload();
  setInterval(reload, 300000);
  setInterval(renderStatus, 30000);
}
