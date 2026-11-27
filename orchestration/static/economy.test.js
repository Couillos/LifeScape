// Pure tests for economy.js: periods in the URL, paging, boards (periods and
// failure reasons), tiles, lots summary and table columns.
// Zero dependency: `node --test economy.test.js`.
const { test } = require('node:test');
const assert = require('node:assert/strict');
const Economy = require('./economy.js');

const deals = [
  { key: '1h', label: '1 h', settled: 6, lost: 2, open: 1, lost_percent: 25, reasons: [{ reason: 'timeout', count: 1 }, { reason: 'no_show', count: 1 }] },
  { key: '24h', label: '24 h', settled: 90, lost: 10, open: 3, lost_percent: 10, reasons: [{ reason: 'timeout', count: 2 }, { reason: 'mismatch', count: 8 }] },
];

test('percentLabel shows a dash when nothing is final', () => {
  assert.equal(Economy.percentLabel(null), '-');
  assert.equal(Economy.percentLabel(25), '25.0 %');
  assert.equal(Economy.percentLabel(33.33, 0), '33 %');
  assert.equal(Economy.percentLabel(1.25, 1, true), '+1.3 %');
});

test('reasonLabel translates known reasons and keeps unknown ones', () => {
  assert.equal(Economy.reasonLabel('need_met'), 'Need met');
  assert.equal(Economy.reasonLabel('brand_new'), 'brand_new');
  assert.equal(Economy.reasonLabel(''), 'No reason (old orders)');
});

test('periods ride the query string, the default is left out', () => {
  assert.deepEqual(Economy.periodsFromQuery(''), { deals: '24h', orders: '24h' });
  assert.deepEqual(Economy.periodsFromQuery('?deals=1h&orders=all'), { deals: '1h', orders: 'all' });
  assert.deepEqual(Economy.periodsFromQuery('?deals=bogus&orders=7d'), { deals: '24h', orders: '7d' });
  assert.equal(Economy.periodsToQuery({ deals: '24h', orders: '24h' }), '');
  assert.equal(Economy.periodsToQuery({ deals: '1h', orders: '7d' }), 'deals=1h&orders=7d');
});

test('paging clamps the page and labels the range', () => {
  const rows = Array.from({ length: 60 }, (_, index) => index);
  assert.deepEqual([Economy.paginate(rows, 0, 25).from, Economy.paginate(rows, 0, 25).to, Economy.paginate(rows, 0, 25).pages], [1, 25, 3]);
  assert.equal(Economy.paginate(rows, 9, 25).page, 2);
  assert.equal(Economy.paginate(rows, 2, 25).rows.length, 10);
  assert.deepEqual(Economy.paginate([], 3, 25), { rows: [], page: 0, pages: 1, from: 0, to: 0, total: 0 });
  assert.equal(Economy.pagerHtml(Economy.paginate(rows.slice(0, 5), 0, 25)), '');
  assert.match(Economy.pagerHtml(Economy.paginate(rows, 0, 25)), /1–25 of 60.*data-page="-1" disabled.*1 \/ 3.*data-page="1"/);
});

test('windows table marks the picked period and carries the shares', () => {
  const html = Economy.windowsHtml('deals', deals, '24h');
  assert.match(html, /<tr class="period" data-period="1h"/);
  assert.match(html, /<tr class="period picked" data-period="24h"/);
  assert.match(html, /<td>10\.0 %<\/td>|10\.0 %/);
  assert.match(html, /failed share/);
  assert.match(Economy.windowsHtml('orders', deals, '1h'), /cancelled share/);
  assert.match(Economy.windowsHtml('deals', [], '1h'), /No period/);
});

test('reasons come most frequent first with their share and bar width', () => {
  const rows = Economy.reasonRows(deals[1]);
  assert.deepEqual(rows.map((row) => [row.label, row.count, row.share, row.width]), [['Items did not match', 8, 80, 100], ['Timed out', 2, 20, 25]]);
  const html = Economy.reasonsHtml('deals', deals[1]);
  assert.match(html, /Failure reasons <span class="muted">10 in the last 24 h/);
  assert.match(html, /Items did not match<\/span><span class="rcount">8<\/span><span class="rshare">80 %/);
  assert.match(Economy.reasonsHtml('orders', { key: 'all', lost: 4, reasons: [{ reason: 'need_met', count: 4 }] }), /Cancellation reasons <span class="muted">4 since the start/);
  assert.match(Economy.reasonsHtml('deals', { key: '1h', lost: 0, reasons: [] }), /No failed deal in this period/);
  assert.match(Economy.reasonsHtml('orders', { key: '1h', lost: 0, reasons: [] }), /No cancelled order in this period/);
  assert.match(Economy.reasonsHtml('deals', undefined), /No data for this period/);
});

test('tiles show the totals, shares and a red failure rate above 5 %', () => {
  const html = Economy.tilesHtml({ total: 1000, settled: 900, failed: 100, fail_rate: 0.1 });
  assert.match(html, /1,000/);
  assert.match(html, /90\.0 % of the total/);
  assert.match(html, /<b class="neg">100<\/b>/);
  assert.match(html, /<b class="neg">10\.0 %<\/b>/);
  assert.match(Economy.tilesHtml({ total: 1000, settled: 990, failed: 10, fail_rate: 0.01 }), /Failure rate<\/span><b>1\.0 %/);
  assert.match(Economy.tilesHtml(undefined), /Deals between bots/);
});

test('closed lots summary shows the gap and its share of the prediction', () => {
  const html = Economy.closedHtml({ lots: 152, predicted: 1000, realized: 1100 });
  assert.match(html, /<b>152<\/b> closed lots/);
  assert.match(html, /gap <span class="up">\+100<\/span> <span class="muted">\(\+10\.0 %\)/);
  assert.match(Economy.closedHtml({ lots: 1, predicted: 100, realized: 50 }), /<span class="down">-50<\/span>/);
});

test('money is signed and coloured, missing is a dash', () => {
  assert.equal(Economy.moneyHtml(5), '<span class="up">+5</span>');
  assert.equal(Economy.moneyHtml(-1234), '<span class="down">-1,234</span>');
  assert.equal(Economy.moneyHtml(0), '<span class="">0</span>');
  assert.equal(Economy.moneyHtml(null), '-');
});

test('confidence chip and runs', () => {
  assert.equal(Economy.confidenceHtml({ measured: true, runs: 8 }), '<span class="chip pos">measured</span> <span class="muted">8 runs</span>');
  assert.match(Economy.confidenceHtml({ measured: false, runs: 1 }), /chip warn">estimated.*1 run</);
  assert.equal(Economy.confidenceHtml(null), '-');
});

test('table rows: gap and sort keys, lot cells in words', () => {
  const trade = Economy.decorateTrade({ account: 'a', lot: 11, bound: 'depth', status: 'selling', method: 'trade:craft/smelt:adamantite_bar', realized: -94171, predicted: 11044, bought_units: 11, planned_units: 11, bought_coins: 94171, sold_units: 0, sold_coins: 0, craft_yield: null });
  assert.equal(trade._gap, -105215);
  const cells = Object.fromEntries(Economy.columns('trades').map((column) => [column.key, column.fmt ? column.fmt(trade[column.key], trade) : trade[column.key]]));
  assert.equal(cells.method, 'smelt:adamantite_bar');
  assert.match(cells.lot, /book depth/);
  assert.match(cells.status, /chip warn">Selling/);
  assert.equal(cells.craft_yield, '-');
  assert.equal(cells._gap, '<span class="down">-105,215</span>');
  assert.equal(Economy.decorateActivity({ confidence: { runs: 4 } })._runs, 4);
  assert.equal(Economy.decorateActivity({ confidence: null })._runs, null);
  assert.equal(Economy.bandText(86), '86-90');
  assert.equal(Economy.bandText(0), null);
});

test('status line', () => {
  assert.equal(Economy.statusHtml('10:30:33', 50), 'updated at 10:30:33 · 50 lots tracked');
  assert.equal(Economy.statusHtml('10:30:33', 1), 'updated at 10:30:33 · 1 lot tracked');
});
