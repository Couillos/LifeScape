// Economy front: deals between bots (settled / failed), orders placed on the
// market, top activities of the money guide, market makers and the 100 %
// market lots (predicted by the guide vs realized by the deals).
//
// Same layout as the new front: four headline tiles, two boards side by side
// (deals, orders: a period table whose row picks the period, then the reasons
// of the failures for that period as bars), the top activities, the market
// makers and the paged lots table. The period of each board rides the query
// string (?deals=1h|24h|7d|all and ?orders=...; 24h is the default).
// Read-only dashboard page: bots never read it. API: /api/economy (about 2 s
// of work on the daemon, polled every 30 s).
//
// Pure helpers (everything above `start`) touch no DOM: `node --test economy.test.js`.
const EconomyView = (function () {
  const PERIOD_KEYS = ['1h', '24h', '7d', 'all'];
  const PERIOD_LABELS = { '1h': '1 h', '24h': '24 h', '7d': '7 days', all: 'all time' };
  const DEFAULT_PERIOD = '24h';
  const PAGE_SIZE = 25;
  const REFRESH_MS = 30000;

  const REASON_LABELS = {
    '': 'No reason (old orders)', timeout: 'Timed out', no_show: 'No-show at the meeting', mismatch: 'Items did not match',
    short: 'Short quantity', 'daemon restart': 'Daemon restart', gear_plan: 'Gear plan revised', need_gone: 'Need gone',
    need_met: 'Need met', need_held: 'Need already covered', arbitrage_resized: 'Arbitrage resized', timeout_streak: 'Too many timeouts',
    stranded: 'Stranded', horizon: 'Horizon exceeded', audit: 'Audit', stale_unowned: 'Items no longer held',
    market_make: 'Market making', maker_retired: 'Maker retired', lot: 'Lot', credibility: 'Credibility', role: 'Role',
  };
  const STATUS = { buying: ['Buying', 'info'], crafting: ['Crafting', 'violet'], selling: ['Selling', 'warn'], closed: ['Closed', ''] };
  const BOUND = { capital: 'capital', demand: 'demand', held: 'stock held', window: 'window', depth: 'book depth' };

  const BOARDS = {
    deals: {
      param: 'deals', title: 'Deals between bots', lost: 'Failed', lostWord: 'failure', reasons: 'Failure reasons', none: 'No failed deal in this period',
      note: 'Failed share = failed ÷ (settled + failed). Deals in progress are not counted.',
    },
    orders: {
      param: 'orders', title: 'Orders placed on the market', lost: 'Cancelled', lostWord: 'cancellation', reasons: 'Cancellation reasons', none: 'No cancelled order in this period',
      note: 'An order counts once, even if its price changed several times: a price change is not a cancellation. Cancelled share = cancelled ÷ (settled + cancelled). Orders still open are not counted. Staff and personnel accounts excluded.',
    },
  };

  function isMissing(value) {
    return value === null || value === undefined || value === '' || (typeof value === 'number' && !isFinite(value));
  }

  // 1234567.8 -> "1,234,568" (digits: decimals kept).
  function num(value, digits) {
    if (isMissing(value)) return '-';
    const fixed = Math.abs(Number(value)).toFixed(digits || 0);
    const parts = fixed.split('.');
    const text = parts[0].replace(/\B(?=(\d{3})+(?!\d))/g, ',') + (parts[1] ? '.' + parts[1] : '');
    return (value < 0 && Number(fixed) !== 0 ? '-' : '') + text;
  }

  function esc(text) {
    return String(text === null || text === undefined ? '' : text)
      .replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
  }

  function reasonLabel(reason) {
    return Object.prototype.hasOwnProperty.call(REASON_LABELS, reason) ? REASON_LABELS[reason] : String(reason);
  }

  function percentLabel(value, digits, signed) {
    if (isMissing(value)) return '-';
    return (signed && value > 0 ? '+' : '') + num(value, digits === undefined ? 1 : digits) + ' %';
  }

  function periodLabel(key) {
    return PERIOD_LABELS[key] || key;
  }

  function signed(value) {
    return (value > 0 ? '+' : '') + num(value);
  }

  // A signed amount, green up / red down: the sign carries the meaning too.
  function moneyHtml(value) {
    if (isMissing(value)) return '-';
    return '<span class="' + (value > 0 ? 'up' : value < 0 ? 'down' : '') + '">' + signed(value) + '</span>';
  }

  function chipHtml(text, tone) {
    return '<span class="chip' + (tone ? ' ' + tone : '') + '">' + esc(text) + '</span>';
  }

  function bandText(value) {
    return value > 0 ? value + '-' + (value + 4) : null;
  }

  // ---- State in the URL ---------------------------------------------------------

  // The period of each board from the query string (unknown value: the default).
  function periodsFromQuery(search) {
    const params = new URLSearchParams(search || '');
    const out = {};
    Object.keys(BOARDS).forEach(function (name) {
      const value = params.get(BOARDS[name].param);
      out[name] = PERIOD_KEYS.indexOf(value) >= 0 ? value : DEFAULT_PERIOD;
    });
    return out;
  }

  // The query string of the periods (the default period is left out).
  function periodsToQuery(periods) {
    const parts = [];
    Object.keys(BOARDS).forEach(function (name) {
      if (periods[name] && periods[name] !== DEFAULT_PERIOD) parts.push(BOARDS[name].param + '=' + encodeURIComponent(periods[name]));
    });
    return parts.join('&');
  }

  // ---- Paging ---------------------------------------------------------------------

  // One page of a list: {rows, page, pages, from, to, total}; `page` (from 0) is clamped.
  function paginate(rows, page, size) {
    const per = size > 0 ? size : PAGE_SIZE;
    const pages = Math.max(1, Math.ceil(rows.length / per));
    const current = Math.min(Math.max(0, page || 0), pages - 1);
    const slice = rows.slice(current * per, (current + 1) * per);
    return { rows: slice, page: current, pages: pages, from: slice.length ? current * per + 1 : 0, to: current * per + slice.length, total: rows.length };
  }

  function pagerHtml(info) {
    if (info.pages <= 1) return '';
    return '<span class="info">' + num(info.from) + '–' + num(info.to) + ' of ' + num(info.total) + '</span><span class="sp"></span>' +
      '<button class="toggle" type="button" data-page="' + (info.page - 1) + '"' + (info.page <= 0 ? ' disabled' : '') + '>Previous</button>' +
      '<span class="info">' + (info.page + 1) + ' / ' + info.pages + '</span>' +
      '<button class="toggle" type="button" data-page="' + (info.page + 1) + '"' + (info.page >= info.pages - 1 ? ' disabled' : '') + '>Next</button>';
  }

  // ---- Tiles, boards ----------------------------------------------------------------

  function tileHtml(label, value, foot, tone) {
    return '<div class="card"><span>' + esc(label) + '</span><b' + (tone ? ' class="' + tone + '"' : '') + '>' + esc(value) + '</b>' +
      (foot ? '<span class="foot">' + esc(foot) + '</span>' : '') + '</div>';
  }

  function tilesHtml(deals) {
    const data = deals || {};
    const failed = data.failed || 0;
    const rate = data.fail_rate || 0;
    return tileHtml('Deals between bots', num(data.total || 0), 'since the start') +
      tileHtml('Settled', num(data.settled || 0), data.total ? percentLabel((data.settled || 0) * 100 / data.total) + ' of the total' : '') +
      tileHtml('Failed', num(failed), data.total ? percentLabel(failed * 100 / data.total) + ' of the total' : '', failed ? 'neg' : '') +
      tileHtml('Failure rate', percentLabel(rate * 100), 'failed ÷ deals', rate > 0.05 ? 'neg' : '');
  }

  // Period table of a board: one row per window, the picked one marked.
  function windowsHtml(name, windows, picked) {
    const board = BOARDS[name];
    if (!windows || !windows.length) return '<div class="empty">No period</div>';
    return '<div class="wrap" data-tbl="windows"><table class="grid windows"><tr><th class="left">period</th><th>settled</th><th>' + esc(board.lost.toLowerCase()) +
      '</th><th>in progress</th><th>' + esc(board.lost.toLowerCase()) + ' share</th></tr>' +
      windows.map(function (row) {
        return '<tr class="period' + (row.key === picked ? ' picked' : '') + '" data-period="' + esc(row.key) + '" tabindex="0" aria-selected="' + (row.key === picked) + '">' +
          '<td class="left">' + esc(periodLabel(row.key)) + '</td><td>' + num(row.settled) + '</td><td>' + num(row.lost) + '</td><td>' + num(row.open) +
          '</td><td>' + percentLabel(row.lost_percent) + '</td></tr>';
      }).join('') + '</table></div>';
  }

  // The reasons of a window's losses, most frequent first, with their share and bar width.
  function reasonRows(window) {
    const reasons = ((window && window.reasons) || []).slice().sort(function (left, right) { return right.count - left.count; });
    const most = Math.max.apply(null, reasons.map(function (entry) { return entry.count; }).concat([1]));
    return reasons.map(function (entry) {
      return { reason: entry.reason, label: reasonLabel(entry.reason), count: entry.count,
        share: window.lost ? entry.count * 100 / window.lost : null, width: Math.max(2, Math.round(entry.count / most * 100)) };
    });
  }

  function reasonsHtml(name, window) {
    const board = BOARDS[name];
    if (!window) return '<div class="empty">No data for this period</div>';
    const rows = reasonRows(window);
    if (!rows.length) return '<div class="empty">' + esc(board.none) + '</div>';
    const span = window.key === 'all' ? 'since the start' : 'in the last ' + periodLabel(window.key);
    return '<h3>' + esc(board.reasons) + ' <span class="muted">' + num(window.lost) + ' ' + span + '</span></h3><ol class="reasons">' + rows.map(function (entry) {
      return '<li data-key="' + esc(entry.reason) + '"><span class="rname">' + esc(entry.label) + '</span><span class="rcount">' + num(entry.count) + '</span>' +
        '<span class="rshare">' + (entry.share === null ? '-' : percentLabel(entry.share, 0)) + '</span>' +
        '<span class="bar" aria-hidden="true"><i style="width:' + entry.width + '%"></i></span></li>';
    }).join('') + '</ol>';
  }

  function closedHtml(closed) {
    const data = closed || {};
    const gap = (data.realized || 0) - (data.predicted || 0);
    return '<span><b>' + num(data.lots || 0) + '</b> closed lots</span><span>predicted <b>' + num(data.predicted || 0) + '</b></span>' +
      '<span>realized <b>' + num(data.realized || 0) + '</b></span><span>gap ' + moneyHtml(gap) +
      (data.predicted ? ' <span class="muted">(' + percentLabel(gap * 100 / data.predicted, 1, true) + ')</span>' : '') + '</span>';
  }

  function statusHtml(updated, lots) {
    return 'updated at ' + updated + ' · ' + num(lots) + ' lot' + (lots === 1 ? '' : 's') + ' tracked';
  }

  // ---- Table rows and columns --------------------------------------------------------

  // Sort keys (`_*`) next to the raw fields: TableSort sorts on the raw value of the column key.
  function decorateActivity(row) {
    return Object.assign({}, row, { _runs: row.confidence ? row.confidence.runs || 0 : null, _method: row.method });
  }

  function decorateMaker(row) {
    return Object.assign({}, row, { _slice: row.slice });
  }

  function decorateTrade(row) {
    return Object.assign({}, row, { _gap: isMissing(row.realized) || isMissing(row.predicted) ? null : row.realized - row.predicted });
  }

  function confidenceHtml(info) {
    if (!info) return '-';
    const runs = info.runs || 0;
    return chipHtml(info.measured ? 'measured' : 'estimated', info.measured ? 'pos' : 'warn') + ' <span class="muted">' + num(runs) + ' run' + (runs === 1 ? '' : 's') + '</span>';
  }

  const ACTIVITY_COLUMNS = [
    { key: 'family', label: 'family', kind: 'str' },
    { key: 'method', label: 'method', kind: 'str', fmt: function (v, row) { return esc(v) + (row.style ? ' <span class="muted">' + esc(row.style) + '</span>' : ''); } },
    { key: 'band', label: 'levels', kind: 'num', fmt: function (v) { return bandText(v) || '-'; } },
    { key: 'profit_6000', label: 'profit / 6,000', kind: 'num', title: 'Profit per 6,000 ticks (one game hour)', fmt: function (v) { return num(v); } },
    { key: '_runs', label: 'reliability', kind: 'num', fmt: function (v, row) { return confidenceHtml(row.confidence); } },
  ];

  const MAKER_COLUMNS = [
    { key: 'account', label: 'bot', kind: 'str' },
    { key: '_slice', label: 'slice', kind: 'num', fmt: function (v, row) { return esc(row.slice + '/' + row.slices); } },
    { key: 'phase', label: 'phase', kind: 'str' },
    { key: 'capital_target', label: 'target capital', kind: 'num', fmt: function (v) { return num(v); } },
    { key: 'capital', label: 'capital', kind: 'num', fmt: function (v) { return num(v); } },
    { key: 'pnl', label: 'P&amp;L', kind: 'num', fmt: function (v) { return moneyHtml(v); } },
    { key: 'mean_spread', label: 'price spread', kind: 'num', fmt: function (v) { return isMissing(v) ? '-' : '×' + num(v, 2); } },
    { key: 'book_share', label: 'book share', kind: 'num', fmt: function (v) { return isMissing(v) ? '-' : percentLabel(v * 100); } },
    { key: 'open_orders', label: 'quotes posted', kind: 'num', fmt: function (v) { return num(v); } },
    { key: 'stock', label: 'stock', kind: 'str', fmt: function (v, row) { return esc((row.stock || []).slice(0, 4).map(function (line) { return line.name + ' ' + num(line.units); }).join(', ')) || '-'; } },
  ];

  const TRADE_COLUMNS = [
    { key: 'account', label: 'bot', kind: 'str' },
    { key: 'method', label: 'recipe', kind: 'str', fmt: function (v) { return esc(String(v).replace('trade:craft/', '')); } },
    { key: 'lot', label: 'lot', kind: 'num', fmt: function (v, row) { return esc(v) + ' <span class="muted" title="What limited the size of the lot">' + esc(BOUND[row.bound] || row.bound) + '</span>'; } },
    { key: 'status', label: 'state', kind: 'str', fmt: function (v) { return STATUS[v] ? chipHtml(STATUS[v][0], STATUS[v][1]) : esc(v); } },
    { key: 'bought_units', label: 'bought', kind: 'num', fmt: function (v, row) { return num(v) + '/' + num(row.planned_units) + ' <span class="muted">for ' + num(row.bought_coins) + '</span>'; } },
    { key: 'made', label: 'crafted', kind: 'num', fmt: function (v) { return num(v); } },
    { key: 'craft_yield', label: 'crafting / 6,000', kind: 'num', title: 'Measured (guide in parentheses)', fmt: function (v, row) { return isMissing(v) ? '-' : num(v, 1) + ' <span class="muted">(guide ' + num(row.guide_per_6000, 1) + ')</span>'; } },
    { key: 'sold_units', label: 'sold', kind: 'num', fmt: function (v, row) { return num(v) + ' <span class="muted">for ' + num(row.sold_coins) + '</span>'; } },
    { key: 'predicted', label: 'predicted', kind: 'num', fmt: function (v) { return num(v); } },
    { key: 'realized', label: 'realized', kind: 'num', fmt: function (v) { return moneyHtml(v); } },
    { key: '_gap', label: 'gap', kind: 'num', title: 'Realized minus predicted', fmt: function (v) { return moneyHtml(v); } },
  ];

  // ---- Page --------------------------------------------------------------------------

  // Columns give way by the width of their box: priority 3 under 760 px, 2 under 520 px (the
  // lists are the column numbers, from 1).
  function hideRules(id, p2, p3) {
    const cells = function (list) {
      return list.map(function (n) { return '[data-tbl="' + id + '"] td:nth-child(' + n + '), [data-tbl="' + id + '"] th:nth-child(' + n + ')'; }).join(', ');
    };
    return '@container (max-width: 760px) { ' + (p3.length ? cells(p3) + ' { display: none; }' : '') + ' }\n' +
      '@container (max-width: 520px) { ' + (p2.length ? cells(p2) + ' { display: none; }' : '') + ' }';
  }

  const CSS = [
    '.up { color: #04A800; } .down { color: #ff1744; }',
    '#clock { margin: 0 0 6px; }',
    '#errors { display: none; color: #ff1744; margin: 0 0 6px; }',
    '.cards { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 10px; margin: 8px 0; max-width: 1400px; }',
    '.card { border: 1px solid #333; border-radius: 3px; padding: 6px 12px; background: #0a0a0a; min-width: 0; }',
    '.card b { display: block; font-size: 18px; color: #ff0; font-variant-numeric: tabular-nums; }',
    '.card b.neg { color: #ff1744; }',
    '.card span { color: #888; font-size: 12px; } .card .foot { display: block; }',
    '.skel { height: 20px; margin: 6px 0; background: #1a1a1a; border-radius: 3px; animation: pulse 1.2s ease-in-out infinite; }',
    '@keyframes pulse { 50% { opacity: 0.4; } }',
    '.pair { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 12px; align-items: start; max-width: 1400px; }',
    '.box { border: 1px solid #333; border-radius: 3px; background: #0a0a0a; margin: 8px 0; min-width: 0; max-width: 1400px; }',
    '.pair .box { margin: 0; }',
    '.box > header { display: flex; gap: 8px; align-items: center; flex-wrap: wrap; padding: 6px 12px; border-bottom: 1px solid #333; }',
    '.box > header h2 { margin: 0; } .box > header .muted { font-size: 12px; } .box > header .sp { flex: 1 1 0; }',
    '.box .body { padding: 8px 12px; }',
    '.box .wrap { container-type: inline-size; overflow-x: auto; max-width: 100%; }',
    '.box table.grid { width: 100%; }',
    '.box .body .wrap { margin: 0 0 8px; }',
    '.seg { display: inline-flex; gap: 4px; flex-wrap: wrap; }',
    'button.toggle { background: #1b1b1b; color: #eee; border: 1px solid #444; padding: 2px 10px; cursor: pointer; border-radius: 3px; font: inherit; }',
    'button.toggle:hover { background: #262626; }',
    'button.toggle[aria-pressed="true"] { color: #ff0; border-color: #ff0; }',
    'button.toggle:disabled { color: #555; cursor: default; }',
    'table.grid { border-collapse: collapse; font-size: 12px; }',
    'table.grid td, table.grid th { border: 1px solid #333; padding: 2px 8px; text-align: right; white-space: nowrap; font-variant-numeric: tabular-nums; vertical-align: middle; }',
    'table.grid th { color: #888; font-weight: normal; user-select: none; }',
    'table.grid th:hover { color: #eee; }',
    'table.grid .left { text-align: left; }',
    'table.grid tbody tr:hover td, table.grid tr:hover td { background: #1a1a1a; }',
    'table.grid tr.period { cursor: pointer; } table.grid.windows th:hover { color: #888; }',
    'table.grid tr.picked td { background: #1f1f00; color: #ff0; }',
    '.box table.grid { border-width: 0; } .box .body table.grid { border-width: 1px; }',
    'h3 { font-size: 12px; margin: 12px 0 4px; color: #888; font-weight: normal; text-transform: uppercase; letter-spacing: 0.04em; }',
    'h3 .muted { text-transform: none; letter-spacing: 0; }',
    '.empty { color: #888; padding: 8px 0; }',
    '.reasons { margin: 6px 0 0; padding: 0; list-style: none; display: flex; flex-direction: column; gap: 8px; }',
    '.reasons li { display: grid; grid-template-columns: minmax(0, 1fr) auto 3.4em; column-gap: 12px; row-gap: 3px; align-items: baseline; }',
    '.rname { min-width: 0; overflow-wrap: anywhere; } .rcount { font-weight: bold; font-variant-numeric: tabular-nums; }',
    '.rshare { color: #888; text-align: right; font-variant-numeric: tabular-nums; }',
    '.bar { grid-column: 1 / -1; height: 5px; border-radius: 3px; background: #1a1a1a; overflow: hidden; }',
    '.bar i { display: block; height: 100%; background: #ff1744; }',
    '.eco-note { margin: 10px 0 0; color: #888; font-size: 12px; line-height: 1.5; }',
    '#closed { display: flex; flex-wrap: wrap; gap: 4px 22px; padding: 8px 12px; border-bottom: 1px solid #333; color: #ccc; }',
    '#closed b { color: #ff0; font-weight: normal; font-variant-numeric: tabular-nums; }',
    '#pager { display: flex; gap: 8px; align-items: center; flex-wrap: wrap; padding: 6px 10px; border-top: 1px solid #333; }',
    '#pager:empty { display: none; } #pager .info { color: #888; } #pager .sp { flex: 1 1 0; }',
    '.chip { display: inline-block; border: 1px solid #444; border-radius: 3px; padding: 0 6px; font-size: 11px; color: #ccc; white-space: nowrap; line-height: 16px; }',
    '.chip.pos { color: #04A800; border-color: #04A800; } .chip.warn { color: #e0a030; border-color: #e0a030; }',
    '.chip.neg { color: #ff1744; border-color: #ff1744; } .chip.info { color: #8ab4ff; border-color: #8ab4ff; } .chip.violet { color: #c39bff; border-color: #c39bff; }',
    hideRules('windows', [4], []),
    hideRules('activities', [1], [3]),
    hideRules('makers', [4, 7, 8, 10], [2, 3, 9]),
    hideRules('trades', [8, 9], [3, 5, 6, 7]),
    '@media (max-width: 1100px) { .pair { grid-template-columns: minmax(0, 1fr); } }',
    '@media (max-width: 760px) { .cards { grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 6px; } .card b { font-size: 16px; } }',
    '@media (max-width: 600px) { .box > header .seg { width: 100%; } }',
    '@media (pointer: coarse) { button.toggle { min-height: 34px; padding: 4px 12px; } }',
  ].join('\n');

  function segHtml(name, picked) {
    return '<span class="seg" data-seg="' + name + '" role="group" aria-label="Period">' + PERIOD_KEYS.map(function (key) {
      return '<button class="toggle" type="button" value="' + key + '" aria-pressed="' + (key === picked) + '">' + esc(periodLabel(key)) + '</button>';
    }).join('') + '</span>';
  }

  function boardHtml(name, periods) {
    return '<section class="box" id="eco-' + name + '"><header><h2>' + esc(BOARDS[name].title) + '</h2><span class="sp"></span>' + segHtml(name, periods[name]) + '</header>' +
      '<div class="body"><div data-slot="windows"><div class="skel"></div><div class="skel"></div></div><div data-slot="reasons"></div><p class="eco-note">' + esc(BOARDS[name].note) + '</p></div></section>';
  }

  function start() {
    const app = document.getElementById('app');
    const sorter = typeof TableSort !== 'undefined' ? TableSort : null;
    const style = document.createElement('style');
    style.textContent = CSS;
    document.head.appendChild(style);

    const state = { data: null, periods: periodsFromQuery(window.location.search), page: 0, error: null };
    // Default orders: biggest profit first, newest lot first (a header click then takes over).
    if (sorter) {
      sorter._state.activities = { key: 'profit_6000', dir: -1 };
      sorter._state.trades = { key: 'lot', dir: -1 };
    }

    app.innerHTML =
      '<div class="cards" id="tiles"><div class="card"><div class="skel"></div></div><div class="card"><div class="skel"></div></div><div class="card"><div class="skel"></div></div><div class="card"><div class="skel"></div></div></div>' +
      '<div class="pair">' + boardHtml('deals', state.periods) + boardHtml('orders', state.periods) + '</div>' +
      '<section class="box"><header><h2>Top activities</h2><span class="muted">profit per 6,000 ticks, from the money guide</span></header>' +
      '<div class="wrap" data-tbl="activities"><table class="grid" id="activities"></table></div></section>' +
      '<section class="box"><header><h2>Market makers</h2><span class="muted">accounts that hold the market: capital, gains, price spread, book share, stock</span></header>' +
      '<div class="wrap" data-tbl="makers"><table class="grid" id="makers"></table></div></section>' +
      '<section class="box"><header><h2>100 % market lots</h2><span class="muted">buy the ingredients, craft, resell: predicted by the guide vs realized by the deals</span></header>' +
      '<div id="closed"></div><div class="wrap" data-tbl="trades"><table class="grid" id="trades"></table></div><div id="pager"></div></section>';

    function el(id) { return document.getElementById(id); }
    function slot(name, part) { return document.querySelector('#eco-' + name + ' [data-slot="' + part + '"]'); }

    function syncUrl() {
      const query = periodsToQuery(state.periods);
      try { history.replaceState(null, '', window.location.pathname + (query ? '?' + query : '')); } catch (error) { /* file:// or sandboxed */ }
    }

    function renderBoards() {
      const outcomes = state.data ? state.data.outcomes : null;
      Object.keys(BOARDS).forEach(function (name) {
        const windows = outcomes ? outcomes[name] || [] : null;
        Array.prototype.forEach.call(document.querySelectorAll('#eco-' + name + ' [data-seg] button'), function (button) {
          button.setAttribute('aria-pressed', String(button.value === state.periods[name]));
        });
        if (!windows) return;
        slot(name, 'windows').innerHTML = windowsHtml(name, windows, state.periods[name]);
        slot(name, 'reasons').innerHTML = reasonsHtml(name, windows.filter(function (row) { return row.key === state.periods[name]; })[0]);
      });
    }

    function renderTable(id, columns, rows, empty, onSort) {
      const cols = columns.map(function (column) { return Object.assign({}, column, { label: column.label.replace(/&amp;/g, '&') }); });
      if (!rows.length) {
        el(id).innerHTML = '<tr>' + cols.map(function (col) { return '<th class="' + (col.kind === 'num' ? '' : 'left') + '">' + esc(col.label) + '</th>'; }).join('') + '</tr><tr><td class="left muted" colspan="' + cols.length + '">' + esc(empty) + '</td></tr>';
        return;
      }
      sorter.render(id, cols, rows, onSort ? { onSort: onSort } : undefined);
      cols.forEach(function (col) {
        const header = el(id).querySelector('th[data-key="' + col.key + '"]');
        if (header && col.title) header.title = col.title;
      });
    }

    function renderTrades() {
      const trades = ((state.data && state.data.trades) || []).map(decorateTrade);
      const info = paginate(sorter.sortedRows('trades', TRADE_COLUMNS, trades), state.page, PAGE_SIZE);
      state.page = info.page;
      renderTable('trades', TRADE_COLUMNS, info.rows, 'No lot yet', function () { state.page = 0; renderTrades(); });
      el('pager').innerHTML = pagerHtml(info);
    }

    function render() {
      const data = state.data;
      el('tiles').innerHTML = tilesHtml(data.deals);
      renderBoards();
      if (data.activities_pending) {
        el('activities').innerHTML = '<tr><td class="left muted">The guides are being built: first build running, come back in a moment.</td></tr>';
      } else {
        renderTable('activities', ACTIVITY_COLUMNS, (data.activities || []).slice(0, 10).map(decorateActivity), 'No priced activity');
      }
      renderTable('makers', MAKER_COLUMNS, (data.makers || []).map(decorateMaker), 'No active market maker');
      el('closed').innerHTML = closedHtml(data.trades_closed);
      renderTrades();
      const date = new Date(data.clock * 1000);
      const pad = function (n) { return String(n).padStart(2, '0'); };
      el('clock').textContent = statusHtml(pad(date.getHours()) + ':' + pad(date.getMinutes()) + ':' + pad(date.getSeconds()), (data.trades || []).length);
    }

    function pickPeriod(name, key) {
      if (PERIOD_KEYS.indexOf(key) < 0) return;
      state.periods[name] = key;
      syncUrl();
      renderBoards();
    }

    app.addEventListener('click', function (event) {
      const target = event.target.closest ? event.target : event.target.parentNode;
      const button = target.closest('[data-seg] button');
      if (button) { pickPeriod(button.closest('[data-seg]').getAttribute('data-seg'), button.value); return; }
      const row = target.closest('tr.period');
      if (row) { pickPeriod(row.closest('.box').id.replace('eco-', ''), row.getAttribute('data-period')); return; }
      const page = target.closest('#pager [data-page]');
      if (page && !page.disabled) { state.page = parseInt(page.getAttribute('data-page'), 10); renderTrades(); el('trades').scrollIntoView({ block: 'nearest' }); }
    });
    app.addEventListener('keydown', function (event) {
      const row = event.target.closest ? event.target.closest('tr.period') : null;
      if (row && (event.key === 'Enter' || event.key === ' ')) { event.preventDefault(); pickPeriod(row.closest('.box').id.replace('eco-', ''), row.getAttribute('data-period')); }
    });

    function load() {
      fetch('/api/economy', { cache: 'no-store' })
        .then(function (response) { return response.json(); })
        .then(function (body) {
          if (!body.ok) throw new Error(body.error || 'The daemon refused the request');
          state.data = body;
          state.error = null;
          el('errors').style.display = 'none';
          render();
        })
        .catch(function (error) {
          // Daemon down: keep the last frame, say so.
          state.error = error && error.message ? error.message : 'daemon unreachable';
          el('errors').textContent = state.error;
          el('errors').style.display = 'block';
        });
    }

    load();
    setInterval(function () { if (!document.hidden) load(); }, REFRESH_MS);
  }

  return {
    start: start, reasonLabel: reasonLabel, percentLabel: percentLabel, periodLabel: periodLabel, num: num, paginate: paginate, pagerHtml: pagerHtml,
    periodsFromQuery: periodsFromQuery, periodsToQuery: periodsToQuery, tilesHtml: tilesHtml, windowsHtml: windowsHtml, reasonRows: reasonRows,
    reasonsHtml: reasonsHtml, closedHtml: closedHtml, statusHtml: statusHtml, confidenceHtml: confidenceHtml, moneyHtml: moneyHtml, bandText: bandText,
    decorateTrade: decorateTrade, decorateActivity: decorateActivity,
    columns: function (name) { return { activities: ACTIVITY_COLUMNS, makers: MAKER_COLUMNS, trades: TRADE_COLUMNS }[name]; },
  };
})();

if (typeof module !== 'undefined' && module.exports) {
  module.exports = EconomyView;
} else if (typeof document !== 'undefined' && document.getElementById('app')) {
  EconomyView.start();
}
