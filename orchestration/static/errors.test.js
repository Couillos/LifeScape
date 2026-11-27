// Offline checks for errors.js pure helpers: query/hash round trip,
// percent and trend text, links, task label, chart series, ages.
var ErrorsPage = require('./errors.js');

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

var state = ErrorsPage.parseQuery('#hours=6&source=nav&zone=Varrock%20Square&bogus=1');
check('hash window', state.hours, 6);
check('hash filter decoded', state.zone, 'Varrock Square');
check('hash unknown key ignored', state.bogus, undefined);
check('hash bad window falls back', ErrorsPage.parseQuery('#hours=5').hours, 24);
check('leading ? accepted', ErrorsPage.parseQuery('?hours=72&source=deal').source, 'deal');
check('old hash alias', ErrorsPage.parseHash('#hours=6').hours, 6);
check('empty hash', ErrorsPage.parseQuery('').source, '');
check('query keeps only set filters', ErrorsPage.queryString(state), 'hours=6&source=nav&zone=Varrock%20Square');
check('query extras', ErrorsPage.queryString({ hours: 24 }, { limit: 300 }), 'hours=24&limit=300');
check('summary skips the signature', ErrorsPage.queryString({ hours: 24, source: 'nav', signature: 'x' }, null, ['signature']), 'hours=24&source=nav');
check('round trip', ErrorsPage.parseQuery('#' + ErrorsPage.queryString(state)), state);
check('signature survives the hash', ErrorsPage.parseQuery('#' + ErrorsPage.queryString({ hours: 24, signature: 'no route (#,#,#) & more' })).signature, 'no route (#,#,#) & more');

check('pct', ErrorsPage.pct(0.2534), '25.3%');
check('pct null', ErrorsPage.pct(null), '-');
check('trend up', ErrorsPage.trendText(12.5), '+12.5%');
check('trend down', ErrorsPage.trendText(-3), '-3%');
check('trend none', ErrorsPage.trendText(null), 'n/a');

check('pos', ErrorsPage.posText([3200, 3420, 0]), '3200, 3420');
check('pos level', ErrorsPage.posText([3200, 3420, 1]), '3200, 3420 · level 1');
check('pos missing', ErrorsPage.posText(null), '-');
check('spectate link', ErrorsPage.spectateHref('fiona_park'), '/#fiona_park');
check('life link', ErrorsPage.lifeHref('a b'), '/life#a%20b');
check('dossier link', ErrorsPage.dossierHref('t01-5.json'), '/api/errors/dossier/t01-5.json');
check('escape', ErrorsPage.esc('<a href="x">&</a>'), '&lt;a href=&quot;x&quot;&gt;&amp;&lt;/a&gt;');

check('task full', ErrorsPage.taskText({ script: 'fishing', node_id: 'n4', method: 'gather:fishing/shrimp' }), 'fishing n4 · gather:fishing/shrimp');
check('task same method', ErrorsPage.taskText({ script: 'market', node_id: '', method: 'market' }), 'market');
check('task empty', ErrorsPage.taskText({}), '');

var hourly = [{ t: 3600, total: 3, nav: 2, task: 1 }, { t: 7200, total: 0, nav: 0, task: 0 }];
var cm = ErrorsPage.chartModel(hourly);
check('chart slots', cm.slots, [3600, 7200]);
check('chart one line per source', cm.series.map(function (s) { return s.name; }), ['task', 'nav', 'deal', 'brain']);
check('chart values, zero kept', cm.series[1].values, [2, 0]);
check('chart missing source is zero', cm.series[2].values, [0, 0]);
check('chart max', cm.max, 2);
check('chart totals', cm.totals, [3, 0]);
check('chart empty', ErrorsPage.chartModel(null).slots, []);
check('ticks', ErrorsPage.axisTicks(7, 4), [0, 2, 4, 6, 8]);
check('ticks of nothing', ErrorsPage.axisTicks(0, 4), [0, 1]);
check('ticks stay whole numbers', ErrorsPage.axisTicks(3, 5), [0, 1, 2, 3]);
check('slot at left', ErrorsPage.slotAt(0, 50, 100, 10), 0);
check('slot at middle', ErrorsPage.slotAt(100, 50, 100, 10), 5);
check('slot clamped right', ErrorsPage.slotAt(900, 50, 100, 10), 9);
check('slot none', ErrorsPage.slotAt(10, 50, 100, 0), -1);

check('rank bars', ErrorsPage.rankRows([{ key: 'a', count: 10 }, { key: 'b', count: 1 }], 12), [{ key: 'a', count: 10, width: 100 }, { key: 'b', count: 1, width: 10 }]);
check('rank limit', ErrorsPage.rankRows([{ key: 'a', count: 1 }, { key: 'b', count: 1 }], 1).length, 1);
check('rank empty', ErrorsPage.rankRows(null), []);
check('split kind', ErrorsPage.splitKind('nav/NoRoute'), { source: 'nav', kind: 'NoRoute' });
check('split kind with slash', ErrorsPage.splitKind('task/a/b'), { source: 'task', kind: 'a/b' });
check('dossier fields', ErrorsPage.dossierFields({ account: 'x', from: { x: 1, z: 2, level: 0 }, dest: { x: 3, z: 4, level: 1 }, error: { kind: 'StepRefused', observed: 'no' } }),
  [['Account', 'x'], ['Type', 'StepRefused'], ['From', '1, 2'], ['To', '3, 4 · level 1'], ['Observed', 'no']]);
check('dossier fields none', ErrorsPage.dossierFields(null), []);
check('active filters', ErrorsPage.activeFilters({ source: 'nav', zone: '', signature: 's' }), [['source', 'nav']]);

check('ago now', ErrorsPage.ago(1000, 1030), 'just now');
check('ago min', ErrorsPage.ago(1000, 1000 + 12 * 60), '12 min ago');
check('ago hours', ErrorsPage.ago(0, 3 * 3600 + 5), '3 h ago');
check('ago days', ErrorsPage.ago(0, 2 * 86400), '2 d ago');

check('kind label StepRefused', ErrorsPage.kindLabel('StepRefused'), 'Step refused');
check('kind label NoRoute', ErrorsPage.kindLabel('NoRoute'), 'No route');
check('kind label graph_stuck', ErrorsPage.kindLabel('graph_stuck'), 'Graph stuck');
check('kind label no_progress', ErrorsPage.kindLabel('no_progress'), 'No progress');
check('kind label unknown as is', ErrorsPage.kindLabel('WeirdKind'), 'WeirdKind');
check('kind label empty', ErrorsPage.kindLabel(undefined), '');
check('kind label no prototype leak', ErrorsPage.kindLabel('constructor'), 'constructor');

check('kind labels live', ['Io','Sdk','RideDidNotMove','RideWrongDestination','mismatch','no_show','short','timeout','Timeout','daemon_restart'].map(ErrorsPage.kindLabel),
  ['Connection','SDK (old)','Ride did not move','Ride landed elsewhere','Items did not match','No-show','Short quantity','Deal timed out','Timed out','Daemon restart']);

if (failures) {
  console.log(failures + ' FAILURE(S)');
  process.exit(1);
}
console.log('errors.js: all checks pass');
