// Offline checks for guides.js (plan rendements R4): query string of the
// filters and profile, visible rows (feasibility, search, top N), paging, URL state,
// conditions and feasibility text (D22: nothing blocked).
var GuidesView = require('./guides.js');

var failures = 0;
function check(name, actual, expected) {
  var ok = JSON.stringify(actual) === JSON.stringify(expected);
  if (!ok) {
    failures++;
    console.log('FAIL ' + name + ': got ' + JSON.stringify(actual) + ', want ' + JSON.stringify(expected));
  } else {
    console.log('ok ' + name);
  }
}


check('query leaves empty filters out', GuidesView.queryOf({ skill: 'mining', level: '', family: undefined, quests: ' doric ' }), 'skill=mining&quests=doric');
check('query carries the profile', GuidesView.queryOf({ level: '30', levels: 'smithing:45', held: 'naturerune:100', coins: '2500' }), 'level=30&levels=smithing%3A45&held=naturerune%3A100&coins=2500');
var rows = [
  { method: 'gather:mining/coal', feasibility: { state: 'feasible' } },
  { method: 'smelt:steel_bar', feasibility: { state: 'infeasible' } },
  { method: 'gather:mining/iron_ore', feasibility: { state: 'after_prereqs' } },
];
check('feasible now', GuidesView.visibleRows(rows, { feasibility: 'now', limit: 0 }).map(function (row) { return row.method; }), ['gather:mining/coal']);
check('feasible or after prerequisites', GuidesView.visibleRows(rows, { feasibility: 'reach', limit: 0 }).map(function (row) { return row.method; }), ['gather:mining/coal', 'gather:mining/iron_ore']);
check('every line kept by default (nothing blocked)', GuidesView.visibleRows(rows, { limit: 0 }).length, 3);
check('search', GuidesView.visibleRows(rows, { search: 'steel', limit: 0 }).map(function (row) { return row.method; }), ['smelt:steel_bar']);
check('top N keeps the best first', GuidesView.visibleRows(rows, { limit: 2 }).length, 2);
// D22 Q1 (R7): a profile given, the feasible lines first, then after
// prerequisites, then infeasible, the API order kept within each.
check('feasible first for a profile', GuidesView.visibleRows(rows, { feasibleFirst: true, limit: 0 }).map(function (row) { return row.method; }), ['gather:mining/coal', 'gather:mining/iron_ore', 'smelt:steel_bar']);
check('feasible first then top N', GuidesView.visibleRows(rows, { feasibleFirst: true, limit: 2 }).map(function (row) { return row.method; }), ['gather:mining/coal', 'gather:mining/iron_ore']);
check('API order without a profile', GuidesView.visibleRows(rows, { limit: 0 }).map(function (row) { return row.method; }), ['gather:mining/coal', 'smelt:steel_bar', 'gather:mining/iron_ore']);
check('a level is a profile', GuidesView.hasProfile({ skill: 'mining', level: '30' }), true);
check('a skill alone is no profile', GuidesView.hasProfile({ skill: 'mining', level: '', family: 'farm' }), false);
check('coins are a profile', GuidesView.hasProfile({ coins: '2500' }), true);

// Conditions (D22): the API's structured list put in words, the impossible
// ones (no site within bank reach: danger::NEVER, never shown as combat 255)
// highlighted by the detail panel.
var conditions = [
  { kind: 'level', skill: 'mining', level: 85, text: 'mining 85', impossible: false },
  { kind: 'site', text: 'no site within bank reach (impossible today)', impossible: true },
  { kind: 'market', item: 'coal', per_lot: 19, asks: 0, recent: 5, shops: 0, text: 'buy coal 19/lot: asks 0, recent 5, shops 0', impossible: false },
  { kind: 'source', reason: 'cooking_apple: nothing makes it', text: 'cooking_apple: nothing makes it (impossible today)' },
];
check('conditions text', GuidesView.conditionsText(conditions), 'mining level 85, No site within bank reach, Buy coal: 19 per lot · 0 for sale, 5 sold recently, 0 in shops, cooking_apple: nothing makes it');
check('no condition', GuidesView.conditionsText([]), '-');
check('condition words', [
  { kind: 'combat', level: 40 }, { kind: 'stock', units: 28, item: 'rune_platebody' }, { kind: 'tool', tool: 'hammer', shop: true }, { kind: 'tool', tool: 'x', shop: false },
  { kind: 'capital', coins: 2500.4 }, { kind: 'ironman' }, { kind: 'quest', quest: 'doric' }, { kind: 'quest_points', points: 1 }, { kind: 'quest_points', points: 5 },
].map(GuidesView.conditionText), ['Combat level 40', 'In stock: 28 × rune_platebody', 'Tool: hammer (sold in shops)', 'Tool: x (not sold in shops)', 'Capital: 2,500 coins', 'Not in ironman mode', 'Quest: doric', '1 quest point', '5 quest points']);
check('level condition html is escaped', GuidesView.conditionHtml({ kind: 'quest', quest: '<x>' }), 'Quest: &lt;x&gt;');
check('level condition carries a skill slot', GuidesView.conditionHtml(conditions[0]), '<span class="skill">mining level 85</span>');
check('skills before a level get a slot, the rest is text', GuidesView.iconizeLevels('smithing 20 -> 30; buy hammer, <b>'), 'smithing 20 -&gt; 30; buy hammer, &lt;b&gt;');
check('xp list of two skills', GuidesView.xpHtml({ mining: 5000, smithing: 200, magic: 0 }, 1), '<span class="xps"><span class="skill">mining 5000</span></span>');
check('no xp', GuidesView.xpHtml({}), '-');
check('conditions are not a table column (detail panel)', GuidesView.columns('money', true).some(function (col) { return col.key === 'conditions_text'; }), false)
check('feasible', GuidesView.feasibilityText({ state: 'feasible', pending: [], reasons: [] }), 'feasible');
check('after prerequisites', GuidesView.feasibilityText({ state: 'after_prereqs', pending: ['smithing 20 -> 30', 'buy hammer'], reasons: [] }), 'after_prereqs: smithing 20 -> 30; buy hammer');
check('infeasible with its reasons', GuidesView.feasibilityText({ state: 'infeasible', pending: [], reasons: ['coal: holds 0, asks 1, shops 0 of 19 per lot'] }), 'infeasible: coal: holds 0, asks 1, shops 0 of 19 per lot');
check('route produced', GuidesView.routeText({ item: 'iron_ore', display: 'Iron ore', cause: 'input', route: 'farm', source: 'gather:mining/iron_ore', farm_coins_per_unit: 12.5, buy_coins_per_unit: 20 }), 'Iron ore (Input): produced by gather:mining/iron_ore [produce 12.5 coins or buy 20 coins per unit]');
check('route html', GuidesView.routeHtml({ item: 'a', cause: 'bait', route: 'buy', buy_coins_per_unit: 4 }), '<li><b>a</b> <span class="muted">(Bait)</span>: bought <span class="muted">· buy 4 coins per unit</span></li>');
check('route bought', GuidesView.routeText({ item: 'fishing_bait', cause: 'bait', route: 'buy', source: '', farm_coins_per_unit: null, farm_ticks_per_unit: null, buy_coins_per_unit: 4 }), 'fishing_bait (Bait): bought [buy 4 coins per unit]');
check('xp text best first', GuidesView.xpText({ mining: 5000, smithing: 200, magic: 0 }), 'mining 5000, smithing 200');
check('freshness of the set', GuidesView.freshnessText({ age_ms: 42400, cycle_ms: 3720, refresh_s: 300, approximate: [] }), 'Guide built 42 s ago, rebuilt every 5 min');
check('fresh guide and market wait', GuidesView.freshnessText({ age_ms: 0, refresh_s: 300, market_wait_ticks: 1134.9 }), 'Guide built just now, rebuilt every 5 min · average market wait: 1,135 ticks (≈ 11 min) per lot');
// No line is greyed, with or without a profile (the chip says it).
var judged = [{ feasibility: { state: 'feasible' } }, { feasibility: { state: 'infeasible' } }, { feasibility: { state: 'after_prereqs' } }, { feasibility: null }];
check('no profile: no line locked', judged.map(function (row) { return GuidesView.rowClass(row, false); }), ['line', 'line', 'line', 'line']);
check('profile: still no line greyed', judged.map(function (row) { return GuidesView.rowClass(row, true); }), ['line', 'line', 'line', 'line']);
check('unjudged feasibility said', GuidesView.feasibilityText(null), 'not judged (no profile)');
check('pending set asks again', GuidesView.retryDelay({ ok: false, pending: true }), 5000);
check('an error is not retried', GuidesView.retryDelay({ ok: false, error: 'x' }), null);

// Confidence column: plain text for sorting, HTML only through the column
// formatter (never raw markup escaped into the cell).
check('confidence text is plain', GuidesView.confidenceText({ measured: false, runs: 0, read: 'PriorOnly' }), 'estimated · n 0 · PriorOnly');
check('confidence html marks estimates', GuidesView.confidenceHtml({ measured: false, runs: 2, read: 'Exact' }), '<span class="prior">estimated</span> · n 2 · Exact');
check('confidence html escapes the read label', GuidesView.confidenceHtml({ measured: true, runs: 3, read: '<b>' }), 'measured · n 3 · &lt;b&gt;');


// Paging: 50 lines a page, the page clamped into range.
var many = []; for (var i = 0; i < 120; i++) many.push({ n: i });
check('first page', GuidesView.paginate(many, 0, 50).rows.length + ':' + GuidesView.paginate(many, 0, 50).from + '-' + GuidesView.paginate(many, 0, 50).to, '50:1-50');
check('last page is the remainder', JSON.stringify([GuidesView.paginate(many, 2, 50).rows.length, GuidesView.paginate(many, 2, 50).to, GuidesView.paginate(many, 2, 50).pages]), '[20,120,3]');
check('page clamped', GuidesView.paginate(many, 99, 50).page, 2);
check('negative page clamped', GuidesView.paginate(many, -3, 50).page, 0);
check('empty list', GuidesView.paginate([], 4, 50), { rows: [], page: 0, pages: 1, from: 0, to: 0, total: 0 });

// URL state: filters, selected line and page ride the query string.
var parsed = GuidesView.stateFromQuery('?skill=mining&family=farm&level=30&feas=now&q=iron&line=a%7Cb&page=3', true);
check('state from query', [parsed.f.skill, parsed.f.family, parsed.f.level, parsed.f.feas, parsed.f.q, parsed.line, parsed.page], ['mining', 'farm', '30', 'now', 'iron', 'a|b', 2]);
check('family ignored on the training guide', GuidesView.stateFromQuery('?family=farm', false).f.family, '');
check('unknown skill and feasibility ignored', [GuidesView.stateFromQuery('?skill=bogus&feas=x').f.skill, GuidesView.stateFromQuery('?skill=bogus&feas=x').f.feas], ['', '']);
check('bad page is the first', GuidesView.stateFromQuery('?page=abc').page, 0);
check('state to query', GuidesView.stateToQuery(parsed.f, parsed.line, parsed.page), 'skill=mining&family=farm&level=30&feas=now&q=iron&page=3&line=a%7Cb');
check('empty state, empty query', GuidesView.stateToQuery(GuidesView.stateFromQuery('').f, null, 0), '');

// Rows: unpriced lines sort last, revenue and cost are plain amounts.
var unpricedRow = GuidesView.decorate({ method: 'm', priced: false, profit_6000: 5, xp_6000: { mining: 100 } });
var pricedRow = GuidesView.decorate({ method: 'm', profit_6000: 5, xp_6000: { mining: 100, smithing: 3 } });
check('unpriced sort key is missing', [unpricedRow.s_profit, pricedRow.s_profit], [null, 5]);
check('top XP sort key', pricedRow.s_xp, 100);
check('unpriced figure said so', GuidesView.coinsHtml(5, unpricedRow), '<span class="muted">unpriced</span>');
check('profit coloured and signed', GuidesView.coinsHtml(1234.4), '<span class="up">+1,234</span>');
check('loss coloured', GuidesView.coinsHtml(-50), '<span class="down">-50</span>');
check('revenue plain', GuidesView.amountHtml(49078651.7), '49,078,652');
check('grouped decimals', GuidesView.grouped(1234.56, 1), '1,234.6');
check('game time', [GuidesView.spanText(50), GuidesView.spanText(3000), GuidesView.spanText(12600), GuidesView.spanText(400000)], ['30 s', '30 min', '2 h 06', '2 d 19 h']);
check('ticks with their time', GuidesView.ticksLabel(1135), '1,135 ticks (≈ 11 min)');
check('decorated search text finds a flow item', GuidesView.visibleRows([GuidesView.decorate({ method: 'x', flows: [{ item: 'iron_ore', display: 'Iron ore' }] })], { search: 'iron ore' }).length, 1);
check('detail has no raw markup of the method', GuidesView.detailHtml(GuidesView.decorate({ method: '<b>', conditions: [], flows: [] }), 'money').indexOf('<b>') < 0, true);
check('detail marks impossible conditions', GuidesView.detailHtml(GuidesView.decorate({ method: 'x', conditions: [{ kind: 'site', text: 'no site', impossible: true }] }), 'training').indexOf('<li class="impossible">') >= 0, true);

if (failures) {
  console.log(failures + ' failure(s)');
  process.exit(1);
}
