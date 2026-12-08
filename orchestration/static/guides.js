// Guides front (plan rendements R4): money making and training guides
// generated from the measured yields and the game priors, priced at the
// current market price. One script for both pages: the page's body says
// which guide (data-guide="money" | "training") and holds an empty
// <div id="app">. Read-only dashboard pages: the API serves the set the
// daemon precomputes (guides_store, its age shown), the bots read the
// same (R7).
//
// Layout (same as the new front): filters row, collapsible bot profile,
// paged table (50 lines, sorting runs over the whole filtered list), a
// detail panel on a line click (flows, stages, conditions, routes), the
// whole view state in the query string (shareable), `pending` handled
// (the daemon builds the first set; retry every 5 s).
//
// The filters that describe a bot (level, levels, quests, held stock,
// coins) ride the API query, which judges each line for that profile
// (D22: no line is ever blocked, each is judged feasible now / after
// prerequisites / infeasible). Search, feasibility filter, sorting and
// paging run here. Sorting rides the shared TableSort helper (table.js).
//
// Pure helpers (everything above `start`) touch no DOM: `node guides.test.js`.
var GuidesView = (function () {
  var SKILLS = ['attack', 'strength', 'defence', 'hitpoints', 'ranged', 'prayer', 'magic', 'cooking', 'woodcutting',
    'fishing', 'firemaking', 'crafting', 'smithing', 'mining', 'runecraft'];
  var FAMILIES = [['farm', 'Gathering'], ['recipe', 'Recipe'], ['chain', 'Chain'], ['market', 'Market']];
  var PAGE_SIZE = 50;
  var RETRY_MS = 5000;
  var REFRESH_MS = 60000;
  var TICK_SECONDS = 0.6;

  function isMissing(value) {
    return value === null || value === undefined || value === '' || (typeof value === 'number' && !isFinite(value));
  }

  function number(value) {
    if (isMissing(value)) return '-';
    var abs = Math.abs(value);
    if (abs >= 1e6) return (Math.round(value / 1e5) / 10) + 'M';
    if (abs >= 1e4) return (Math.round(value / 100) / 10) + 'k';
    return String(Math.round(value * 10) / 10);
  }

  // 1234567.8 -> "1,234,568" (digits: decimals kept).
  function grouped(value, digits) {
    if (isMissing(value)) return '-';
    var fixed = Math.abs(Number(value)).toFixed(digits || 0);
    var parts = fixed.split('.');
    var text = parts[0].replace(/\B(?=(\d{3})+(?!\d))/g, ',') + (parts[1] ? '.' + parts[1] : '');
    return (value < 0 && Number(fixed) !== 0 ? '-' : '') + text;
  }

  function escapeHtml(text) {
    return String(text === null || text === undefined ? '' : text)
      .replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
  }

  function bandText(band) {
    return band > 0 ? band + '-' + (band + 4) : '-';
  }

  function ticksText(ticks) {
    if (isMissing(ticks)) return '-';
    if (ticks >= 6000) return (Math.round(ticks / 600) / 10) + ' × 6000';
    return String(Math.round(ticks));
  }

  // A span of seconds: "45 s", "12 min", "3 h 05", "2 d 3 h".
  function durationText(seconds) {
    if (isMissing(seconds)) return '-';
    var total = Math.max(0, Math.round(seconds));
    if (total < 90) return total + ' s';
    if (total < 5400) return Math.round(total / 60) + ' min';
    if (total < 172800) {
      var hours = Math.floor(total / 3600);
      var minutes = Math.round((total - hours * 3600) / 60);
      return hours + ' h' + (minutes ? ' ' + (minutes < 10 ? '0' : '') + minutes : '');
    }
    var days = Math.floor(total / 86400);
    var rest = Math.round((total - days * 86400) / 3600);
    return days + ' d' + (rest ? ' ' + rest + ' h' : '');
  }

  // A span of game time from ticks of 0.6 s.
  function spanText(ticks) {
    return isMissing(ticks) ? '-' : durationText(ticks * TICK_SECONDS);
  }

  // "1,135 ticks (≈ 11 min)".
  function ticksLabel(ticks) {
    return isMissing(ticks) ? '-' : grouped(Math.round(ticks)) + ' ticks (≈ ' + spanText(ticks) + ')';
  }

  // "Guide built 2 min ago, rebuilt every 5 min · average market wait: 1,135
  // ticks (≈ 11 min) per lot": the age of the precomputed set the API read
  // (guides_store).
  function freshnessText(payload) {
    if (!payload) return '';
    var age = Math.round((payload.age_ms || 0) / 1000);
    var text = 'Guide built ' + (age < 5 ? 'just now' : durationText(age) + ' ago') + ', rebuilt every ' + durationText(payload.refresh_s || 300);
    if (payload.market_wait_ticks) text += ' · average market wait: ' + ticksLabel(payload.market_wait_ticks) + ' per lot';
    return text;
  }

  // Milliseconds before asking again: the first set is still building.
  function retryDelay(body) {
    return body && body.pending ? RETRY_MS : null;
  }

  // "mining 5000, smithing 200": a skill → XP map, best first.
  function xpEntries(map) {
    var source = map && typeof map === 'object' ? map : {};
    return Object.keys(source).filter(function (skill) { return source[skill] > 0.05; })
      .sort(function (left, right) { return source[right] - source[left]; })
      .map(function (skill) { return [skill, source[skill]]; });
  }

  function xpText(map) {
    return xpEntries(map).map(function (entry) { return entry[0] + ' ' + number(entry[1]); }).join(', ') || '-';
  }

  // Skill sprite (LifeIcons) beside a name; without the icon sheet, the name alone.
  function skillIcon(name) {
    return typeof LifeIcons !== 'undefined' ? LifeIcons.skill(name) : '';
  }

  function skillWithIcon(name, text) {
    return '<span class="skill">' + skillIcon(name) + escapeHtml(text === undefined ? name : text) + '</span>';
  }

  // "mining 5.0k  smithing 200", each with its sprite: the skills of an XP map, best first.
  function xpHtml(map, limit) {
    var entries = xpEntries(map);
    if (limit > 0) entries = entries.slice(0, limit);
    return entries.length ? '<span class="xps">' + entries.map(function (entry) { return skillWithIcon(entry[0], entry[0] + ' ' + number(entry[1])); }).join('') + '</span>' : '-';
  }

  // "smithing 20 -> 30": the sprite of a skill named before a level.
  function iconizeLevels(text) {
    var pattern = new RegExp('\\b(' + SKILLS.join('|') + ') (?=\\d)', 'g');
    return escapeHtml(text).replace(pattern, function (match, name) { return skillIcon(name) + name + ' '; });
  }

  var PLURAL_POINT = function (n) { return grouped(n) + ' quest point' + (n === 1 ? '' : 's'); };

  // One condition of a line, in words (plain text; the API also sends its own text).
  function conditionText(condition) {
    switch (condition.kind) {
      case 'level': return condition.skill + ' level ' + grouped(condition.level);
      case 'combat': return 'Combat level ' + grouped(condition.level);
      case 'stock': return 'In stock: ' + grouped(condition.units) + ' × ' + condition.item;
      case 'tool': return 'Tool: ' + condition.tool + (condition.shop ? ' (sold in shops)' : ' (not sold in shops)');
      case 'capital': return 'Capital: ' + grouped(Math.round(condition.coins)) + ' coins';
      case 'ironman': return 'Not in ironman mode';
      case 'quest': return 'Quest: ' + condition.quest;
      case 'quest_points': return PLURAL_POINT(condition.points);
      case 'site': return 'No site within bank reach';
      case 'market': return 'Buy ' + condition.item + ': ' + grouped(condition.per_lot) + ' per lot · ' + grouped(condition.asks) + ' for sale, ' +
        grouped(condition.recent) + ' sold recently, ' + grouped(condition.shops) + ' in shops';
      default: return condition.reason || condition.text || condition.kind;
    }
  }

  // Markup of a condition: a level carries its skill sprite.
  function conditionHtml(condition) {
    if (condition.kind === 'level') return skillWithIcon(condition.skill, conditionText(condition));
    if (condition.kind === 'market') {
      return escapeHtml('Buy ' + condition.item + ': ' + grouped(condition.per_lot) + ' per lot') + ' <span class="muted">· ' + escapeHtml(grouped(condition.asks) + ' for sale, ' +
        grouped(condition.recent) + ' sold recently, ' + grouped(condition.shops) + ' in shops') + '</span>';
    }
    return escapeHtml(conditionText(condition));
  }

  function conditionsText(conditions) {
    if (!conditions || !conditions.length) return '-';
    return conditions.map(conditionText).join(', ');
  }

  // "after_prereqs: smithing 20 -> 30, buy hammer" or "infeasible:
  // coal: holds 0, asks 1, shops 0 of 19 per lot": the API's judgement
  // for the profile of the query. No profile typed in: no line judged.
  function feasibilityText(feasibility) {
    if (!feasibility) return 'not judged (no profile)';
    var parts = (feasibility.pending || []).concat(feasibility.reasons || []);
    return feasibility.state + (parts.length ? ': ' + parts.join('; ') : '');
  }

  var STATE_LABELS = { feasible: 'Feasible now', after_prereqs: 'After prerequisites', infeasible: 'Infeasible' };
  var STATE_CLASS = { feasible: 'pos', after_prereqs: 'warn', infeasible: 'neg' };

  function stateLabel(state) {
    return STATE_LABELS[state] || state || '';
  }

  function chipHtml(text, tone) {
    return '<span class="chip' + (tone ? ' ' + tone : '') + '">' + escapeHtml(text) + '</span>';
  }

  function feasibilityChip(row) {
    var state = row.feasibility && row.feasibility.state;
    return state ? chipHtml(stateLabel(state), STATE_CLASS[state]) : '';
  }

  // Plain text (sort key and search), never markup.
  function confidenceText(confidence) {
    if (!confidence) return '-';
    return (confidence.measured ? 'measured' : 'estimated') + ' · n ' + (confidence.runs || 0) + ' · ' + (confidence.read || '');
  }

  // Markup of the confidence (estimates highlighted).
  function confidenceHtml(confidence) {
    if (!confidence) return '-';
    var source = confidence.measured ? 'measured' : '<span class="prior">estimated</span>';
    return source + ' · n ' + (confidence.runs || 0) + ' · ' + escapeHtml(confidence.read || '');
  }

  // ---- Query string ------------------------------------------------------------

  // Filters of the API query: the view (skill, level, family) and the
  // profile the API judges each line for (level, levels, quests, held, coins).
  var QUERY_KEYS = ['skill', 'level', 'family', 'quests', 'levels', 'held', 'coins'];
  var PROFILE_KEYS = ['level', 'levels', 'quests', 'held', 'coins'];

  function present(value) {
    return value !== undefined && value !== null && String(value).trim() !== '';
  }

  // Query string of a filter object (empty values left out).
  function queryOf(filter) {
    var parts = [];
    QUERY_KEYS.forEach(function (key) {
      if (present(filter[key])) parts.push(key + '=' + encodeURIComponent(String(filter[key]).trim()));
    });
    return parts.join('&');
  }

  // True when the filter describes a bot (a level, levels, quests, held
  // stock, coins): its feasible lines then come first (D22 Q1, R7).
  function hasProfile(filter) {
    return PROFILE_KEYS.some(function (key) { return present(filter[key]); });
  }

  // The page's view state from its URL: filters (API keys + `feas`, `q`),
  // the selected line (`line`) and the page (`page`, from 1).
  function stateFromQuery(search, hasFamily) {
    var params = new URLSearchParams(search || '');
    var skill = params.get('skill');
    var family = params.get('family');
    var feas = params.get('feas');
    var page = parseInt(params.get('page'), 10);
    return {
      f: {
        skill: SKILLS.indexOf(skill) >= 0 ? skill : '',
        family: hasFamily && FAMILIES.some(function (entry) { return entry[0] === family; }) ? family : '',
        level: params.get('level') || '',
        levels: params.get('levels') || '',
        quests: params.get('quests') || '',
        held: params.get('held') || '',
        coins: params.get('coins') || '',
        feas: feas === 'reach' || feas === 'now' ? feas : '',
        q: params.get('q') || '',
      },
      line: params.get('line') || null,
      page: page > 1 ? page - 1 : 0,
    };
  }

  // The URL query of a view state (empty values left out).
  function stateToQuery(f, line, page) {
    var parts = [];
    ['skill', 'family', 'level', 'levels', 'quests', 'held', 'coins', 'feas', 'q'].forEach(function (key) {
      if (present(f[key])) parts.push(key + '=' + encodeURIComponent(String(f[key]).trim()));
    });
    if (page > 0) parts.push('page=' + (page + 1));
    if (line) parts.push('line=' + encodeURIComponent(line));
    return parts.join('&');
  }

  // ---- Rows --------------------------------------------------------------------

  // Feasibility filter: '' every line, 'reach' feasible or after
  // prerequisites (no infeasible condition), 'now' feasible now.
  function keepFeasibility(row, wanted) {
    var state = row.feasibility ? row.feasibility.state : '';
    if (wanted === 'now') return state === 'feasible';
    if (wanted === 'reach') return state === 'feasible' || state === 'after_prereqs';
    return true;
  }

  // Order rank of a line's feasibility (D22 Q1): feasible now, after
  // prerequisites, infeasible, unjudged last.
  var STATE_RANK = { feasible: 0, after_prereqs: 1, infeasible: 2 };
  function stateRank(row) {
    var state = row.feasibility ? row.feasibility.state : '';
    return STATE_RANK.hasOwnProperty(state) ? STATE_RANK[state] : 3;
  }

  // Rows the page lists: the feasibility for the profile, the text
  // search, the feasible lines first when a profile is given (the API's
  // order kept within each state), then (optionally) the best `limit`.
  function visibleRows(rows, options) {
    var needle = (options.search || '').trim().toLowerCase();
    var out = rows.filter(function (row) {
      if (!keepFeasibility(row, options.feasibility || '')) return false;
      if (!needle) return true;
      return (row.search_text || [row.method, row.style, row.site, row.tool, row.family, row.skill, row.supply].filter(Boolean).join(' ')).toLowerCase().indexOf(needle) >= 0;
    });
    if (options.feasibleFirst) {
      out = out.map(function (row, index) { return { row: row, index: index }; })
        .sort(function (left, right) { return stateRank(left.row) - stateRank(right.row) || left.index - right.index; })
        .map(function (entry) { return entry.row; });
    }
    return options.limit > 0 ? out.slice(0, options.limit) : out;
  }

  // One page of a list: {rows, page, pages, from, to, total}; `page`
  // (from 0) is clamped into range. from/to are 1-based, 0 when empty.
  function paginate(rows, page, size) {
    var per = size > 0 ? size : PAGE_SIZE;
    var pages = Math.max(1, Math.ceil(rows.length / per));
    var current = Math.min(Math.max(0, page || 0), pages - 1);
    var slice = rows.slice(current * per, (current + 1) * per);
    return { rows: slice, page: current, pages: pages, from: slice.length ? current * per + 1 : 0, to: current * per + slice.length, total: rows.length };
  }

  // Row class: every line looks the same; the feasibility chip of the
  // column and of the detail says what a profile can do (nothing is greyed).
  function rowClass() {
    return 'line';
  }

  // Stable identity of a line (selection, URL).
  function keyOf(row) {
    return [row.family, row.skill, row.method, row.style, row.site, row.tool, row.band, row.supply].join('|');
  }

  function unpricedHtml() {
    return '<span class="muted">unpriced</span>';
  }

  // Signed coin amount: green gain, red loss (an input nothing prices: said so).
  function coinsHtml(value, row) {
    if (row && row.priced === false) return unpricedHtml();
    if (isMissing(value)) return '-';
    var rounded = Math.round(value);
    return '<span class="' + (rounded > 0 ? 'up' : rounded < 0 ? 'down' : '') + '">' + (rounded > 0 ? '+' : '') + grouped(rounded) + '</span>';
  }

  // Plain amount (revenue, cost): no sign, no colour.
  function amountHtml(value, row) {
    if (row && row.priced === false) return unpricedHtml();
    return isMissing(value) ? '-' : grouped(Math.round(value));
  }

  function figureHtml(value, row) {
    if (row && row.priced === false) return unpricedHtml();
    return isMissing(value) ? '-' : grouped(Math.round(value));
  }

  var SUPPLY_LABELS = { market: 'Bought on the market', autonomous: 'Autonomous', quest: 'Quest' };

  // Flattened display and sort fields of an API row. Sort keys (`s_*`)
  // hold the raw value, null for a line nothing prices (sorts last).
  function decorate(row) {
    var priced = row.priced !== false;
    var xp = row.xp_6000 && typeof row.xp_6000 === 'object' ? row.xp_6000 : row.other_xp_6000;
    row._key = keyOf(row);
    row.xp_text = xpText(xp);
    row.feasibility_text = feasibilityText(row.feasibility);
    row.confidence_text = confidenceText(row.confidence);
    row.s_profit = priced ? row.profit_6000 : null;
    row.s_revenue = priced ? row.revenue_6000 : null;
    row.s_cost = priced ? row.cost_6000 : null;
    row.s_eff = priced ? row.effective_xp_6000 : null;
    row.s_coins = priced ? row.coins_6000 : null;
    row.s_cpx = priced ? row.coins_per_xp : null;
    row.s_xp = (xpEntries(xp)[0] || [0, null])[1];
    row.s_rank = stateRank(row);
    row.search_text = [row.method, plain(row.method), row.style, row.site, row.tool, row.family, row.skill, row.supply, SUPPLY_LABELS[row.supply],
      (row.flows || []).map(function (flow) { return flow.item + ' ' + (flow.display || ''); }).join(' ')].filter(Boolean).join(' ');
    return row;
  }

  // ---- Columns -----------------------------------------------------------------

  function methodCell(value, row) {
    return '<span class="m"><b>' + escapeHtml(value) + '</b>' + (row.style ? ' <span class="muted">' + escapeHtml(row.style) + '</span>' : '') +
      (row.site ? '<span class="muted site">site ' + escapeHtml(row.site) + '</span>' : '') + '</span>';
  }

  function siteCell(value) {
    return value ? escapeHtml(value) : '<span class="muted">best</span>';
  }

  function familyLabel(key) {
    var found = FAMILIES.filter(function (entry) { return entry[0] === key; })[0];
    return found ? found[1] : key;
  }

  function skillCell(value) {
    return skillWithIcon(value);
  }

  function xpCell(value, row) {
    return xpHtml(row.xp_6000, 2);
  }

  var FEAS_COL = { key: 's_rank', label: 'feasibility', title: 'Judged for the bot profile', kind: 'num', fmt: function (v, row) { return feasibilityChip(row) || '-'; } };

  function moneyColumns(judged) {
    return [
      { key: 'method', label: 'method', kind: 'str', fmt: methodCell },
      { key: 'family', label: 'family', kind: 'str', fmt: function (v) { return escapeHtml(familyLabel(v)); } },
      { key: 'band', label: 'levels', kind: 'num', fmt: bandText, title: 'Level band of the line' },
      { key: 's_profit', label: 'profit / h', title: 'Coins earned per game hour (6,000 ticks), costs deducted', kind: 'num', fmt: function (v, row) { return coinsHtml(row.profit_6000, row); } },
      { key: 's_revenue', label: 'revenue / h', kind: 'num', fmt: function (v, row) { return amountHtml(row.revenue_6000, row); } },
      { key: 's_cost', label: 'cost / h', kind: 'num', fmt: function (v, row) { return amountHtml(row.cost_6000, row); } },
      { key: 's_xp', label: 'XP / h', title: 'The two skills that earn the most XP', kind: 'num', fmt: xpCell },
      { key: 'site', label: 'site', kind: 'str', fmt: siteCell },
      { key: 'tool', label: 'tool', kind: 'str' },
    ].concat(judged ? [FEAS_COL] : []);
  }

  function trainingColumns(judged) {
    return [
      { key: 'skill', label: 'skill', kind: 'str', fmt: skillCell },
      { key: 'method', label: 'method', kind: 'str', fmt: methodCell },
      { key: 'band', label: 'levels', kind: 'num', fmt: bandText, title: 'Level band of the line' },
      { key: 's_eff', label: 'effective XP / h', title: 'XP per hour counting the time spent earning the coins the method costs', kind: 'num', fmt: function (v, row) { return figureHtml(row.effective_xp_6000, row); } },
      { key: 'xp_6000', label: 'XP / h', title: 'XP earned per game hour (6,000 ticks)', kind: 'num', fmt: function (v) { return figureHtml(v); } },
      { key: 's_coins', label: 'coins / h', title: 'Coins earned (or spent, negative) per hour', kind: 'num', fmt: function (v, row) { return coinsHtml(row.coins_6000, row); } },
      { key: 's_cpx', label: 'coins / XP', kind: 'num', fmt: function (v, row) { return row.priced === false ? unpricedHtml() : isMissing(row.coins_per_xp) ? '-' : String(Math.round(row.coins_per_xp * 100) / 100); } },
      { key: 'ticks_to_band_end', label: 'time to band end', title: 'Game time to finish the level band', kind: 'num', fmt: spanText },
    ].concat(judged ? [FEAS_COL] : []);
  }

  var GUIDES = {
    money: {
      title: 'Money making guide',
      hasFamily: true,
      intro: 'The ways of earning coins, best first. Open a line to see what you spend, what you get and what you need.',
      note: 'Figures are per hour of play at current market prices. Activities with several variants (sites, tools, combat styles) are grouped: click one to list them.',
      columns: moneyColumns,
    },
    training: {
      title: 'Training guide',
      hasFamily: false,
      intro: 'The training guide ranks the ways of gaining XP per game hour, counting the money a method costs. The bots use it to pick how to level a skill; each line also lists what it requires (levels, tools, quests, items to buy).',
      columns: trainingColumns,
    },
  };

  // ---- Detail panel ------------------------------------------------------------

  var CAUSE_LABELS = { input: 'Input', product: 'Product', rune: 'Runes', fee: 'Fee', byproduct: 'Byproduct', death: 'Death losses', bait: 'Bait',
    ground_spawn: 'Picked up', ammo: 'Ammunition', food: 'Food', loot: 'Loot', supply: 'Supplies' };
  var OUTLET_LABELS = { market: 'Market', shop: 'Shop' };
  var BASIS_LABELS = { traded: 'traded', shop: 'shop', own: 'own price', thin: 'thinly traded', none: 'no price', book: 'reference price',
    'book+shop': 'reference + shop', 'book+none': 'reference, no outlet' };
  var PRICE_LABELS = { traded: 'Traded prices', thin: 'Thinly traded market', 'book/npc': 'Reference or shop prices' };
  var READ_LABELS = { PriorOnly: 'estimate only', Exact: 'exact measure', AllSites: 'measure over all sites', AllSitesTools: 'measure over all sites and tools' };

  // The way an input or consumable comes by (decisions 2026-11-16 §1/§3):
  // produced by its source or bought, with what each way costs a unit.
  function routeParts(route) {
    var costs = [];
    if (!isMissing(route.farm_coins_per_unit)) costs.push('produce ' + number(route.farm_coins_per_unit) + ' coins');
    else if (!isMissing(route.farm_ticks_per_unit)) costs.push('produce ' + number(route.farm_ticks_per_unit) + ' ticks');
    if (!isMissing(route.buy_coins_per_unit)) costs.push('buy ' + number(route.buy_coins_per_unit) + ' coins');
    return { name: route.display || route.item, cause: CAUSE_LABELS[route.cause] || route.cause, costs: costs.length ? costs.join(' or ') + ' per unit' : '' };
  }

  function routeText(route) {
    var parts = routeParts(route);
    var way = route.route === 'farm' ? 'produced by ' + (route.source || '?') : 'bought';
    return parts.name + ' (' + parts.cause + '): ' + way + (parts.costs ? ' [' + parts.costs + ']' : '');
  }

  function routeHtml(route) {
    var parts = routeParts(route);
    var way = route.route === 'farm' ? 'produced by <code>' + escapeHtml(route.source || '?') + '</code>' : 'bought';
    return '<li><b>' + escapeHtml(parts.name) + '</b> <span class="muted">(' + escapeHtml(parts.cause) + ')</span>: ' + way +
      (parts.costs ? ' <span class="muted">· ' + escapeHtml(parts.costs) + '</span>' : '') + '</li>';
  }

  function kvHtml(pairs) {
    return '<dl class="kv">' + pairs.filter(Boolean).map(function (pair) {
      var value = isMissing(pair[1]) ? '-' : pair[1];
      return '<dt>' + escapeHtml(pair[0]) + '</dt><dd>' + value + '</dd>';
    }).join('') + '</dl>';
  }

  function summaryPairs(row, kind) {
    if (kind === 'money') {
      return [
        ['Profit / h', coinsHtml(row.profit_6000, row)],
        ['Revenue / h', amountHtml(row.revenue_6000, row)],
        ['Cost / h', amountHtml(row.cost_6000, row)],
        ['Extra waiting / h', row.extra_ticks_6000 > 0 ? ticksLabel(row.extra_ticks_6000) : null],
        ['XP / h', xpEntries(row.xp_6000).length ? xpHtml(row.xp_6000) : null],
      ];
    }
    return [
      ['XP / h', figureHtml(row.xp_6000)],
      ['Effective XP / h', figureHtml(row.effective_xp_6000, row)],
      ['Coins / h', coinsHtml(row.coins_6000, row)],
      ['Coins / XP', row.priced === false ? unpricedHtml() : isMissing(row.coins_per_xp) ? null : String(Math.round(row.coins_per_xp * 100) / 100)],
      ['Time to earn those coins', row.converted_ticks_6000 > 0 ? spanText(row.converted_ticks_6000) : null],
      ['Left in the band', spanText(row.ticks_to_band_end)],
      ['Inputs come from', SUPPLY_LABELS[row.supply] || row.supply],
    ];
  }

  function flowsHtml(row) {
    var flows = row.flows || [];
    var drops = row.other_drops && row.other_drops.items > 0 ? row.other_drops : null;
    if (!flows.length && !drops) return '';
    var body = flows.map(function (flow) {
      return '<tr><td class="left" title="' + escapeHtml(flow.item) + '">' + escapeHtml(flow.display || flow.item) + '</td><td class="left">' + escapeHtml(CAUSE_LABELS[flow.cause] || flow.cause) + '</td>' +
        '<td>' + grouped(flow.per_6000, 1) + '</td><td>' + grouped(flow.unit_price, 1) +
        (flow.traded ? '' : ' <span class="chip warn" title="Price not from real trades">' + escapeHtml(BASIS_LABELS[flow.basis] || flow.basis || 'untraded') + '</span>') + '</td>' +
        '<td>' + coinsHtml(flow.value_6000) + '</td><td class="left">' + escapeHtml(OUTLET_LABELS[flow.outlet] || flow.outlet) + '</td></tr>';
    }).join('');
    if (drops) {
      body += '<tr><td class="left">Other drops (' + drops.items + ' object' + (drops.items > 1 ? 's' : '') + ')</td><td class="left">Loot</td><td>' + grouped(drops.units_6000, 1) + '</td><td>-</td><td>' + coinsHtml(drops.value_6000) + '</td><td class="left">Market</td></tr>';
    }
    return '<h3>Items involved <span class="muted">per game hour</span></h3><div class="wrap"><table class="grid sub"><tr><th class="left">item</th><th class="left">role</th><th>quantity</th><th>unit price</th><th>value</th><th class="left">outlet</th></tr>' + body + '</table></div>';
  }

  function stagesHtml(row) {
    if (!row.stages || !row.stages.length) return '';
    var body = row.stages.map(function (stage) {
      return '<tr><td class="left">' + escapeHtml(stage.method) + '</td><td class="left">' + escapeHtml(stage.product) + '</td><td>' + grouped(stage.ticks_per_unit, 1) + '</td><td>' + coinsHtml(stage.profit_6000) + '</td></tr>';
    }).join('');
    return '<h3>Chain stages</h3><div class="wrap"><table class="grid sub"><tr><th class="left">stage</th><th class="left">product</th><th>ticks / unit</th><th>profit / h if sold here</th></tr>' + body + '</table></div>';
  }

  function detailHtml(row, kind) {
    if (kind === 'money') return moneyDetailHtml(row);
    var confidence = row.confidence;
    var feasibility = row.feasibility;
    var otherXp = xpEntries(row.other_xp_6000);
    var conditions = row.conditions || [];
    var chips = [];
    if (row.family) chips.push(chipHtml(familyLabel(row.family), 'info'));
    if (row.style) chips.push(chipHtml(row.style));
    if (row.band > 0) chips.push(chipHtml('levels ' + bandText(row.band)));
    chips.push(feasibilityChip(row));
    var html = '<div class="dhead"><div><h2>' + (row.skill ? skillCell(row.skill) + ' ' : '') + '<span class="m">' + escapeHtml(row.method) + '</span></h2><div class="chips">' + chips.join('') + '</div></div>' +
      '<button class="toggle" type="button" data-act="close" title="Close the detail" aria-label="Close the detail">&times; Close</button></div>';
    html += kvHtml(summaryPairs(row, kind).concat([
      row.site ? ['Site', escapeHtml(row.site)] : null,
      row.tool ? ['Tool', escapeHtml(row.tool)] : null,
      ['Prices', escapeHtml(PRICE_LABELS[row.price_confidence] || row.price_confidence || '-')],
      confidence ? ['Reliability', (confidence.measured ? 'measured' : '<span class="prior">estimated</span>') + ' · ' + (confidence.runs || 0) + ' run' + (confidence.runs === 1 ? '' : 's') + ' · ' + escapeHtml(READ_LABELS[confidence.read] || confidence.read || '-')] : null,
    ]));
    if (otherXp.length) html += '<h3>Extra XP <span class="muted">per game hour</span></h3><div>' + xpHtml(row.other_xp_6000) + '</div>';
    if (row.quest_xp > 0) html += '<div class="muted">Quest XP ' + grouped(Math.round(row.quest_xp)) + (row.quest_ticks ? ', measured duration ' + spanText(row.quest_ticks) : '') + '</div>';
    html += '<h3>Conditions</h3>';
    html += conditions.length ? '<ul>' + conditions.map(function (condition) {
      return '<li' + (condition.impossible ? ' class="impossible"' : '') + '>' + (condition.impossible ? chipHtml('impossible', 'neg') + ' ' : '') + conditionHtml(condition) + '</li>';
    }).join('') + '</ul>' : '<div class="muted">None</div>';
    html += '<h3>For the profile typed in</h3>';
    if (feasibility) {
      html += '<div>' + feasibilityChip(row) +
        ((feasibility.pending || []).length ? '<div><span class="muted">To do first:</span> ' + iconizeLevels(feasibility.pending.join('; ')) + '</div>' : '') +
        ((feasibility.reasons || []).length ? '<div><span class="muted">What blocks it:</span> ' + iconizeLevels(feasibility.reasons.join('; ')) + '</div>' : '') + '</div>';
    } else {
      html += '<div class="muted">No profile typed in: the line is not judged.</div>';
    }
    html += flowsHtml(row) + stagesHtml(row);
    if (row.routes && row.routes.length) html += '<h3>How to get the inputs</h3><ul>' + row.routes.map(routeHtml).join('') + '</ul>';
    return html;
  }

  // ---- Money guide: grouped list and 3-block detail -----------------------------------

  var VERB_NAMES = { ground: 'Pick up', alch: 'High alch', fire: 'Light', pick: 'Pick', fill: 'Fill' };
  var FAMILY_TAGS = { recipe: 'recipe', chain: 'full chain', market: 'inputs bought' };
  var STAGE_NAMES = { buy: 'bought on the market' };
  var UNCERTAIN_TIP = 'price from an old trade, no live offer';

  function plain(text) {
    return String(text === null || text === undefined ? '' : text).replace(/_/g, ' ').replace(/\s+/g, ' ').trim();
  }

  function upperFirst(text) {
    return text ? text.charAt(0).toUpperCase() + text.slice(1) : text;
  }

  // "smelt:runite_bar" -> {verb: 'smelt', kind: '', target: 'runite_bar'};
  // "fight:melee/dark_wizards" -> kind 'melee', target 'dark_wizards'.
  function methodParts(method) {
    var text = String(method || '');
    var colon = text.indexOf(':');
    var verb = colon >= 0 ? text.slice(0, colon) : text;
    var rest = colon >= 0 ? text.slice(colon + 1) : '';
    var slash = rest.lastIndexOf('/');
    return { verb: verb, kind: slash >= 0 ? rest.slice(0, slash) : '', target: slash >= 0 ? rest.slice(slash + 1) : rest };
  }

  // "Smelt runite bar", "Fight dark wizards": the plain name of a method.
  function activityName(method) {
    var parts = methodParts(method);
    var verb = VERB_NAMES[parts.verb] || upperFirst(plain(parts.verb));
    return (verb + ' ' + plain(parts.target)).trim() || 'Unknown activity';
  }

  function styleText(row) {
    var text = plain(row.style || '').replace(/:/g, ', ');
    if (text) return text;
    var parts = methodParts(row.method);
    return parts.verb === 'fight' ? plain(parts.kind) : '';
  }

  // Name of one line: "Fight dark wizards (melee, defence)".
  function rowName(row) {
    var style = styleText(row);
    return activityName(row.method) + (style ? ' (' + style + ')' : '');
  }

  function isStockLot(row) {
    if (row.stock_lot === true || row.stock_lot === false) return row.stock_lot;
    return (row.conditions || []).some(function (condition) { return condition.kind === 'stock'; });
  }

  function supplyShare(row) {
    return typeof row.supply_share === 'number' && isFinite(row.supply_share) ? Math.max(0, Math.min(1, row.supply_share)) : 1;
  }

  function isLimited(row) {
    return supplyShare(row) < 0.999;
  }

  function groupKeyOf(row) {
    return row.variant_key || [row.method, row.family, row.band].join('|');
  }

  // Lines sharing an activity in one entry {key, rows, head}; the head is the
  // first (best) line, entries keep the order of their best line.
  function groupRows(rows) {
    var order = [];
    var byKey = {};
    rows.forEach(function (row) {
      var key = groupKeyOf(row);
      if (!byKey[key]) { byKey[key] = { key: key, rows: [], head: row }; order.push(byKey[key]); }
      byKey[key].rows.push(row);
    });
    order.forEach(labelVariants);
    return order;
  }

  // What tells the lines of a group apart: method, style, tool, spot (the sites
  // are coordinates, so named "spot 1, 2…").
  function labelVariants(group) {
    var rows = group.rows;
    var methods = {}, sites = [];
    rows.forEach(function (row) {
      methods[row.method] = true;
      if (row.site && sites.indexOf(row.site) < 0) sites.push(row.site);
    });
    var severalMethods = Object.keys(methods).length > 1;
    // A style or tool every line shares tells nothing apart: leave it out.
    var styles = {}, tools = {};
    rows.forEach(function (row) { styles[styleText(row)] = true; if (row.tool) tools[row.tool] = true; });
    var severalStyles = Object.keys(styles).length > 1, severalTools = Object.keys(tools).length > 1;
    // A line with no site is the average over every spot: name it once another line has one.
    var anySpot = rows.some(function (row) { return !row.site; });
    var spotWords = sites.length > 1 || (sites.length === 1 && anySpot);
    var seen = {};
    rows.forEach(function (row) {
      var parts = [];
      if (severalMethods) parts.push(activityName(row.method));
      var style = styleText(row);
      if (style && severalStyles) parts.push(style);
      if (row.tool && severalTools) parts.push(plain(row.tool));
      if (row.site_name) parts.push(row.site_name);
      else if (spotWords) parts.push(!row.site ? 'any spot' : sites.length > 1 ? 'spot ' + (sites.indexOf(row.site) + 1) : 'one spot');
      var label = parts.join(' · ') || 'Standard';
      seen[label] = (seen[label] || 0) + 1;
      row._vlabel = seen[label] > 1 ? label + ' #' + seen[label] : label;
      row._vcount = rows.length;
    });
  }

  function levelNeeds(row) {
    return (row.conditions || []).filter(function (condition) { return condition.kind === 'level' && condition.level > 1; })
      .sort(function (left, right) { return right.level - left.level; });
  }

  function needChips(row) {
    var chips = [];
    var levels = levelNeeds(row);
    levels.slice(0, 3).forEach(function (condition) {
      chips.push('<span class="chip">' + skillIcon(condition.skill) + escapeHtml(condition.skill + ' ' + condition.level) + '</span>');
    });
    if (levels.length > 3) {
      chips.push('<span class="chip" title="' + escapeHtml(levels.slice(3).map(function (condition) { return condition.skill + ' ' + condition.level; }).join(', ')) + '">+' + (levels.length - 3) + '</span>');
    }
    (row.conditions || []).forEach(function (condition) {
      if (condition.kind === 'combat' && condition.level > 3) chips.push(chipHtml('combat ' + condition.level));
      if (condition.kind === 'tool') chips.push('<span class="chip info" title="' + escapeHtml(condition.shop ? 'sold in shops' : 'not sold in shops') + '">' + escapeHtml(plain(condition.tool)) + '</span>');
      if (condition.kind === 'quest') chips.push(chipHtml('quest ' + plain(condition.quest), 'warn'));
    });
    return chips.join('') || '<span class="muted">nothing special</span>';
  }

  function shorten(text, max) {
    return text.length > max ? text.slice(0, max - 1) + '…' : text;
  }

  // Status chip: judged for a profile, else what the price says.
  function statusChip(row) {
    var feasibility = row.feasibility;
    if (feasibility && feasibility.state) {
      if (feasibility.state === 'feasible') return chipHtml('feasible', 'pos');
      if (feasibility.state === 'after_prereqs') {
        var first = (feasibility.pending || [])[0] || 'prerequisites';
        return '<span class="chip warn" title="' + escapeHtml((feasibility.pending || []).join('; ')) + '">' + escapeHtml('needs ' + shorten(plain(first), 26)) + '</span>';
      }
      return '<span class="chip neg" title="' + escapeHtml((feasibility.reasons || []).join('; ')) + '">blocked</span>';
    }
    if (row.priced === false) return '<span class="chip" title="Nothing prices this line">no price</span>';
    var chips = [];
    if (row.uncertain) chips.push('<span class="chip warn" title="' + escapeHtml(UNCERTAIN_TIP) + '">uncertain price</span>');
    if (isLimited(row)) chips.push('<span class="chip warn" title="The market cannot supply or absorb a full hour">limited supply</span>');
    return chips.join(' ');
  }

  function coinsCell(row) {
    if (row.priced === false) return unpricedHtml();
    return (row.uncertain ? '<span class="approx" title="' + escapeHtml(UNCERTAIN_TIP) + '">≈ </span>' : '') + coinsHtml(row.profit_6000, row);
  }

  function bestXpCell(row) {
    var entries = xpEntries(row.xp_6000);
    if (!entries.length) return '<span class="muted">-</span>';
    var more = entries.length > 1 ? ' <span class="muted">+' + (entries.length - 1) + '</span>' : '';
    return '<span title="' + escapeHtml(xpText(row.xp_6000)) + '">' + skillWithIcon(entries[0][0], entries[0][0] + ' ' + number(entries[0][1])) + more + '</span>';
  }

  // Chain rows: what the later steps add over the best simpler plan (one
  // of the chain's own sources sold at its own stage); null when the row
  // carries none (other families, older guide versions).
  function simplerGain(row) {
    var plan = row && row.simpler;
    if (!plan || row.priced === false || isMissing(plan.profit_6000) || isMissing(row.profit_6000)) return null;
    return row.profit_6000 - plan.profit_6000;
  }

  function simplerNote(row) {
    var gain = simplerGain(row);
    if (gain === null) return '';
    return ' <span class="muted small" title="What the later steps add to the same work sold at its own stage">' + (gain >= 0 ? '+' : '-') + grouped(Math.abs(Math.round(gain))) + '/h over ' + escapeHtml(activityName(row.simpler.method)) + ' alone</span>';
  }

  function activityCell(row, group, sub) {
    var tag = FAMILY_TAGS[row.family];
    if (sub) return '<span class="vlabel">' + escapeHtml(row._vlabel || 'Standard') + '</span>';
    var name = group && group.rows.length > 1 ? activityName(row.method) : rowName(row);
    return '<b>' + escapeHtml(name) + '</b>' + (tag ? ' <span class="muted tag">' + escapeHtml(tag) + '</span>' : '') + simplerNote(row);
  }

  function lineCells(row, left) {
    return left + '<td class="needs" data-label="Needs">' + needChips(row) + '</td>' +
      '<td class="coins" data-label="Coins / hour">' + coinsCell(row) + '</td>' +
      '<td class="xp" data-label="XP / hour">' + bestXpCell(row) + '</td>' +
      '<td class="stat">' + statusChip(row) + '</td>';
  }

  function moneyHeader() {
    return '<thead><tr><th class="left">Activity</th><th class="left">Needs</th><th title="Coins earned per hour of play, costs deducted">Coins / hour</th><th title="XP per hour in the best skill">XP / hour</th><th class="left">Status</th></tr></thead>';
  }

  function groupLineHtml(group, open, picked) {
    var head = group.head;
    var key = escapeHtml(group.key);
    if (group.rows.length === 1) {
      return '<tr class="line' + (picked === head._key ? ' picked' : '') + '" tabindex="0" data-key="' + escapeHtml(head._key) + '">' + lineCells(head, '<td class="act left">' + activityCell(head, group) + '</td>') + '</tr>';
    }
    return '<tr class="line group" tabindex="0" aria-expanded="' + open + '" data-group="' + key + '">' +
      lineCells(head, '<td class="act left"><span class="caret">' + (open ? '▾' : '▸') + '</span>' + activityCell(head, group) +
        ' <span class="chip">×' + group.rows.length + ' variants</span></td>') + '</tr>';
  }

  function variantLineHtml(row, group, picked) {
    return '<tr class="line variant' + (picked === row._key ? ' picked' : '') + '" tabindex="0" data-key="' + escapeHtml(row._key) + '">' +
      lineCells(row, '<td class="act left">' + activityCell(row, group, true) + '</td>') + '</tr>';
  }

  // ---- Detail blocks

  function qtyText(value) {
    var abs = Math.abs(value);
    if (abs > 0 && abs < 0.005) return '<0.01';
    if (abs >= 100) return grouped(Math.round(abs));
    return grouped(abs, abs >= 10 ? 1 : 2).replace(/\.?0+$/, '');
  }

  function priceText(value) {
    if (isMissing(value)) return '-';
    return value >= 100 ? grouped(Math.round(value)) : grouped(value, 1).replace(/\.0$/, '');
  }

  function itemName(entry) {
    return plain(entry.display || entry.item || '?');
  }

  function stageNote(stage) {
    if (!stage) return '';
    return 'from: ' + (STAGE_NAMES[stage] || activityName(stage));
  }

  // One line of an item table from a flow or a named drop.
  function itemLine(entry, sign) {
    var value = Math.abs(entry.value_6000 || 0);
    var priced = !isMissing(entry.unit_price) && entry.unit_price > 0;
    return '<tr><td class="it left"><span class="nm" title="' + escapeHtml(entry.item || '') + '">' + escapeHtml(itemName(entry)) + '</span>' +
      (entry.stage ? '<span class="note">' + escapeHtml(stageNote(entry.stage)) + '</span>' : '') + '</td>' +
      '<td class="q" data-label="per hour">' + qtyText(entry.per_6000 || 0) + '</td>' +
      '<td class="p" data-label="each">' + (priced ? (entry.uncertain ? '<span class="approx" title="' + escapeHtml(UNCERTAIN_TIP) + '">≈ </span>' : '') + priceText(entry.unit_price) : '<span class="muted">no price</span>') + '</td>' +
      '<td class="t ' + (sign < 0 ? 'down' : 'up') + '" data-label="total">' + (sign < 0 ? '−' : '+') + grouped(Math.round(value)) + '</td></tr>';
  }

  function itemTable(entries, sign) {
    return '<table class="items"><thead><tr><th class="left">Item</th><th>Per hour</th><th>Price each</th><th>Total</th></tr></thead><tbody>' +
      entries.map(function (entry) { return itemLine(entry, sign); }).join('') + '</tbody></table>';
  }

  // A line too small to read: a coin or less per hour and under 0.05 units.
  function isTrace(entry) {
    return Math.abs(entry.per_6000 || 0) < 0.05 && Math.round(Math.abs(entry.value_6000 || 0)) <= 1;
  }

  function isSpendFlow(flow) {
    return flow.value_6000 < 0 || (!flow.value_6000 && flow.per_6000 < 0);
  }

  function sumValues(entries) {
    return entries.reduce(function (sum, entry) { return sum + Math.abs(entry.value_6000 || 0); }, 0);
  }

  // One line per item, step and side: the engine splits an item by cause
  // (input, loss on death, loot…), the reader wants one total.
  function mergeFlows(flows) {
    var order = [], byKey = {};
    flows.forEach(function (flow) {
      var key = (flow.item || flow.display || '') + '|' + (flow.stage || '') + '|' + (isSpendFlow(flow) ? '-' : '+');
      var line = byKey[key];
      if (!line) { byKey[key] = line = Object.assign({}, flow); order.push(line); return; }
      line.per_6000 = (line.per_6000 || 0) + (flow.per_6000 || 0);
      line.value_6000 = (line.value_6000 || 0) + (flow.value_6000 || 0);
      line.uncertain = line.uncertain || flow.uncertain;
      if (isMissing(line.unit_price) || !(line.unit_price > 0)) line.unit_price = flow.unit_price;
      else if (line.per_6000 && line.value_6000) line.unit_price = Math.abs(line.value_6000 / line.per_6000);
    });
    return order;
  }

  // {spend, get, minorSpend, minorGet, spendTotal, getTotal}: the detail's
  // numbers. Every flow and named drop lands in exactly one list, so the lists
  // add up to the profit; the minor ones are too small for the main tables.
  function moneyBreakdown(row) {
    var byValue = function (left, right) { return Math.abs(right.value_6000 || 0) - Math.abs(left.value_6000 || 0); };
    var spend = [], minorSpend = [], getFlows = [];
    mergeFlows(row.flows || []).forEach(function (flow) {
      if (isSpendFlow(flow)) (isTrace(flow) ? minorSpend : spend).push(flow);
      else getFlows.push(flow);
    });
    var drops = row.other_drops && row.other_drops.items > 0 ? row.other_drops : null;
    var list = drops && drops.list && drops.list.length ? drops.list : null;
    var gross = getFlows.reduce(function (sum, flow) { return sum + (flow.value_6000 || 0); }, 0) + (drops ? drops.value_6000 || 0 : 0);
    var bar = Math.max(0.015 * gross, 1.5);
    var get = [], minorGet = [];
    // A rare product (a few units a day) worth little stays out of the main table.
    getFlows.forEach(function (flow) {
      var rare = Math.abs(flow.per_6000 || 0) < 0.01 && Math.abs(flow.value_6000 || 0) < bar;
      (isTrace(flow) || rare ? minorGet : get).push(flow);
    });
    if (list) {
      list.slice().sort(byValue).forEach(function (entry, index) {
        (!isTrace(entry) && (index < 3 || Math.abs(entry.value_6000 || 0) >= bar) ? get : minorGet).push(entry);
      });
    } else if (drops) {
      get.push({ display: 'Other drops (' + drops.items + ' object' + (drops.items > 1 ? 's' : '') + ')', item: '', per_6000: drops.units_6000, unit_price: drops.units_6000 > 0 ? drops.value_6000 / drops.units_6000 : null, value_6000: drops.value_6000 });
    }
    [spend, minorSpend, get, minorGet].forEach(function (entries) { entries.sort(byValue); });
    var getTotal = get.concat(minorGet).reduce(function (sum, entry) { return sum + (entry.value_6000 || 0); }, 0);
    return { spend: spend, get: get, minorSpend: minorSpend, minorGet: minorGet, spendTotal: sumValues(spend) + sumValues(minorSpend), getTotal: getTotal };
  }

  // Folded list of the small lines under a table.
  function minorHtml(entries, sign) {
    if (!entries.length) return '';
    var total = sumValues(entries);
    return '<details class="minor"><summary>' + entries.length + ' small item' + (entries.length > 1 ? 's' : '') + ' <span class="muted">· ' + (sign < 0 ? '−' : '+') + grouped(Math.round(total)) + '</span></summary>' + itemTable(entries, sign) + '</details>';
  }

  function requirementItems(row) {
    var items = [];
    levelNeeds(row).forEach(function (condition) { items.push(skillWithIcon(condition.skill, condition.skill + ' level ' + condition.level)); });
    (row.conditions || []).forEach(function (condition) {
      if (condition.kind === 'level' || condition.kind === 'market' || condition.kind === 'stock') return;
      if (condition.kind === 'combat' && condition.level <= 3) return;
      if (condition.kind === 'tool') items.push(escapeHtml('Tool: ' + plain(condition.tool)) + ' <span class="muted">(' + (condition.shop ? 'sold in shops' : 'not sold in shops') + ')</span>');
      else items.push((condition.impossible ? chipHtml('impossible', 'neg') + ' ' : '') + conditionHtml(condition));
    });
    return items;
  }

  function stepsHtml(row) {
    var stages = row.stages || [];
    if (!stages.length) return '';
    var seen = {};
    var steps = [];
    stages.forEach(function (stage) {
      var text = activityName(stage.method) + (stage.product ? ' → ' + plain(stage.product) : '');
      if (!seen[text]) { seen[text] = true; steps.push(escapeHtml(text)); }
    });
    steps.push('<b>' + escapeHtml(rowName(row)) + '</b>');
    return '<details class="steps"><summary>Steps (' + steps.length + ')</summary><ol>' + steps.map(function (step) { return '<li>' + step + '</li>'; }).join('') + '</ol></details>';
  }

  function moneyDetailHtml(row) {
    var feasibility = row.feasibility;
    var chips = [];
    if (row._vcount > 1 && row._vlabel) chips.push(chipHtml(row._vlabel, 'info'));
    if (FAMILY_TAGS[row.family]) chips.push(chipHtml(FAMILY_TAGS[row.family]));
    chips.push(statusChip(row));
    var html = '<div class="dhead"><div><h2><span class="m">' + escapeHtml(activityName(row.method)) + '</span></h2><div class="chips">' + chips.join('') + '</div></div>' +
      '<button class="toggle" type="button" data-act="close" title="Close the detail" aria-label="Close the detail">&times; Close</button></div>';
    if (row.priced === false) {
      html += '<p class="muted">Nothing prices this line yet, so there is no profit figure.</p>';
    } else {
      var parts = moneyBreakdown(row);
      html += '<h3>You spend <span class="muted">per hour</span></h3>' + (parts.spend.length ? itemTable(parts.spend, -1) : parts.minorSpend.length ? '' : '<div class="muted">Nothing: this costs no coins.</div>') + minorHtml(parts.minorSpend, -1);
      html += '<h3>You get <span class="muted">per hour</span></h3>' + (parts.get.length ? itemTable(parts.get, 1) : parts.minorGet.length ? '' : '<div class="muted">Nothing priced.</div>') + minorHtml(parts.minorGet, 1);
      var profit = row.profit_6000;
      html += '<div class="total"><span>Profit / hour = get − spend</span><span class="eq">' + coinsHtml(profit, row) + ' <span class="muted">= ' + grouped(Math.round(parts.getTotal)) + ' − ' + grouped(Math.round(parts.spendTotal)) + '</span></span></div>';
      var gain = simplerGain(row);
      if (gain !== null) {
        var what = row.simpler.display || plain(row.simpler.product);
        html += '<div class="muted small">Over ' + escapeHtml(activityName(row.simpler.method)) + ' alone, selling ' + escapeHtml(what) + ': <span class="' + (gain > 0 ? 'up' : gain < 0 ? 'down' : '') + '">' + (gain >= 0 ? '+' : '-') + grouped(Math.abs(Math.round(gain))) + '</span> / hour (what the later steps add).</div>';
      }
      if (Math.abs(parts.getTotal - parts.spendTotal - profit) > 2) {
        html += '<div class="muted small">The lines above do not add up to the profit: this guide version does not list every step of the chain.</div>';
      }
      if (isLimited(row)) {
        var share = supplyShare(row) * 100;
        html += '<div class="warnline">Limited by market supply: ' + (share < 1 ? '<1' : String(Math.round(share))) + ' % of an hour\'s volume.</div>';
      }
      if (row.uncertain) html += '<div class="muted small">≈ marks a price taken from an old trade, with no live offer.</div>';
    }
    var xp = xpEntries(row.xp_6000);
    if (xp.length) html += '<div class="xpline"><span class="muted">XP / hour</span> ' + xpHtml(row.xp_6000) + '</div>';
    html += '<h3>Requirements</h3>';
    var needs = requirementItems(row);
    html += needs.length ? '<ul class="reqs">' + needs.map(function (item) { return '<li>' + item + '</li>'; }).join('') + '</ul>' : '<div class="muted">Nothing special.</div>';
    if (feasibility && ((feasibility.pending || []).length || (feasibility.reasons || []).length)) {
      html += '<div class="small">' + ((feasibility.pending || []).length ? '<span class="muted">To do first:</span> ' + iconizeLevels(feasibility.pending.join('; ')) : '') +
        ((feasibility.reasons || []).length ? ' <span class="muted">Blocked by:</span> ' + iconizeLevels(feasibility.reasons.join('; ')) : '') + '</div>';
    }
    html += stepsHtml(row);
    var confidence = row.confidence;
    html += '<div class="muted small foot">' + (confidence && confidence.measured && confidence.runs > 0 ? 'Measured from ' + confidence.runs + ' run' + (confidence.runs === 1 ? '' : 's') + '.' : 'Estimated from game data, not measured yet.') + '</div>';
    return html;
  }

  // ---- Page --------------------------------------------------------------------

  var CSS = [
    '.card, .box { border: 1px solid #333; border-radius: 3px; background: #0a0a0a; margin: 8px 0; }',
    '#intro { padding: 8px 12px; } #intro .note { margin: 0; } #intro .note + .note { margin-top: 4px; }',
    '.note { color: #888; margin: 2px 0 8px; max-width: 980px; line-height: 1.5; }',
    '#intro .note:first-child { color: #ccc; }',
    '.muted { color: #888; } .prior { color: #e0a030; } .impossible { color: #ff1744; }',
    '.up { color: #04A800; } .down { color: #ff1744; }',
    '#filters { display: flex; gap: 8px; flex-wrap: wrap; align-items: flex-end; padding: 8px 12px; margin: 8px 0; }',
    '#filters .spacer { flex: 1 1 0; }',
    '#filters .pick { display: flex; align-items: center; gap: 4px; } #filters .pick .ic { margin: 0; } #filters .pick .ic:empty { display: block; }',
    '#app label.field { display: flex; flex-direction: column; gap: 2px; color: #888; font-size: 12px; }',
    '#app input, #app select { padding: 3px 5px; background: #0a0a0a; color: #eee; border: 1px solid #444; border-radius: 3px; font: inherit; }',
    '#app input:focus, #app select:focus { outline: none; border-color: #ff0; }',
    '#app select:disabled { color: #666; }',
    '#filters input[type=search], #filters #q { min-width: 240px; }',
    'button.toggle { background: #1b1b1b; color: #eee; border: 1px solid #444; padding: 3px 10px; cursor: pointer; border-radius: 3px; font: inherit; }',
    'button.toggle:hover { background: #262626; }',
    'button.toggle[aria-pressed="true"] { color: #ff0; border-color: #ff0; }',
    'button.toggle:disabled { color: #555; cursor: default; }',
    '.badge { color: #ff0; margin-left: 4px; } .badge:empty { display: none; }',
    '#profile { padding: 8px 12px; margin: 8px 0; }',
    '#profile[hidden] { display: none; }',
    '#profile p { margin: 0 0 8px; color: #888; }',
    '#profile .grid2 { display: grid; grid-template-columns: repeat(auto-fit, minmax(210px, 1fr)); gap: 8px 12px; }',
    '#profile input { width: 100%; box-sizing: border-box; }',
    '#status { margin: 4px 0; min-height: 18px; }',
    '#status strong { color: #ff0; font-weight: normal; }',
    '#status .banner { display: flex; gap: 8px; align-items: center; border: 1px solid #333; border-radius: 3px; padding: 6px 10px; background: #0a0a0a; }',
    '#status .approx { color: #e0a030; }',
    '.spin { flex: none; width: 12px; height: 12px; border-radius: 50%; border: 2px solid #ff0; border-right-color: transparent; animation: spin 0.9s linear infinite; }',
    '@keyframes spin { to { transform: rotate(360deg); } }',
    '@keyframes pulse { 50% { opacity: 0.4; } }',
    '.skel { height: 22px; background: #1a1a1a; border-radius: 3px; animation: pulse 1.2s ease-in-out infinite; }',
    '#status .err { color: #ff1744; }',
    '#layout { display: grid; grid-template-columns: minmax(0, 1fr); gap: 12px; align-items: start; }',
    '#layout.has-detail { grid-template-columns: minmax(0, 1fr) minmax(340px, 440px); }',
    '#layout > section { min-width: 0; }',
    '#results { container-type: inline-size; overflow: hidden; margin: 0; padding: 0; }',
    '#results table.grid { border-width: 0; } #results .wrap { margin: 0; }',
    '#layout .wrap, #detail .wrap { overflow-x: auto; max-width: 100%; }',
    '#results.stale { opacity: 0.6; }',
    'table.grid { border-collapse: collapse; font-size: 12px; }',
    'table.grid td, table.grid th { border: 1px solid #333; padding: 2px 8px; text-align: right; white-space: nowrap; font-variant-numeric: tabular-nums; vertical-align: middle; }',
    'table.grid th { color: #888; font-weight: normal; user-select: none; }',
    'table.grid th:hover { color: #eee; }',
    'table.grid .left { text-align: left; }',
    'table.grid td.left { white-space: normal; }',
    '#guide tr.line { cursor: pointer; }',
    'table.grid tbody tr:hover, table.grid tr:hover td { background: #1a1a1a; }',
    '#guide tr.picked td { background: #1f1f00; color: #ff0; }',
    '#guide tr.locked td { color: #777; }',
    '#guide .m { display: inline-block; min-width: 170px; max-width: 360px; white-space: normal; overflow-wrap: anywhere; }',
    '#guide .m b { font-weight: normal; }',
    '#guide .m .site { display: block; font-size: 11px; }',
    '.skill { white-space: nowrap; } .xps { display: inline-flex; flex-wrap: wrap; gap: 2px 14px; justify-content: flex-end; }',
    '#detail .xps { justify-content: flex-start; }',
    '#detail dl.kv dd .xps { justify-content: flex-end; }',
    '#pager { display: flex; gap: 8px; align-items: center; flex-wrap: wrap; padding: 6px 10px; border-top: 1px solid #333; }',
    '#pager .info { color: #888; } #pager .sp { flex: 1 1 0; }',
    '.chip { display: inline-block; border: 1px solid #444; border-radius: 3px; padding: 0 6px; font-size: 11px; color: #ccc; white-space: nowrap; line-height: 16px; }',
    '.chip.pos { color: #04A800; border-color: #04A800; } .chip.warn { color: #e0a030; border-color: #e0a030; }',
    '.chip.neg { color: #ff1744; border-color: #ff1744; } .chip.info { color: #8ab4ff; border-color: #8ab4ff; }',
    '#detail { border: 1px solid #333; border-radius: 3px; background: #0a0a0a; padding: 8px 12px; position: sticky; top: 8px; margin: 0; max-height: calc(100vh - 16px); overflow: auto; }',
    '#detail[hidden] { display: none; }',
    '#detail h2 { font-size: 14px; margin: 0 0 4px; color: #ff0; display: flex; align-items: center; gap: 6px; flex-wrap: wrap; }',
    '#detail h3 { font-size: 13px; margin: 12px 0 4px; color: #ff0; font-weight: normal; }',
    '#detail h3 .muted { font-size: 12px; }',
    '#detail .dhead { display: flex; gap: 8px; justify-content: space-between; align-items: flex-start; margin-bottom: 8px; }',
    '#detail .chips { display: flex; flex-wrap: wrap; gap: 4px; }',
    '#detail code, #unrated code { font-family: monospace; font-size: 12px; }',
    '#detail ul { margin: 4px 0; padding-left: 18px; } #detail li { margin: 3px 0; overflow-wrap: anywhere; }',
    '#detail .m { overflow-wrap: anywhere; }',
    '#detail dl.kv { display: grid; grid-template-columns: auto 1fr; gap: 3px 16px; margin: 0; }',
    '#detail dl.kv dt { color: #888; } #detail dl.kv dd { margin: 0; text-align: right; font-variant-numeric: tabular-nums; overflow-wrap: anywhere; }',
    '#detail table.sub { margin: 2px 0; } #detail table.sub td.left:first-child { min-width: 120px; }',
    '#unrated { padding: 0; } #unrated summary { cursor: pointer; color: #ff0; padding: 8px 12px; }',
    '#unrated .inner { border-top: 1px solid #333; padding: 4px 12px 8px; }',
    '#unrated ul { margin: 4px 0; padding-left: 18px; } #unrated li { margin: 3px 0; overflow-wrap: anywhere; }',
    // Columns give way by the width of the results box (a detail panel narrows it): 2 under 520 px, 3 under 760 px.
    '@container (max-width: 760px) {',
    '  #guide.training td:nth-child(n+6):nth-child(-n+8), #guide.training th:nth-child(n+6):nth-child(-n+8) { display: none; }',
    '}',
    '@container (max-width: 520px) {',
    '  #guide.training td:nth-child(3), #guide.training th:nth-child(3), #guide.training td:nth-child(5), #guide.training th:nth-child(5), #guide.training td:nth-child(9), #guide.training th:nth-child(9) { display: none; }',
    '}',
    // Money guide: tabs, grouped list, 3-block detail.
    '#tabs { display: flex; gap: 6px; align-items: center; flex-wrap: wrap; padding: 8px 10px; border-bottom: 1px solid #333; }',
    '#tabs .tab { background: #1b1b1b; color: #ccc; border: 1px solid #444; border-radius: 3px; padding: 4px 12px; cursor: pointer; font: inherit; }',
    '#tabs .tab:hover { background: #262626; } #tabs .tab.on { color: #ff0; border-color: #ff0; }',
    '#tabs .tabnote { flex: 1 1 200px; font-size: 12px; }',
    '#guide.money { width: 100%; }',
    '#guide.money th, #guide.money td { white-space: normal; text-align: left; padding: 6px 8px; font-size: 13px; vertical-align: top; }',
    '#guide.money th { color: #aaa; } #guide.money td.coins, #guide.money th:nth-child(3), #guide.money td.xp, #guide.money th:nth-child(4) { text-align: right; }',
    '#guide.money td.coins, #guide.money td.xp { white-space: nowrap; }',
    '#guide.money td.needs { max-width: 280px; } #guide.money td.needs .chip { margin: 0 4px 3px 0; white-space: normal; }',
    '#guide.money td.act b { font-weight: normal; color: #eee; } #guide.money .tag { font-size: 11px; margin-left: 4px; }',
    '#guide.money .caret { display: inline-block; width: 14px; color: #888; }',
    '#guide.money tr.variant td { background: #0f0f0f; } #guide.money tr.variant td.act { padding-left: 28px; }',
    '#guide.money .vlabel { color: #ccc; } #guide.money .approx, #detail .approx, .inlinedetail .approx { color: #e0a030; cursor: help; }',
    '#guide.money tr.group:hover td { background: #1a1a1a; } #guide.money tr.group[aria-expanded="true"] td { border-bottom-color: #555; }',
    '#guide.money tr.detailrow > td { padding: 0; background: #0a0a0a; } .inlinedetail { padding: 8px 12px; border-left: 3px solid #ff0; }',
    '#app table.items { width: 100%; border-collapse: collapse; margin: 2px 0; }',
    '#app table.items th, #app table.items td { border: 0; border-bottom: 1px solid #222; padding: 4px 6px; text-align: right; white-space: normal; font-size: 12px; font-variant-numeric: tabular-nums; vertical-align: top; }',
    '#app table.items th { color: #888; font-weight: normal; border-bottom-color: #333; } #app table.items .left { text-align: left; }',
    '#app table.items td.it .nm { overflow-wrap: anywhere; } #app table.items td.it .note { display: block; color: #888; font-size: 11px; }',
    '#app table.items td.t { white-space: nowrap; }',
    '.total { display: flex; justify-content: space-between; gap: 12px; flex-wrap: wrap; border-top: 1px solid #555; margin-top: 8px; padding-top: 6px; font-size: 13px; }',
    '.total .eq { text-align: right; font-variant-numeric: tabular-nums; }',
    '.warnline { color: #e0a030; margin: 4px 0; } .small { font-size: 12px; margin: 4px 0; } .foot { margin-top: 10px; }',
    '.xpline { margin: 8px 0 0; } .xpline .xps { display: inline-flex; margin-left: 6px; justify-content: flex-start; }',
    'details.minor, details.steps { margin: 6px 0; } details.minor summary, details.steps summary { cursor: pointer; color: #ccc; padding: 2px 0; }',
    'details.steps ol { margin: 4px 0; padding-left: 22px; } details.steps li { margin: 3px 0; overflow-wrap: anywhere; }',
    '.reqs { list-style: none; padding-left: 0 !important; } .reqs li { margin: 3px 0; }',
    '@media (max-width: 1100px) {',
    '  #layout.has-detail { grid-template-columns: minmax(0, 1fr); }',
    '  #layout.has-detail #detail { order: -1; position: static; max-height: none; overflow: visible; }',
    '}',
    '@media (max-width: 600px) {',
    '  #filters label.field { flex: 1 1 140px; }',
    '  #filters .spacer { display: none; }',
    '  #filters label.field.search { flex-basis: 100%; }',
    '  #filters button.toggle { flex: 1 1 140px; }',
    '  #filters select, #filters input { width: 100%; box-sizing: border-box; }',
    '  .note.long { display: none; }',
    '  #guide .m { min-width: 120px; }',
    '  #guide.money { display: block; } #guide.money thead { display: none; } #guide.money tbody { display: block; }',
    '  #guide.money tr.line { display: flex; flex-wrap: wrap; align-items: center; gap: 2px 12px; padding: 8px 10px; border-bottom: 1px solid #333; }',
    '  #guide.money tr.line td { display: block; border: 0; padding: 0; }',
    '  #guide.money td.act { flex: 1 1 100%; } #guide.money td.needs { flex: 1 1 100%; max-width: none; }',
    '  #guide.money td.coins::before, #guide.money td.xp::before { content: attr(data-label) " "; color: #888; font-size: 11px; }',
    '  #guide.money td.stat { margin-left: auto; } #guide.money td.stat:empty { display: none; }',
    '  #guide.money tr.variant td.act { padding-left: 14px; }',
    '  #guide.money tr.detailrow { display: block; padding: 0; } #guide.money tr.detailrow > td { display: block; }',
    '  #app table.items { display: block; } #app table.items thead { display: none; } #app table.items tbody { display: block; }',
    '  #app table.items tr { display: flex; flex-wrap: wrap; align-items: baseline; gap: 0 6px; padding: 5px 0; border-bottom: 1px solid #222; }',
    '  #app table.items td { display: block; border: 0; padding: 0; font-size: 13px; }',
    '  #app table.items td.it { flex: 1 1 100%; text-align: left; }',
    '  #app table.items td.q::after { content: " ×"; color: #888; } #app table.items td.p::after { content: " ="; color: #888; }',
    '  #app table.items td.t { margin-left: auto; }',
    '  .total { flex-direction: column; } .total .eq { text-align: left; }',
    '}',
    '@media (pointer: coarse) { button.toggle { min-height: 34px; padding: 4px 12px; } }',
  ].join('\n');

  function optionsHtml(values, selected, allLabel) {
    return '<option value="">' + allLabel + '</option>' + values.map(function (entry) {
      var value = typeof entry === 'string' ? entry : entry[0];
      var label = typeof entry === 'string' ? entry : entry[1];
      return '<option value="' + value + '"' + (value === selected ? ' selected' : '') + '>' + label + '</option>';
    }).join('');
  }

  function field(label, control) {
    return '<label class="field' + (label === 'Search' ? ' search' : '') + '"><span>' + label + '</span>' + control + '</label>';
  }

  function start(kind) {
    var guide = GUIDES[kind];
    var app = document.getElementById('app');
    var sorter = typeof TableSort !== 'undefined' ? TableSort : null;
    var style = document.createElement('style');
    style.textContent = CSS;
    document.head.appendChild(style);
    document.title = guide.title + ' — LifeScape bots';

    var initial = stateFromQuery(window.location.search, guide.hasFamily);
    var money = kind === 'money';
    var state = { tab: new URLSearchParams(window.location.search).get('tab') === 'stock' ? 'stock' : 'hour', open: {}, groups: [], f: initial.f, line: initial.line, page: initial.page, profileOpen: PROFILE_KEYS.some(function (key) { return present(initial.f[key]); }),
      payload: null, rows: [], pending: false, error: null, loading: true };
    var f = state.f;

    app.innerHTML =
      '<section class="card" id="intro"><p class="note">' + escapeHtml(guide.intro) + '</p>' +
      '<p class="note long">' + escapeHtml(guide.note || 'Figures are per game hour (6,000 ticks) at current market prices. Click a line for its detail.') + '</p></section>' +
      '<div class="card" id="filters">' +
      field('Search', '<input id="q" type="search" placeholder="Search a method, item, site…" autocomplete="off" value="' + escapeHtml(f.q) + '">') +
      field('Skill', '<span class="pick"><span id="skill-ic">' + (f.skill ? skillIcon(f.skill) : '') + '</span><select id="skill">' + optionsHtml(SKILLS, f.skill, 'All skills') + '</select></span>') +
      (guide.hasFamily ? field('Family', '<select id="family">' + optionsHtml(FAMILIES, f.family, 'All families') + '</select>') : '') +
      field('Feasibility', '<select id="feas" title="Needs a bot profile (Bot profile button)"><option value="">All lines</option>' +
        '<option value="reach"' + (f.feas === 'reach' ? ' selected' : '') + '>Feasible, or after prerequisites</option>' +
        '<option value="now"' + (f.feas === 'now' ? ' selected' : '') + '>Feasible now</option></select>') +
      '<span class="spacer"></span>' +
      '<button class="toggle" type="button" id="profile-toggle" aria-pressed="' + state.profileOpen + '" aria-expanded="' + state.profileOpen + '" aria-controls="profile">Bot profile<span class="badge" id="badge"></span></button>' +
      '<button class="toggle" type="button" id="reset">Reset</button>' +
      '</div>' +
      '<div class="card" id="profile"' + (state.profileOpen ? '' : ' hidden') + '>' +
      '<p>Describe a bot so the guide judges each line for it (feasible now, after prerequisites, or not) and lists the feasible lines first.</p>' +
      '<div class="grid2">' +
      field('Level of every skill', '<input id="level" type="number" min="1" max="99" placeholder="empty: each method at its own gate" value="' + escapeHtml(f.level) + '">') +
      field('Levels per skill', '<input id="levels" placeholder="smithing:40, magic:55" autocomplete="off" spellcheck="false" value="' + escapeHtml(f.levels) + '">') +
      field('Quests done', '<input id="quests" placeholder="doric, runemysteries" autocomplete="off" spellcheck="false" value="' + escapeHtml(f.quests) + '">') +
      field('Items held', '<input id="held" placeholder="naturerune:100, iron_platebody:28" autocomplete="off" spellcheck="false" value="' + escapeHtml(f.held) + '">') +
      field('Free coins', '<input id="coins" type="number" min="0" placeholder="empty: capital not judged" value="' + escapeHtml(f.coins) + '">') +
      '</div></div>' +
      '<div id="status"></div>' +
      '<div id="layout"><section class="card" id="results">' + (money ? '<div id="tabs" role="tablist"></div>' : '') + '<div class="wrap"><table class="grid ' + kind + '" id="guide"></table></div><div id="pager"></div></section>' +
      '<aside id="detail" aria-label="Line detail" hidden></aside></div>' +
      '<details class="card" id="unrated" hidden></details>';

    function el(id) { return document.getElementById(id); }
    var currentSorted = [];
    var aborter = null;
    var retryTimer = null;

    function judged() { return !!(state.payload && state.payload.judged); }
    function columns() { return guide.columns(judged()); }

    function shownRows() {
      var all = visibleRows(state.rows, { search: f.q, feasibility: judged() ? f.feas : '', feasibleFirst: judged() });
      return money ? all.filter(function (row) { return isStockLot(row) === (state.tab === 'stock'); }) : all;
    }

    function syncUrl() {
      var query = stateToQuery(f, state.line, state.page) + (money && state.tab === 'stock' ? '&tab=stock' : '');
      query = query.replace(/^&/, '');
      try { history.replaceState(null, '', window.location.pathname + (query ? '?' + query : '')); } catch (error) { /* file:// or sandboxed */ }
    }

    function renderStatus(shown) {
      var box = el('status');
      if (state.pending) {
        box.innerHTML = '<div class="banner"><span class="spin" aria-hidden="true"></span><span>The daemon is building the guide for the first time (about a minute after it starts). Trying again every 5 seconds.</span></div>';
      } else if (state.error && !state.payload) {
        box.innerHTML = '<div class="err">' + escapeHtml(state.error) + '</div>';
      } else if (!state.payload) {
        box.innerHTML = '';
      } else {
        var payload = state.payload;
        box.innerHTML = '<div><strong>' + grouped(shown) + (money ? ' activit' + (shown === 1 ? 'y' : 'ies') : ' line' + (shown === 1 ? '' : 's')) + '</strong>' + (money ? '' : ' <span class="muted">of ' + grouped(state.rows.length) + '</span>') +
          (state.loading ? ' <span class="muted">updating…</span>' : '') + (state.error ? ' <span class="err">' + escapeHtml(state.error) + '</span>' : '') + '</div>' +
          '<div class="muted">' + escapeHtml(money ? 'Guide updated ' + (Math.round((payload.age_ms || 0) / 1000) < 5 ? 'just now' : durationText(Math.round((payload.age_ms || 0) / 1000)) + ' ago') : freshnessText(payload)) + '</div>' +
          (payload.approximate || []).map(function (note) { return '<div class="approx">Approximation: ' + escapeHtml(note) + '</div>'; }).join('');
      }
    }

    function renderPager(info) {
      el('pager').hidden = info.pages <= 1;
      el('pager').innerHTML = info.pages <= 1 ? '' :
        '<span class="info">' + grouped(info.from) + '–' + grouped(info.to) + ' of ' + grouped(info.total) + '</span><span class="sp"></span>' +
        '<button class="toggle" type="button" data-page="' + (info.page - 1) + '"' + (info.page <= 0 ? ' disabled' : '') + '>Previous</button>' +
        '<span class="info">' + (info.page + 1) + ' / ' + info.pages + '</span>' +
        '<button class="toggle" type="button" data-page="' + (info.page + 1) + '"' + (info.page >= info.pages - 1 ? ' disabled' : '') + '>Next</button>';
    }

    function renderUnrated() {
      var box = el('unrated');
      var gaps = (state.payload && state.payload.unrated) || [];
      box.hidden = !gaps.length;
      if (!gaps.length || box.getAttribute('data-n') === String(gaps.length)) return;
      box.setAttribute('data-n', String(gaps.length));
      box.innerHTML = '<summary>Methods without an estimate (' + gaps.length + ')</summary><div class="inner"><p class="muted">Neither a measure nor a computable starting value: the reason is given for each.</p><ul>' +
        gaps.map(function (gap) { return '<li><b>' + escapeHtml(gap.method) + '</b> <span class="muted">' + escapeHtml(gap.reason) + '</span></li>'; }).join('') + '</ul></div>';
    }

    function narrow() { return window.matchMedia('(max-width: 1100px)').matches; }

    function renderDetail() {
      if (money) {
        var picked = state.line ? state.rows.filter(function (candidate) { return candidate._key === state.line; })[0] : null;
        var side = !!picked && !narrow();
        el('layout').classList.toggle('has-detail', side);
        el('detail').hidden = !side;
        el('detail').innerHTML = side ? detailHtml(picked, kind) : '';
        return;
      }
      var row = state.line ? state.rows.filter(function (candidate) { return candidate._key === state.line; })[0] : null;
      el('layout').classList.toggle('has-detail', !!row);
      el('detail').hidden = !row;
      el('detail').innerHTML = row ? detailHtml(row, kind) : '';
      Array.prototype.forEach.call(document.querySelectorAll('#guide tr.line'), function (line) {
        line.classList.toggle('picked', !!row && line.getAttribute('data-key') === row._key);
      });
    }

    function renderTabs() {
      var counts = { hour: 0, stock: 0 };
      var rows = visibleRows(state.rows, { search: f.q, feasibility: judged() ? f.feas : '', feasibleFirst: false });
      rows.forEach(function (row) { counts[isStockLot(row) ? 'stock' : 'hour']++; });
      el('tabs').innerHTML = [['hour', 'Per hour'], ['stock', 'Use your stock']].map(function (tab) {
        return '<button type="button" role="tab" class="tab' + (state.tab === tab[0] ? ' on' : '') + '" aria-selected="' + (state.tab === tab[0]) + '" data-tab="' + tab[0] + '">' + tab[1] +
          ' <span class="muted">' + grouped(counts[tab[0]]) + '</span></button>';
      }).join('') + (state.tab === 'stock' ? '<span class="tabnote muted">Recipes for items the bots already hold, not ranked per hour.</span>' : '');
    }

    function renderMoneyTable() {
      var rows = shownRows();
      var groups = groupRows(rows);
      state.groups = groups;
      var info = paginate(groups, state.page, PAGE_SIZE);
      state.page = info.page;
      var inline = narrow();
      var html = moneyHeader() + '<tbody>';
      var detailRow = function (row) {
        return state.line === row._key && inline ? '<tr class="detailrow"><td colspan="5"><div class="inlinedetail">' + detailHtml(row, kind) + '</div></td></tr>' : '';
      };
      info.rows.forEach(function (group) {
        var open = group.rows.length > 1 && (!!state.open[group.key] || group.rows.some(function (row) { return row._key === state.line; }));
        html += groupLineHtml(group, open, state.line);
        if (group.rows.length === 1) html += detailRow(group.head);
        else if (open) group.rows.forEach(function (row) { html += variantLineHtml(row, group, state.line) + detailRow(row); });
      });
      if (!info.rows.length) {
        var skeleton = [0, 1, 2, 3, 4, 5].map(function () { return '<tr><td class="left" colspan="5"><div class="skel"></div></td></tr>'; }).join('');
        html += state.payload ? '<tr><td class="left muted" colspan="5">' + (state.rows.length ? 'Nothing matches the filters here.' : 'No activity') + '</td></tr>' : (state.pending ? '' : skeleton);
      }
      el('guide').innerHTML = html + '</tbody>';
      renderTabs();
      renderPager(info);
      renderStatus(groups.length);
      el('results').classList.toggle('stale', state.loading && !!state.payload);
      el('feas').disabled = !judged();
      var count = PROFILE_KEYS.filter(function (key) { return present(f[key]); }).length;
      el('badge').textContent = count ? String(count) : '';
    }

    function renderTable() {
      if (money) return renderMoneyTable();
      var rows = shownRows();
      var cols = columns();
      var sorted = sorter ? sorter.sortedRows('guide', cols, rows) : rows;
      currentSorted = sorted;
      var info = paginate(sorted, state.page, PAGE_SIZE);
      state.page = info.page;
      var profiled = judged();
      var attrs = function (row) { return { 'data-key': row._key, tabindex: '0', class: rowClass(row, profiled) + (row._key === state.line ? ' picked' : '') }; };
      if (sorter) sorter.render('guide', cols, info.rows, { rowAttrs: attrs, onSort: function () { state.page = 0; syncUrl(); renderTable(); } });
      if (!info.rows.length) {
        var skeleton = [0, 1, 2, 3, 4, 5].map(function () { return '<tr><td class="left" colspan="' + cols.length + '"><div class="skel"></div></td></tr>'; }).join('');
        el('guide').innerHTML = '<tr>' + cols.map(function (col) { return '<th class="' + (col.kind === 'num' ? '' : 'left') + '">' + escapeHtml(col.label) + '</th>'; }).join('') + '</tr>' +
          (state.payload ? '<tr><td class="left muted" colspan="' + cols.length + '">' + (state.rows.length ? 'No line matches the filters' : 'No line') + '</td></tr>' : (state.pending ? '' : skeleton));
      } else {
        cols.forEach(function (col) {
          var header = el('guide').querySelector('th[data-key="' + col.key + '"]');
          if (header && col.title) header.title = col.title;
        });
      }
      renderPager(info);
      renderStatus(rows.length);
      el('results').classList.toggle('stale', state.loading && !!state.payload);
      el('feas').disabled = !judged();
      var count = PROFILE_KEYS.filter(function (key) { return present(f[key]); }).length;
      el('badge').textContent = count ? String(count) : '';
    }

    function renderAll() {
      renderTable();
      renderUnrated();
      renderDetail();
    }

    // Page of the selected line in the current order (jump to it).
    function revealLine() {
      if (!state.line) return;
      if (money) {
        var line = state.rows.filter(function (row) { return row._key === state.line; })[0];
        if (line) state.tab = isStockLot(line) ? 'stock' : 'hour';
        var groups = groupRows(shownRows());
        var at = groups.map(function (group) { return group.rows.some(function (row) { return row._key === state.line; }); }).indexOf(true);
        if (at >= 0) state.page = Math.floor(at / PAGE_SIZE);
        return;
      }
      var index = currentSorted.map(function (row) { return row._key; }).indexOf(state.line);
      if (index >= 0) state.page = Math.floor(index / PAGE_SIZE);
    }

    function load() {
      clearTimeout(retryTimer);
      if (aborter) aborter.abort();
      var controller = new AbortController();
      aborter = controller;
      state.loading = true;
      renderTable();
      var query = queryOf(f);
      fetch('/api/guides/' + kind + (query ? '?' + query : ''), { signal: controller.signal, cache: 'no-store' })
        .then(function (response) { return response.json(); })
        .then(function (body) {
          if (controller.signal.aborted) return;
          aborter = null;
          state.loading = false;
          if (!body.ok) {
            var delay = retryDelay(body);
            state.pending = !!delay;
            state.error = delay ? null : (body.error || 'The daemon refused the request');
            renderTable();
            if (delay) retryTimer = setTimeout(load, delay);
            return;
          }
          state.pending = false;
          state.error = null;
          state.payload = body;
          state.rows = (body.rows || []).map(decorate);
          if (state.line && !state.rows.some(function (row) { return row._key === state.line; })) state.line = null;
          renderTable();
          revealLine();
          renderAll();
          syncUrl();
        })
        .catch(function (error) {
          if (error && error.name === 'AbortError') return;
          aborter = null;
          state.loading = false;
          state.error = 'daemon unreachable';
          renderTable();
        });
    }

    function select(key) {
      state.line = state.line === key ? null : key;
      syncUrl();
      if (money) {
        renderTable();
        renderDetail();
        if (state.line && narrow()) {
          var open = document.querySelector('#guide tr.picked');
          if (open && open.scrollIntoView) open.scrollIntoView({ block: 'nearest' });
        } else if (state.line) el('detail').scrollTop = 0;
        return;
      }
      renderDetail();
      if (state.line) {
        var detail = el('detail');
        if (window.matchMedia('(max-width: 1100px)').matches) detail.scrollIntoView({ block: 'start' });
        else detail.scrollTop = 0;
      }
    }

    // Selects and profile fields ask the API again on change (typing is not a request).
    QUERY_KEYS.forEach(function (key) {
      var node = el(key);
      if (!node) return;
      node.onchange = function () {
        f[key] = node.value.trim();
        if (key === 'skill') el('skill-ic').innerHTML = f.skill ? skillIcon(f.skill) : '';
        state.page = 0; syncUrl(); load();
      };
    });
    el('feas').onchange = function () { f.feas = el('feas').value; state.page = 0; syncUrl(); renderTable(); };
    el('q').oninput = function () { f.q = el('q').value; state.page = 0; syncUrl(); renderTable(); };
    el('profile-toggle').onclick = function () {
      state.profileOpen = !state.profileOpen;
      el('profile').hidden = !state.profileOpen;
      el('profile-toggle').setAttribute('aria-pressed', String(state.profileOpen));
      el('profile-toggle').setAttribute('aria-expanded', String(state.profileOpen));
    };
    el('reset').onclick = function () {
      Object.keys(f).forEach(function (key) { f[key] = ''; });
      state.line = null;
      state.page = 0;
      Array.prototype.forEach.call(app.querySelectorAll('input, select'), function (node) { node.value = ''; });
      el('skill-ic').innerHTML = '';
      syncUrl();
      load();
    };
    function activate(line) {
      var group = line.getAttribute('data-group');
      if (group !== null) {
        var expanded = line.getAttribute('aria-expanded') === 'true';
        state.open[group] = !expanded;
        if (expanded && state.line) {
          var inside = state.groups.filter(function (entry) { return entry.key === group; })[0];
          if (inside && inside.rows.some(function (row) { return row._key === state.line; })) { state.line = null; syncUrl(); }
        }
        renderTable();
        renderDetail();
      } else select(line.getAttribute('data-key'));
    }
    if (money) {
      el('tabs').onclick = function (event) {
        var button = event.target.closest ? event.target.closest('[data-tab]') : null;
        if (!button) return;
        state.tab = button.getAttribute('data-tab');
        state.page = 0;
        state.line = null;
        syncUrl();
        renderTable();
        renderDetail();
      };
      var wide = window.matchMedia('(max-width: 1100px)');
      var relayout = function () { if (state.payload) { renderTable(); renderDetail(); } };
      if (wide.addEventListener) wide.addEventListener('change', relayout);
    }
    el('guide').onclick = function (event) {
      if (event.target.closest && event.target.closest('[data-act="close"]')) { select(state.line); return; }
      var line = event.target.closest ? event.target.closest('tr.line') : null;
      if (line) activate(line);
    };
    el('guide').onkeydown = function (event) {
      var line = event.target.closest ? event.target.closest('tr.line') : null;
      if (line && event.target === line && (event.key === 'Enter' || event.key === ' ')) { event.preventDefault(); activate(line); }
    };
    el('detail').onclick = function (event) {
      if (event.target.closest && event.target.closest('[data-act="close"]')) select(state.line);
    };
    el('pager').onclick = function (event) {
      var button = event.target.closest ? event.target.closest('[data-page]') : null;
      if (!button || button.disabled) return;
      state.page = parseInt(button.getAttribute('data-page'), 10);
      syncUrl();
      renderTable();
      renderDetail();
      el('results').scrollIntoView({ block: 'start' });
    };

    load();
    setInterval(function () { if (!document.hidden && state.payload) load(); }, REFRESH_MS);
  }

  return {
    start: start, hasProfile: hasProfile, rowClass: rowClass, confidenceText: confidenceText, confidenceHtml: confidenceHtml,
    queryOf: queryOf, visibleRows: visibleRows, conditionsText: conditionsText, conditionText: conditionText, conditionHtml: conditionHtml, xpHtml: xpHtml, iconizeLevels: iconizeLevels, durationText: durationText, ticksLabel: ticksLabel,
    feasibilityText: feasibilityText, xpText: xpText, number: number, routeText: routeText, routeHtml: routeHtml, freshnessText: freshnessText,
    retryDelay: retryDelay, paginate: paginate, stateFromQuery: stateFromQuery, stateToQuery: stateToQuery, decorate: decorate,
    grouped: grouped, spanText: spanText, coinsHtml: coinsHtml, amountHtml: amountHtml, columns: function (name, judgedNow) { return GUIDES[name].columns(judgedNow); },
    detailHtml: detailHtml, activityName: activityName, groupRows: groupRows, isStockLot: isStockLot, moneyBreakdown: moneyBreakdown,
  };
})();

if (typeof module !== 'undefined' && module.exports) {
  module.exports = GuidesView;
} else if (typeof document !== 'undefined' && document.body && document.body.getAttribute('data-guide')) {
  GuidesView.start(document.body.getAttribute('data-guide'));
}
