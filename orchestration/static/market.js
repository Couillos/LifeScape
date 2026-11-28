// Market front: item list, OHLC candles over volume bars, book and last
// trades. Canvas maison via the shared LifeChart module (chart.js).
// Four views: 24 h of 15-minute candles (default, D42; quarters, user
// 2026-11-17), 7 days of hourly candles, 30 days or 6 months of daily
// candles. Fixed time slots (96, 168, 30 or 183) ending on the live
// window; no gap
// (user rule 2026-11-13): every candle opens at the previous close and a
// trade-less slot is a flat grey candle at the last close (the server
// history is already chained, `LifeChart.carryFlat` keeps the live tail
// chained). The newest candle stretches live with every WS tick (the
// `market` field of the 1 Hz frame).
// Item icons (icons.js); absent (daemon without the icon route): none.
const Icons = typeof LifeIcons !== 'undefined' ? LifeIcons : { item: () => '', skill: () => '' };
const escText = (text) => String(text === undefined || text === null ? '' : text)
  .replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');

// Rows per page of the item list: as many as its box holds (desktop: the
// box runs down to the bottom of the screen, pager in view, user
// 2026-11-27); 25 until measured.
let PAGE_SIZE = 25;
let items = [];
let selected = null;
// Chart views: candle resolution, slot width and slot count.
const VIEWS = {
  hour: { res: '15m', width: 900, count: 96 },
  week: { res: '1h', width: 3600, count: 168 },
  month: { res: '1d', width: 86400, count: 30 },
  day: { res: '1d', width: 86400, count: 183 },
};
let view = 'hour';
let candles = [];
// Last trade price before the history window: the close the leading
// trade-less slots carry (one flat candle per empty slot).
let prevClose = null;
let trades = [];
let tradesLot = 1;
// `to` of the loaded history: its candles already hold every print
// before it, so only prints at or after it fold into the live tail.
let historyTo = 0;
let pageIndex = 0;
let query = "";
let liveClock = 0;
let recent = [];
let recentHavePseudos = false;
// Names seen in the deal feed: a traded good with no open order is not in
// `items` (list = open books only) but must still show and open by name.
const knownNames = new Map();

async function getJson(url) {
  const response = await fetch(url);
  return response.json();
}

async function loadList() {
  try {
    const payload = await getJson('/api/market/list?limit=2000&active=1');
    // `active=1` keeps every good with at least one open order (bid or
    // ask) or at least one past execution, sorted server-side by descending 24h volume, then by the
    // open quantity (remaining units, bids and asks).
    if (payload.ok) items = payload.items;
  } catch (e) { /* daemon down: keep the last list */ }
  if (selected === null && items.length) selected = items[0].item;
  renderList();
}

async function loadDetail() {
  if (selected === null) return;
  const requested = view;
  const res = VIEWS[view].res;
  // Same windows as the drawn slots: the server chains candles from the
  // first slot (opened by `prev_close`) up to the live one.
  const to = Math.floor(Date.now() / 1000);
  const from = currentSlots(to).slots[0];
  try {
    const payload = await getJson('/api/market/history?item=' + selected + '&res=' + res + '&from=' + from + '&to=' + to);
    // A view switched mid-request keeps the newer view's candles.
    if (payload.ok && requested === view) {
      candles = payload.candles;
      prevClose = payload.prev_close === undefined ? null : payload.prev_close;
      trades = payload.trades;
      tradesLot = payload.lot;
      historyTo = to;
    }
  } catch (e) { /* keep the last frame */ }
  try {
    const book = await getJson('/api/market/book?item=' + selected + '&depth=8');
    if (book.ok) renderBook(book);
  } catch (e) { /* keep the last book */ }
  renderTrades();
  draw();
}

function filtered() {
  const needle = query.trim().toLowerCase();
  if (!needle) return items;
  return items.filter(item => item.name.toLowerCase().includes(needle));
}

function changeText(promille) {
  if (!promille) return '±0.0%';
  const sign = promille > 0 ? '+' : '';
  return sign + (promille / 10).toFixed(1) + '%';
}

// Item table columns (shared TableSort, table.js): raw values sort, fmt
// only changes the display. Default order = the API order (most traded
// first); a header click sorts the whole filtered list, then pages.
const ITEM_COLUMNS = [
  { key: 'name', label: 'Item', kind: 'str', fmt: (value, row) => Icons.item(row.id) + escText(value) },
  { key: 'price', label: 'Price', kind: 'num', fmt: (value, row) => value + lotSuffix(row && row.lot) },
  { key: 'change', label: '24 h', kind: 'num', fmt: (value) => {
    const cls = value > 0 ? 'up' : (value < 0 ? 'down' : '');
    return '<span class="' + cls + '">' + changeText(value) + '</span>';
  } },
  { key: 'volume', label: 'Volume 24 h', kind: 'num' },
];

function itemRow(item) {
  return { id: item.item, name: item.name, price: item.price, lot: item.lot, change: item.change24h, volume: item.volume24h };
}

function renderList() {
  const matches = TableSort.sortedRows('items', ITEM_COLUMNS, filtered().map(itemRow));
  const pages = Math.max(1, Math.ceil(matches.length / PAGE_SIZE));
  pageIndex = Math.min(Math.max(pageIndex, 0), pages - 1);
  const slice = matches.slice(pageIndex * PAGE_SIZE, pageIndex * PAGE_SIZE + PAGE_SIZE);
  if (slice.length) {
    TableSort.render('items', ITEM_COLUMNS, slice, {
      rowAttrs: (row) => ({ 'data-id': row.id, class: selected === row.id ? 'cur' : '' }),
      onSort: () => { pageIndex = 0; renderList(); },
    });
  } else {
    document.getElementById('items').innerHTML = '<tr><td class="left muted">' + (query ? 'no match' : 'no traded item yet') + '</td></tr>';
  }
  document.getElementById('pageinfo').textContent = 'page ' + (pageIndex + 1) + '/' + pages + ' · ' + matches.length + ' item(s)';
  if (typeof requestAnimationFrame !== 'undefined') requestAnimationFrame(fitList);
}


// Rows a box `available` px tall holds under a `headerH` px header,
// `rowH` px per row; at least 10 so a short screen still pages sensibly.
function rowsThatFit(available, headerH, rowH) {
  if (!(rowH > 0) || !(available > 0)) return 25;
  return Math.max(10, Math.floor((available - headerH) / rowH));
}

// Desktop (side by side, >= 900 px): the list box runs from its top to
// the bottom of the window, leaving room for the pager. Re-measures and
// re-pages when the row count changes, keeping the first visible item.
function fitList() {
  const wrap = document.getElementById('itemswrap');
  const table = document.getElementById('items');
  const pager = document.getElementById('pager');
  const head = table.rows[0];
  const row = table.rows[1];
  if (!wrap || !head || !row || !row.hasAttribute('data-id')) return;
  let room = wrap.clientHeight;
  if (window.innerWidth >= 900) {
    const top = wrap.getBoundingClientRect().top + window.scrollY;
    room = Math.max(240, window.innerHeight - top - (pager ? pager.offsetHeight + 12 : 0) - 12);
    wrap.style.maxHeight = room + 'px'; // the pager sits right under the last row
  } else {
    wrap.style.maxHeight = '';
  }
  const fit = rowsThatFit(room, head.offsetHeight, row.offsetHeight);
  if (fit === PAGE_SIZE) return;
  const first = pageIndex * PAGE_SIZE;
  PAGE_SIZE = fit;
  pageIndex = Math.floor(first / PAGE_SIZE);
  renderList();
}

function page(delta) {
  pageIndex += delta;
  renderList();
}

function onSearch() {
  query = document.getElementById('search').value;
  pageIndex = 0;
  renderList();
  const match = items.find(item => item.name.toLowerCase() === query.trim().toLowerCase());
  if (match) pick(match.id !== undefined ? match.id : match.item);
}

function pick(id) {
  selected = id;
  renderList();
  loadDetail();
}

function setView(next) {
  view = next;
  for (const key of Object.keys(VIEWS)) {
    document.getElementById('v-' + key).className = key === next ? 'cur' : '';
  }
  loadDetail();
}

function aggregateLevels(levels, descending) {
  const totals = new Map();
  for (const level of levels || []) {
    totals.set(level[0], (totals.get(level[0]) || 0) + level[1]);
  }
  const rows = [...totals.entries()];
  rows.sort((left, right) => descending ? right[0] - left[0] : left[0] - right[0]);
  let cumul = 0;
  return rows.map(([price, qty]) => ({ price, qty, cumul: cumul += qty }));
}

// Width of a level's depth bar: its cumul against the deepest cumul of
// both sides, in whole percent (the two sides share one scale).
function depthWidth(cumul, most) {
  return most > 0 ? Math.max(0, Math.min(100, Math.round(cumul / most * 100))) : 0;
}

// One ladder row per level, the depth bar (red asks, green bids) drawn
// behind it from the right edge, as wide as the level's cumul.
function depthRows(rows, side, most) {
  return rows.map(row => '<tr class="' + side + '" style="--depth:' + depthWidth(row.cumul, most) + '%"><td>' + row.price + '</td><td>' + row.qty + '</td><td>' + row.cumul + '</td></tr>');
}

// Exchange-style ladder: asks on top (best ask right above the spread),
// the spread line, then bids (best bid right below it). Cumuls grow away
// from the spread on both sides.
function renderBook(book) {
  const bids = aggregateLevels(book.buys, true);
  const asks = aggregateLevels(book.sells, false);
  const out = ['<tr><th>price' + lotSuffix(book.lot) + '</th><th>qty</th><th>cumul</th></tr>'];
  if (!bids.length && !asks.length) {
    out.push('<tr><td colspan="3" class="muted">empty book</td></tr>');
  } else {
    const most = Math.max(0, ...bids.map(row => row.cumul), ...asks.map(row => row.cumul));
    out.push(...depthRows(asks, 'ask', most).reverse());
    let spread = '—';
    if (bids.length && asks.length) {
      const gap = asks[0].price - bids[0].price;
      spread = 'spread ' + gap + ' · mid ' + ((asks[0].price + bids[0].price) / 2);
    } else if (asks.length) {
      spread = 'no bids';
    } else {
      spread = 'no asks';
    }
    out.push('<tr class="spread"><td colspan="3">' + spread + '</td></tr>');
    out.push(...depthRows(bids, 'bid', most));
  }
  document.getElementById('book').innerHTML = out.join('');
}

// Exchange-style ticker of the picked item (user 2026-11-18): the last
// trade and its 24 h change large, coloured by the change's sign, then
// the bots' reference price and the day's volume.
function tickerHtml(item) {
  if (!item) return '';
  const change = Number(item.change24h) || 0;
  const tone = change > 0 ? 'tk-up' : (change < 0 ? 'tk-down' : 'tk-flat');
  const ref = item.ref === undefined ? item.price : item.ref;
  // Every figure is one block, a small label over its value; the blocks
  // line up on the values' baseline beside the item name (user 2026-11-27).
  const stat = (label, value, cls) => '<span class="tk-stat"><span class="tk-label">' + label + '</span><span class="tk-value' + (cls ? ' ' + cls : '') + '">' + value + '</span></span>';
  return stat('Last', item.price + lotSuffix(item.lot), 'tk-last ' + tone)
    + stat('24 h', changeText(change), 'tk-change ' + tone)
    + stat('Bots\' ref', ref)
    + stat('Volume 24 h', item.volume24h);
}

// Last trades row (user 2026-11-18): green background when a buyer took
// the ask liquidity (taker side `buy`), red when a seller hit the bids
// (`sell`), plain when the taker is unknown.
function tradeRowHtml(trade) {
  const date = new Date(trade.t * 1000);
  const label = String(date.getHours()).padStart(2, '0') + ':' + String(date.getMinutes()).padStart(2, '0');
  const taker = trade.s === 'buy' ? ' class="taker-buy" title="a buyer took the asks"' : trade.s === 'sell' ? ' class="taker-sell" title="a seller hit the bids"' : '';
  return '<tr' + taker + '><td>' + trade.q + '</td><td>' + trade.p + '</td><td>' + partyHtml(trade.buyer, trade.buyer_maker) + '</td><td>' + partyHtml(trade.seller, trade.seller_maker) + '</td><td>' + label + '</td></tr>';
}

function renderTrades() {
  const rows = ['<tr><th>qty</th><th>price' + lotSuffix(tradesLot) + '</th><th>buyer</th><th>seller</th><th>time</th></tr>'];
  for (const trade of trades.slice(0, 12)) rows.push(tradeRowHtml(trade));
  document.getElementById('trades').innerHTML = rows.join('');
}

function statusLabel(status) {
  // Failed handovers never reach the feed (backend filter, user rule
  // 2026-11-13): the market shows trades that happened or are under way
  // (matched, convened, both at the square, trading).
  return status === 'settled' ? 'settled' : 'pending';
}

// A party's pseudo; a market maker's in gold (user 2026-11-17); a link to
// its spectate view (user 2026-11-18). An unknown party ('—', empty)
// links nowhere.
function partyHtml(name, maker) {
  const raw = String(name === undefined || name === null ? '' : name);
  const text = raw.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
  const shown = maker ? '<span class="maker" title="market maker">' + text + '</span>' : text;
  if (!raw || raw === '—') return shown || '—';
  return '<a class="party" href="/#' + encodeURIComponent(raw) + '" title="spectate ' + text + '">' + shown + '</a>';
}

// Plan prix lot D (user 2026-11-18): a cheap object is quoted per lot of
// 10 or 100 units; its prices carry the lot ("140 /100").
function lotSuffix(lot) {
  return lot > 1 ? ' <span class="lot">/' + lot + '</span>' : '';
}

function itemLot(id) {
  const item = items.find(entry => entry.item === id);
  return item ? item.lot : undefined;
}

function renderRecent() {
  const rows = ['<tr><th class="item-col">item</th><th>qty</th><th>price</th><th>buyer</th><th>seller</th><th>status</th><th>time</th></tr>'];
  for (const trade of recent.slice(0, 15)) {
    const date = new Date(trade.t * 1000);
    const label = String(date.getHours()).padStart(2, '0') + ':' + String(date.getMinutes()).padStart(2, '0');
    // The item opens its market (chart, book, last trades) on click.
    rows.push('<tr><td class="item-link" data-id="' + Number(trade.item) + '" title="open this item"><span class="iclabel">' + Icons.item(trade.item, trade.q) + '<span>' + escText(itemName(trade.item)) + '</span></span></td><td>' + trade.q + '</td><td>' + trade.p + lotSuffix(itemLot(trade.item)) + '</td><td>' + partyHtml(trade.buyer, trade.buyerMaker) + '</td><td>' + partyHtml(trade.seller, trade.sellerMaker) + '</td><td>' + statusLabel(trade.status) + '</td><td>' + label + '</td></tr>');
  }
  document.getElementById('recent').innerHTML = rows.join('');
}


function itemName(id) {
  const item = items.find(entry => entry.item === id);
  if (item) return item.name;
  return knownNames.has(id) ? knownNames.get(id) : ('#' + id);
}

async function loadRecent() {
  // Preferred feed: backend `recent` op (deals with buyer/seller).
  // Falls back to the anonymous prints of `trades` (no item = all)
  // when the op is unknown or the daemon predates it.
  try {
    const payload = await getJson('/api/market/recent?limit=20');
    if (payload.ok && Array.isArray(payload.deals)) {
      recentHavePseudos = true;
      for (const deal of payload.deals) {
        if (deal.name) knownNames.set(deal.item, deal.name);
      }
      recent = payload.deals.map(deal => ({ item: deal.item, q: deal.qty, p: deal.price, t: deal.t, buyer: deal.buyer, seller: deal.seller, buyerMaker: deal.buyer_maker === true, sellerMaker: deal.seller_maker === true, status: deal.status }));
      renderRecent();
      return;
    }
  } catch (e) { /* fall through to the anonymous feed */ }
  try {
    const payload = await getJson('/api/market/trades?limit=20');
    if (payload.ok) {
      recentHavePseudos = false;
      recent = payload.trades.slice().reverse().map(trade => ({ item: trade.item, q: trade.q, p: trade.p, t: trade.t, buyer: '—', seller: '—', status: 'settled' }));
      renderRecent();
    }
  } catch (e) { /* keep the last frame */ }
}

// Fixed slots of one view: 96 quarter-hour, 168 hourly, 30 or 183 daily
// windows, aligned on multiples of the width since epoch (same buckets as
// the store candles), the last one holding `now`: the live candle. (It
// used to end one window early, so the current hour never showed: live
// 2026-11-13, Bronze axe's chart closed at 20 while its last trades read
// 8, 8, 8, 6.)
function viewSlots(key, now) {
  const { width, count } = VIEWS[key];
  return { slots: LifeChart.liveSlots(now, width, count), width };
}

function currentSlots(now) {
  return viewSlots(view, now === undefined ? Math.floor(Date.now() / 1000) : now);
}

// Rows drawn on the slots: the loaded history plus the live tail, chained.
// The newest WS prints (at or after `loadedTo`, within the last two
// slots) fold into a copy of the candles, oldest first so the close ends
// on the freshest print; a print past the last stored candle opens its
// slot (same `width` buckets as the store: a 15-minute view folds into
// the live quarter), then `carryFlat` opens it at the previous close like
// every other candle. Pure: the inputs are never mutated.
function chartRows(slots, width, history, prints, previousClose, loadedTo) {
  const byTime = new Map();
  for (const row of history) byTime.set(row.t, { ...row });
  const last = slots.length ? slots[slots.length - 1] : 0;
  const fresh = prints
    .filter(trade => slots.length && trade.t >= loadedTo && trade.t >= last - width && trade.t < last + width)
    .slice()
    .sort((a, b) => a.t - b.t);
  for (const trade of fresh) {
    const start = Math.floor(trade.t / width) * width;
    let tail = byTime.get(start);
    if (!tail) {
      tail = { t: start, o: trade.p, h: trade.p, l: trade.p, c: trade.p, v: 0, vb: 0, vs: 0, n: 0 };
      byTime.set(start, tail);
    }
    // Split by the print's taker side (`s`: buy, sell, null = unknown).
    LifeChart.foldPrint(tail, trade);
  }
  return LifeChart.carryFlat(LifeChart.fillSlots(slots, [...byTime.values()]), previousClose);
}

function draw() {
  const canvas = document.getElementById('chart');
  const item = items.find(entry => entry.item === selected);
  // Title: the picked item's icon before its name.
  const heading = document.getElementById('title');
  const headingHtml = selected === null ? 'Pick an item' : Icons.item(selected) + escText(item ? item.name : itemName(selected));
  if (heading._html !== headingHtml) { heading._html = headingHtml; heading.innerHTML = headingHtml; }
  document.getElementById('ticker').innerHTML = tickerHtml(item);

  const { slots, width } = currentSlots();
  // Live tail: the newest WS prints stretch the live slot.
  const rows = chartRows(slots, width, candles, trades, prevClose, historyTo);
  LifeChart.draw(canvas, {
    slots,
    width,
    kind: 'candles',
    rows,
    live: true,
    leftTitle: 'price',
    rightTitle: 'volume',
    // Volume pane: buy volume (a buyer took the asks) green above the
    // baseline, sell volume (a seller hit the bids) red below; volume
    // settled before the side was recorded stacks grey above the green.
    legend: [
      { swatch: 'up', color: LifeChart.UP, label: 'candle' },
      { swatch: 'bar', color: LifeChart.UP, label: 'buy volume' },
      { swatch: 'bar', color: LifeChart.DOWN, label: 'sell volume' },
    ],
    emptyText: 'No history yet for this item.',
    tooltipFor: (slot, row) => LifeChart.candleTooltip(slot, width, row),
  });
}

// Live prints ride the dashboard WS: same socket, `market` field of the
// 1 Hz frame. Anything newer than the loaded trades stretches the last
// candle without a reload.
function watchLive() {
  const scheme = location.protocol === "https:" ? "wss://" : "ws://";
  let socket = null;
  try {
    socket = new WebSocket(scheme + location.host + "/ws");
  } catch (e) { return; }
  socket.onmessage = event => {
    let frame = null;
    try { frame = JSON.parse(event.data); } catch (e) { return; }
    const fresh = frame && frame.market && frame.market.trades;
    if (!fresh || !fresh.length) return;
    let moved = false;
    for (const trade of fresh) {
      if (!recentHavePseudos && (!recent.length || trade.t > recent[0].t)) {
        recent.unshift({ item: trade.item, q: trade.q, p: trade.p, t: trade.t, buyer: '—', seller: '—', status: 'settled' });
        recent = recent.slice(0, 30);
        renderRecent();
      }
      if (trade.item !== selected) continue;
      if (trade.t > liveClock) liveClock = trade.t;
      if (!trades.length || trade.t > trades[0].t || (trade.t === trades[0].t && trade.p !== trades[0].p)) {
        trades.unshift(trade);
        moved = true;
      }
    }
    if (moved) {
      trades = trades.slice(0, 60);
      renderTrades();
      draw();
    }
  };
  socket.onclose = () => setTimeout(watchLive, 5000);
}

let resizeTimer = null;

// Page wiring (browser only; node loads the pure helpers for its tests).
function boot() {
  // One listener on the stable <table>: rows are rebuilt on every render.
  document.getElementById('items').addEventListener('click', (event) => {
    const row = event.target.closest('tr[data-id]');
    if (row) pick(Number(row.getAttribute('data-id')));
  });
  // One listener on the stable table: rows are rebuilt every 10 s.
  document.getElementById('recent').addEventListener('click', (event) => {
    const cell = event.target.closest('td.item-link[data-id]');
    if (!cell) return;
    pick(Number(cell.getAttribute('data-id')));
    document.getElementById('chart')?.scrollIntoView({ behavior: 'smooth', block: 'start' });
  });
  window.addEventListener('resize', () => {
    clearTimeout(resizeTimer);
    resizeTimer = setTimeout(() => { if (candles.length) draw(); fitList(); }, 150);
  });
  loadList().then(() => { loadDetail(); loadRecent(); });
  setInterval(loadList, 60000);
  setInterval(loadDetail, 30000);
  setInterval(loadRecent, 10000);
  watchLive();
}

if (typeof document !== 'undefined') boot();
if (typeof module !== 'undefined' && module.exports) module.exports = { VIEWS, viewSlots, chartRows, partyHtml, tradeRowHtml, tickerHtml, lotSuffix, depthWidth, depthRows, rowsThatFit };
