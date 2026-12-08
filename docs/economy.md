# Économie (lot L5 : market + simulateur)

But : prix issus de l'offre et de la demande entre bots, rendements mesurés
en continu, visibles au dashboard et dans une base interrogeable.

## Market

Double enchère continue, un carnet par objet échangeable F2P : priorité prix
puis ancienneté, exécutions partielles au prix de l'ordre au carnet, modifier
= annuler + replacer (perte d'ancienneté). Carnet jamais croisé (sauf
un compte contre lui-même, et la paire d'un deal échoué pendant son
refroidissement de 3000 ticks) : tout ordre qui (ré)entre — placement,
amend, relist après échec, réinsertion au boot — est TAKER et paie le
prix de l'ordre déjà au repos ; `market_uncross` guérit le reste (boot,
puis chaque tour de convocation). Code pur dans
`rs/crates/market/` : `book` (carnet + appariement), `guards` (prix ≥ 1 +
couverture), `deals` (machine à états), `price` (prix courant = médiane des 5
derniers fills bornée par les prix d'impact du carnet, bougies OHLCV), `trends` (signaux publics), `zip` (cotation),
`concession` (courbe vague 2), `maker` (teneurs de marché vague 3 :
tranches, capital cible, cotation selon le stock), `discovery` (ancrages
publics d'un objet jamais échangé, M7), `sim`, `sim_discovery`,
`sim_lifecycle` et `sim_maker` (simulateurs à graines fixes).

Billets = objet (2026-11-19, décision utilisateur : « les items et les
banknote de ces items sont les mêmes items et doivent être mesurés,
évalués, échangés de la même manière, c'est le même objet même si l'id
diffère ») : `lifescape_gamedata::base_obj_id` / `base_obj_name` /
`obj_forms` replient `cert_<nom>` sur `<nom>` partout où l'on compte,
valorise ou échange. Stocks de la flotte (`holdings` : totaux, liste,
variation 24 h, courbes qui additionnent aussi les anciennes lignes
billet), classement (`hiscores::valuation`, prix sous l'id de base),
stocks du cerveau (`brain_plan::stacks_of` : surplus, gardés, verrous,
équipement, outils, nourriture, souhaits, ventes et leur réserve),
registre de couverture du daemon (`market_audit::ledger_holdings`),
opérations `quote`/`book`/`history`/`trades`/`seller_quote`,
`check-method`. Jamais pour UTILISER (même jour : « les banknotes ne
peuvent pas être utilisés pour les craft ») : un billet transporte un
grand nombre d'unités pour échanger ou vendre ; une recette, un sort ou
un repas ne prend que l'objet non noté (les scripts comptent le sac tel
quel ; un dépôt en banque dénote). Restent sous l'id billet : 7
exécutions antérieures au 2026-11-16 (avant `rebase_note_orders`).

Tick réel (plan marché Q0, 2026-11-16) : le serveur tourne à 60 ms
(`../lostcity/engine/data/config/world.json`, `tickRate` 60 ; la variable
`NODE_TICK_RATE=600` du processus ne sert qu'à migrer un ancien `.env`).
Toute durée de marché s'exprime en ticks : 2000 ticks = 120 s, l'attente
de fill de 6000 ticks = 6 min, un horizon de 36 000 ticks = 36 min
(×10 le jour où le serveur passera à 600 ms).

Lignée et motif (plan marché M0-M2, schéma 6, `decisions.md`
2026-11-16) : un amend (annulation + nouvelle ligne : la priorité est
perdue) reste la MÊME intention. La ligne de remplacement porte
`replaces` (la ligne qu'elle remplace), `root_id` et `root_clock` (t0) de
sa lignée, le `motive` de l'ordre ; la ligne remplacée reste `cancelled`
avec `cancel_reason = 'amended'`. Une vraie annulation est une ligne
terminale annulée (jamais remplacée), sa raison dite (`gear_plan`,
`audit`, `need_met`, `need_gone`, `credibility`). L'âge d'une offre (poids
de la demande, `market_demand`), son rang à l'audit de couverture et sa
durée de vie se lisent sur la lignée. Motifs et horizons
(`market_lineage`) : `need` 6 000 ticks (nœud bloquant, offre D-B),
`gear`/`tool`/`surplus`/`market_make` 36 000, `stock`/`loot` 72 000 ; vide =
non dit (ordres de worker). `QuoteBounds` porte lignée, t0, motif,
horizon et ouverture (la courbe de concession de la vague 2 les lira).
Un besoin garde UNE offre par (compte, objet) : `place_obtain_bid` et
les souhaits reprennent l'offre au repos (sa marche continue) au lieu de
l'annuler ; l'échéance de 6000 ticks termine la jambe marché du nœud,
pas l'offre. L'attente ne court pas pendant que le démon est arrêté
(2026-11-23) : `run/downtime.json` garde le dernier instant vivant (réécrit
au plus 1 fois/min par la boucle de supervision), le démarrage du démon et
les 64 derniers intervalles d'arrêt ; au démarrage `[dernier vivant,
démarrage)` s'y ajoute, et l'attente = temps écoulé depuis l'entrée
`awaiting_fill` moins l'arrêt qui chevauche (`orch-core::downtime`,
`awake_secs`) ; sans fichier (premier démarrage), le dernier vivant est le
plus récent `ended` de toutes les vies (`brain_downtime::newest_life_stamp`).
Même pause pour les minuteries qui PÉNALISENT : mise de côté d'un jalon
qui attend un achat (`brain_wait_answer`) et offre rendue après un blocage
(`upkeep::blocked_bid_give`) ; cooldowns, bans, relance filler, étranglement
d'ambition et révision de graphe bloqué ne font que libérer : inchangés.
`orchestrator economy [heures]` imprime les critères du
plan (§ Section marché ci-dessous).

Marche de 10 %, passée à 5 % le 2026-11-22 (`WALK_PCT` 5, `MIN_WALK_PCT` 1, `maker::NO_DEMAND_STEP` 0,05 ; les chiffres « 10 % » de ce paragraphe valent désormais 5 %) (2026-11-19, décision utilisateur : « la règle des 10 %
vaut pour tout le monde en bid et ask, sinon les prix ne sont pas
réels ») : constat live, bûches d'if sans échange pendant 7 h, carl_miller
mis en vente à 68 (2 × son coût de 34), descendu à 34, retiré à
l'horizon, remis à 68, huit fois de suite ; tim_wolfe 5 h à 96, son coût.
Désormais chaque fenêtre (`concession::step`, `WALK_PCT`) : un ask
invendu baisse de 10 % (arrondi au-dessus, au moins une pièce) jusqu'à
la VALEUR PROPRE du vendeur (2026-11-22, miroir de B1 : ce que l'unité
coûte à CE bot à refaire par son travail, `brain_reserve` = ticks
mesurés × valeur de son temps + intrants ; sous-produit, butin ou
ramassage sans travail dédié : 1 pièce ; jamais boutique/alchimie ni
plancher de marché), où il attend (plus de retrait à l'horizon ; la
décroissance du plancher par horizon invendu est supprimée ; la limite
est gardée avec l'ordre, schéma 11, colonne `ask_limit`, reportée par
chaque amend et chaque adoption ; une offre déjà sous sa valeur remonte
à sa valeur à sa prochaine fenêtre) ; un bid non servi monte de
10 % (au moins une pièce) jusqu'à son plafond (ce que l'acheteur peut
payer). Toutes les offres d'achat montent (2026-11-20, décision
utilisateur : « il faut les faire monter les offres d'achat pour inciter
les gens à vendre » ; constat : 351 offres des teneurs à 1 pièce,
figées depuis un jour, et 48 offres sans motif figées 18 à 67 h, leur
marche perdue au redémarrage) : l'offre d'un teneur non servie depuis
sa passe précédente monte de 10 % (`maker::quote`, plus de descente
vers 1 sans demande ; servie, nouvelle cotation ; la quantité suit les
plafonds de capital) ; le plafond d'une offre est gardé dans le carnet
(schéma 10, colonne `ceiling`, transmis par chaque amend) et, 600 s
après le démarrage du démon, toute offre que personne ne fait marcher
est reprise par la marche (`market_reprice::adopt_bids`) avec son
plafond ; chaque amend écrit le plafond vivant de la marche (une lignée
d'avant le schéma 10 en gagne un). Sans plafond gardé, une offre d'un
motif vivant (besoin, équipement, stock, outil) attend la passe de son
propriétaire (`keep_bid`, son vrai plafond) ; une offre orpheline (sans
motif) monte jusqu'à ce que l'acheteur peut payer, l'ordre entier
borné à `UNSAID_SHARE_PCT` = 10 % de ses pièces (libres plus les
siennes) (constat 2026-11-20 : la rune de la nature d'eva_dale montée à
1 853 pièces, 122 298 engagées, plus une pièce libre). Restent : recul ZIP de 5 % après un fill propre, tirage à
mi-chemin vers un prix public, prise du meilleur prix opposé quand
pressé ou quand la marche suivante l'atteint. La courbe ci-dessous ne
fixe plus que le plafond de l'acheteur (sa limite) ; ouverture, β et
horizon ne pilotent plus le prix. Simulateurs (graines fixes) : plus
d'échanges (1,4 à 2,2 × les paires compatibles), acheteurs servis plus
tôt, prix final 17 à 27 % sous l'équilibre des limites tirées (les
vendeurs vendent sous leur coût) ; un excès de butin descend sous toutes
les valeurs de garde.

Lot 3 marché (2026-11-21, plan progression B1 à B5, `decisions.md`) :
constat live, 9 700 ordres créés et 9 000 annulés par heure pour 689
échanges, 21 % des échanges à 1 pièce sur 24 h, 66 offres « gear » sur
l'amulette de pouvoir de 1 740 à 2,6 M. Aucun plancher ni plafond de
marché : seule la valeur PROPRE de l'acheteur borne sa montée.
- B1 [remplacé le 2026-11-25 : le plafond d'équipement est la seule part du budget, voir `decisions.md`] (`planner::gear_plan::own_value`, `GearWant::own_ceiling`,
  `brain_gear`) : plafond d'un équipement = `min(part de portefeuille du
  plan, taux × hausse × horizon)`, `taux` = valeur du temps du bot
  (`brain_d17::coin_rate`, pièces par tick), `hausse` = gain de score de
  style de la pièce / (score porté + gain), en millièmes
  (`uplift`, flottant), `horizon` = `GEAR_VALUE_HORIZON_TICKS` = 360 000
  ticks (moitié de la fenêtre de 12 h du taux). Exemple : 0,3 pièce/tick,
  3 % → 3 240 pièces, pas 2,6 M. Intrants : la réserve dérivée
  (`derived_demand::obtain_ceiling`) borne déjà le plafond. Le plafond
  persisté (colonne `ceiling`) est réécrit à chaque passe du propriétaire
  (`Store::set_order_ceiling`, `market_reprice::amend_resting`) : une
  offre existante redescend à la nouvelle limite et un redémarrage
  l'adopte avec elle. Une offre de compte hors ligne garde son plafond
  persisté jusqu'à sa prochaine passe.
- B3 (`lifescape_market::auction::next_mode`, `trade_gap_ticks`,
  `equivalent_gap_ticks`, `market_auction::auction_round`) : la même
  grandeur dans les deux modes, le temps moyen entre deux échanges. En
  continu : écart moyen entre les 8 derniers échanges (au moins le temps
  depuis le dernier). En enchère l'objet n'échange qu'à chaque enchère,
  ses exécutions ne peuvent pas le ramener : écart équivalent = période
  (6 000 ticks) / nombre moyen de PAIRES servies par enchère (une paire =
  un deal = une exécution, l'unité que compte l'écart continu), sur les
  `AUCTION_HISTORY` = 4 dernières enchères, au moins 2 enchères (avant,
  les exécutions décident). Au-dessus de `ENTER_GAP_TICKS` = 2 000 ticks
  (fenêtre de marche la plus lente) : enchère ; à `EXIT_GAP_TICKS` = 1 000
  (soit 6 paires par enchère) ou moins : continu ; entre les deux le mode
  reste. Moins de deux échanges : enchère. Premier ordre d'un objet pas
  encore mesuré (aussi après un redémarrage) : son mode est fixé avant
  qu'il puisse s'apparier (`market_auction::ensure_mode`, appelé par
  `place`) : un objet échangé moins de deux fois est en enchère dès sa
  pose.
- B2 (`auction::clear_pairs`, `Book::set_batch` / `run_auction`,
  `MarketService::auction_books`) : toutes les `AUCTION_PERIOD_TICKS` =
  6 000 ticks (trois fenêtres lentes ; l'ancienne attente de fill), chaque
  objet en enchère s'échange à UN prix : celui qui fait échanger le plus
  d'unités, calculé sur les paires réellement permises (jamais un compte
  contre lui-même, jamais une paire en refroidissement : un teneur qui a
  achat et vente au carnet ne fausse plus l'équilibre) ; l'appariement
  suit les mêmes paires (glouton par priorité puis chemins augmentants :
  volume maximal des paires permises). Départage : milieu, arrondi bas, de
  l'intervalle des prix d'ordre qui atteignent ce maximum ; si le milieu
  échange moins, le prix d'ordre optimal le plus proche (le plus bas à
  égalité). Chaque paire devient un deal (même rendez-vous). Entre deux
  enchères le carnet de l'objet ne croise rien et ses ordres ne marchent
  pas ; juste après une enchère, les ordres restés au carnet marchent
  UNE fois (la marche de 10 %). Ordre pressé (motif `need`, ou `urgent` :
  vente de fin de charge, banque pleine) posé sur un objet en enchère :
  enchère immédiate sur cet objet (`pressed_auction`), même prix unique
  pour tous les ordres présents, jamais l'attente de la période ; ses
  paires comptent dans la période en cours.
- B4 (`market_auction::anchor_of`) : la marche s'ancre
  sur le prix moyen pondéré par le volume des échanges réglés des
  `ANCHOR_WINDOW_TICKS` = 36 000 derniers ticks (au plus 50, les échanges
  du compte exclus DANS la requête, la limite ne compte que les autres :
  table des deals, `Store::settled_fills_since`, index `idx_deals_item_clock` créé à
  l'ouverture sans changer la version du schéma), à la place du dernier
  prix échangé ; le tirage à mi-chemin vers cette ancre reste. Un échange
  isolé à 1 pièce parmi dix à 50 : ancre 46.
- B5 (`concession::step_pct`) : pas = écart relatif à l'ancre arrondi au
  pour cent supérieur, borné [`MIN_WALK_PCT` 1 ; `WALK_PCT` 10] (au moins
  une pièce) ; sans ancre 10 %.
Simulation sur la base du 2026-11-21 : 157 objets avec ordres au carnet,
151 en enchère groupée, 6 en continu (13 jamais ou une seule fois
échangés) ; 1 543 des 1 572 ordres au repos sont dans une enchère.

Pénurie du marché, jamais une interdiction (2026-11-19) : un achat
resté sans vendeur ou refusé par le marché n'interdit aucune compétence
(`planner::market_shortfall`, `brain_succession::close_goal_history` ;
122 interdictions du matin venaient d'achats non servis).

Jamais plus promis que détenu (2026-11-19, décision utilisateur, point
1) : constat hana_91 (teneur), 144 022 pièces et 148 893 engagées dans
29 offres d'achat, la marche de 10 % les montait sans contrôle (`amend`
ne vérifiait pas la couverture) et chaque passe retentait des offres
refusées (129 refus « buyer holds 0 coins »). Désormais une hausse
d'offre d'achat ne dépasse jamais les pièces libres : `op_amend` la
refuse si elle n'est pas couverte, la marche s'arrête au prix que les
pièces libres permettent (`market_audit::affordable_raise`), et un
teneur ne pose ni ne monte une offre non couverte (`market_maker::
move_covered`, sans ligne de refus) ; côté vente, il n'annonce que son
stock libre (`market_maker::sell_leg_within`, lots entiers, rien si
rien n'est libre ; live rae_stone : 370 seaux annoncés pour 131 libres,
refusés à chaque passe). Biens promis (point 2) : les
objets vendus pas encore livrés (deals ouverts côté vendeur,
`brain_locks::promised_names`) entrent dans le `--keep` du concierge de
banque : jamais remis en vente ni jetés (ida_reed, 84 big bones vendus
à thorn_vera remis en vente pendant l'attente de la remise).

Courbe de concession (vague 2, M3/M4, `lifescape_market::concession`,
`market_reprice`, remplace le pas de 5 % par fenêtre) : un ordre posé
avec un `ceiling` (acheteur) ou un `floor` (vendeur) concède dans le temps
vers sa limite PROPRE, `p(t) = ouverture + (limite − ouverture) ×
(t/H)^(1/β)`, t compté depuis le t0 de la lignée (relancé par un fill
propre), H l'horizon du motif, β = `concession_beta(price_patience,
urgence)` = 2^(1 − 2 × patience) × (×2 `need`/banque pleine, ×0,5
`stock`/`loot`, ×1 sinon), borné [0,25 ; 4] ; `price_patience` est lu
dans la vie du bot (`account_patience`, plus le 0,5 du store). Fenêtre
= H/12 bornée [500 ; 2000] ticks, phase propre à chaque ordre (hash
compte/objet : jamais une marche en bloc après un redémarrage).
Chaque fenêtre (`concession::step`) : fill propre → recul ZIP de 5 %
(≥ 1 pièce : le vendeur remonte, l'acheteur redescend) et courbe
relancée de là ; un prix courant échangé (hors fill propre) du côté où
l'ordre concède le tire de moitié vers lui ; sans fill, le prix ne va
que vers la limite (jamais hors [ouverture, limite]) ; amend seulement
au-delà de 1 % (≥ 1 pièce) ou pour poser la limite. M4 : un ordre pressé
(`need`, ou `urgent` : banque pleine) prend le meilleur prix opposé
dans sa limite, tout ordre prend celui que sa courbe atteindrait à la
fenêtre suivante. Q4 (RETIRÉ le 2026-11-19 par la marche de 10 %) : un vendeur à son plancher après H sans fill est
retiré (`cancel_reason = 'horizon'`) et son stock reste en banque un
horizon (`withdrawn_recently`, sauf banque pleine) ; un acheteur reste
à son plafond tant que son besoin existe. Simulateur
`sim_lifecycle` (graines fixes, tableau contre l'ancien pas dans
`decisions.md` 2026-11-16 vague 2).
Acheteur : ouvre à l'ask s'il le couvre, sinon à son propre dernier
prix d'achat de l'objet, sinon au prix courant (`remembered_bid`),
plafond = ce que son portefeuille paie (plus de plafond « juste »).
Vendeur (ouverture ; la marche de 10 % descend ensuite sous le plancher
jusqu'à 1) : plancher = sa réserve, son PROPRE coût (§ Réserve vendeur),
ouverture à la référence échangée (ou au meilleur bid plus riche), à
`max(meilleur bid, 2 × réserve)` pour un objet jamais échangé, jamais
sous la réserve (`seller_open`). Une vente monte sans plafond propre
(seule la demande l'arrête). AUCUN PLANCHER DE PRIX (décision
utilisateur 2026-11-18, « retire les floor de prix ») : le plancher d'un
vendeur est son seul coût propre, jamais ce qu'une boutique paie, le net
d'une alchimie ni un prix de surstock ; un butin (`found_open`)
REJOINT le meilleur ask d'un autre vendeur sur un objet jamais échangé
au lieu de le sous-coter d'une pièce (fin de la cascade à 1) ; sur un
objet échangé il s'ouvre au prix courant, jamais relevé par l'ask plus
cher d'un autre (2026-11-18) ; seul un vendeur pressé (banque
pleine) frappe un bid ≥ son plancher ou sous-cote d'un pas relatif de
1 % (≥ 1 pièce). Surstock (2026-11-18) : un stock libre au-delà des bids
+ 2 jours de volume (au moins un inventaire, `market_fit::overstocked`)
n'est pas détourné vers la boutique (Q3), sans plancher particulier.
Plancher appris (plan prix §1, 2026-11-18 ; lu sous l'objet de base du
carnet pour un lot noté depuis le 2026-11-19 : `cert_yew_logs` ne lisait
jamais ses retraits) : chaque horizon terminé sans
vente (retrait `horizon` au carnet, 24 h glissantes, moins les ventes
réglées) baisse le plancher de 10 %, jusqu'à 1 pièce, sous le coût de
fabrication s'il le faut (`discovery::learned_floor`, `Store::
seller_learning`) ; un lot retiré est remis en vente aussitôt à ce
plancher plus bas (l'ancienne attente Q4 est retirée). Ouverture (§2) :
jamais sur le plancher, au moins plancher × (1 + marge de profil), une
pièce au-dessus au minimum (`discovery::open_over_floor`) ; un bid hors
besoin bloquant s'ouvre sous son plafond (`bid_under_ceiling`). Le
repricing saute un ordre sorti du carnet (deal en livraison). Cotation
par lot (plan prix lot D, 2026-11-18, RETIRÉE le même jour : tout est
coté à l'unité, `LOT_QUOTATION = false`) : un objet qui s'échange en vrac
(empilable, ou ingrédient d'une recette ; jamais un équipement, un outil
transporté ni les pièces) et vaut ≤ 5 pièces se cote pour 100 unités,
≤ 20 pour 10 ; décidé une fois au premier démarrage sur le prix observé
(`items.lot`, `Store::set_item_lot` remet l'historique à l'échelle,
annule les ordres ouverts qui ne sont pas des lots entiers). Carnet,
deals, exécutions et chandelles en pièces par lot ; quantités en lots
entiers ; pièces d'un deal = quantité × prix / lot (`market_units::
deal_coins`, envoyé aux scripts). Le cerveau, les guides et les scripts
gardent des prix par unité : `market_units` convertit à la frontière du
service (`reference` par unité, `reference_lot` interne). Les méthodes
`alch:<objet>` du guide argent remontent d'elles-mêmes. Production
(point 2) : un lot argent sur stock (`--use`) ne fait jamais plus
d'actions que ce que le marché de son produit absorbe
(`market_fit::absorbable_actions` : bids + 2 jours de volume, moins ce
qui est en vente et ce que le bot détient) ; sans place, pas de ligne. Filtre de ramassage (`brain_loot`) : un combattant
laisse au sol les drops de son spot dont la pile vaut moins de 20 ticks
de son propre taux (`--skip-loot`, valeur publique = prix courant
échangé ou prix boutique, le plus riche ; jamais les pièces ni les os).
Voir § Prix par l'offre
et la demande et § Réserve vendeur. Vente aux PNJ (Q3, vague 2,
`decisions.md`) : un surplus qu'une boutique F2P paie PLUS que le marché
(meilleur bid, prix courant échangé ; rien pour un objet jamais échangé
sans bid) n'est pas listé ; quand le gain dépasse 1500 ticks au taux du
bot, le nœud janitor (`SpaceCleanup`, `market cleanup --sale-shop
--sale-site --shopsell ITEM:QTY:MIN`) va à la boutique qui paie le plus
(gardien le plus proche) et vend tant que la valeur serveur minorée
(`shop_sale::unit_value_floor`, delta 30) reste ≥ MIN = ce que paie le
marché + 1. Par paquets depuis le 2026-11-19 (décision utilisateur : « on
doit pas vendre clic par clic, mais en utilisant les options ») : avant
chaque clic, le stock live de la boutique donne le nombre d'unités qui
paient encore MIN (`kit::shop::units_paying`, la valeur de l'unité i se
lit au stock + i comme dans `shop.rs2` `sell_item`) et le bot clique le
plus gros bouton qui tient dedans (`sell_batch_for` : vendre 10, 5 puis
1 ; une boutique n'a pas de « vendre X » en rev 274) ; 28 bûches d'if =
6 clics au lieu de 28. Les pièces créées sont `shop_sold` dans le
registre de pièces ; `orchestrator economy` imprime « npc shop sales ».
Stock probable de la boutique (lot 8, 2026-11-19) : la boutique ne se
juge plus à son stock de base. Chaque voyage envoyé (`brain_npc_sale::
take`) est retenu en mémoire du démon (compte, boutique, heure, objets et
unités prévues, 6 h) ; les lignes `shop_sold` des rapports suivants du
compte (store, horloge unix) donnent ce que la flotte a vraiment vendu
là, et quand ; seul le rapport du nœud janitor du voyage (`node_id`)
compte comme son retour (le rapport de la tâche précédente, ingéré la
même seconde, non). Tant que ce rapport manque (2 h au plus), ses
unités prévues comptent comme vendues au départ du voyage (décrues
depuis, une session tuée ne bloque pas la boutique) : un deuxième bot
planifié pendant le trajet (~1000 ticks au Bandit Camp) ne lit jamais le
stock de base. Lecture : une seule requête (`Store::shop_sales_since`,
index `idx_task_reports_clock` créé à l'ouverture, version de schéma
inchangée) depuis le plus ancien voyage retenu, en cache 45 s, faite
seulement si un objet du passage a une boutique acheteuse
(`cpu_profile` « sales.npc_shop_rows »). La valeur décroît du
`shop_delta` de chaque gardien (`shop_haggle.json` : Horvik 20,
Noterazzo 30 ; 30 si inconnu), plus 30 pour tous.
Règle serveur du réassort (`../lostcity/engine/src/engine/World.ts`
l. 1189-1207, `INV_STOCKRATE` l. 122) : à chaque tick multiple du taux,
un objet listé au-dessus de son stock de base perd une unité (taux de
son entrée, `shops.json` `rate`), un objet non listé d'un magasin
général en perd une toutes les 100 ticks. `shop_sale::likely_held` =
stock de base + ventes de la flotte, chacune décrue depuis son arrivée
(unités entières, arrondi prudent) ; `likely_unit_value` = valeur
minorée de l'unité suivante à ce stock. Le choix « la boutique paie plus
que le marché » (`brain_sales`) et le plan du voyage (`plan_shop_sale`,
`shops_at_likely_stock`) lisent cette valeur : jamais un voyage dont la
première unité paie déjà sous le minimum (live : 743 lots du jour
arrêtés d'emblée par « the next unit pays under », taxfree à 13 cottes
de mithril tenues paie 1092 < 1212). Après un redémarrage du démon la
mémoire des voyages est vide : retour au stock de base jusqu'aux
voyages suivants.
Depuis le 2026-11-15 tout
objet F2P qu'un marchand stocke peut lui être acheté (§ Achats aux
marchands de `planner.md`, `decisions.md`). Les marchands tirés (~10 %,
méthode de revente) sont SUPPRIMÉS en vague 3 : des teneurs de marché
dédiés cotent tout l'univers (§ Teneurs de marché ci-dessous).

Couverture vérifiée à l'ordre (objet possédé, pièces disponibles, registre
en mémoire ; les holdings live des connectés se brancheront sur le même
contrôle). Aucune bande de prix (décision utilisateur 2026-11-15 : l'offre et la
demande seules font les prix) : `guards::check_price` refuse seulement un
prix < 1 ; plus de plafond 5× ni de plancher 0,2× autour de la référence,
ni au placement, ni à l'amend, ni dans la marche (`market_reprice`) ou
l'ouverture vendeur. Deals livrés physiquement place
de Varrock (anneau autour de la fontaine, voir § Place ci-dessous) :
`matched → convened(case d'échange, échéance) → both_arrived →
trading → settled | failed{no_show|mismatch|death|timeout|nav_down}`.
Échéance = 2× trajet ETA max + marge (ticks) ; départs échelonnés par
ETA nav (cache par zone de départ, un plan par zone) pour une arrivée
simultanée ; regroupement 300 ticks (une convocation par bot, paires
regroupées en un seul échange) ; une convocation = case + heure de
départ seulement (jamais la position de l'autre). Les ticks sont des
époques par login : la convocation porte des décalages
(`deliver +<départ> +<échéance>`, `market_convene::deliver_args`), que le
worker ancre sur sa propre horloge à la réception
(`market_handover::anchor_deliver_args`) ; un `+N` non ancré est refusé
(`Usage`). Le balayage des expirés suit l'horloge murale du daemon
(mesure live du tick, sans interrupteur dev/prod). Le registre règle à
l'appariement ; un `failed` ultérieur rembourse le transfert, replace
la partie présente **avec sa priorité** (seq d'origine conservée) et ne
touche la fiabilité qu'en cas de faute (absent, refuseur ; mort,
timeout, nav_down : neutre). Sans nav : aucune convocation,
appariements conservés, expirations en `nav_down` sans pénalité.

Tout deal se termine (2026-11-13) : `settled` seulement sur le message
serveur « Accepted trade. » (fenêtre fermée sans lui = refus/départ du
partenaire, `ExchangeOutcome::Declined`) ; un worker qui meurt après
`trading` rapporte quand même (acceptation vue → settled, sinon
`timeout`) et le balayage expire aussi `trading` ; un compte reste
convoqué tant qu'un deal de sa convocation est en vol ; chaque côté
interroge le daemon toutes les 100 ticks (un partenaire `short` libère
l'autre aussitôt). Partie absente d'un deal `matched` (aucune session) :
le daemon l'ouvre (`open_job`, admission et cadence respectées, une à la
fois, `market_absent.rs`) ; compte staff/privé, ouverture refusée ou
absence > 3000 ticks → `no_show`, ordres de l'absent annulés, côté
honnête replacé avec sa priorité.

### Stock futur (plan marché M6, Q5, 2026-11-17)

Chaque bot (non Iron, hors teneur qui cote) pose à l'avance des bids
PATIENTS (motif `stock`, horizon 72 000 ticks, β 0,5) pour les intrants
et consommables de sa tranche en cours et de la suivante
(`planner::stock_target`, `orchestrator::brain_stock`, passe de 600 s
après l'alchimie, `decisions.md` 2026-11-17). Cible d'un objet = Σ
consommation /6000 (flux sortants input, ammo, rune, bait, supply, food
du rendement publié de la méthode au niveau et à l'outil du bot ;
nourriture convertie en PV puis en la nourriture qu'il s'offre) × durée
de la tranche (XP de la tranche ÷ XP dérivée /6000), × part d'affinité
`(affinité − 0,25) / 0,75` (sous 0,25 : rien, le bot farme). Bid quand
le détenu libre + en vol tombe sous la moitié de la cible, pour le
reste de la cible ; gardé au repos sinon (marche continue) ; retiré à
la cible (`need_met`) ou quand l'objet quitte le plan (`need_gone`).
Plafond unitaire : prix courant échangé, sinon meilleur ask, jamais
au-dessus du marchand F2P le moins cher (aucun plancher public) ;
budget 50 % du portefeuille libre, la tranche en cours d'abord. Un
objet déjà enchéri par un autre motif reste à ce bid ; les objets du
stock ne sont jamais listés ; les bids `stock` de l'alchimie
(`brain_alch::claimed`) ne sont jamais retirés par cette passe.
Exemples : pêcheur mouche 20-25 → plumes (≈ une par prise de la
tranche) ; firemaker → bûches ; mage → runes du sort ; combattant →
nourriture adaptée à ses PV, s'il en mange.

### Montées en mode marché : bids `need` au volume de la tranche (2026-11-17)

Levier utilisateur « entraînement marché plus fréquent » (`decisions.md`
2026-11-17) : une montée dont le tirage R7 prend une ligne MARCHÉ du
guide d'entraînement (`brain_train`, `TrainPick::buys_inputs`) marque son
nœud (`Node::buys_inputs`, écrit dans la vie, remis à zéro à chaque
résolution). Quand elle bloque sur ses intrants (barres, bûches, poisson
cru, runes, os, peaux, essence…), l'obtention déposée (`replan`,
`replan::buys_by_market`) n'a que la jambe `market:buy`, dimensionnée sur
la tranche (`need_count_with` : intrants de son niveau live à la fin de
la tranche) : un ask couvert est pris, sinon un bid `need` au repos au
volume de la tranche, borné par ce que le portefeuille paie
(`resolve_obtain::buy_quantity`), le reste au blocage suivant ; sans
pièces, `have_coins` d'abord. Jamais de production en parallèle ni de
fonte/coupe de l'intrant. Les outils (marteau, tinderbox) gardent leurs
jambes. Une ligne autonome garde toutes ses jambes (production d'abord).
Ironman : jamais (aucune ligne marché).

### Découverte du prix d'un objet jamais échangé (plan marché M7, 2026-11-17)

Un objet sans aucun fill s'ouvre sur des ancrages PUBLICS seulement
(`lifescape_market::discovery`, lus par `orchestrator::market_discovery`,
`decisions.md` 2026-11-17) : offre d'une boutique F2P ouverte à tous
(Q3, `calc_shop_value`) ; net d'une alchimie (le vendeur : son propre
sort, haute ou basse, runes au prix courant ; acheteur et teneur : la
basse alchimie) ; coût de production publié par les guides
(`planner::guide_cost` : ligne cotée recette, chaîne ou 100 % market la
moins chère, coût/6000 ÷ produit/6000, mis en cache par jeu publié) ;
prix de vente d'une boutique F2P ouverte à tous. Ce sont des repères
d'OUVERTURE, jamais des planchers (2026-11-18). Règles : plancher
vendeur = son coût propre ; ouverture vendeur = coût publié × (1 + marge
du profil), à défaut 2 × plancher (butin : sa valeur de haute alchimie),
jamais au-dessus du prix boutique ni sous le plancher, un bid plus riche
est pris ; ouverture acheteur = valeur d'usage × (1 − marge) (prix
attendu du gear, réserve dérivée, sinon coût publié, sinon prix
boutique), jamais au-dessus du coût publié ni du prix boutique ni du
plafond, 1 pièce sans valeur connue ; aucune offre d'achat n'est
refusée pour « manque de crédibilité » ; un ask couvert reste pris. Marge =
`0,05 + 0,15 × price_patience` (`Profile::margin`). Sans ancrage :
règles existantes, aucun prix inventé, ligne de guide « non cotée »
inchangée. Premier fill fait : prix courant, concession et ZIP
reprennent la main. Simulateur `sim_discovery` (chiffres dans
`decisions.md`).

### Section marché d'`orchestrator economy` (critères du plan marché §6)

Sur la fenêtre `[maintenant − heures, maintenant)`, staff exclu
(`Store::market_criteria`) : part des objets actifs cotés des deux côtés
(base 12,7 % → ≥ 35 %) ; écart médian meilleur ask / meilleur bid sur
ceux-là (×1,72 → ≤ ×1,25) ; lignées d'achat terminées : vraies
annulations / réglées (6 217 / 6 929 → ≤ 0,2) ; annulations du plan
d'équipement (`gear_plan`, ~5 300/24 h → ≤ 200) ; lignées d'achat
annulées puis rouvertes plus bas par le même compte (46 % → ≤ 5 %) ; vie
médiane d'une lignée d'achat non servie, de t0 à son annulation (~1 080 s
→ ≥ son horizon) ; volume réglé (unités, pièces) ; objets échangés à 1
pièce dont la consommation mesurée (`task_flows` input/ammo/rune/bait/
supply/food, lignes v1 `consumed`) est > 0 (≥ 6 → 0) ; asks à 1 pièce
(objets, ordres, unités) ; objets en asks seuls jamais échangés (65 →
≤ 20) ; amends de la fenêtre (par minute : CPU de la marche).

### Section « équilibre » d'`orchestrator economy` (plan-equilibre, étape 0)

Tableau horaire de docs/plan-equilibre.txt (lot 0), staff et exclusions
hors champ, chaque chiffre à côté de sa base du 2026-11-19 et de sa cible
(docs/plan-equilibre-dev.txt §M). Requêtes : `store/src/balance.rs` ;
calcul et impression : `orchestrator/src/economy_balance.rs`.

- Jours de stock invendu (`Store::unsold_stock`) : unités au repos dans
  les annonces de vente maintenant (ouvertes ou appariées, reste > 0, non
  dormantes) / unités échangées par jour sur la fenêtre (`executions`).
  Total flotte = toutes les unités en annonce / tout le volume de la
  fenêtre par jour (`Store::window_traded_units` : toutes les exécutions,
  objets épuisés sans annonce restante compris) ; les 15 objets échangés
  au stock le plus long ; à part, les objets en annonce jamais échangés
  dans la fenêtre (nombre, unités, les 5 plus gros). Les quantités sont
  des unités : la cotation par lot est coupée
  (`market_units::LOT_QUOTATION = false`). Pas de cible §M : à suivre.
- Temps de la flotte par compétence (`Store::work_by_method`) :
  `task_reports.work_ticks` de la fenêtre par méthode du planificateur ;
  un rapport compte tout son travail à l'heure où il est enregistré (fin
  du run) : un long run commencé avant la fenêtre y tombe en entier, un
  run en cours n'y est pas encore. La compétence vient de
  `planner::activity::band_skill` (style de combat d'abord, sinon la voie
  du jeu de la méthode, lots 100 % marché par leur recette), jamais d'une
  liste à la main ; le travail qu'aucune compétence ne règle (teneurs,
  boutique, ramassage…) est noté `(none) <famille>`. La part « magie »
  compte aussi le combat magique (`fight:magic/…`) et les malédictions
  (`curse:…`) ; la récolte d'essence (`essence:`) compte en minage.
  Lignes cibles : artisanat + magie + cuisine + runes (3,2 % → > 10 %) et
  ifs (méthodes dont la voie produit des bûches d'if, 21 % → < 10 %).
- Part du remplissage : travail des nœuds `fill-*`
  (`brain_filler::is_filler_node`), 20 % → < 10 %.
- Lots 100 % marché : réalisé / prévu des lots fermés (totaux R5 de
  `trade_report::closed_totals`), lots ouverts dans la fenêtre puis tous
  les lots enregistrés, 16 % → ≥ 70 % ; à côté, le nombre de lots encore
  ouverts (achat, fabrication ou vente) dont le réalisé reste à venir.

## Place de Varrock (échange physique)

Centre : fontaine (3213, 3429, niveau 0), bassin x 3211-3215 / z 3427-3431.
Anneau calculé au démarrage du market service via l'op `tiles_flags`
(cases marchables autour du bassin, hors bustes (3210,3429), (3213,3426),
(3213,3432), (3216,3429) et étals (3220,3425), (3220,3431)) ; banques
`lifescape_gamedata::banks` (Varrock ouest x 3186 / z 3436-3446, Varrock
est z 3419 / x 3252-3256). Chaque deal reçoit une paire de cases
adjacentes libre, répartie autour de la fontaine ; 2e anneau si plein,
puis file d'attente. Rendez-vous : attente jusqu'à l'échéance, le plus
petit id de compte envoie la demande. Échange SDK `trade_exchange` :
billets (`bank_main:com_93` = notes, `com_94` = items) pour les gros
lots, redépôt après l'échange, les DEUX écrans vérifiés avant accept.

Référence (PRD3, remplacée le 2026-11-14 par le prix courant, § Prix
courant) = VWAP 24 h ; sinon dernier print ; sinon milieu du
carnet ; sinon **1 pièce** (jamais le prix magasin). Ce repli public
reste honnête (« pas de donnée ») mais aucun vendeur n'en part : un
objet non échangé (référence non `traded`) ouvre à `2 × réserve`. Bougies OHLCV en horloge (1 h / 7 jours,
1 jour / 6 mois et plus), recalculables depuis `executions` (source de
vérité), tick serveur stocké avec chaque exécution. Tendances calculées
uniquement sur données publiques (profondeur du carnet + exécutions :
pénurie, momentum, score lissé borné) ; aucun état d'un autre bot n'y
entre jamais.

Service daemon `orchestrator/src/market_service.rs` (+ `market_seed.rs` :
catalogue F2P + historique de démonstration) : socket `run/market.sock`
(JSON-lines, une requête une réponse), API `quote/book/history/trades/
list/place/amend/cancel/my_orders/my_deals/deal_arrived/deal_report/fund/
tick/stats` ; persistance via `lifescape-store` (ouvert par le daemon
seul). Page `/market` (2026-11-13) : liste `list?active=1` = biens avec
au moins un ordre ouvert OU au moins une exécution passée (pas de
plafond ; carnet vide jamais échangé caché) ; `recent` porte le `name`
de chaque deal, le flux et le titre ne dépendent plus de la liste. Les
ETA de convocation passent par le service de navigation (un plan par
zone de départ, `market_eta`).

Fin de remise (2026-11-19, décisions utilisateur : « relancer son
activité depuis la place Varrock », puis « une livraison doit mettre en
pause la tâche en cours, pas l'arrêter ») : après les échanges, la
livraison dépose TOUT à la banque la plus proche de la place, sauf les
outils (tout objet qu'une voie du jeu porte comme outil,
`gamedata::obtain::is_carried_tool` : hache, pioche, filet, ciseau,
marteau, briquet, moules, aiguille…) et les objets que le script en
pause tient (`market_lots::pack_kept_after_trades`, `pack_stays`) ; plus
de retrait de l'ancien sac ni de marche retour. La tâche en pause
REPREND depuis la place (`session_rescue::gate_market`) : le trajet en
cours se replanifie depuis là (`travel_pause`), les scripts retournent à
leur site et à leur banque d'eux-mêmes. La banque de la livraison est
atteinte par un vrai trajet puis ouverte, un second essai
(`market_lots::open_bank_here`, live : 39 « lots not secured » quand le
bot repartait vers son site).

Échecs de remise (revue 2026-11-13, deals 1100–1285) :
- `timeout` dominant : la pause market tourne DANS la tâche en cours
  (souvent une fenêtre d'argent de 1500 ticks) et le crochet de budget
  comptait la pause en vol comme du travail → `interrupted: run stopped`
  au milieu de la remise, souvent sur la case. La pause est facturée dès
  son premier tick (`Bot::begin_pause` / `pause_ticks_now`, `budget_due`).
- Convocation calée sur l'instantané d'un login précédent (worker rouvert
  à t=1, départ 61826) : corrigé par les décalages ci-dessus.
- `mismatch` à tort (1116, 1124) : une relance (marche d'approche ou
  `op_player`) croise la fenêtre que le partenaire vient d'ouvrir et la
  ferme (« Other player declined trade. »), les deux côtés lisaient un
  désaccord. `trade_request` relit le flux avant tout clic ; une fenêtre
  fermée avant les lots est `ExchangeOutcome::WindowClosed` /
  `SellerOffer::Closed` : la paire se retrouve (`MEET_RETRIES` = 3) tant
  que le daemon garde le deal.
- Restent hors marché : « nearest bank did not open » (marche vers la
  banque refusée par une porte/un loc, nav) et paires adjacentes qui ne
  se voient jamais (`cannot see`, liste joueurs SDK ; la ligne journalise
  désormais `debug_players`).
Échecs de remise (revue 2026-11-13 soir, deals 1643–1799, après le
déploiement de 21:19 CET) :
- `short` = lot promis deux fois. Un ordre entièrement apparié ne
  laisse aucune ligne au repos, mais ses biens (ou ses pièces) restent en
  banque jusqu'à la remise ; le registre les ré-miroitait depuis le
  snapshot à chaque tour, le cerveau les relistait et la relance
  s'appariait aussitôt (bct5rxpg 1716 + 1722 pour 12 flèches,
  fiona_park 1698 + 1721, 1692 + 1720) ; même chose côté pièces avec les
  offres permanentes reposées après un balayage complet (bd23dqpq « 98/98 »
  puis « 97/98 », 1643–1652 ; bct5rxpg 1772, 1789). Corrigé : le miroir
  du registre est net des deals en vol (`market_audit::net_of_deals`) ;
  depuis le 2026-11-19 il ne recopie qu'un instantané qui voit le sac ET
  la banque depuis l'ouverture de la session (`witnesses_holdings` :
  `inv_streamed`, `bank_streamed`), sinon le registre connu reste
  (thorn_vera après un redéploiement : banque pas encore vue, registre
  mis à 0 pièce 0 objet, bids « buyer holds 0 coins » et six ventes
  « seller holds 0 » refusés pendant ~20 s),
  `op_place` ne couvre que le non-engagé (registre moins les ordres au
  repos du même côté, `market_audit::uncommitted`) ; côté cerveau, le
  surplus est net des verrous (`brain_sales::free_stacks`), les pièces
  engagées comptent les deals acheteurs en vol (`brain_gear::deal_coins_from`)
  et l'offre permanente attend la remise d'un achat en vol
  (`brain_market::buying_in_flight`). Ni piles ni billets en cause : les
  quantités retirées en banque étaient exactes, la banque avait moins.
- `no_show` will_field (×7) : `spin` bloqué depuis 20:19 UTC. Le
  level-up a cassé la chaîne make-X avec de la laine restante ;
  `produce::drain_chained` (cible `u32::MAX` pour `want` 0) attendait
  sans fin, modale de chat ouverte, donc jamais de point sûr pour la
  pause market. Une chaîne qui ne consomme rien pendant `ITEM_TICKS`
  s'arrête (`produce::chain_stalled`).
- `no_show` t01 (1671/1672/1684) et cascade (1687 `timeout`, 1689
  `no_show` contre bd23dqpq pourtant présent) : un worker inactif pompe
  sur le thread de service (`idle_pump`) et la porte de pause y lançait
  la livraison en ligne, bloquant l'accept du socket pendant tout le
  trajet ; chaque pose du daemon expirait, la liste `unposed` renvoyait
  la convocation périmée (1664, déjà close) à chaque tour, qui écrasait
  la nouvelle et relançait 500 ticks de banque Falador ↔ Varrock.
  Corrigé : la porte ne s'ouvre qu'en présence d'un thread de script
  (`gate_tick`, sinon `drain_idle_market`) ; le daemon ne renvoie que la
  pose la plus récente par compte et seulement si un de ses deals est
  ouvert (`market_daemon::prune_unposed`) ; une livraison sans deal
  ouvert rend la main sans aller en banque.
- Cascade de groupes : un bot à plusieurs partenaires attendait un absent
  sur sa case pendant qu'un autre partenaire l'attendait, immobile, à
  quelques cases (bd23dqpq/nina_rhodes, 1689). Un partenaire hors de vue
  depuis `SERVE_FIRST_AFTER_TICKS` (100) cède le tour au premier groupe
  suivant dont le partenaire attend sur son point (`market_handover::
  serve_first`, au plus 2 détours par groupe, jamais une fois la fenêtre
  ouverte).
- `trade gave no harpoon` (bdr53jee) : la pause market dépose tout sauf
  les outils ; l'achat en magasin interrompu reprenait sans ses pièces
  (« You don't have enough coins »). La livraison rend désormais le sac
  d'avant la pause après les échanges (`market_lots::carried_before`,
  `redeposit`), formes billets comprises, sans jamais retirer deux fois
  ni sortir le verrouillé.
- Trajet coupé par une pause (bct5rxpg, bdr53jee, b5xntyz6 : « step
  refused »/porte jamais ouverte avec « last game: Accepted trade. ») :
  la livraison tourne dans le pump d'un segment en cours ; au retour la
  jambe périmée échouait, avec dossier et arête bannie. Une pause finie
  pendant le plan (`Bot::pauses_done`) explique l'échec : replan depuis
  la position, sans ban ni dossier, échéance recalculée
  (`travel::paused_mid_trip`).
Les holdings live ne sont pas encore branchées au registre.

## Simulateur

Graines fixes, agents ZIP synthétiques (offres/demandes tirées des
catalogues). Mesuré : convergence des prix à ±10 % de l'équilibre en 2
appariements sur le scénario symétrique (12 acheteurs / 12 vendeurs) ;
choc d'offre (+6 vendeurs au rabais) sans oscillation entretenue (16
inversions sur 120 appariements, prix final dans la bande) ; deux
marchands resserrés sur carnet clairsemé : 124 appariements contre 93
sans eux (+33 %).

## Rendements

Une seule mesure (décision 2026-11-16, `docs/decisions.md`, plan
`docs/plan-rendements.txt`) : le RENDEMENT d'une activité, bilan de flux
SIGNÉ par 6000 ticks de travail — tout ce qui entre (+) et tout ce qui
sort (−) d'un run, chaque flux avec sa cause. L'XP et le profit en sont
dérivés (XP = Σ unités porteuses × XP de l'unité du dump ; profit = Σ flux
× prix courant), jamais mesurés à part ; les guides money making et
entraînement en sont générés (lots R2-R8, à venir).

Contrat de rapport 2 (lot R1, `session_report.rs`, `report_contract.rs`),
poussé par la session à chaque fin de tâche :
- contexte : `planner_method` (méthode fine du nœud lancé, transmise par
  `--method` que la session retire avant le script ; `method_source` =
  `node`, ou `none` quand la jambe ne l'a pas portée : rien n'est deviné),
  `site` [x, z, niveau], `target` (ressource, spot ou recette donnée au
  script), `tool` (meilleur palier de la famille d'outil détenu au départ,
  ou arme + munitions portées d'un combat), `combat_style`
  (`melee:<skill entraîné>`, `ranged`, `magic`), `levels_start` (tous les
  skills), `work_ticks` et `pause_ticks` séparés ;
- `flows` : bilan signé [{name, cause, qty}] tiré du registre par action
  du SDK (`item_ledger`, `coin_ledger`), jamais du diff net. Causes
  (`flow_causes.rs`, données du jeu, jamais une liste) : `product` (P),
  `byproduct` (brûlé, gemme), `input` (C : cru cuit, minerai, barre,
  argile, bûche brûlée, os enterré, essence, objet alché/enchanté),
  consommables de méthode `ammo` (flèches tirées −, ramassées +), `rune`,
  `bait` (appât, plumes), `supply` (fil), `food`, `discarded` (jeté),
  `loot` (ramassé en combat), `ground_spawn` (ramassé ailleurs), `fee`,
  `death`, `shop_bought`, `shop_sold`, `traded`, et `unattributed` ;
- `units` : unités porteuses d'XP comptées brutes (fabriquées puis mangées
  dans le même run comprises) — `product`, `input`, `cast` (sorts payés
  par leur XP de magie), `kill` et `damage` par type de PNJ (masques de
  dégâts NPC_INFO sur la cible du bot ; le serveur n'envoie pas
  l'attaquant) ;
- `alerts` : `unattributed` (flux que rien n'explique) et `residual`
  (écart entre le diff net sac + porté + banque et la somme des flux d'un
  objet : contrôle de cohérence D4/D19), loggées par la session
  (`task_report alert …`), objectif zéro, jamais un rendement.

Les champs v1 (`activity`, `items` aux provenances D45, `ticks`,
`market_pause_ticks`) restent, dérivés des causes (`legacy_provenance` :
product → produced, consommables → consumed, discarded → lost…) : ils
servent le store v1 et le carnet marchand, plus aucun rendement (R2).

Registre SDK : sac et équipement porté observés ensemble (porter ne sort
rien, une flèche tirée sort du carquois), à chaque frontière de tick
serveur (avant chaque `PLAYER_INFO`, plus une fois au début et à la fin
d'un rapport) : le serveur écrit sac et porté en deux trames, une
observation en milieu de tick lisait un échange d'équipement comme quatre
flux `unattributed` ; actions ciblées par objet et par signe (manger,
enterrer, jeter, ramasser, lancer) ; contexte boutique, échange,
dialogue ; XP par stat dans les 8 ticks (`skill`) ; banque ouverte =
transfert ; fermée depuis moins de 2 ticks = transfert, sauf action
ciblée envoyée depuis (un jet juste après la fermeture reste `discarded`) ;
pertes dans les 30 ticks d'une mort = `death`. Contrôle de cohérence :
billets repliés sur l'objet de base (la banque ne tient que l'objet de
base, un lot du marché arrive noté) ; banque de fin = banque vivante, ou
telle qu'à son dernier `UPDATE_INV_STOP_TRANSMIT` (`World::inv_closed`).

Store (schéma 5) : `task_reports` + `measure_version` (1 = rapport par
diff net, 2 = contrat 2), méthode fine, source, site, cible, outil, style,
ticks de travail et de pause ; `task_levels`, `task_flows` (cause),
`task_units`, `task_alerts`. Purge des mesures 1 (D8) préparée,
exécutée seulement sur confirmation utilisateur, daemon arrêté :
`orchestrator purge-measures-v1` (simulation) puis `--confirm` (lignes
v1 de `task_reports`/`task_yields` et `run/rates-snapshot.json`).

Store (schéma 13, 2026-11-23, voir `decisions.md`) : `task_levels` ne
garde qu'une ligne par changement de niveau (clé compte + métier + rapport,
`task_reports.levels_mode` 0/1 pour la relecture exacte) ; le carnet vivant
a ses index partiels. Après la migration, le fichier ne rétrécit qu'avec
`orchestrator store-compact` (daemon arrêté ; `VACUUM`, refuse de tourner
si le daemon vit, jamais lancé automatiquement).

Ingestion : la session pousse le rapport, le superviseur du daemon le
verse dans le store (`jobs::ingest_report_into` : lignes v1 + mesure du
contrat 2) puis dans l'agrégat persisté (`rates_service`,
`run/rates-snapshot.json` schéma 4, rechargé au redémarrage ; fichier
absent, corrompu ou d'un schéma plus ancien : reconstruit depuis les
rapports contrat 2 du store, rejoués par la même admission). Écriture
différée (`rates_flush.rs`) : au plus une réécriture par minute, plus
l'arrêt propre. Un lecteur prend un `Arc` du snapshot, jamais une copie.

Estimateur (R2, `rates_estimator`, `rates_measure`, `rates_read`) :
- clé d'ACTIVITÉ (R2.1, `planner::activity`) : ce que le run a FAIT,
  jamais l'objet voulu. Un drop farm est le combat qu'il lance
  (`farm:feather` en `melee:attack` sur les poulets → `fight:melee/
  chickens`, style dans la clé ; ranged `fight:ranged/<spot>`, magie
  `fight:magic/<sort lancé>/<spot>`), une pêche son option de spot
  (`farm:raw_salmon`, `gather:fishing/raw_salmon` → `gather:fishing/
  raw_trout`), `farm:<minerai|bûche>` le récolteur, `farm:blankrune`
  `essence:blankrune`, `cook/<cru>` `cook:<plat>` ; le reste nomme déjà
  son activité. Le store garde méthode, style, cible et site : la clé
  se dérive au rejeu (schéma 4 → reconstruction au démarrage). Le
  cerveau lit par la même dérivation (`brain_plan::rate_key`), prior de
  SA méthode (un drop farm garde le prior de son objet) ;
- seules les causes de rendement entrent dans un taux
  (`rates_measure::RATED_CAUSES` : product, byproduct, input, ammo,
  rune, bait, supply, food, discarded, loot, ground_spawn, fee, death) ;
  `traded`, `shop_bought`, `shop_sold`, `unattributed` restent au store ;
- seul le contrat 2 l'alimente ; un rapport sans méthode du
  planificateur (`method_source = none`), un marchand, le tutoriel ou une
  méthode sans voie du jeu (equip, quest, space…) n'est jamais agrégé
  (loggé, rien de deviné) ;
- clé D2 = (méthode fine, style de combat, site, palier d'outil, tranche
  de 5 niveaux du skill de la méthode ; 0 sans skill) ; chaque run
  alimente aussi deux cumuls « tous sites » et « tous sites et outils » ;
- seau = sommes déclinées, jamais d'échantillons (mémoire bornée,
  `MAX_BUCKETS` seaux au plus) : flux signés par (objet, cause), unités
  porteuses, ticks de travail et de pause ; taux = Σ quantités /
  Σ work_ticks × 6000 ; avant chaque run de t ticks, tout est multiplié
  par 0,5^(t / 60 000) (D7) ; run < 300 ticks pondéré t / 300 ;
- `failed` / `blocked` : hors taux, taux d'échec du seau ; échantillon
  au-dessus du plafond physique (ticks d'action du serveur, succès
  certain, une action de marge) : rejeté et loggé ;
- lecture : clé exacte, sinon tous sites, sinon tous sites et outils
  (repli loggé ; les cumuls restent INTERNES, jamais publiés comme
  lignes) ; seuil unique n ≥ 3 (page ET cerveau), puis mélange
  avec le prior (le prior pèse 6000 ticks de travail) ; sous le seuil, le
  prior seul (marqué) ; ni mesure ni prior calculable = `RateError`
  typée, jamais un chiffre par défaut ; le cerveau lit à sa tranche
  réelle (niveau live, meilleur outil possédé) ;
- confiance : n, âge, dispersion du taux d'unités par run, taux
  d'échec, rejets.

Priors (R2, `planner::method_rate`) calculés du jeu pour chaque famille :
6000 / (ticks d'une tentative + (aller-retour banque + ops de banque) /
tentatives par sac) × flux par tentative. Ticks d'action relus dans les
scripts serveur (boucles p_op : roll toutes les N + 1 ticks, `p_delay(n)`
répété toutes les n + 2) ; succès `stat_random` au niveau
(`gamedata::action_odds`, dump `action_odds.json` : roches, pioches,
arbres par hache, poissons, cuisson feu/fourneau, runes par essence,
repousse des roches et abattage des arbres, jet de gemme d'une roche et
`mining_gem_table` relus de `mining.rs2`, `mining_gems`) ;
combat : `melee_math` (mêlée), modèle `sizing` (distance, magie). Familles
sans timing (moulin, combinaisons de préparation) : `PriorError`.
Ressources épuisables (`method_rate_trip`, audit 2026-11-16) : une roche
minée se vide (`rock_respawnrate`, `p_delay(0)` d'une roche normale), un
arbre normal tombe à chaque bûche (120 + random(80) ticks), les autres une
fois sur 8 (`respawnrate`), un objet au sol ou un mouton tondu (100 ticks)
repousse : chaque succès paie la marche vers la ressource voisine du
groupe (même voie à ≤ 10 cases) et un petit groupe attend ses repousses
(au plus `nombre / repousse` par tick) ; sans site demandé, le site de
travail est celui qui minimise marche banque + coût par succès, jamais le
monde entier. Trajets : un site souterrain (z ≥ 6400) remonte par son
échelle (`gamedata::underground`, `transitions.json`) ; la mine
d'essence passe par la téléportation d'Aubury (6 ticks) et le portail
(3) ; une visite de banque = ouvrir, déposer, fermer + 2 ops par retrait
(bouton, quantité) ; runecraft : entrée des ruines (`p_delay(1)`) et
portail par charge. Tailler une gemme reste 1 tick (`[opheldu,chisel]`
sans délai ni make-X). Gardes : `method_rate_server_tests` (un test par
famille épinglé au script serveur, plafond physique sur tout le
catalogue, ×2 d'une mesure de référence).

XP dérivée (R3.1/R3.2, `planner::unit_xp`) : XP/6000 par skill = Σ unités
porteuses × XP de l'unité (dump / 10) : produit (récolte, cuisson,
forge, artisanat, enchantement, superheat Magic + Smithing, telegrab),
intrant (bûche brûlée, os enterré — dans tout run, combat compris —,
essence, objet alché), lancer (téléport, malédiction, bananes, base d'un
sort de combat), dégâts (×4 au skill du style, contrôlé ×1,33 à chacun
des trois, distance ×4, magie ×2, PV ×1,33). Les seaux d'XP mesurée sont
supprimés ; l'XP observée sert au contrôle D4 à l'ingestion (écart > 5 %
loggé `rates: xp coherence`).

XP et temps dérivés PARTOUT (R3.3, 2026-11-17, `planner::work_rate`) :
le planificateur ne cote plus une montée avec ses propres constantes
(presse 5 ticks, `BANK_TRIP_TICKS` 60, `HIT_ODDS` 0,6, ticks et XP écrits
dans les étapes de chaîne) ; il lit un `WorkRate` (actions, XP dérivée
des unités, flux signés par 6000 ticks) : ticks par XP = 6000 / XP,
consommables par XP = |flux| / XP. Lecteurs : `training` (pricer,
`TrainPrices::rate`), `sizing` (XP par action, durée et consommation
d'une tranche, niveau par niveau ; prior du jeu, `*_with` pour une
mesure), durée des tranches `ReachLevel` (`est_ticks`), chaînes D58
(`eval_chain_with`, une étape sans rendement laisse la chaîne non
cotée). Le prior des combats à distance et de magie suit les jets du
serveur (attaque contre `rangedefence` / magie + `magicdefence` du PNJ,
dump `npc_combat.json`) au lieu de `HIT_ODDS`. Détail :
`docs/planner.md` § « XP et temps dérivés des rendements ».

Page `rates` = vue MESURES (R2.1, `web_rates::measure_rows`) : une
ligne par clé exacte mesurée, avec SES sommes (Σ / Σ ticks de travail),
jamais la valeur d'un cumul ni le prior ; `thin` sous n = 3 ; les
ramassages sous `guide_flows::NEGLIGIBLE_DROP_PER_6000` (1 par 6000
ticks : moins d'une fois par fenêtre, une ligne qui ne tient qu'à un ou
deux ramassages) se replient en une ligne « other drops » par clé,
valorisée au prix courant (le profit garde chaque pièce). Copie de la
base live du 2026-11-16 rejouée (`orchestrator rates-rebuild <copie>`) :
735 clés mesurées (637 sous n = 3), 107 activités × style, 2 730 lignes
de flux (contre 9 583 publiées avant, copies et échanges compris).
Page agrégée (2026-11-17, `rates_view`, `docs/orchestrator.md`) : la
liste plate atteignait 18 388 lignes de flux (+ 10 948 unités, 6 904 XP)
sur la copie du 2026-11-17 ; la page sert une ligne par activité mesurée
(188 ; 88 « mesurées seulement », vue par défaut) ou par clé exacte
(3 433), produits et consommations principaux, XP dérivée, confiance
(mesurée n ≥ 3 / estimée thin), filtres et pagination serveur, détail
de chaque activité (tous les flux, other drops, unités, clés en
sous-lignes). Une ligne d'activité plie ses clés en Σ / Σ ticks de
travail : chiffre de vue seulement (les cumuls de l'estimateur restent
internes, le cerveau lit la clé exacte).

Guides (R4, `planner::guide_*`, moteur pur ; `web_guides`,
`/api/guides/money|training?skill&level&family&quests`, pages
`/guides-money`, `/guides-training`) : une ligne pour chaque activité F2P
du planificateur (`guide_methods::catalogue` : jambes de production de
tout objet F2P par activité, combats en 4 styles, sorts D18, feu, os,
essence, tranches d'entraînement, alchimie des objets fabriqués) × site
(le meilleur du prior, puis chaque clé mesurée de la tranche dont la clé
EXACTE porte la mesure, n ≥ 3 : un site mesuré que l'estimateur lit par
un cumul ou le prior ne fait aucune ligne, jamais une copie ; une clé
listée deux fois, une ligne — décision 2026-11-16 §4) × outil (le palier
du niveau) × tranche : une ligne par (méthode, style, site, outil,
tranche, famille ou mode). Lecture : estimation `rates_read` avec
le prior des guides (`method_rate::guide_prior` : un combat y ajoute sa
table de drops ; le cerveau garde `method_prior`). Prix (2026-11-16,
`guide_engine`), toujours pour le VOLUME d'une ligne (unités / 6000
ticks), jamais le prix d'une unité appliqué à une fenêtre :
- vente d'un objet échangé : prix courant (D12), ou le PNJ s'il paie
  plus (Q3) ; un bid qui lève le prix au-dessus de la médiane ne paie que
  ses propres unités (un bid d'1 unité paie 1 unité, le reste à la
  médiane) ;
- PRIX BORNÉ AU VOLUME RÉCENT (décision 2026-11-16 sous 5 fills, étendue
  2026-11-17 à tout nombre de fills) : le prix courant ne vaut que pour
  le volume réellement échangé RÉCEMMENT, c.-à-d. Σ des quantités des
  fills qui forment la médiane (les 5 derniers fills de l'objet,
  `PRICE_FILLS`, quel que soit leur âge : la même fenêtre que D12,
  `Quote::fill_units`, `web_guides::quote_of`) ; au-delà, vente aux bids
  restants pour leur profondeur, puis au PNJ (Q3), sinon 0, comme un
  objet jamais échangé (1 fill d'1 unité à 15 411 : 1 unité à 15 411,
  pas 300 ; Leather cowl, 5 fills d'1 unité vers 462 : 5 unités à 462
  sur 988 par fenêtre, pas 988). Moins de 5 fills marquent le prix
  `thin`, de même qu'un volume qui dépasse le volume échangé quand le
  prix courant en porte encore la majorité ;
- DEMANDE PARTAGÉE (plan équilibre étape 2, 2026-11-19) : la demande du
  marché (bids + volume des 5 derniers fills au prix courant) est
  servie d'abord par l'offre déjà là : les annonces au repos à ce prix
  ou dessous (le meilleur bid pour un objet jamais échangé) et les
  unités RÉCLAMÉES par les producteurs au tableau des commandes
  (`Quote::claimed`, `guide_engine::ahead_units`). Ces unités prennent
  les meilleurs acheteurs d'abord (bids au-dessus du prix, puis le
  volume au prix, puis les bids restants) ; la boutique PNJ n'a pas de
  profondeur à partager. Construction du guide : TOUTES les
  réclamations du moment (`market_claims::claimed_total`, lues par
  `web_guides::quote_on_board` dans `guides_store::build_set` et dans la
  reconstruction `web_guides::build_guide` du daemon ; un processus sans
  le tableau du daemon n'en lit aucune) ; choix d'un bot : celles des AUTRES
  telles qu'elles sont à l'instant (§ Tableau des commandes). Test
  `guide_volume_tests::the_guide_shares_the_recent_volume_with_claims_and_resting_asks` ;
- vente d'un objet jamais échangé : pas de prix courant ; bids pour
  leur profondeur, le reste au PNJ (Q3, `web_guides::NPC_SALE_VOLUME`)
  ou 0 sans débouché ;
- ACHAT (décision 2026-11-16) : au moins le meilleur ask disponible :
  asks au repos (chaque unité à max(prix courant, ask) pour un objet
  échangé, à l'ask seul sinon) et fenêtre des boutiques F2P parcourus
  ENSEMBLE du moins cher pour le volume (boutique d'abord à prix égal) ;
  au-delà (D22, 2026-11-17 : plus aucune ligne bloquée) le prix courant
  d'un objet échangé, jamais moins que la dernière unité parcourue (un
  objet jamais échangé : la dernière unité parcourue ; rien parcouru :
  NON COTÉ, `priced` false, aucun profit inventé) ; ce que carnet et
  boutiques tiennent est une CONDITION de la ligne (`MarketNeed`), jugée
  par chaque bot (`guide_feasible::feasible_for`) ; médiane 7 sous un
  ask à 35 : achat à 35. Même
  logique de volume que la vente : le prix courant n'est qu'un plancher,
  jamais une profondeur (5 fills de 5 000 unités ne vendent pas une
  unité que personne n'offre ; test
  `guide_volume_tests::current_price_gives_no_purchase_depth`) ;
- STOCK BOUTIQUE FINI (décision 2026-11-16 §2, `gamedata::shop_buy`) :
  une boutique vend par fenêtre de 6000 ticks son stock de base, unité
  par unité au prix serveur du stock restant (`shop.rs2`
  `adjusted_item_cost_buying` = `calc_shop_value(coût, shop_delta,
  multiplicateur de vente, stock − base)`, au moins 1 pièce : le prix
  monte à chaque unité achetée), puis son réassort de la fenêtre (une
  unité toutes les `rate` ticks sous la base, `World.ts`, achetée au
  stock 1) ; chacune à son ouvreur F2P le moins cher, `shop_delta` relu des configs
  (`gamedata/data/shop_haggle.json` : param des `.npc`, défaut de
  `shopkeeper.param`, argument des `~openshop`) ; au-delà, comme au-delà
  des asks : prix courant, condition « buy X N/lot: asks A, recent R,
  shops S » (D22) ;
- BOUTIQUES À CONDITION (Q7, décision 2026-11-16, achat ET vente
  alignés) : toute boutique F2P qu'un non-membre atteint
  (`gamedata::obtain::shop_reach`) est dans la fenêtre d'achat
  (`shop_buy::purchase_steps`) et parmi les débouchés PNJ
  (`shop_sale::npc_sale_shops_reachable`), sa condition avec elle :
  quête F2P de l'ouvreur (Oziach, `runeplateshop` : Dragon Slayer) ou
  points de quête de la porte (Champions' Guild, `championshop` et
  `runiteshop` : 32). Une ligne qui achète ou vend à une telle boutique
  en porte la condition en prérequis (`Prereqs::quests`,
  `Prereqs::quest_points` ; `guide_prereq::require_shop`, points tenus =
  `quest_points_of(quêtes faites)`) ; une recette valorisant son stock
  au prix de vente (D5) ne commerce avec personne : aucune condition.
  Exclues, inaccessibles en F2P : Magic Guild (membres), Lundail (Mage
  Arena, hors carte F2P). Le cerveau (voyage de vente Q3,
  `npc_sale_shops`/`npc_sale_value`) ne garde que les boutiques ouvertes
  à tous (ni quête ni points) ;
- OBJET ≠ NOM AFFICHÉ (correctif 2026-11-16) : un prix du guide se lit
  sur l'OBJET (`web_guides::quote_of`, id de l'objet dans le store),
  jamais sur le premier objet d'un nom affiché ; les flux d'une activité
  (rapports et prior en noms affichés) se relisent dans les objets de SA
  voie (`rates_names::debug_in` : sortant = intrants et outils de la voie,
  entrant = son produit). Cas réel : « Sapphire amulet » = amulette
  enfilée (que `enchant:strung_sapphire_amulet` prend) ET non enfilée
  (que `string:` prend) ; la ligne market de l'enchantement achetait
  les 150 asks à 540 de l'amulette non enfilée et affichait 1,24 M/6000
  (fixant D17 au niveau 30) quand l'amulette enfilée n'a qu'un ask ;
- confiance prix par flux (`basis` : traded, thin, shop, book,
  book+shop, book+none, none, own ; prix courant si la majorité du
  volume y est, sinon ce que carnet et PNJ en portent) et par ligne
  (`price_confidence` : traded | thin | book/npc).
Recette sur stock (D5) : condition `stock` = un lot de chaque intrant
(paquet de 28 cases) ; guide général (rien détenu) : économie d'une
fenêtre pleine, infaisable pour le bot sans stock (jamais lue par D17) ;
pour un bot (`held=objet:qté,...`, R7) : évaluée sur SON stock (part de
la fenêtre que le stock couvre) et jugée sur lui. Un nœud argent lance
TOUTE recette sur son stock (suite R7, 2026-11-17 : cuire sa pêche,
fondre ses minerais, forger ses barres, filer sa laine, tanner et coudre
ses peaux, tailler ses gemmes, cuire ses poteries, ses runes…, plus
seulement l'alchimie) : lot = actions que son stock libre couvre
(`planner::stock_lot`, l'intrant le plus rare décide), lancé avec
`--use <intrant> N` (fin `goal_reached` à N consommés ou au stock épuisé,
`scripts::kit::stock_use`) ; produits vendus par la vente par défaut.
CONDITIONS ET FAISABILITÉ (D22, 2026-11-17, `planner::guide_feasible`,
décision datée dans `docs/decisions.md`) : aucune ligne n'est bloquée.
Chaque ligne porte sa liste structurée d'exigences (`conditions`) —
niveaux, combat, site (`site` : aucun site à portée de banque,
`danger::NEVER`, IMPOSSIBLE aujourd'hui pour tous, jamais « combat
255 »), quêtes, points de quête, outils (`shop` : une boutique F2P le
vend), stock d'un lot, capital d'un lot, pas d'Ironman, disponibilité de
chaque objet acheté (`market` : unités/6000, unités par lot, asks, flux
récents = unités des derniers fills, affichés jamais comptés (D21),
boutiques, coté ou non), sources manquantes (`source` : impossible
aujourd'hui). Un lot = un paquet de 28 objets non empilables que la
ligne consomme, sinon la fenêtre. Un objet que rien ne cote (jamais
échangé, aucun ask, aucune boutique) laisse la ligne NON COTÉE (`priced`
false, profit `null` à l'API, classée après les lignes cotées).
`feasible_for(ligne, bot)` (pure, unique) rend `feasible` |
`after_prereqs` (niveau, combat, quête, points, outil à acheter ou
obtenir, pièces d'un lot) | `infeasible` (site, source, stock < un lot,
détenu + asks + boutiques < un lot d'un objet acheté, objet non coté non
détenu, Ironman sur le marché). « À portée » (`within_reach`) =
faisable, ou après un outil ou des pièces seulement : ce que lisent D17
(meilleure ligne cotée à portée) et les offres du cerveau. Exemple JSON
d'une condition : `{"kind": "market", "text": "buy naturerune 28/lot:
asks 0, recent 40, shops 0", "impossible": false, "item": "naturerune",
"cause": "rune", "per_6000": 1000, "per_lot": 28, "asks": 0, "recent":
40, "shops": 0, "priced": true}` ; faisabilité : `{"state":
"infeasible", "within_reach": false, "pending": [], "reasons":
["naturerune: holds 0, asks 0, shops 0 of 28 per lot"]}`.
- money making, profit/6000 au prix courant = Σ flux signés × prix,
  pauses comptées dans les ticks ; familles farm, recipe (intrants au
  prix de vente, D5), chain (D16 révisé 2026-11-16 §3 : chaque intrant
  et consommable par la voie la MOINS COÛTEUSE, farmer — ses ticks au
  prix D17 du bot moins les autres flux de sa source — ou acheter — prix
  au volume, asks et boutique finie ; égalité = farmer ; prix D17 lu sur
  la meilleure ligne accessible HORS chaînes, la boucle est coupée là ;
  ticks par unité sommés sur les étages farmés, chaque étage avec son
  profit « vendu ici », la voie de chaque intrant affichée `routes` :
  objet, cause, farm/buy, source, coût farmé et coût acheté par unité ;
  une chaîne qui achète tout n'est plus une chaîne : la ligne market la
  couvre ; une chaîne n'est listée que si elle BAT chaque plan plus
  simple fait de ses propres étapes, au même niveau : chaque source
  farmée de la chaîne, sous-sources comprises, vendue à son propre
  étage (un combat avec tout son butin vendu, ou la chaîne arrêtée à
  un étage intermédiaire), lue par la même mécanique que la ligne ;
  égalité = le plan simple gagne, donc pas de ligne ; la ligne garde le
  meilleur plan simple (`simpler` : méthode, objet, profit) et le front
  affiche le gain « over X alone » ; la ligne market à 100 % et les
  variantes de sourcing restent des alternatives, jamais des plans
  simples ; une chaîne sans chiffre (non cotée, ou sans volume parce
  que personne ne vend ce qu'elle achète) ne prouve aucun gain : pas de
  ligne (sa ligne market dit ce qui manque), elle revient dès que le
  marché lui donne un chiffre qui gagne ; un plan simple sans chiffre
  n'est pas un concurrent ; coût de
  production d'une chaîne = ce qu'elle abandonne pour l'unité hors le
  travail propre du dernier étage (ticks amont au prix du temps, achats
  et frais, nets des autres butins : `make_cost`), c'est l'ancrage lu
  par la découverte de prix, publié seulement s'il est > 0), market
  (D15 : intrants achetés, aller-retour place de Varrock ↔ atelier et
  attente market mesurée par lot, capital d'un lot, Ironman exclu) ;
  XP/6000 en bonus ; conditions (D22 ci-dessus) ; confiance (mesuré/estimé, n, âge, dispersion, échec, clé
  lue) ;
- entraînement : skill × tranche × activité × site × outil × mode
  (autonome, D13 « le bot fait tout lui-même » : chaque intrant de
  recette OBTENU par sa source autonome la plus rapide, récursive comme
  une chaîne D16 (`guide_chain::Sourcing::Farm` : aucun achat d'intrant
  en amont), temps compté, XP/6000 = XP de l'action ÷ (ticks de l'action
  + ticks d'obtention) ; intrant sans source autonome au niveau →
  condition `source` (impossible aujourd'hui), ligne non cotée, jamais
  achetée ; consommables de
  méthode (runes, munitions, appât, fil, nourriture ; décision
  2026-11-16 §1) PRODUITS de la même façon quand une activité les fait
  au niveau (sources du guide : jambes de production, drops et
  sous-produits — runes élémentaires par runecraft, plumes des poulets,
  loi par les drops de hobgobelins), leur temps compté ; tout drop
  compte, même rare (décision 2026-11-16 : aucun seuil de rareté, la
  ligne montre la lenteur, ex. 2 lois par fenêtre = 3000 ticks par rune ;
  test `a_rare_drop_is_farmed_in_autonomous_mode_however_slow`) ; seuls ceux
  qu'aucune activité ne fait restent achetés (péages et pièces jamais
  produits) ; la ligne affiche la voie de chacun (`routes`) ; marché : intrants achetés selon la règle d'achat ci-dessus,
  volume au-delà des asks + boutique → prix courant et condition (D22) ;
  un aller-retour place de Varrock et une attente market mesurée par
  ACHAT, un achat portant les intrants de toute la tranche de 5 niveaux
  (`guide_training::band_slots`, au moins un sac ; levier utilisateur
  2026-11-17 « entraînement marché plus fréquent » : la montée achète
  sa tranche d'un coup par des bids `need` à son volume, jamais un sac
  par visite au marché ; avant, l'attente de 1 224 ticks par sac de 28
  plafonnait toute ligne marché rapide à ~110 intrants/6000 ticks) ;
  conditions inchangées (disponibilité d'un sac, capital d'un sac) ; la
  ligne 100 % market du guide money garde un achat par sac ; une méthode qui ne
  consomme QUE des consommables (téléports, malédictions, munitions,
  appât : aucun intrant de stock) a aussi sa ligne marché (décision
  2026-11-17) : chaque consommable acheté au volume disponible (asks,
  boutiques), au-delà au prix courant, sa disponibilité en condition,
  même règle que les autres lignes marché ; aucune ligne
  marché quand la ligne autonome achète déjà tous ses consommables
  (aucun n'est produit : ce serait sa copie) ; pièces converties
  en ticks au profit de la meilleure ligne money making à portée, D17) ;
  ligne non cotée : aucune XP effective (comme aucun profit en money) ;
  sources d'une chaîne = jambes de production + activités du catalogue
  dont le prior des guides donne l'objet en sous-produit ou drop (gemmes
  brutes : 1 jet de minage sur 256, `mining_gem_table` de `mining.rs2`,
  dump `action_odds.json` `mining_gems` (`gamedata::action_odds::
  mining_gems`, test qui relit le script serveur), prior des guides
  seul ; drops des combats) ; XP/6000 = unités × XP du dump ; pièces/6000,
  pièces/XP, ticks jusqu'à la fin de tranche ; raccourcis de quête (D20,
  XP forfaitaire sur la durée mesurée des runs `quest:<clé>`) ;
- sans `level`, chaque méthode est lue à son propre seuil (vue
  catalogue) ; avec, un bot à ce niveau dans tous les skills, ses
  quêtes faites (`quests`) ; toute ligne reste listée, jugée pour le
  profil de la requête (`level`, `levels=skill:n,...`, `quests`,
  `held`, `coins` : clé `feasibility` de chaque ligne ; front : colonnes
  conditions et faisabilité, filtre « faisable maintenant / après
  prérequis ») ; SANS profil (aucune de ces clés, 2026-11-17) : aucune
  ligne jugée, jamais pour un bot fictif (D22 : chaque bot juge) —
  `feasibility` null sur chaque ligne, `judged` false à la racine ; le
  front n'en grise aucune (« not judged (no profile) »), seules les
  conditions impossibles pour tous restent en rouge ; avec un profil,
  les lignes `infeasible` pour lui sont grisées ;
- MAGASIN PRÉCALCULÉ (2026-11-17, `orchestrator::guides_store`) : aucune
  requête ne construit un guide. Le thread `guides` du daemon construit
  toutes les `REFRESH_PERIOD` (300 s) un jeu complet dans UN moteur
  (rendements, devis, sources et prix D17 partagés) : vues catalogue
  money et training, et une vue money + training par tranche (1-5 …
  96-99) construite au DERNIER niveau de la tranche (5, 10, …, 95, 99),
  pour un bot sans quête ni stock ; l'API `/api/guides/*` et le cerveau
  (R7, `guides_store::current()`, `Arc` partagé, `GuideSet::money|
  training(filtre)`) lisent la dernière version avec son âge (`age_ms`,
  `cycle_ms`, `cycle_cpu_ms`, `refresh_s`). Filtres appliqués en LISANT la
  vue (`planner::guide_read`), jamais en reconstruisant : `skill`,
  `family` (lignes retirées, ordre gardé) ; `level` = vue de sa tranche,
  activités au-dessus du niveau retirées, faisabilité et ticks de fin
  de tranche à ce niveau, rendements du dernier niveau de la tranche
  (exact à 5, 10, …, 99) ; `quests` = faisabilité, raccourcis de quête
  faits retirés, D17 du training relu dans la vue money avec ces quêtes ;
  une ligne chain garde les choix farmer/acheter du bot sans quête ;
  `held` = les seules lignes recette de la vue réévaluées sur ce stock
  (aux devis du cycle ; un objet que le cycle n'a pas coté → erreur
  typée). Ce que la lecture approxime est dit dans `approximate` (vide :
  lecture identique au guide construit avec ce filtre, vérifié sur la
  copie du 2026-11-17 et par `web_guides_tests::the_precomputed_set_
  serves_what_a_direct_build_gives`). `rates-rebuild <copie>
  --guides-store <dossier> [money|training:requête …]` construit le jeu
  hors ligne et en donne le coût (docs/resources.md) ;
- les bots CHOISISSENT dans ces guides (R7, 2026-11-17, `docs/planner.md`
  § « Choix des bots dans les guides ») : argent et toute montée, lignes
  jugées par `feasible_for` sur l'état live du bot, faisables d'abord,
  tirage pondéré parmi les lignes à ≤ 15 % du meilleur score (poids =
  score × profil), 5 % d'exploration des lignes à < 3 mesures ; les asks
  lus sont ceux du cycle. Un profil donné à l'API (`level`, `levels`,
  `quests`, `held`, `coins`) trie les lignes faisables d'abord (D22 Q1),
  le front aussi ; avec `held`, le guide d'entraînement ajoute les lignes
  `stock` (recettes sur le stock du lecteur, R7 (a)). Une ligne de bande
  demande la PORTE de l'activité dans sa compétence, jamais le dernier
  niveau de la bande (constat live 2026-11-17 : « attack 72->80: no
  attack line within reach »). Le trait rapide ↔ économe ne pèse PAS
  sur l'argent (décision 2026-11-17 : pas tant que la mesure live ne
  montre pas de manque) : `merit_money` = profit × affinité marché seule.

### Chiffres du guide money : flux, volume, prix âgés (audit 2026-11-29)

Quatre règles (utilisateur, 2026-11-29), `guide_chain_row`,
`guide_engine::input_supply_share`, `Engine::uncertain_price` :

- **Flux = profit.** Pour toute ligne cotée, Σ `flows.value_6000` +
  `other_drops.value_6000` = `profit_6000` (±1 pièce) ; revenue = Σ des
  valeurs positives, cost = Σ des négatives (test
  `guide_truth_tests`). Une ligne chain liste TOUS les objets de TOUTES
  ses étapes (`stage` = méthode amont, `buy` pour un achat, vide pour son
  étape propre) ; ce qu'une étape amont fabrique et que la suivante
  consomme (minerai farmé) s'annule : ni ligne ni coût, seul le SURPLUS se
  vend. Une activité amont qui nourrit plusieurs intrants est UN run
  (`guide_chain::Run`) : son temps est compté une fois (le plus long des
  besoins), son butin partagé, jamais recompté par intrant ;
  `stages[].profit_6000` = part du profit portée par l'étape (somme des
  flux de l'étape), `ticks_per_unit` = ses ticks par unité du produit
  final.
- **Volume réel.** Chaque ligne cotée est construite au volume que le
  marché fournit (intrants : annonces + boutiques F2P ; consommables
  achetés ; stock d'une recette dans le guide général) : `supply_share`
  (0..1), flux, revenue, cost, profit et xp déjà mis à l'échelle ; les
  produits sont ensuite vendus à CE volume (la marche de vente valorise
  déjà à 0 les unités sans preneur : jamais appliqué deux fois). D22 :
  une ligne limitée reste listée, jamais cachée ; pas de plafond ni de
  plancher de prix. Un bot qui détient du stock (`held`) garde le volume
  de la fenêtre (jugé sur ce qu'il a, `feasible_for`). La lecture du
  cerveau (`kind_profits`) ne multiplie plus par `supplied_share` : le
  profit est déjà le gain réel.
- **Prix âgés.** `Quote::last_fill_age_secs` : un flux est `uncertain`
  quand son prix repose sur un prix mince (moins de 5 fills, volume
  au-delà des fills, carnet d'un objet jamais échangé, rien) ou sur le prix courant d'un objet dont le
  dernier fill a plus de `UNCERTAIN_FILL_SECS` (6 h) sans ordre vivant du
  côté du flux (bids pour une vente / un stock, asks pour un achat) ; le
  prix n'est pas modifié. La ligne est `uncertain` si un tel flux pèse
  plus de 10 % du revenue ou du cost. Tri : lignes certaines, incertaines,
  non cotées (chacune par profit).
- **Lots de stock et variantes.** `stock_lot` = recette sur stock détenu
  (le front les sépare) ; `variant_key` = méthode + famille + bande ;
  `other_drops.list` nomme les drops repliés ; chaque flux porte
  `display`.

### Exécution 100 % market (R5, 2026-11-17)

Le guide money dit QUOI faire, `trade:craft/<recette>` le fait
(`docs/planner.md` § « Exécution 100 % market ») : pour une ligne market
cotée, rentable et à portée du bot (D22 : `feasible_for` sur ses niveaux,
combat, quêtes, avoirs, bourse libre et les asks du cycle — un intrant
qu'il détient compte), le bot achète tous les intrants au marché (jambes
`market:buy` existantes, au prix et au volume des asks du cycle, lot borné
par sa bourse libre, la profondeur du carnet et le volume d'une fenêtre de
la ligne), crafte avec le script de la recette, vend le produit par la
vente par défaut (motif `trade`, horizon d'un surplus, réserve = son coût
propre). Ironman exclu. Le guide reste la seule source du choix (lecture
du jeu précalculé, aucun calcul à la demande).

Demande partagée (plan équilibre étape 2, 2026-11-19 ; constat : prévu
+208 k, réalisé +34 k, barre de mithril de 1 301 à 350, pots non cuits
faits par plusieurs bots à la fois) : un lot est taillé et prévu sur ce
que le marché prend ENCORE pour ce bot, jamais sur tout le volume récent
(`trade_craft::offer_from_row`, `brain_trade::offers_for`) :
- demande = bids + volume des 5 derniers fills au prix courant, moins
  les annonces au repos à ce prix ou dessous, moins les unités réclamées
  par les AUTRES producteurs au tableau des commandes à l'instant du
  choix (`market_claims::claimed_by_others`, la cotation du cycle porte
  ces réclamations vives) ; échelle de vente partagée du produit
  (`guide_engine::sale_ladder`, `TradeOffer::sale`) ;
- aucune demande restante (moins d'une unité) : aucun lot proposé (log
  de refus « no demand left for … ») ; la boutique PNJ ne compte pas
  comme demande d'un lot 100 % market (son produit part en annonce) ;
- taille : au plus la demande (`LotBound::Demand`, « demand » dans le
  log et le suivi), en plus de la fenêtre, des asks des intrants et de
  la bourse ;
- profit de classement (revue lot 2, point 5) = net du lot réellement
  pris (vente le long de l'échelle partagée − intrants au prix du guide,
  `TradeOffer::lot_profit`) par 6000 ticks de CE lot : son craft
  (`craft_ticks_per_unit`, le temps de la ligne hors achats) plus UN
  achat (trajet à la place + attente du marché, `Prereqs::purchase_ticks`,
  fixe par lot) : `TradeOffer::lot_rate`. L'offre le calcule sur le lot
  que la demande prend (au plus une fenêtre) ; les lignes du bot
  (`brain_money::lines_for`) sur le lot que SA bourse, les asks et la
  demande permettent (`lot_size`). Jamais une marge de 15 unités
  extrapolée à une fenêtre ; aucune porte sur le profit du guide (qui
  compte la propre réclamation du bot) : seul ce profit relu décide.
  Prévu du lot (`TradeLot::predicted`) = `lot_profit` du lot verrouillé ;
- le lot réclame ses produits au tableau dès le verrou (`brain_trade::
  note_lot`, horizon = craft au rendement du guide + une fenêtre
  d'achats), jusqu'au rapport du run de craft.

Suivi « profit prévu vs réalisé » (`trade_report.rs`, section de
`orchestrator economy`, tableau « 100 % market lots » de la page economy,
`/api/economy` clés `trades` et `trades_closed`) : une ligne par lot des
vies (`memory.trades`) : prévu = profit du guide × lot ; achats = deals
d'achat des intrants du compte depuis le verrou, plafonnés aux unités
planifiées ; craft = produits faits et leur rendement /6000 ticks de
travail face à celui du guide ; ventes = deals de vente du produit,
plafonnées aux produits faits ; réalisé = ventes − achats ; statut
`buying` | `crafting` | `selling` | `closed` (les deals d'un lot s'arrêtent
à l'ouverture du lot suivant du compte). Staff exclu (règle 11).
- le cerveau lit le guide d'ENTRAÎNEMENT (R6, 2026-11-17,
  `brain_train` : `guides_store::current()`, aucune construction à la
  demande) pour choisir la méthode d'une tranche cotée à la résolution
  (forge, magie dès confuse, cuisine, artisanat, feu, prière) : score
  d'une ligne pour le bot = ticks propres par XP + poids(thrift) ×
  pièces par XP converties à la valeur du temps du bot (D1, § Valeur du
  temps : le gain réel mesuré ; le D17 avant le 2026-11-19), une ligne
  marché ×(1,5 −
  market_affinity) (`planner::train_score`, `docs/planner.md` §
  « Entraînement par le guide et les traits ») ; meilleur score en
  tirage pondéré de R7 (`train_score::pick`, `guide_pick`) ; le guide
  money making est lu par les nœuds argent (R7, `brain_money`).

Une seule source de profits (2026-11-17, `decisions.md` « Une seule
source de profits ») : le guide money précalculé. L'ancienne table
`rates_profit` (rentabilité par activité × tranche tous sites et outils,
calculée avant les guides, avec ses aberrations : `enchant:strung_
sapphire_amulet` à 21,8 M/6000) est SUPPRIMÉE, avec `cached_profit_rows`,
`brain_bids::rate_rows`/`realizable_rows`, `market_demand::chain_profits`,
`brain_market::saturated_profit`, `market_fit::coin_rate` et le champ
`profit` de `/api/rates/table`. Chaque lecteur du cerveau lit
`guides_store::current()` via `brain_d17` (jamais un calcul à la
demande), sémantique R7 :
- D17 d'un bot (`brain_d17::best_row`, affichage seul depuis D1) = meilleur profit/6000 des lignes
  cotées et gagnantes de SES vues (`brain_money::bot_rows` : la vue de
  bande de son niveau dans chaque compétence) à sa portée
  (`feasible_for(..).within_reach()`, jugé comme `guide_read::
  best_profit_in` : sans stock, sans bourse, asks du cycle ; Ironman :
  aucune ligne marché) ; un bot au même niveau partout lit exactement le
  D17 de `brain_train` ;
- taux de pièces d'un bot (`brain_d17::coin_rate`) : REMPLACÉ le
  2026-11-19 par le gain réel mesuré (D1, § Valeur du temps : le gain
  réel mesuré) ; le D17 ne sert plus qu'à l'affichage (`bid-why`) et au
  classement propre du guide ;
- `ReadyCtx::coins_per_tick` (temps d'un achat) = cette même valeur du
  temps mesurée, posée par `brain_plan::ready_ctx` pour tout nœud
  (`brain_market::guide_coins` ne la touche plus) ;
- profit d'une méthode d'un nœud argent/pièces (`method_profit`) = sa
  meilleure ligne cotée dans les lignes du bot (`brain_d17::
  method_profit_in`, clé d'activité) ; le guide valorise déjà ce que le
  marché absorbe (D12), net des annonces au repos et des réclamations
  (demande partagée, plan équilibre étape 2) : plus de saturation
  par-dessus ; au tirage du nœud, les lignes du bot sont revalorisées
  sur les réclamations des autres à l'instant (`brain_money::lines_for`,
  `guide_share`) ;
- poids des ambitions par type (`market_demand::kind_profits`) =
  meilleure ligne du catalogue par type (`brain_d17::kind_profits` :
  lignes cotées sans condition impossible pour tous, type de leur
  compétence de bande, chaînes comprises).

## Tendances

Signaux publics (carnet, exécutions) : pénurie et momentum, score lissé
borné ; bonus de rentabilité pondéré, anti-oscillation par lissage, durées
aléatoires et profils. Les bids des teneurs de marché ne sont jamais de la
demande (`market_demand::signals_from` : liquidité, pas consommation).

## Teneurs de marché (plan marché vague 3, décision Q6, 2026-11-16)

Des comptes DÉDIÉS cotent les deux côtés de TOUS les objets F2P
échangeables, à profit, informations publiques seulement (D22), sans
triche (règle 13) : leur stock vient de leurs deals.
- Univers (`gamedata::f2p::market_universe`) : les 1128 lignes F2P
  échangeables du catalogue du marché moins les 552 billets (`cert_*`,
  échangés dans le carnet de leur objet de base) et les pièces = 575
  objets, un carnet chacun.
- Capacité d'un compte (`lifescape_market::slice_capacity`) : banque F2P
  60 types (`bank.constant ^bank_free_slots`) + sac 28, moins 20 cases
  gardées (pièces 1, trousse permanente 4, nourriture 1, demi-sac 14 pour
  les livraisons), × 80 % de marge = 54 objets. N = ⌈575 / 54⌉ = 11
  comptes. Au plus 49 types de la tranche détenus à la fois
  (`market_maker::MAX_HELD_TYPES` = 55 − pièces − trousse 4 − 1,
  strictement sous la ligne du concierge) : aucun bid n'ouvre un 50e
  type, le concierge ne se déclenche jamais sur le stock du teneur (sa
  tranche est en plus dans la liste gardée du concierge).
- Tranches (`lifescape_market::partition`) ÉQUILIBRÉES PAR CAPITAL : chaque
  objet coûte son lot plafonné (ci-dessous) au capital équilibré
  (`balanced_capital` : point fixe Σ min(lot_i, 10 % × T) / 11, arrondi au
  millier, 100 000) ; d'abord les objets lourds (une unité vaut plus
  qu'un lot), puis les légers, chacun par id croissant vers la tranche de
  plus haut poids (hachage rendez-vous) qui a encore de la place (≤ 54
  objets) sous le plafond de capital de l'étape (capital déjà placé / 11,
  arrondi au millier, + un lot pour les légers), sinon vers la tranche la
  moins chargée qui a de la place. Couverture totale, sans recouvrement,
  déterministe. Stabilité retenue : un objet léger ajouté après les
  autres ne déplace rien ; un objet ajouté n'importe où en déplace peu
  (mesuré sur l'univers réel, 38 ajouts : médiane 3, au plus 26 objets
  déplacés sur 575, < 5 %).
  Besoin par tranche à la cible commune : 98 312 à 102 590 pièces (écart
  4,2 %), 49 à 54 objets. Un compte garde son indice de tranche à vie
  (vie : `profile.maker`).
- Capital cible COMMUN (`market_maker::common_capital_target`,
  `lifescape_market::common_capital_target`) : besoin d'une tranche = un
  lot d'achat (1000 pièces, ≤ 500 unités) sur chaque objet à son ancrage
  public (valeur boutique), chacun plafonné à 10 % du capital ; la cible
  est le plus petit millier T, à partir du capital équilibré, qui couvre
  le besoin de TOUTES les tranches à T : 103 000 pièces, identique pour
  les 11 teneurs (avant : 60 000 à 290 000 selon la tranche).
- Migration (`market_maker::migrate_role`, à chaque chargement de vie,
  idempotente, une ligne de journal) : un rôle écrit avant l'équilibrage
  garde son indice de tranche, sa phase et sa base de P&L, prend la cible
  commune et le nombre de tranches courant ; le contenu de la tranche
  suit la nouvelle partition. Teneur déjà en cotation : réassigné au
  redémarrage, sans perte de stock (ses cotations sur les objets sortis
  de sa tranche sont annulées à la passe suivante, `stale_quotes`, et ce
  stock part par la passe de vente comme tout reste hors tranche ; les
  objets entrés sont cotés à la passe suivante).
- Cycle de vie : le compte naît comme tout bot (`create-user --role
  market_maker`, tutoriel), joue (ambition opérateur `market_maker` :
  échelle de pièces 5 000 → 1 000 000, méthodes d'argent productrices)
  jusqu'au capital cible (pièces live sac + banque + porté,
  `brain_plan::holdings_count`, comparées par `switch_due`), puis bascule
  pour toujours
  (`market_maker::maybe_switch`, `lifescape_planner::become_quoting`).
  `orchestrator economy` et le tableau de bord affichent comme capital
  d'un teneur en phase `earning` CETTE bourse (lue dans
  `run/users/<compte>.json`, « n/a » sans instantané), celui d'un teneur
  en cotation = pièces à la bascule + P&L (2026-11-17 : la phase earning
  lisait 0, bascule + P&L n'existant pas encore). À la bascule :
  achats ouverts et annonces de sa tranche annulés (`role`), nœuds
  abandonnés, but `MakeMarket` = un nœud `market:make` après l'autre (le
  script `market make --post x,z,niveau` se tient à son poste, une case
  de l'anneau de remise de la fontaine de Varrock, mange, revient au
  poste après une livraison). Plus d'ambition, d'équipement, de souhait,
  d'alchimie ; restent la banque, les livraisons, la vente de ses restes
  hors tranche et la vente PNJ (Q3).
- Cotation (`lifescape_market::maker::quote`, passe démon toutes les
  1000 ticks, `market_maker::quote_pass`, motif `market_make`, prix fixe :
  jamais sur la courbe de concession) :
  juste valeur v = prix courant échangé, sinon milieu bid/ask des autres,
  sinon (jamais échangé, M7) le coût de production publié par les guides,
  borné par plafond / (1 + h) où plafond = min(valeur boutique, meilleur
  ask des autres), à défaut plafond / (1 + h) ; AUCUN plancher (décision
  2026-11-18 : « les teneurs doivent s'adapter au marché ») ; lot =
  1000 / v (1..500) ;
  biais de stock r = clamp((stock − lot)/lot, −1, 1), prix de réserve
  p = v (1 − h r) ; bid = ⌊p (1 − h)⌋ ≤ v − 1 ; ask = ⌈p (1 + h)⌉ ≥ v + 1,
  > bid (peut passer sous ce que paie une boutique, exutoire net compris :
  aucun plancher, D2 ci-dessous). h = 4 % (liquide : achats d'autres
  ≥ un lot sur 72 000 ticks), 8 % (mince), 10 % (découverte, quart de
  lot, jamais relevé par un stock bas). Stock haut → bid ET ask baissent ;
  stock bas → les deux montent. Sans demande (échangé, aucun bid d'un
  autre, aucun achat d'un autre depuis 72 000 ticks) : le bid descend de
  10 % par passe jusqu'à 1, le rythme des vendeurs (plus de bid plancher) ;
  un ask du teneur encore invendu au passage suivant baisse aussi de 10 %
  (jusqu'à son bid + 1), quel que soit le dernier prix échangé, le stock au-delà d'un lot part au magasin PNJ
  (Q3, `take_dumps` → plan de vente de `brain_sales`). Plafonds :
  capital engagé par objet (stock à max(valeur, coût) + bid) ≤ 10 % des
  fonds propres, stock ≤ 500 unités, part d'un côté ≤ 25 % de la
  profondeur des autres (seul sur un côté : un lot).
- Simulateur (`sim_maker`, `sim_lifecycle::run_with_maker`, 5 graines,
  40 objets façon constat) : voir `decisions.md` 2026-11-16 vague 3.
- Opérateur : section « market makers » d'`orchestrator economy` et carte
  « Market makers » de la page `economy` (capital, P&L, écart moyen
  coté, part du carnet, stock par objet ; `market_maker_report`).
- Financement (utilisateur 2026-11-17, `orchestrator fund-makers`,
  procédure dans `orchestrator.md`) : les comptes les plus riches de la
  flotte donnent aux teneurs encore en jeu le manque à la cible commune
  (capital = pièces sac + banque, lu comme la bascule), chacun gardant
  une réserve nommée (bids et deals acheteurs engagés, prochain achat
  d'équipement et d'outil, marge 10 % ≥ 5 000) ; répartition gloutonne
  du plus riche vers le plus grand manque (`funding_plan`). Un don est un
  deal de son propre genre (`funding_gifts`) : objet coins, prix 0,
  vendeur = donateur, acheteur = teneur ; il suit toute la remise
  physique (convocation, départs échelonnés, partie absente ouverte,
  `market deliver`, double écran, balayage) mais ne touche ni carnet, ni
  registre, ni exécution, ni bougie, ni fiabilité, ni relist ; son id
  (≥ 10^12) n'a pas de ligne en base, l'état vit dans le daemon et le
  journal `run/funding.jsonl`. Le teneur rapporte les pièces reçues
  (`received`, comparées au montant). Échec typé retenté une fois, puis
  abandonné (section « funding » d'`orchestrator economy`). Ce n'est pas
  de la triche (règles 12-13) : de vrais échanges en jeu entre comptes
  de la flotte, jamais le staff, jamais un ordre au marché.

## Front et base

Page `market` (prix au-dessus des bâtons de volume ; vues 24 h en
bougies de 15 min, 96 créneaux, `res=15m` (demande utilisateur
2026-11-17), 7 j / heure (`1h`), 30 j et 6 mois / jour (`1d`) ; dernier
point temps réel par le WS, replié dans le créneau en cours de la vue
(le quart d'heure en 24 h, `chartRows` de `market.js`) ; carnet +
dernières exécutions ; canvas maison, zéro dépendance). La fenêtre
demandée est recalée sur les bornes des bougies (`web::snap_range` :
900, 3600 ou 86400 s) pour que la bougie en cours reste dedans. Bougies continues, sans trou (règle
utilisateur 2026-11-13) : chaque bougie ouvre à la clôture de la
précédente (haut/bas élargis à cette ouverture), une fenêtre sans
échange est une bougie plate grise à la dernière clôture (volume 0), de
la première exécution connue jusqu'à la fenêtre en cours. Le chaînage est
fait à la lecture côté serveur (`store::candle_chain`, op `history`,
`prev_close` = dernier prix avant la fenêtre) ; la table `candles` garde
les agrégats bruts par fenêtre et par résolution (`15m`, `1h`, `1d` :
`YieldCandleResolution::ALL`), tous repeints ensemble à chaque échange
réglé (`Store::rebuild_all_candles`, une transaction). Les `15m` de
l'historique existant sont reconstruits depuis `executions` par la
migration 7 du store (au démarrage, dans la transaction de migration) ;
une fenêtre sans bougie en cache mais avec des exécutions est
reconstruite à la demande (`candles_or_rebuild`). Le front rechaîne la queue live
(`LifeChart.carryFlat`) et ses créneaux finissent sur la fenêtre en cours
(`LifeChart.liveSlots`). L'anneau des prints (`trades`, `tick`, WS) est
rechargé depuis `executions` au démarrage du daemon. Page rendements (vue mesures, § Rendements) : tableaux activité ×
site × outil × tranche, guides money making et entraînement, nombre de bots engagés
par script (information pour l'opérateur humain uniquement, jamais lue
par les bots). Page `life` (`/api/lives`, `/api/life/<compte>`) : but,
profil, engagement en cours, graphe des tâches (statuts colorés,
méthode choisie et alternatives avec coûts estimés, avancement,
ticks dépensés), historique des issues. Page `economy`
(`/api/economy`) : deals
(réglés, ratés, taux d'échec), top activités par profit/6000 ticks
(guide money précalculé, `web_lives::guide_activities` : vue catalogue
de `guides_store::current()`, mêmes chiffres que la page guides ; les
10 lignes cotées sans condition impossible pour tous, avec famille,
méthode, tranche, confiance ; jamais l'ancienne table `rates_profit`),
teneurs de marché
(tranche, phase, capital cible, capital, P&L, écart moyen coté, part du
carnet, stock), lots 100 % marché (masse monétaire, top holdings et
tendances retirés de la page le 2026-11-17 ; les tendances restent
calculées dans le store et lues par le cerveau). Les bots ne lisent
aucune de ces pages.

Base `lifescape-store` (SQLite, daemon seul) : ordres, deals,
exécutions, bougies, rapports, rendements, fiabilité, tendances.

## PRD3 : économie centrale

- Ventes par défaut : le cerveau liste le surplus échangeable des bots
  inactifs (`brain_sales`, toutes les 600 s) par LOTS (§ Réserve
  vendeur), prix qui marche ensuite avec la demande sans passer sous la
  réserve ; protégés : pièces, nourriture ≤ 100, keep-list du graphe,
  intrants de tout ce que le plan du bot travaillera
  (`brain_sales::planned_methods` : méthodes et alternatives des nœuds
  niveau/argent ouverts, tranche d'un nœud niveau pas encore résolu,
  tranche de chaque jalon niveau et production de chaque jalon produire
  non finis de l'ambition ; bûches d'un futur allumeur, poisson cru
  d'un futur cuisinier, minerai/barres d'un fondeur/forgeron, runes
  d'un sort de combat) et un produit qu'une autre méthode ouverte
  consomme, outils, porté, pièces de l'échelle d'équipement et palier
  suivant, envies. Les produits fabriqués (barres, forgé, artisanat,
  cuisine) sont vendus. Les annonces sans bornes (posées avant un
  redémarrage) sont réadoptées à chaque passe, marchands compris
  (`market_seller::adoption`) : sous la réserve → relevée à la réserve,
  au-delà du lot de demande ou sans coût connu → retirée (stock rendu à
  la banque, la passe suivante liste un lot), au-dessus de l'ouverture
  du jour → descendue à elle, sinon marche jusqu'à la réserve (voir
  § Butin).
- Achats : `market:buy` posé par le cerveau (offre avec plafond) puis
  PARQUÉ (`park_for_fill`, D-SIDE) : l'offre attend au carnet pendant que
  le worker lance le nœud prêt suivant, sinon une fenêtre d'argent de
  1500 ticks (`brain_filler`, voir Remplissage ci-dessous) ; jamais un worker inactif ;
  à côté d'une production, offre permanente (D-B) annulée quand le nœud
  aboutit.
- Remplissage (plan équilibre étape 3, 2026-11-19 ; constat : 20 % du
  temps de la flotte, dont 52 % de bûches d'if restées à 1 pièce par
  millions, choisies sur une liste fixe sans le guide) : la fenêtre
  d'argent d'une attente choisit comme un nœud d'argent normal
  (`brain_filler::pick_window`). Le cerveau publie les lignes du guide
  d'argent du bot (`brain_money::publish` : profit de chaque ligne relu
  AU CHOIX sur la demande partagée, réclamations des autres comprises,
  § Tableau des commandes), puis `money_pick` tire avec sa graine propre
  (`seed_for`, nœud `fill-<id>`, compteur de tirages). Nouveau pour le
  remplissage : il peut aussi ALCHIMER son stock libre (lignes `alch:`
  du guide, et `brain_alch::publish` pour le classement statique), ou
  transformer son stock libre (cuire, fondre… : recette sur stock),
  jamais ce que le bot garde (équipement, outils, intrants de son plan,
  objet de l'achat en attente). Le choix est loggé et gardé en mémoire
  sous le type `filler` (`brain_picks::record_filler`), dans une
  réserve à part de 20 (`FILLER_PICKS_CAP`) : il ne pousse jamais dehors
  les choix des vrais nœuds (40, `PICKS_CAP`) ; section « choix des
  bots » d'`orchestrator economy`, ligne `filler`. Une récolte dont la
  demande restante est nulle ne gagne plus rien : elle n'est pas une
  ligne, donc jamais tirée. Seules les lignes qu'une fenêtre travaille
  seule ET tout de suite restent (`window_works`) : classe 0 de
  `money_pick` seulement (outils en main, nourriture en main là où le
  spot mord : un combat sans nourriture s'arrêterait `food_blocked`
  après la banque ; une ligne dont l'outil reste à obtenir bloquerait le
  worker toute l'attente) ; jamais un lot 100 % marché (ses achats sont
  des nœuds du graphe qu'une fenêtre ne pose pas) ; jamais une
  compétence d'un remplissage qui vient d'échouer (sinon un guide de
  cette seule compétence ne laisserait aucun travail, « no filler » pendant
  500 ticks). Aucun guide publié ou aucune ligne tirable : classement
  statique comme pour tout nœud d'argent (docs/planner.md, R7), loggé
  (« no money guide line a window works now (N kept): static money
  method … »). Une réclamation de remplissage sur une recette sur stock
  est bornée par ce que la fenêtre fabrique à son rendement mesuré
  (`run_units`), jamais tout le lot. Une tentative refusée n'est pas
  relue à chaque passe : le compte attend `FILLER_REFUSAL_TICKS` (50
  ticks) avant la suivante, un lancement efface l'attente. Inchangé : la
  fenêtre de 1500 ticks, l'étiquette `filler:`, les bans (`steer_for_work`,
  hors compétences des remplissages qui viennent d'échouer), la
  réclamation au tableau des commandes et sa libération au rapport,
  l'interruption pour une livraison, la lecture du rapport
  (`fold_filler_report`). Un refus est typé (`FillerRefusal` : rien de
  travaillable hors bans, nœud bloqué, aucune méthode) et loggé.
  Affluence (2026-11-19, après le lot 3 : 39 % du remplissage au
  charbon, demande réelle de ~3 100 charbons à 88-101 pièces, rocs de
  Barbarian Village « contended » 38 fois et Wilderness 19 fois en 2 h) :
  le remplissage lit bien la foule de la flotte (`site_crowd`) et publie
  sa réclamation avant le choix suivant ; la cause était la capacité d'un
  champ de rocs comptée en rocs (4 sièges pour 4 rocs de charbon qui
  repoussent en 100 ticks). Elle compte désormais les mineurs que les
  repousses nourrissent (docs/planner.md, Contention) : un deuxième
  remplissage ne tire plus des rocs qu'un premier vide déjà, il mine
  ailleurs. Coût (`filler.launch` 27 → 212 ms CPU par appel après le lot
  3) : la publication du guide relisait les avoirs du bot ~270 fois (copie
  de l'instantané live et deux requêtes des verrous à chaque fois) ;
  lecture unique par publication (`brain_plan::Holdings`), ce que le bot
  garde lu une fois pour l'alchimie et l'argent (`publish_window`),
  `money_launchable` mémorisé : mêmes lignes, mêmes choix (banc
  `cpu_bench_tests::filler_bench` sur une copie : 260 → 54 ms CPU par
  choix).
- Équipement : échelle par paliers (§ Équipement par paliers) ; les
  envies (`brain_wishlist`) ne portent plus que les outils pour les buts
  mêlée/non combattants (plafond 25 % du portefeuille par outil), et
  l'équipement des buts distance/magie (50 % partagés) ; une offre au
  repos garde sa marche (`market_reprice::keep_bid`), seul son plafond
  suit le portefeuille ; jamais vendues.
- Pièces comme objectif : un achat non couvert crée `have_coins`, résolu
  d'abord par les PNJ qui lâchent des pièces (hommes ~8,2/kill, gobelins
  ~2,2, tables de drop F2P : seule entrée de pièces sans acheteur, les
  magasins n'achetant jamais), puis la méthode d'argent la plus rentable
  (rates par script) ; le choix de site redescend la liste si le niveau
  de combat manque.
- Intrants des skills de transformation : un `blocked{missing}` (cuisinier
  sans poisson cru, allumeur sans bûches, fondeur sans minerai) crée une
  obtention dimensionnée à la charge d'inventaire (`planner::need_count` :
  27 intrants, 13+13 pour le bronze ; un outil = 1 ; une obtention de N
  barres demande N × l'intrant de la recette ÷ les chances de succès :
  2 minerais de fer par barre de fer, `Way::success` 0,5 lu dans
  `smelting.rs2`), résolue marché
  d'abord ; la progression de niveau remet le compteur de blocages à zéro
  (une charge par blocage est le rythme normal).
- Demande (2026-11-13) : `market_demand::signals()` (offres d'achat au
  repos par objet : nombre, acheteurs, quantité non servie, meilleure
  offre, âge, poids) et `kind_profits()` (guide money, `brain_d17`)
  nourrissent les ambitions (voir `docs/planner.md` § Ambitions) ; lecture seule.
- Couverture : pièces et stock en banque comptent (banque connue gardée
  par le SDK après fermeture, voir `docs/protocol.md`) côté cerveau
  (`holdings_count`) et registre (`market_service::ledger_holdings`).
  Côté cerveau, le stock verrouillé par les propres ventes/deals vendeur
  du bot (`locks_for`, les verrous poussés aux workers) n'est PAS détenu :
  `holdings_count`, outils portés (`carried_tools`), base des quotas
  (`brain_locks`, 2026-11-13 : b3gybcev, marteau en vente lu « détenu »,
  forge bannie). Les outils de travail (haches, pioches, filets, cannes,
  appât, tinderbox, marteau, burin, aiguille, cisailles, couteau) ne sont
  jamais mis en vente et leurs annonces existantes sont annulées par la
  passe de ventes (jamais réadoptées).
- Demande vue par un bot (jalons demande, buts d'appoint, tirages) : les
  offres de TOUS les autres comptes, jamais les siennes
  (`market_demand::signals_for`) ; l'affectation de flotte lit la demande
  globale.

## Équipement obtenable maintenant (2026-11-18)

Un bot marché ne vise que les pièces obtenables MAINTENANT
(`gear_plan::obtainable_now`) : un ask au carnet, une boutique que ses
points de quête ouvrent, ou une voie de fabrication dont un bot de la
flotte a le niveau (`brain_gear_fleet`, niveaux relevés à chaque passe
d'équipement, staff exclu ; le plan attend 75 % de la flotte relevée
après un démarrage du daemon). Live : felix_rook (défense 76) enchérissait
sur un rune kiteshield que personne ne vend ni ne forge pendant que 529
mithril kiteshields restaient invendus.

Exception, les commandes (2026-12-04, `brain_gear_orders`) : aucun forgeron
ne montait au-delà de 90, car personne ne demandait une pièce que personne
ne sait faire (jambières, cotte, boucliers en rune : forge 93 à 99) et seule
une offre d'achat fait monter un producteur. Un emplacement que le plan ne
couvre pas (le bot a déjà le meilleur disponible) peut donc COMMANDER une
meilleure pièce que personne ne fait encore, si un fabricant de la flotte
atteint son niveau dans la même fenêtre que celle où un producteur accepte
une offre (`gear_plan::orderable`, `DEMAND_REACH_LEVELS` = 10 niveaux
au-dessus du meilleur niveau de la flotte). La commande est payée avec
l'argent que le plan laisse libre (budget moins le prix attendu de ses
achats) ; c'est une simple offre d'achat, jamais un pas : dès qu'une mise
en vente apparaît, la pièce est obtenable maintenant et le plan normal la
prend. Le cas felix_rook reste protégé : le bot achète d'abord ce qui
existe, et une pièce qu'aucun fabricant n'atteint n'est pas commandée.

Une commande attend son fabricant des jours ; elle ne doit donc pas tomber
pour ce qui ne dure que quelques minutes (2026-12-04, 246 commandes
retirées en 10 h 40, dont 170 avec les autres offres d'équipement du bot à
la même seconde). Chaque style de combat (mêlée, distance, magie) garde
ses propres commandes : quand un objectif fait passer le bot à un autre
style, les commandes des autres styles restent voulues, comme
l'équipement qu'il garde à un changement d'objectif (`kept_orders`). Elles
sont lues dans le carnet d'offres (les offres d'équipement du bot sur des
pièces que son style actuel ne choisit jamais), pas dans la mémoire du
démon : un redémarrage vidait cette mémoire et faisait tomber, 30 min plus
tard, les commandes de tous les bots partis sur un objectif d'un autre
style (18 commandes rune le 2026-12-04 à 12:08-12:15). Un
creux d'argent passe par le lissage du plan tenu, comme tout budget
d'équipement, au lieu d'annuler la commande sur-le-champ.

Un seul budget d'équipement pour toutes les offres d'un bot (2026-12-04,
`brain_gear_orders::one_budget`) : les pièces du plan et les commandes de
tous les styles se partagent la même moitié de l'argent libre, chacune au
prorata de son prix attendu, jamais sous ce prix. Avant, le plafond d'une
pièce du plan était sa part du budget entier et celui des commandes la part
du budget moins le seul prix ATTENDU des pièces du plan : un bot qui voulait
une cape bleue à 19 pièces pouvait monter jusqu'au budget entier sur la cape
ET sur ses commandes, soit tout son argent libre (hill_eric : 2 215 170 sur
la cape, 2 215 150 sur les commandes). L'argent tenu par une offre
d'équipement manquait alors à l'objectif du bot : 16 bots bloqués faute
d'argent en une heure, dont jane_95, forgeronne en montée vers le bouclier
rune, avec 4,7 M dans ses offres d'équipement et 996 pièces pour acheter
ses barres d'acier. Une offre au-dessus de son nouveau plafond est baissée
au passage suivant (`keep_bid_from`), y compris les offres déjà posées.

Une seule mesure de « la meilleure pièce d'un emplacement » (2026-12-04,
`gear_choice::plan_for_frame`) : le script qui équipe le bot et la
protection contre la vente (`kept_gear`) classent les pièces au score à
plat du style ; le plan, lui, les classait au modèle de combat. Il
demandait donc des pièces que le bot ne portait jamais (une amulette de
défense pour un mage qui a l'amulette de magie) : la vente du surplus la
revendait, le plan la redemandait, environ 200 pas par heure pour les
amulettes et les gants. Le plan ne propose plus qu'une pièce qui bat au
score à plat celle que le bot a déjà ; seule l'arme de mêlée reste au
modèle de combat, comme dans le script d'équipement.

## Équipement par paliers (2026-11-13)

Remplacé le 2026-11-14 pour le CHOIX des pièces par § Équipement : le
meilleur abordable (tous les emplacements à la fois) ; les mécaniques de
pas (`insert_gear_step`, retrait des pas morts, `next_ready`) restent.

Règles pures dans `planner/src/gear_ladder.rs`, câblage `brain_gear.rs`
(une passe par compte toutes les 60 s, bots non Iron, but mêlée ou non
combattant).
- Paliers bronze → fer → acier → mithril → adamant → rune (F2P,
  forgeables) ; le noir compte comme l'acier s'il est possédé mais n'est
  jamais un palier (pas de recette : objet marchand D-A).
- Emplacements dans l'ordre : arme (cimeterre, sinon épée longue), corps
  (plastron, sinon cotte), jambes (jambières, sinon jupe), casque
  (heaume, sinon casque moyen), bouclier (kite, sinon carré).
- Le palier visé est le SUIVANT de ce que le bot possède (sac, banque,
  porté) dans le premier emplacement que ses niveaux ouvrent (attaque
  pour l'arme, défense pour l'armure, verrou de quête → famille
  suivante) ; jamais la meilleure pièce absolue.
- Plafond = `GEAR_SHARE_PCT` = 50 % du portefeuille LIBRE (sac + banque
  moins ce qu'engagent les autres achats au repos du bot, prix × reste,
  ouverts ou partiellement appariés : `brain_gear::free_coins`) ; même
  règle pour les envies (25 % par outil) et les achats du graphe (le
  `have_coins` qu'ils déposent rajoute l'engagé à la cible) : chaque plafond
  se prend sur ce que les autres laissent, plus jamais sur tout le
  portefeuille à chaque fois (revue 2026-11-13) ;
  un seul palier à la fois, il monte avec les pièces ; l'autre moitié
  reste aux intrants, outils et achats du graphe.
- Décision (`gear_move`) : pièce possédée non portée → nœud
  `equip_best` seul (une fois par heure et par pièce) ; vendeur au
  carnet ou portefeuille trop mince pour enchérir → nœuds
  `obtain_items` (marché seul, jamais `shop:buy`) + `equip_best`
  (marqueur `gear:ladder`), lancés avant le nœud suivant du but
  (`next_ready`) : un ask ≤ plafond est pris, un ask plus cher bloque en
  `missing:coins:<2×ask>` → `have_coins` (hommes, gobelins, puis la liste
  de sites) ; aucun vendeur → offre permanente D-B (`keep_bid`) à la
  référence, qui monte jusqu'au plafond pendant que le bot continue son
  but.
- Un palier mort (un nœud de sa chaîne abandonné) est retiré à CHAQUE
  passe de lancement, avant `graph_state`, quel que soit le style du but
  (`gear_ladder::withdraw_dead_steps`) : jamais un but clos `stuck` ni une
  compétence bannie pour une cause d'équipement. Un but qui quitte la
  mêlée annule ses offres d'échelle (ses envies distance/magie restent).
- Un palier dont le vendeur a disparu au moment de résoudre (et
  portefeuille suffisant), ou abandonné, est retiré du graphe
  (`lifecycle::withdraw_gear_step`, historique `gear_withdrawn`, ids
  jamais réutilisés) : un palier ne bloque jamais le but.
- Les offres sur d'autres pièces portables (ancien palier, anciennes
  envies « meilleur équipement ») sont annulées ; les pièces gardées
  (meilleure portable par emplacement et paliers supérieurs, palier
  visé) ne sont jamais vendues, les paliers inférieurs le sont.
- Limites connues : distance/magie gardent les envies ; les Iron n'ont
  pas d'échelle (achat au marché uniquement).

## Prix par l'offre et la demande (2026-11-13)

1 pièce n'est que le prix d'amorçage public. Règles
(`lifescape_market::zip`, `market_reprice`) : ouverture à la référence
échangée (VWAP 24 h → dernier print), `2 × réserve` sinon, puis un pas
de 5 % (≥ 1) par fenêtre de 2000 ticks selon les exécutions de la
fenêtre (voir § Market). Un vendeur qui ne vend pas descend jusqu'à sa
réserve (son propre coût, § Réserve vendeur) et y reste ; un vendeur
qui vend monte ; un acheteur qui n'est pas servi monte jusqu'à ce que
son portefeuille paie. Le prix suit donc la masse monétaire : plus de
pièces → plafonds plus hauts → prix plus hauts.

## Réserve vendeur, mémoire des fills, anti-dumping (2026-11-14)

Constat 2026-11-14 : 104 carnets actifs sur 117 à 1 pièce, 84 % des
deals à 1, masse monétaire ×25 en 11 h. Causes : plancher vendeur =
référence/2 avec référence = VWAP 24 h pondéré en quantité (un gros dump
abaisse le plancher : saule 13 → 6 → 2 → 1) ; objets jamais échangés
ouverts à 1 ; stock de revente des marchands (rôle supprimé en vague 3)
relisté à la référence (ryan_park : 81 % du côté vente à 1) ; lots
entiers jetés d'un coup.

Toutes les entrées sont les données PROPRES du bot (ses rapports, ses
fills) ou publiques (carnet, prints) ; jamais l'état privé d'un autre.

- Réserve (`brain_reserve`) = ticks qu'une unité a coûté AU BOT × ses
  pièces par tick, arrondi au supérieur (≥ 1). Ticks par unité mesurés
  sur ses 200 derniers rapports : les ticks d'un rapport sont partagés
  entre ses lignes de farm (`produced`, `loot`, `ground_spawn`, pièces
  ramassées) au prorata `quantité × valeur de jeu` (pièces à 1) ; un
  rapport de récolte ou de production donne tous ses ticks à son
  produit, un rapport de combat sa part de butin à chaque drop. Une unité
  fabriquée ajoute les intrants qu'elle a mangés (lignes `consumed` de
  ses rapports, même partage, `measured_inputs_per_unit`), chacun à SON
  coût propre (ticks mesurés × pièces par tick + ses propres intrants,
  3 niveaux, sinon a priori, jamais sous son dernier prix d'achat ;
  `OwnCosts::unit_cost`) : casque de fer = ses ticks + 2 barres, une
  barre = ses ticks de fonte + son minerai. Non
  mesuré : l'estimation du planificateur (`est_ticks` / quantité d'une
  alternative de farm d'un nœud d'obtention du graphe du bot), sinon le
  taux de démarrage à froid du script (`rates_service::prior_for`).
  Pièces par tick : la valeur du temps du bot (D1, la seule du
  cerveau depuis le lot 5 du plan équilibre, 2026-11-19 :
  `brain_d17::coin_rate`, lue AVANT de verrouiller le store et passée à
  `OwnCosts::load`), jamais sous `market_fit::MIN_COIN_RATE` (0,1, le
  plancher du coût unitaire de `bid_response` : le temps n'est jamais
  gratuit ; saule à 43,6 ticks → 5 pièces). L'ancien second taux
  (meilleure méthode propre au dernier prix de vente) est supprimé. Un objet ACHETÉ coûte au moins son propre dernier prix
  d'achat. Plafond partagé avec la réponse aux offres : la réserve ne
  dépasse jamais le coût de FABRICATION que `bid_response` donne au bot
  (`bid_response::production_cost` = chemin « make » de `unit_cost`,
  pièces + ticks × taux du bot (sa valeur du temps mesurée, D1,
  `brain_d17::coin_rate`) ; calculé une fois par passe
  par `brain_bids::production_costs_for`, mêmes niveaux, bans, quêtes,
  rendements et carnet que le tirage), arrondi bas, ≥ 1 : un quota compte
  les bids au-dessus de ce coût, le producteur ne garde donc jamais le
  stock que ces bids achèteraient. Butin (`loot`, `ground_spawn`,
  `drop`) : coût nul, réserve `Found` à 1 (§ Butin) ; aucune trace
  propre : coût de fabrication si le bot sait le faire, sinon trouvé.
- Ouverture (`zip::seller_open`) : référence échangée (ou meilleur bid
  plus riche) ; objet jamais échangé : `max(meilleur bid, 2 × réserve)` ;
  jamais sous la réserve ; ramenée à 5× d'une référence échangée (bande).
- Mémoire des fills (`market_seller`, `Engine::own_sells` + `deals`) :
  après une vente RAPIDE (servie ≤ `FAST_FILL_TICKS` = `PATIENCE_TICKS`
  = 2000 ticks après la mise en vente, soit dans la première fenêtre,
  avant tout pas de descente, durée mesurée
  depuis `QuoteBounds::listed_wall` ; un ask qui croise un bid à l'arrivée
  = 0), le lot suivant ouvre à ≥ 105 % de ce prix. Après redémarrage le
  prix revient du store (deals non échoués du bot), la vitesse non (pas
  de hausse). Une offre d'achat ouvre à son propre dernier prix d'achat
  (`remembered_bid`), l'ask couvert restant pris d'abord.
- Anti-dumping : un lot = `market_fit::sale_lot` (bids des AUTRES
  comptes + volume 24 h, au moins 28, plafonné au stock libre ; une
  seule règle avec la réponse aux offres) ; le reste reste en banque, le
  lot suivant part quand le précédent n'a plus de ligne au repos
  (vendu). Jamais sous la réserve, jamais d'expiration qui brade. Ce que
  le plan du bot consommera n'est pas du surplus : jalons ouverts de
  l'ambition par `market_fit::own_use_items` (`cleanup_keep`), nœuds
  ouverts du graphe par `brain_sales::planned_methods` (tranche d'un nœud
  niveau non résolu, runes d'un sort de combat). Mêmes règles pour le
  `market sell` et le `market cleanup` des workers (op `seller_quote`,
  niveaux live lus au superviseur pour le plafond de fabrication).
- (Marchands : cotation de revente supprimée en vague 3, remplacée par
  les teneurs de marché, § Teneurs de marché. La tranche d'un teneur qui
  cote n'est jamais relistée par `maybe_list_surplus`.)
- Coût CPU du repricing (2026-11-14, ~55 amends/s et ~10 000 lignes de
  log en 3 min après le redémarrage) : patience 2000 ticks (était 200) ;
  un ordre dans sa fenêtre est sauté avant toute lecture du store ; un
  ordre parqué à une borne (réserve, plafond) ferme sa fenêtre sans
  amend ni log ; une référence lue une fois par objet et par passe ; les
  amends d'une passe partagent une transaction (`Store::begin_batch` /
  `commit_batch`) ; une ligne de synthèse par passe (`market-reprice: N
  moved, P at a bound, R refused`). Adoption idempotente : un ordre
  adopté (ou relevé, retiré) une fois n'est jamais repris
  (`Engine::adopted`, `market_reprice::handled`), une ligne de synthèse
  par compte et par passe.
- Plafond acheteur (décision utilisateur) : le plafond « juste »
  `min(pièces/qté, max(3 × réf, 20))` est retiré
  (`resolve_obtain::bid_ceiling` = pièces / quantité) ; aucun plafond lié
  à la richesse.

Simulations hors ligne (`market/src/sim_demand.rs`,
`orchestrator/src/economy_sim_tests.rs`) : un acheteur (plafond 60)
fait monter son offre depuis 1 ; le producteur (intrants 20) démarre
dès que l'offre couvre ses intrants et vend avec marge ; un ask servi à
chaque fenêtre monte de 1 à ~10 (ce que paient les acheteurs), servi une
fenêtre sur trois il reste plus bas ; une surabondance reste à ~1. Bout
en bout : cimeterre de fer (2 barres à 15), combattant à 200 pièces
(plafond 100) → le forgeron vend à 31, marge positive ; à 40 pièces
(plafond 20 < 30) aucune production tant que `have_coins` ne porte pas
le portefeuille à 62.

Crochet de production (`planner/src/profit.rs`, pour les ambitions et
les producteurs) : `chain_profit(objet, prix, unités_par_6000)` →
`ChainProfit { way, sale_price, inputs, input_cost, margin,
units_per_6000, profit_per_6000 }` ou une erreur typée
(`NotProduced`, `MissingSalePrice`, `MissingInputPrice`, `BadYield`).
`prix` = prix marché par nom debug : celui de l'objet (meilleur bid au
repos si un acheteur attend, sinon la référence) et de chaque intrant
(référence, ou meilleur ask s'il faut l'acheter) ; jamais un prix de
magasin. Rendement = rates mesurés (`task_yields`) ou estimation de
démarrage. La meilleure recette dont tous les intrants ont un prix est
retenue ; les intrants récoltés soi-même sont comptés au prix de marché
(coût d'opportunité). `profit_per_6000 > 0` avec une offre au-dessus de
`input_cost` = signal de produire (entraîner le skill, acheter les
intrants).

## Producteurs qui répondent aux offres (point 7, 2026-11-14)

À un tirage de but (`brain_succession::draw_next`) où l'ambition ne peut
pas être travaillée maintenant (jalon mis de côté sur un achat, tous les
jalons bannis ou au repos, aucun jalon à tirer ; le jalon tirable passe
TOUJOURS d'abord, 2026-11-24, `brain_draw_order`), le cerveau lit le carnet PUBLIC (`brain_bids` : ordres au repos du moteur,
ses propres offres exclues, volume 24 h des exécutions) et demande au
planner (`planner/src/bid_response.rs`, pur) s'il existe une offre
d'achat que ce bot sait fabriquer avec profit :
- Coût unitaire (`unit_cost`, récursif sur la recette, 3 niveaux) : le
  moins cher de ACHETER (asks au repos qui couvrent la quantité) et
  FABRIQUER (jambe de production praticable MAINTENANT : niveau atteint
  et compétence non bannie, quête faite, outils détenus ou achetables —
  ask au repos, ou magasin PNJ si D-A l'autorise —, site hors guilde ;
  ses ticks = 6000 / unités par 6000, mesurées sinon a priori, sinon 600
  fabrication / 200 récolte ; chaque intrant à SON coût unitaire). Un
  stock détenu coûte ce que sa vente rapporterait (meilleur bid public)
  et aucun temps. Total = pièces + ticks × taux du bot.
- Taux du bot (`brain_bids::bot_rate` → `brain_d17::coin_rate`) : ce
  que son travail a réellement rapporté par tick sur 12 h (D1, § Valeur
  du temps : le gain réel mesuré), la moyenne mesurée de la flotte sans
  mesure propre, plancher 0,1 pièce/tick (le temps n'est jamais
  gratuit). Avant le 2026-11-19 : son D17 / 6000.
- Profondeur : bids qui paient plus que le coût total ; moins les asks au
  repos à ≤ 125 % du meilleur bid (offre déjà en route : ces vendeurs
  descendent vers les bids) ; moins le stock libre du bot (il le vend
  sans fabriquer) ; le bot en prend la MOITIÉ (`PRODUCER_SPLIT`, arrondi
  haut, ≤ 100). Revendre l'objet acheté n'est pas produire (marchands).
- Règle de score : taux brut = (revenu des bids pris − pièces dépensées)
  / (ticks de production + trajet réel du lot, § Rentabilité de tout le
  marché ; l'ancien forfait de 800 ticks par réponse est retiré). L'offre
  passe DEVANT l'ambition si ce taux ≥ le taux propre du bot (aucune
  marge : `BID_PREEMPT` retiré le 2026-11-18) et si le net après le temps ≥ 50 pièces
  (`BID_MIN_PROFIT`). Entre plusieurs, le meilleur taux, incliné de
  ±15 % par un mot propre au bot et à l'objet.
- Son métier seulement (2026-11-20, `planner::bid_trade`, mesure
  00:15-01:15 UTC : 60 bots sur 63 hors teneurs sur une réponse, le gain
  mesuré de chacun (D1, 0,1 à 1 pièce/tick) battu par presque tout lot ;
  runiers sur des barres de mithril, prêtres sur des haches de mithril,
  cuisiniers sur des runes d'eau ; cuisine, prière, feu 0 % du temps ;
  minage, fonte, forge 51 %) : un bot dont l'ambition suit le besoin ne
  répond qu'aux objets que la compétence PRINCIPALE de son ambition
  fabrique (`ambition_catalog::serves` = 1 : son échelle les liste ou sa
  compétence principale les fait en une étape) : forgeron barres et
  armures, mineur minerai, cuisinier plats cuits, runier runes, artisan
  bijoux et poterie, mage enchantements. Prêtre, allumeur, archer,
  guerrier ne fabriquent rien : aucune réponse, ils s'entraînent et
  ACHÈTENT ce qu'ils brûlent. Exceptions (D3) : Zezima, N0valyfe,
  Yogosun, les sortes sans métier (teneur, overall, généraliste,
  alchimiste), une vie sans ambition : tout le marché. L'arbitrage
  marchand (D2) est une autre voie, ouverte à tous. État existant : un but
  `bid:` ouvert hors du métier est rendu au passage suivant
  (`brain_bid_release::release_off_trade`, après le nœud en cours, sans
  ban ni mise à l'écart, historique `bid_off_trade:<origine>`, log
  `bid:<objet> given back: off the <sorte>'s trade`), le tirage suivant
  libère réclamation, achats et places et revient à l'ambition.
- Pendant une attente, tout le marché (l'hybride, 2026-11-20, mesure
  01:36-02:36 UTC après la règle du métier : les consommateurs achètent,
  personne ne vend, remplissage 37 % au lieu de 16 %, transformation 5 %
  au lieu de 29 %) : un but d'ambition (jalon) dont le seul travail prêt
  est un achat posé qui attend depuis au moins une fenêtre de
  remplissage (`FILLER_TICKS` = 1500 ticks), sans nœud en cours, est mis
  de côté si un lot de N'IMPORTE QUEL métier paie maintenant
  (`brain_wait_answer`, `brain_bids::whole_market_lot`) : travail du but
  abandonné sauf les achats postés (ils restent au carnet), lien au jalon
  retiré avant la clôture (jalon ni fait ni bloqué), tirage sur tout le
  marché (`draw_next_with(.., true)`), réponse marquée
  `wait_answer:<origine>` (jamais rendue comme hors métier,
  `bid_trade::drawn_while_waiting`). Le tirage suivant revient à
  l'ambition : l'achat laissé au carnet par le but mis de côté ne tient
  pas le graphe ouvert (`lifecycle::earlier_wait` : nœud sous le plancher
  du but courant, dernière entrée `awaiting_fill` ; `graph_state` le
  compte comme fini), ni ne déclenche une nouvelle mise de côté (seuls
  les achats du but courant comptent) ; un jalon de niveau reprend aux
  niveaux vivants, un jalon de production est crédité de ce que son but
  a fait depuis le tirage (`bid_trade::credit_made`, stock tenu au
  tirage exclu) et ne redemande que le reste (`goal_for_milestone`). Aucun lot : le
  remplissage comme avant. Log `milestone mX waits on a buy, set aside
  for a market answer`.
  Sites pleins (mesure 08:43-09:43 UTC après l'hybride : remplissage
  30 %, 13 mineurs sur l'or et l'adamantite, chaque rocher occupé, une
  heure de remplissage par refroidissement) : un nœud du but courant
  qui attend un refroidissement (`cool_wait:`, chaque site plein ou
  refroidi, `cooldown::waiting_nodes`) déclenche la mise de côté tout de
  suite (le refroidissement, 6000 ticks, dépasse la fenêtre). Un but
  secondaire (`side:`, jalons bannis) se met de côté comme un jalon.
- Étalement (sans état d'un autre bot) : un bot ne répond à un objet que
  dans une fenêtre de 6000 ticks sur deux choisie par son mot
  (`answers_now`, rotation par fenêtre) ; avec la moitié de la
  profondeur par producteur, les bots capables ne se ruent pas tous sur
  le même carnet.
- Places et achats réservés (2026-11-20, mesure 22:20-23:20 UTC après
  ce3dfdf : 59 bots sur 74 sur une réponse, 7 sur le mithril à une place
  par champ, 14 sur 51 amulettes de pouvoir pour 6 diamants bruts en
  vente, 41 % du temps en remplissage) : une jambe de récolte sur un site
  à places limitées (`combat::site_capacity` : rocs, arbres, pêche) ne
  compte que si un site ouvert a une place libre, places prises = les
  bots qui y travaillent (dernier lancement) ET ceux qu'une autre réponse
  y a engagés (`Producer::seats`, `market_value::leg_site_seated`) ; tous
  pleins : pas de jambe, pas de réponse. La réponse choisie publie ses
  places (`site_crowd::engage`, comptées aussi par les choix de site de
  la résolution, une fois par bot) et ce qu'elle ACHÈTE aux asks au repos
  (`market_claims::claim_purchases`, `Opportunity::purchases` : unités
  achetées par unité × lot) ; les réponses suivantes lisent ces asks
  retirés, les moins chers d'abord (`MarketReader::live_answering`,
  `BookView::without_bought`). Même vie que la réclamation du lot :
  tirage suivant ou expiration. Les plafonds de prix (réserve vendeur,
  valeur d'un achat) lisent le carnet sans ces réservations et le coût de
  fabrication sans les places. Les outils achetés au marché pour le lot
  (hache, pioche, marteau sur un ask) sont réservés aussi, une fois par
  lot (`UnitCost::bought_once`). Un achat qui arrive rend sa part : un
  remplissage partiel réduit la réservation (`purchase_landed`), le
  besoin atteint la clôt (`purchase_done` depuis
  `brain_market::cancel_open_buys`) : les asks achetés ont quitté le
  carnet, jamais comptés deux fois.
- Sites refroidis et réponses rendues : les sites que CE bot a
  refroidis pour la méthode (joueurs sur place `contended:`, échecs) ne
  servent pas une réponse (`leg_site_seated(…, avoid)`, comme à la
  résolution) ; un objet dont le bot a rendu la réponse depuis moins de
  `BID_SHUN_TICKS` = 3 × 6000 ticks n'est pas repris
  (`bid_release::shunned_items`, historique `bid_released:`) : un bot
  bloqué à chaque fois sur un blocage que les places de la flotte ne
  montrent pas (vrais joueurs) n'y perd au plus que 6000 / (6000 +
  18 000) = 25 % de son temps, sous la part de remplissage de référence
  (26 %).
- Redémarrage et fin de rôle : places, réclamations et achats vivent en
  mémoire. Au premier passage après un redémarrage, un but `bid:` ouvert
  sans place engagée réengage les places que son lot prend maintenant
  (`brain_bid_release::reengage_after_restart`, une fois par compte, log
  `re-engages its seats after a restart`). Le passage en teneur de
  marché (`market_maker::maybe_switch`) libère tout
  (`brain_bid_release::free_board`) ; `close` et `unload` ne libèrent
  rien (le but `bid:` continue à la reprise, les réservations expirent
  sinon d'elles-mêmes).
- Réponse rendue (`brain_bid_release`, règle pure
  `planner::bid_release`) : un nœud du but `bid:` qui attend toutes ses
  méthodes refusées (`cool_wait:`, `full:`/`cooled:`) depuis
  `BID_WAIT_RELEASE_TICKS` = `COOL_TICKS` (6000 ticks : un
  refroidissement complet, puis la relecture des places à son terme les
  a trouvées encore pleines), sans travail entre-temps (seulement
  attentes, lancements `contended`), rend la réponse : travail du but
  abandonné (`abandon_goal_work`), but clos sans ban (`succeed_goal`
  non bloqué), historique `bid_released:<origine>|<nœud>|<ticks>`, le
  tirage suivant libère réclamation, achats et places et revient à
  l'ambition (méthode refroidie : la même réponse n'est pas reprise). Log
  `brain <compte>: bid:<objet> given back: nX waited N ticks on refused
  sites (>= 6000), no ban; …`. Un but de jalon attend toujours. Lot à
  plusieurs nœuds (un intrant récolté et une fabrication, ou deux
  récoltes) : UN nœud qui attend au-delà du délai rend toute la réponse,
  même si un autre nœud du but a déjà avancé ou travaille encore : un
  nœud en cours d'exécution est attendu (son rapport d'abord), puis la
  réponse est rendue au passage suivant ; les achats déjà postés, les
  étapes d'équipement et le concierge restent ; le stock déjà produit
  part par la vente par défaut. Sans l'intrant bloqué le lot ne se livre
  pas, et attendre garderait sa réclamation contre les autres
  producteurs.
- But : `GoalKind::Produce{objet, N}` (jambes de production seules,
  intrants par les sous-tâches, marché d'abord), origine `bid:<objet>` :
  aucun jalon, ambition intacte, le tirage suivant la repèse. Log
  `brain <compte>: answers bids: produce N <objet> (best bid …, unit …
  coins + … ticks, … coins/tick vs own …, net …; plan)`. Le produit fini
  sort de la keep-list et part par la vente par défaut (`brain_sales`,
  ouverture au meilleur bid, pas de 5 % ensuite).
- Iron : jamais.

## Saturation et usage propre (« les bots jouent comme des joueurs », 2026-11-14)

`planner/src/market_fit.rs` (pur, carnet public + état du bot) :
- `saturation_factor(vue, lot)` = (profondeur des bids + volume 24 h) /
  (asks au repos + lot), borné [0, 1] ; 1 sans ask (le premier vendeur
  fixe le prix) ou sans donnée. Lu par `bid_response` (ce qu'un lot
  ajoute à un carnet) ; les méthodes d'argent n'appliquent plus ce
  facteur (2026-11-17) : leur profit est leur ligne du guide money, qui
  valorise déjà le volume absorbé (D12 : le prix courant ne vaut que pour
  le volume de ses 5 derniers fills, puis bids, PNJ, sinon 0).
- `own_use_items(ambition)` : ce que les jalons ouverts du bot
  consommeront (chaque tranche d'un jalon de niveau, de son niveau live à
  la cible, `sizing::tranche_consumption` : bûches de l'allumeur, poisson
  cru du cuisinier, minerais de la fonte, os du prêtre, runes, flèches ;
  intrants d'un quota et les leurs : barres puis minerais). Ajouté à
  `brain::cleanup_keep` ⇒ ni vendu (`brain_sales::working_keep`) ni
  jeté au rangement : un allumeur coupe ses bûches pour les brûler.
- `sale_lot(stock, vue)` = ce que les acheteurs prennent (bids + volume
  24 h), au moins un inventaire (28), jamais plus que le stock : taille
  d'une annonce de joueur. Câblé (2026-11-14) dans la vente par défaut,
  l'adoption des annonces et `seller_quote` (`market_seller`, § Réserve
  vendeur).
- Origine des volumes absurdes (revue 2026-11-14, `task_yields`) :
  plumes ≈ 115 000 en montées de combat sur les poulets (butin, jamais
  lâché) ; saule ≈ 8 900 en tranches de bûcheronnage, 6 500 en `make_money`
  et ≈ 11 500 en obtentions : b8jxrdd2 n93/n109 = `obtain willow_logs
  2359` d'une tranche d'allumage 30→45 (`tranche_consumption`), chaîne
  abandonnée puis 2 035 bûches listées à 1 (corrigé par l'usage propre) ;
  paul_rhodes n60 `obtain oak_logs 308` a coupé 3 187 saules en 106 839
  ticks (le script coupe un autre arbre que la ressource du nœud : bug
  script hors de ce lot). Les quotas des échelles (100–200) sont sains.

## Prix courant : les 5 derniers fills (2026-11-14)

Décision utilisateur : plus aucune décision de bot ne lit la VWAP 24 h.
Un bot price comme un joueur qui regarde les dernières ventes :
`lifescape_market::current_price` = médiane des 5 DERNIERS fills de
l'objet (quel que soit leur âge ; nombre pair = moyenne des deux du
milieu), bornée par les PRIX D'IMPACT du carnet vivant (§ Borne
d'impact : un bid d'impact plus haut est le prix du moment, un ask
d'impact plus bas aussi). Jamais échangé : milieu du carnet, sinon son
seul côté, sinon 1 pièce, `traded: false` (les règles d'ouverture
s'appliquent : `seller_open` ouvre à `max(meilleur bid, 2 × réserve)`).
Branché partout où la référence décidait : `MarketService::reference`
(ouvertures `opening_ask`/`opening_bid`/`remembered_bid`, repricing,
vente, réserve, gear, résolution des nœuds), `rates_price::price_estimate`
(profits publiés, marges de demande `market_demand`, chaînes
`planner::profit`), la cotation `quote` et le prix de la page marché.
Le « % 24 h » de la page reste un affichage (VWAP du jour contre la
veille), aucun bot ne le lit.

CPU (« attention au cpu ») : jamais de scan de l'historique d'un objet.
Le service garde un anneau en mémoire par objet (`Engine::last_fills`,
5 fills (prix, quantité)), chargé une fois par une lecture indexée
`LIMIT 5` (`Store::last_fills`, index `executions(item_id, clock)`), puis
poussé à chaque fill réglé (`settle_print` → `Engine::note_fill`). Avant,
chaque `reference()` lisait TOUTES les exécutions de l'objet depuis 0.
Le volume 24 h du `seller_quote` et des bids est un `SUM` indexé
(`Store::volume_between`), plus les lignes. `price_estimate` (rates) : 3
lectures indexées (5 fills, puis les meilleurs bids et les meilleurs
asks jusqu'à couvrir la taille d'impact, `Store::book_levels_covering`,
`LIMIT 64` ordres par côté, arrêt dès la taille couverte).

### Borne d'impact (2026-11-14)

Défaut corrigé : borner par le MEILLEUR bid/ask laissait une poussière
fixer le prix — une unité listée à 1 pièce ramenait à 1 le prix d'un
objet échangé par lots de 100, pour tous les bots (le cliquet à 1 pièce
historique). Comme le « mark price » des dérivés (prix d'impact), la
borne lit maintenant le prix qu'il faut pour remplir un lot réel :

- taille d'impact N = médiane des QUANTITÉS des 5 mêmes derniers fills
  (`lifescape_market::impact_size`, au moins 1, plafond `IMPACT_CAP` =
  1000) ; jamais échangé → N = 1 ;
- ask d'impact = prix de la N-ième unité en remontant les asks au repos
  depuis le meilleur ; bid d'impact pareil sur les bids
  (`impact_price`) ; un côté dont la profondeur totale est < N ne borne
  PAS (un côté mince ne fait pas le prix) ;
- prix courant = médiane des 5 derniers prix bornée dans
  [bid d'impact, ask d'impact] (bid d'abord, puis ask, l'ask gagne si
  le carnet est croisé) ;
- jamais échangé (aucun fill) : règles inchangées (milieu des deux
  côtés, sinon le seul côté, sinon 1), avec N = 1 donc les meilleurs
  prix.

Exemples (tests `price.rs`, `market_impact_tests.rs`) : plumes en lots
de 100 à 4, une unité à 1 → prix 4 ; 150 unités à 2 → prix 2 ; 10 unités
bidées à 9 → prix 4 ; 90 de plus à 7 → prix 7 (la 100e unité). Les
bornes de la bande anti-bug ×5/×0,2 lisent toujours `guard_anchor` =
cette référence, `traded` garde son sens (vrai dès un fill).
Coût : `MarketService::reference` parcourt dans le carnet mémoire les
quelques meilleurs ordres de chaque côté jusqu'à N unités
(`Book::levels_covering`), une passe, jamais le côté entier.

## Équipement : le meilleur abordable, tous les emplacements (2026-11-14)

Constat live : 25 combattants niveau 40-58 en heaume moyen de bronze et
dague de fer ; seuls des cimeterres de BRONZE montaient au carnet (18
offres, 29 → 7321), un emplacement à la fois (`gear_ladder` : palier
suivant de l'arme d'abord), jamais un plastron, des bottes ou une
amulette ; les obtentions d'anciens buts `equip_best` (`iron_platebody`,
`amulet_of_power`, `black_cape`, `leather_boots`…) ouvraient à 1 et
étaient annulées après 6000 ticks à 1-20 pièces (« unfilled after 6000
ticks », ~1 000 à 1 600 fois chacune dans les lignes « graph stuck »).

Règle (`planner/src/gear_plan.rs`, pur ; câblage `brain_gear.rs`, une
passe par compte toutes les 60 s, tout style de but, jamais Iron) :
- Emplacements : arme, corps, jambes, tête, bouclier, pieds, mains, cou,
  cape. Candidats par style (calculés une fois) : objets F2P échangeables,
  obtenables sans quête, score de style > 0 (`gear::score` : mêlée =
  bonus + 2 × force, distance = arc et cuir, magie = bâton et robes) ;
  mêlée et magie à une main (bouclier), distance à l'arc (pas de
  bouclier) ; munitions et runes restent des consommables des tranches.
  Une pièce qui baisse l'attaque du style (magie, distance) ne score
  jamais pour lui (−1, utilisateur 2026-11-20 : sorts lancés en corps et
  jambières cloutés, bouclier de mithril ; la défense de mêlée masquait
  le malus) : un emplacement vide vaut mieux. Côté script, une course de
  magie ou de distance ne prévoit pas ces pièces (`kit::gear::
  armour_fits_style`) et retire celles qui sont portées
  (`off_style_armour`, `take_off`, log `took off <pièce>: off style`) ;
  la mêlée garde son armure.
- Le bot veut, par emplacement, la meilleure pièce que ses niveaux
  ouvrent et qui bat ce qu'il possède (sac, banque, porté). Le choix de
  l'arme suit le score (hache de bataille, cimeterre ou épée longue).
- Budget = 50 % (`GEAR_SHARE_PCT`) du portefeuille libéré de ses achats
  NON équipement ; prix attendu = médiane des 5 derniers fills, sinon la
  valeur de haute alchimie (personne ne vend dessous) ; tant que la somme
  dépasse le budget, l'emplacement le plus cher descend à sa pièce
  suivante moins chère (ou sort). Plafond de chaque envie = sa part du
  budget (attendu × budget / total) ; l'offre ouvre AU PRIX ATTENDU
  (`market_reprice::keep_bid_from`, jamais à 1) et monte avec la patience.
- TOUS les emplacements enchérissent à la fois. Un ask au repos sous le
  plafond, ou une pièce que seul un magasin vend (D-A), devient un nœud
  `obtain_items` + `equip_best` (un pas ouvert à la fois, `shop:buy`
  ajouté pour le seul cas D-A). Une pièce possédée meilleure que la
  portée → `equip_best`. Les offres sur des pièces que le plan ne veut
  plus sont annulées.
- Gardé (jamais vendu) : par style et emplacement, la meilleure pièce
  portable et toute meilleure pas encore portable (`kept_gear`) ; les
  pièces remplacées sont du surplus (vente par défaut, ou alchimie d'un
  lanceur). La liste d'envies (`brain_wishlist`) ne garde que les outils.

## Trousse permanente : hache, pioche, marteau, tinderbox (2026-11-14)

Constat live : personne au-delà d'une pioche de bronze ; 185 offres
« wish … pickaxe » jamais remplies (aucune recette F2P ne forge de pioche
en rev 274, aucun monstre F2P n'en lâche : seul Nurmof, `pickaxeshop`,
Dwarven Mine, vend fer → rune) ; puis décision utilisateur : chaque bot
(Iron compris) possède en permanence une hache, une pioche, un marteau et
une tinderbox, et ne les revend plus en changeant de but.
Règle (`planner::tool_kit`, passe `brain_tool_shop.rs` de 60 s, banque
diffusée, avant le plan d'équipement) : trousse de base d'abord (marteau,
tinderbox, pioche, hache manquants : meilleur palier ≤ 25 % du portefeuille
libre, sinon le moins cher ≤ 50 %), puis améliorations (meilleur palier que
le niveau ouvre au-dessus du palier qui travaille, ≤ 25 % `TOOL_SHARE_PCT`).
Chaque achat devient un pas d'équipement (`file_step` : un pas à la fois,
cooldown `WITHDRAWN_RETRY_SECS`, jamais de bannissement) : `shop:buy`
(Nurmof, magasins généraux) ou, pour une hache, ask couvert puis Bob's
Brilliant Axes (exception D-A `kit_shop_route`, bronze → acier). Aucune
offre marché sur un outil vendu en boutique (`brain_wishlist::biddable`),
les anciennes sont annulées ; les haches mithril+ (forgées seulement)
gardent l'offre de la liste d'envies. Garde (`brain_tools::kept_tools`) :
meilleure hache/pioche détenue + meilleure qui travaille, 1 marteau,
1 tinderbox ; le reste se vend. Les outils inutilisés restent en banque :
chaque script ne garde au sac que son outil (`ToolSpec::keep_ids`), le
voyage en banque dépose le reste une fois, rien ne les retire hors besoin.
La Dwarven Mine est un étage de boutiques routé
(`access::shop_floor_routed`, trappe de Falador) : la cueillette et les
fermes de drop y restent refusées.

Depuis le 2026-11-17 (décision utilisateur, cas jim_ellis, decisions.md) :
la cible d'une famille est le meilleur palier OBTENABLE MAINTENANT
(boutique, meilleur ask du carnet, production propre au niveau ;
`planner::tool_upgrade`), jamais le palier absolu ; au-dessus du quart du
portefeuille, l'outil s'achète quand les ticks qu'il économise sur le
travail planifié dépassent son prix en ticks du bot, financé par un pas
`have_coins` du prix si les pièces manquent (`tool_kit::kit_purchases_in`,
`brain_tool_shop`). Le bid patient sur les paliers introuvables reste (Q8).

## Producteurs : entraînement pour une offre (2026-11-14)

Constat live : personne ne forgeait de cimeterre à 2 812 pièces parce
que TOUTE la flotte avait forge 1 (sara_miller 18, harry_page 10,
bh99tw2f 7) et que `bid_response` n'ouvrait que les jambes praticables
au niveau ACTUEL (cimeterre de bronze : forge 5). Les tirages, eux, sont
fréquents (~120 par heure pour ~25 bots) : la fenêtre n'était pas le
frein. Depuis : une jambe jusqu'à 15 niveaux au-dessus
(`MAX_TRAIN_LEVELS`, RETIRÉ le 2026-11-19 : voir § Rentabilité de tout
le marché) d'une compétence de production (forge, artisanat,
cuisine, minage, pêche, bûcheronnage, allumage, runes) compte pour une
offre (`unit_cost_training`) ; l'entraînement (méthode de tranche
`reach_method`, actions par la table d'XP serveur, rythme du bot,
intrants à leur coût unitaire) est un coût unique du lot, ajouté aux
pièces et ticks de l'opportunité (`training_cost`). Le but `Produce`
bloque sur le niveau (`missing:level:…`) et s'entraîne d'abord. Le
plafond de la réserve vendeur (`production_cost`) reste sans
entraînement.

## Réponses au-delà de la montée (2026-11-20)

Constat live (« le smithing avance si lentement », « le marché doit
s'équilibrer ») : l'entraînement d'une réponse à une offre d'achat ne
coûtait rien dès que l'ÉCHELLE de l'ambition montait la compétence un
jour (`ladder_level` : paliers 10 à 90, donc toute la forge jusqu'à 90
pour un forgeron). alice_knight, forge 73, répondait à 28 plastrons
d'adamant (forge 88) comme à un « lot de 517 ticks, 132 pièces/tick » ;
la montée 73 -> 88 (2,4 M d'XP) était déposée, ses achats dimensionnés
dessus (29 004 charbons, 5 717 minerais d'adamantite en bids `need`)
restaient sans vendeur, le but bloquait après trois jambes marché, les
bids fermaient `need_gone`, la réponse suivante était la même ; 13 bots
attendaient `level:smithing:66-88`, pendant que l'adamantite partait au
marchand faute d'acheteur.

Règle (`planner::bid_reach`) :
- ce que l'ambition monte MAINTENANT = ses jalons niveau ouverts
  (`planned_levels`), jamais le sommet de son échelle ; au-delà, la
  réponse porte sa part de la montée comme tout bot (un lot sur 4, le
  coût décide : décision « tout le temps » du 2026-11-19 gardée) ;
- état persisté révisé : une réponse `bid:` tirée AVANT la règle
  (aucune marque `bid_rule:planned_milestones` après son `next:` ;
  `brain_succession::draw_next_with` la pose désormais à chaque tirage
  d'une réponse) est rendue (`brain_bid_release::release_beyond_reach`,
  appelée par `brain_launch` comme `release_off_trade`) quand (a) chaque
  voie qui fabrique l'objet demande un niveau au-dessus du bot et de ses
  jalons ouverts, ou (b) son graphe monte encore un niveau (nœud
  `reach_level` ouvert : sa ligne choisie et ses intrants dimensionnés
  sous l'ancien score d'entraînement, docs/planner.md § gain compté
  zéro). Travail abandonné, aucune interdiction, aucune mise à l'écart :
  le tirage suivant repèse l'objet sous les nouvelles règles. Journal :
  `brain <compte>: bid:X given back (drawn under the old rule): …`,
  historique `bid_beyond_reach:<origine>|<raison>`.

## Alchimie (2026-11-14)

`planner/src/alchemy.rs` (pur) + `orchestrator/src/brain_alch.rs` :
- Sorts de la table serveur : haute alchimie (magie 55, 1 nature + 5
  feu, 65 XP), basse (21, 1 nature + 3 feu) ; un bâton de feu paie le
  feu. Valeur = `alch_high`/`alch_low` des configs (coût × 0,6 / 0,4).
  Net d'un lancer = valeur − runes au prix courant ; 1 lancer par 5 ticks.
- Méthode d'argent : la meilleure alchimie du stock propre du bot (hors
  keep-list, gear gardé, verrous d'annonces), seulement si le net bat la
  vente (meilleur bid, sinon prix courant), est publiée `alch:<objet>`
  dans `method_profit` des nœuds argent/pièces (`brain_alch::publish`) ;
  `resolve_money` la classe avec les autres ; `required_tool` exige une
  rune de nature et du feu (bâton accepté).
- Tirage : un stock à alcher qui vaut le temps du bot comme une offre
  (taux ≥ 2 × son taux, net ≥ 50, runes de nature en main pour ≥ 10
  lancers) devient un but `MakeMoney` d'origine `alch:<objet>`
  (ambition intacte).
- Ventes : un lanceur ne liste pas ce qui s'alche mieux que ça ne se
  vend (`alch_keep`) et ne vend jamais sous le net du lancer (plancher
  `alch_floor`) : la valeur d'alchimie devient le plancher naturel du
  marché.
- Marché (`market_pass`, toutes les 600 s) : runes de nature pour le
  stock à alcher (offre au prix courant + la moitié de la marge ; le
  marché seulement : un spot de combat les lâche, D-A), et l'ask d'un
  autre compte le plus loin sous `net − 5 ticks × taux` est acheté pour
  l'alcher.
- 2026-11-15 : les billets (`cert_*`) comptent comme leur objet dans le
  stock à alcher (`stacks_of` ; avant, un lot acheté arrivé noté lisait
  « missing » et le nœud abandonnait) ; un lanceur garde ses runes de
  nature, de feu et son bâton (`caster_means`, ventes et `cleanup`) ; il
  enchérit sur les runes de nature pour la meilleure occasion, son stock
  ou à défaut le meilleur ask à alcher (plafond = prix courant + moitié
  de la marge, `nature_ceiling`) ; les achats à alcher descendent la
  liste par profit par lancer DÉCROISSANT (`rank_by_profit`) tant que
  runes, pièces et lot suivent.
- 2026-12-01 : un lanceur ne garde plus toute sa pile de runes, seulement
  la QUANTITÉ que ses propres lancers consommeront
  (`brain_alch::reserve_means`, appelée par le vendeur de surplus à côté
  de la charge de débuff) : lancers = unités des objets qu'il garde pour
  alcher (ceux d'`alch_keep`), runes de nature = lancers × le compte du
  sort (1), runes de feu = lancers × 5 (haute) ou 3 (basse), aucune avec un
  bâton de feu, plus un bâton s'il en a un. Les usages d'une même rune
  s'additionnent (jamais un max) ; le reste est un surplus ordinaire que le
  vendeur liste. Le concierge (`cleanup`) garde toujours les runes et le
  bâton par nom (`alch_keep_with_means`) : une pile de runes est une seule
  case de banque, jamais jetée ni vendue au PNJ. Inchangés : ce que
  consomme un plan ouvert (`working_keep`), le stock acheté d'avance, la
  charge de débuff et la passe marché qui achète les runes de nature.
- Entraînement, classement (décision utilisateur 2026-11-15 : « la
  méthode la plus rentable », remplace le moindre coût par XP) : toute
  méthode qui gagne des pièces passe avant toute perte, la meilleure en
  pièces par tick (temps non compté) ; si toutes perdent, la plus petite
  perte en pièces par XP (`training::sort_best_first`, `rank_key`).
- Entraînement (2026-11-14, `training.rs`, `brain_train.rs`, voir
  docs/planner.md « Entraînement au prix ») : dès magie 21, chaque
  tranche compare au lancement le sort de combat et l'alchimie (stock
  propre ou asks d'autres comptes au plus à la valeur d'alchimie) en
  pièces par XP, perte comprise : l'alchimie entraîne même à petite perte
  quand elle coûte moins par XP que les sorts. Le lot (lancers que stock,
  runes et bourse couvrent) part en `alchemy <objet> <lot> --level magic
  N` ; runes de nature au marché seulement (drops F2P, aucune boutique
  F2P hors Wilderness), bâton de feu acheté quand il coûte moins que les
  runes de feu de la montée. Aucun bot n'a magie 21 aujourd'hui (max 10) :
  vérifié par simulation (magie 25 et 60, `brain_train_tests.rs`).

## Rentabilité de tout le marché (2026-11-14)

Demande utilisateur : « le brain doit être capable d'évaluer la
rentabilité en fonction de toutes les dépendances et des rates (si
existants), pour tout le marché » ; une forte demande d'un produit doit
faire produire et vendre, et tirer le prix de ses composants vers le
haut. Constat live (11:40) : seuls les bids `pot_flour` trouvaient
preneur ; bst29bh9 (forge 22, minerai de fer en banque) perdait 559 sur
3 heaumes de fer à 123 à cause du forfait de 800 ticks ; le bouclier de
fer (forge 27) portait toute la montée 22→27 (−12 431) ; personne
n'enchérissait sur les barres ni les minerais au prix que les produits
justifient.

Évaluation (`planner/src/bid_response.rs`, `market_value.rs`, câblage
`brain_bids.rs`) — à chaque tirage, pour CHAQUE objet de valeur
(offres d'autres comptes, prix courant échangé avec volume 24 h, plancher
d'alchimie du bot lanceur) qu'une jambe de production fabrique :
- Coût unitaire récursif (profondeur 4 : amulette enfilée, amulette,
  barre, minerai) : acheter (asks qui couvrent la quantité) ou fabriquer
  (niveau, bans, quête, outils, rendements appris sinon a priori), chaque
  intrant à son propre coût ; stock détenu au prix de sa vente.
- Frais fixes du LOT, jamais par réponse : site choisi comme le brain le
  ferait (`market_value::leg_site` = `combat::pick_site_gated` au niveau
  de combat du bot, sites sûrs et ouverts seulement) ; marche (Manhattan,
  1 tick/case) de chaque étape vers l'étape suivante (minerai → fourneau
  → enclume → fontaine), péage Al Kharid aller-retour (sauf Prince Ali)
  et bateau de Karamja, outils achetés une fois, trajet fontaine → site
  pour les intrants achetés (une remise : le plus long), trajet de la
  position du bot au premier site, remise à la fontaine (`HANDOVER_TICKS`
  = 100). Le coût par unité étale ces frais sur le lot (`total_for`).
- Revenu = ce que le marché absorbe (`market_value::absorbed_lot`) :
  bids au-dessus du coût, moins les asks à ≤ 125 % du meilleur bid (offre
  en route) ; plus les ventes au prix courant sur la journée (50 % du
  volume 24 h moins les asks déjà au repos à ce prix ou dessous) ; moins
  le stock libre du bot et les unités RÉCLAMÉES par d'autres producteurs
  (tableau public, ci-dessous) ; le bot en prend la moitié
  (`PRODUCER_SPLIT`, ≤ 100) ; un lanceur ajoute son plancher d'alchimie
  (net des runes et de 5 ticks de lancer au taux du bot) jusqu'à un
  inventaire (28).
- Entraînement = investissement (`training_charge`) : coût brut de la
  montée (temps au taux du bot + intrants) moins la valeur des produits
  faits en montant (prix courant ou meilleur bid × saturation), puis une
  PART seulement : rien quand l'ambition du bot monte déjà cette
  compétence MAINTENANT (jalon niveau ouvert, `bid_reach::planned_levels`
  ; plus le sommet de l'échelle du catalogue depuis le 2026-11-20, voir
  § Réponses au-delà de la montée), un lot sur `TRAINING_AMORTIZE_LOTS`
  (4) sinon. Plus de plafond de niveaux (2026-11-19, décision utilisateur
  « tout le temps ») : n'importe quel écart se chiffre, le coût de
  l'entraînement décide ; la magie s'entraîne pour une offre (`TRAINABLE`
  de `bid_response`). Constat live : 51 offres d'achat d'amulettes de
  puissance (3 557 à 1 042 900), intrants à quelques pièces, personne ne
  répondait (artisanat 53 au mieux, 70 requis ; magie jamais entraînée ;
  lot de 26 pour 6 diamants bruts en vente). Le coût d'entraînement prend
  la méthode la moins chère ouverte au niveau du bot (méthode de tranche
  et toutes les recettes de `training_production::candidates`, net de
  la valeur des produits ; jamais 7 071 bagues en diamant introuvables) ;
  une méthode sans produit (combat magique) se chiffre au temps par XP
  (`sizing::tranche_ticks_with`). `bid-why` affiche la méthode retenue.
- Lot réduit aux intrants (2026-11-19, `bid_response::feasible_lot`) :
  quand les intrants en vente ou détenus ne couvrent pas toute la
  demande, le lot descend au plus grand nombre qu'ils couvrent (bissection,
  la faisabilité ne fait que baisser avec la quantité), jamais à rien ;
  la demande reste lue entière (`market_value::absorbed_lot_within`).
- Règle de choix inchangée : taux ≥ 2 × taux du bot et net ≥ 50 ;
  meilleur taux incliné ±15 % ; étalement une fenêtre sur deux. Log :
  `brain <compte>: answers the market: produce N <objet> (k to bids, best
  …; k at the current price; k alched; revenue …, unit …, lot … ticks,
  … coins/tick vs own …, net …, train …; plan)`.
- CPU : un choix par compte et par fenêtre d'étalement mis en cache 60 s
  (`CHOICE_TTL_SECS` ; un tirage réessayé à chaque passe le réutilise) ;
  prix courants et volumes lus à la demande et mémorisés par lecteur ;
  objets sans jambe de production écartés avant toute lecture du store ;
  volume lu seulement pour un objet avec bids, prix échangé ou alchimie.

Taux du bot (2026-11-19, D1) : son gain réel mesuré (§ Valeur du temps :
le gain réel mesuré) ; `bid-why` affiche ce taux, sa source (mesure
propre, moyenne de la flotte ou plancher) et, à titre indicatif, la
ligne D17. Historique (2026-11-17) : son D17 dans le guide money
précalculé (`brain_bids::bot_rate`, `brain_d17`), plus la table `rates_profit`
« réalisable » (`rate_rows`/`realizable_rows`, supprimées) : le guide
valorise déjà ce que le marché absorbe (D12) ; le cas live de 2026-11-14
(`smith` tranche 1 à 65 929 / 6000 sur quelques fills de cimeterres,
11 pièces/tick pour tous) ne peut plus se produire, chaque ligne étant
cotée au volume de ses fills. `orchestrator bid-why` affiche la ligne D17
du bot (famille, méthode, tranche, profit).

Tableau des commandes (`market_claims.rs`) : un bot qui prend un lot
publie « N unités de X réclamées » ; tout bot lit le total réclamé par
les autres (jamais qui, jamais autre chose) et le retire de ce que le
marché absorbe. Public comme le tableau des commandes d'artisanat d'un
vrai jeu : D22 tient (voir `decisions.md`). En mémoire, expire après 2 ×
la durée estimée du lot (10 min à 6 h), libéré au tirage suivant du bot.

Toute production publie (plan équilibre étape 2, 2026-11-19 ; constat :
le guide prêtait à CHAQUE bot toute la demande récente d'un objet, tous
se ruaient sur la même activité, son prix s'effondrait) :
- réponse à une offre (`bid:<objet>`) : son lot, clé « but »
  (`market_claims::claim`), libéré au tirage suivant ;
- run d'un nœud argent/pièces (`brain_launch` → `brain_money::
  claim_launch`) et fenêtre de remplissage (`brain_filler::launch_filler`)
  : clé = l'id du nœud (`claim_run`) ; unités = unités par 6000 ticks
  MESURÉES pour ce bot (`brain_plan::farm_yield` : son niveau, son outil)
  × ticks du budget / 6000 (`run_units`), une recette sur son stock son
  lot d'actions × produits par action, un lot 100 % market son lot ;
  rien pour l'alchimie, un combat sans produit ou une méthode sans
  rendement estimé (`brain_money::run_claim`) ; expire à 2 × le budget ;
- lot 100 % market : ses produits dès le verrou (`brain_trade::note_lot`),
  remplacés par le lot du run de craft à son lancement ;
- publication seulement au lancement RÉEL (après le contrôle du script) ;
- libération : à TOUT rapport qui nomme le nœud, avant toute autre
  vérification, même un rapport ignoré (nœud retiré, inconnu, déjà
  déplacé : `brain_fold::reported_node`) et au rapport d'une fenêtre de
  remplissage (`fold_filler_report`) ; au run sans rapport (ouvrier
  inactif : `brain_inflight::fold_lost_report`, arrêt opérateur ou
  redémarrage : `fold_stopped`) ; au lancement refusé
  (`fold_refused_launch`, remplissage refusé) ; au nœud sans script
  (`fail_no_script`) ; au tirage du but suivant (`release`) ; sinon à
  l'expiration (même règle qu'avant).
- biais connu (revue lot 2, point 3) : les vues partagées du guide
  comptent TOUTES les réclamations, celle du bot lui-même comprise ;
  jusqu'au cycle suivant (300 s au plus), ce que le cerveau lit du
  guide SANS revalorisation au choix voit donc la production du bot
  comme une offre d'un autre : son D17 (`brain_d17::bot_d17`, taux de
  pièces `coin_rate`, `ReadyCtx::coins_per_tick` de `guide_coins`) et le
  profit d'une méthode d'un nœud (`method_profit_in`) peuvent baisser
  pendant qu'il produit. Le lot 1 remplace `coin_rate` par le gain
  mesuré ; restent `guide_coins` et `method_profit`. Les lignes du guide
  money au tirage et les lots 100 % market, eux, relisent la demande
  avec les réclamations des AUTRES seulement : un bot enchaîne son
  propre lot.
Lecteurs : la construction du guide money (toutes les réclamations,
`claimed_total`, vues partagées) ; au CHOIX d'un bot, les réclamations
des AUTRES à l'instant (`claimed_by_others`) : lignes du guide money
(`brain_money::publish` → `planner::guide_share::SharedDemand` : chaque
produit d'une ligne revalorisé sur la demande que les autres laissent,
la ligne qui ne gagne plus disparaît ; place d'un lot sur stock moins
les unités réclamées), offres 100 % market (§ Exécution 100 % market),
réponses aux offres (`MarketReader`, inchangé). Deux bots qui
choisissent l'un après l'autre ne reçoivent donc jamais tous deux la
demande entière : le premier publie au lancement, le second lit ce qui
reste. Toujours aucun plancher ni bande de prix : seules l'offre (annonces,
réclamations) et la demande (bids, volume récent) bougent la valeur.

Demande dérivée (`planner/src/derived_demand.rs`,
`brain_market::derived_reserve`) : quand un nœud d'obtention nourrit un
produit du graphe (barres d'un heaume, minerai d'une barre), son prix de
réserve = (ce que le produit se vend − temps de l'étape au taux du bot −
autres intrants au meilleur ask / prix courant) / unités par produit,
récursif (le minerai vaut la valeur DÉRIVÉE de la barre). L'offre
permanente posée à côté de la production (D-B) a pour plafond
`min(portefeuille, réserve)` et ouvre à au moins la moitié de la réserve
(`derived_bounds`) : une barre à 2 pièces que personne ne remplit ne
fait bouger aucun mineur, une barre à 23 si. Fondeurs et mineurs y
répondent par le même moteur (les barres et minerais ont des jambes de
production). Une réserve ≤ 0 (produit qui vaut moins que ses intrants)
plafonne l'offre à 1. Log `standing bid … (ceiling C, derived reserve R)`.
Toutes les recettes F2P passent par ces chemins (forge, fonte, cuisine,
artisanat, poterie, cuir, bijoux, filage, runes, récoltes).

Ingrédients bon marché (plan équilibre étape 4, 2026-11-19 ; constat :
ingrédients à 1 pièce par millions, offres d'achat sous les annonces,
charbon offert à 1 avec une réserve dérivée de −67, barres d'or à 1 avec
−27 à −46 : le temps du fondeur valait 4,69 pièces/tick au lieu de ~0,3
mesurées, et la réserve gardait 20 % du produit pour elle) : un
ingrédient sous sa valeur de transformation fait acheter et transformer.
- Ce que le produit se vend (`derived_demand::product_value`) = la
  demande PARTAGÉE du lot du graphe (`product_lot` : le compte du nœud
  qui le fabrique), sur le livre public (ordres des autres) : offres
  d'achat des autres, puis la moitié du volume du jour au prix courant
  derrière les annonces déjà à ce prix ou dessous ; l'offre qui passe
  devant est retirée des MEILLEURS prix (comme `guide_engine::net_ahead`) :
  d'abord l'offre en route (annonces à 125 % ou moins de la meilleure
  offre) sur les offres d'achat, puis les unités réclamées par les autres
  producteurs ; le total du lot est réparti sur toutes ses unités (une
  unité que le marché ne prend plus ne vaut rien pour les intrants
  achetés pour elle). Les débouchés boutique PNJ et alchimie n'y comptent
  pas (lecture prudente : ils ne relèvent jamais le plafond). Plus de
  prix courant périmé (sans volume du jour, il ne vaut rien) ni de
  meilleure offre déjà servie par d'autres ; aucun prix connu (jamais
  échangé, aucune offre) : pas de réserve, comme avant.
- Seulement pour un produit FAIT POUR ÊTRE VENDU (relecture lot 4,
  point 3 ; `derived_demand::sale_reserve`, `made_for_sale`) : l'intrant
  aboutit, par chacun de ses consommateurs et toujours comme intrant de
  leur recette, au quota `Produce` de la vie (jalon d'ambition ou réponse
  à une offre, vendu par la vente par défaut). Un produit que le bot
  UTILISE (équipement porté, outil de son kit, objet de quête, objet
  obtenu pour lui, ou un produit qu'une chaîne vendue emploie comme
  outil) n'est pas évalué à sa vente : ses intrants gardent le plafond du
  portefeuille (sinon un prix connu sans volume donnerait 0, plafond 1,
  barres d'acier offertes à 1 sous des annonces à 34-37, jamais
  servies).
- Temps = taux RÉEL du bot (étape 1, `brain_d17::coin_rate`).
- Plus aucune marge privée (l'ancien × 0,8) : le temps payé au taux réel
  est déjà la rémunération du bot.
- L'offre permanente d'un intrant suit la réserve et le besoin
  d'AUJOURD'HUI : à chaque lancement de la production, son offre `need`
  au repos est reprise (`brain_market::refresh_standing_bid` →
  `market_reprice::refresh_resting_bid`, un seul amend) avec le plafond
  et l'ouverture du moment (montée à l'ouverture si dessous, descendue au
  plafond si dessus, lignée et marche conservées) et son reste coupé au
  besoin du moment (compte du nœud moins le détenu, jamais la quantité
  bornée par le portefeuille : une offre réduite par la bourse ne
  regrandirait pas), jamais relevé (amend `max_remaining` ; constat :
  l'offre de 2 758 charbons de nathan_t gardait son reste pendant qu'il
  en minait 588, elle pouvait en acheter 3 346 pour un besoin de 2 760).
  Une hausse avec coupe est couverte sur le NOUVEAU reste ; une coupe
  n'est pas un remplissage pour la marche (son dernier reste baisse des
  unités coupées : pas de recul ni de faux « remplissage propre »).
  Log `standing bid <objet> kept @ P (was …), ceiling C (was …),
  remainder R (was …)` seulement quand quelque chose bouge ; un refus
  (hausse non couverte par les pièces libres) loggé seulement s'il est
  nouveau. Une offre servie entre-temps n'est jamais reposée par la
  reprise : la pose normale repasse par le contrôle des livraisons en
  cours (`buying_in_flight`). Avant, l'offre gardait le plafond de sa
  pose (1 pour une réserve négative) pendant des heures. Les offres d'un
  autre motif ne sont pas touchées.
- Les lots qui transforment (réponse aux offres `bid_response::
  opportunity`, lot 100 % marché `trade_craft::offer_from_row`) lisent
  déjà la demande partagée et le taux réel : un ingrédient à 1 sous la
  valeur de son produit y donne un lot ; plus de demande pour le produit,
  aucun lot (tests `derived_demand_tests`, `brain_trade`,
  `brain_market_refresh_tests`).
Exemple (test) : heaume de fer vendu 8 (200 offres), forgeron à 0,25
pièce/tick (10 ticks par heaume), barres à 1 : réserve d'une barre =
(8 − 2,5) / 2 = 2,75 → plafond 2, au-dessus de l'annonce à 1 (avec
l'ancienne marge : 1,95 → plafond 1) ; et le forgeron prend le lot. Les
mêmes offres de heaume toutes réclamées, ou un prix courant de 200 sans
volume : plafond 1, aucun lot. Toujours aucun plancher ni bande de prix.

Ambitions (`ambition_catalog::kind_weights`, `serves`) : une offre
compte pour un type quand son échelle liste l'objet OU que sa
compétence primaire le fabrique à n'importe quel palier (adamant hors de
portée de toute la flotte → forgerons), et pour moitié par étape de
recette quand sa compétence en fabrique un intrant (minerai, charbon →
mineurs) ; une marge connue négative ne tire personne. Depuis la
décision D3 (2026-11-19) le métier suit le BESOIN seul : le poids d'un
type est ce besoin (`KindDemand::need` : part de la masse des offres
servies, chaque objet compressé ln(1 + ln(1 + poids)) pour qu'une offre
aberrante ne décide pas seule, doublé quand aucune annonce de vente ne
repose ; + part du profit ; ÷ (1 + bots qui tiennent déjà le type)),
plus aucune adéquation aux niveaux ; un type sans besoin n'est tiré que
si aucun n'en a. Exceptions (tirage au niveau d'avant) : Zezima,
N0valyfe, Yogosun et les teneurs de marché
(`ambition_fleet::LEVEL_LED_ACCOUNTS`). Un achat non servi ou refusé
par le marché n'est plus un jalon bloqué (jamais de changement
d'ambition « bloqué 3 fois » pour un manque du marché) : le jalon se
refroidit 6000 ticks (décision utilisateur 2026-11-19), le bot passe au
suivant ou à un but d'appoint. L'échelle du
forgeron va jusqu'à l'adamant (minage 70, forge 78 dague/heaume/
cimeterre, forge 88 plastron/jambières).

Vendeur : un ask ancré sur un fill isolé descend (test
`market/src/outlier_tests.rs`, cas du cimeterre de bronze) : le prix
courant est borné par l'ask d'impact (1 unité → 1149, pas 2747), un
nouveau lot ouvre là, et les asks au repos marchent de 5 % par fenêtre
jusqu'à leur réserve (≤ 140 en 60 fenêtres). Bande ×5 inchangée.

### Valeur d'une demande non servie, montée en niveau comprise (A1 + A4, 2026-11-21)

La rentabilité de tout le marché sert maintenant aussi à CHOISIR l'ambition
(`planner/src/investment.rs`, `ambition_value.rs`, détail dans
`docs/planner.md` § « Entraînement = investissement ») : pour chaque offre
d'achat non servie ET pour les ventes absorbées au prix courant (volume du jour,
`market_demand::sale_lines`), mêmes sources de prix que `profit::chain_profit` (prix
demandé du produit, intrants au prix courant du marché, flux de la voie par
6000 ticks), valeur = gain par tick sur un horizon de 720 000 ticks, la montée
au niveau qui débloque la voie déduite (XP manquante / meilleur taux d'XP
connu), plafonné par la marge × la quantité demandée. Les montées longues
lucratives (artisanat 70 / amulette de pouvoir, forge 85 + minage de rune,
magie 55 / alchimie) se comparent ainsi aux lignes rapides. Pas de plancher ni
de plafond de prix : l'offre, la demande, le prix du marché. Le débouché des
tas (plumes, os, bûches, poisson cru) entre dans le score : ce qu'un bot du
métier consomme sur l'horizon, borné par le tas restant, au prix courant (les
compétences qui consomment sont des puits ; les tas se règlent en consommant
plus, jamais en récoltant moins).


## Butin : coût nul, lots entiers, prix qui écoule (2026-11-14)

Constat live (15:40, frank_lane, mêlée aux guerriers d'Al Kharid) :
banque 52/60 types dont 88 heaumes moyens de bronze, 41 dagues de fer,
838 flèches de bronze ; une seule annonce de dague (1 @628 pour ~30),
aucune pour les heaumes ni les flèches ; bâton 2 @1644, flèche d'acier
1 @729, rune de loi 2 @330 ; « holding 1 bronze_dagger (no own cost
known) ». Causes vérifiées :
- la réserve partageait les ticks du combat entre les drops au prorata
  de leur valeur : une flèche d'acier « coûtait » 3 541, une flèche de
  bronze 12 (hors bande 5× d'un prix de 2 → gardée), un drop absent des
  200 derniers rapports n'avait aucun coût → gardé ;
- le heaume PORTÉ protégeait par son nom toute la pile de la banque
  (idem pour la meilleure pièce gardée par `kept_gear`) ;
- une annonce de 1 unité excluait l'objet des passes suivantes : la pile
  grossissait derrière un éclat jamais vendu ;
- une annonce réadoptée gardait son prix ancré sur l'ancienne réserve et
  ne descendait que de 5 % par fenêtre.

Règles :
- Coût propre (`brain_reserve`) : seules les unités `produced` portent
  des ticks (récolte, fabrication) ; le butin, les drops et les
  apparitions au sol sont TROUVÉS : le combat se paie en XP ou en
  pièces, ils ne coûtent rien (`own_origin`, réserve `Found` à 1). Un
  objet à la fois fabriqué et trouvé garde le coût de sa part fabriquée
  (ticks et intrants × part fabriquée). Sans trace propre : estimation
  du plan ou a priori d'une récolte (pêche, bûcheronnage, minage ; plus
  jamais l'a priori de combat), sinon coût de fabrication `bid_response`
  si le bot sait le faire, sinon trouvé. Un achat garde son prix payé
  comme plancher. Un intrant trouvé ne coûte rien non plus
  (`unit_cost`).
- Ouverture d'un objet trouvé (`lifescape_market::found_open`) : objet
  échangé → prix courant (médiane des 5 derniers fills bornée par
  l'impact) ou meilleur bid plus riche ; jamais échangé → juste sous
  l'ask le moins cher (ou dans un bid plus riche), carnet vide → valeur
  de haute alchimie (donnée publique, le prix attendu de `gear_plan`),
  sinon 2 × plancher ; jamais au-dessus de la bande 5× d'un objet
  échangé ; mémoire d'un fill rapide inchangée. Plancher 1, ou le net
  d'alchimie d'un lanceur (`alch_floor`) ; les lanceurs achètent sous ce
  net (`brain_alch`), c'est le plancher naturel du marché. La patience
  (5 % par fenêtre de 2000 ticks) descend l'ask jusqu'au plancher.
- Lots entiers : `sale_lot` inchangé (bids + volume 24 h, au moins un
  inventaire, jamais plus que la pile). Une annonce intacte qui n'offre
  qu'un éclat d'une grosse pile (≤ moitié du lot de la pile entière,
  `market_seller::undersized`) est retirée et la pile part en un lot
  dans la même passe (`brain_sales::regroup_slivers` ; objets non
  gardés, lignes `open` seulement, jamais la tranche d'un teneur de
  marché).
- Réadoption (après redémarrage) : un ask au-dessus de l'ouverture du
  jour descend à elle (`Adoption::Lower`), jamais sous la réserve.
- Équipement porté ou gardé : UNE copie de rechange reste (une mort fait
  perdre le porté), le reste est du surplus
  (`gear_plan::spare_gear_units`) ; une pièce que le plan garde entière
  (obtention, quête) n'est pas touchée.
- Gardé (inchangé) : nourriture jusqu'à 100 unités, outils de travail,
  intrants des méthodes ouvertes, gear gardé, objets d'ambition et de
  quête ; un plan à distance garde ses munitions (`fight:ranged/` →
  flèches de la tranche), un combattant de mêlée vend les siennes.

Vérification hors ligne (`loot_check_tests.rs`, ignoré, mêmes variables
que `live_check` + `LIFESCAPE_CHECK_ACCOUNT` optionnel) : sur une copie
de la base et un `/api/status`, les annonces regroupées, abaissées et
les lots que chaque bot posterait.

## Entraînement en achetant les composants (2026-11-15)

Cooking, crafting, firemaking et prayer rejoignent la forge et la magie
dans l'entraînement au prix (`planner/src/training_production.rs`, voir
`docs/planner.md` § Magie, ranged, demande servie) : chaque recette
ouverte est chiffrée à ce que coûtent ses intrants au bot (stock détenu
à sa valeur de vente, sinon achat au marché ou fabrication, temps du bot
compris à son taux de gain) moins ce que le marché paie le produit. La
plus rentable gagne, sinon la moins chère par XP : un bot qui gagne
mieux en farmant de l'argent achète les composants bon marché au lieu de
les récolter.


## Registre de pièces et mesure de l'économie (2026-11-15)

Le classement des pièces par écart de stock avant/après (heuristique de
`session_report`) attribuait 1,35 M de « ventes en boutique » en 24 h alors
qu'aucun bot ne vend aux PNJ. Le SDK tient désormais un registre
(`sdk/src/client/coin_ledger.rs`) : chaque variation des pièces du sac est
un flux, attribué au contexte que l'action a nommé pour quelques ticks
(`Bot::coin_context`) : `shop` (boutons de la grille ou du côté sac d'une
boutique), `trade` (écrans d'échange), `fee` (péage, passeur, tanneur),
`loot` (objet au sol ramassé), `alch` (sort sur un objet porté),
`dialogue` (achat par dialogue). Une variation banque ouverte est un
transfert, jamais un flux ; ce qu'aucun contexte n'explique reste
`unattributed`. Le rapport de tâche lit ces flux (provenances `shop_sold`,
`shop_bought`, `traded`, `fee` (nouvelle), `loot`, `produced`, reste
`unattributed`/`lost`).

`orchestrator economy [heures]` : masse monétaire (instantané
`holdings_hourly`, staff et exclusions hors champ) et sa variation par jour,
flux de pièces de la fenêtre par provenance (`traded` = transfert entre
joueurs), indice de prix de Laspeyres de la fenêtre contre la précédente
sur les exécutions réelles, nombre d'objets échangés à 1 pièce.

## Remises : paiement Offer-X, banque pleine, péage (2026-11-15)

Diagnostic sur 24 h (3 818 `timeout`, 1 027 `short`) :
- 64 % des timeouts : l'acheteur payait en Offer-10, un clic par aller-
  retour serveur, avec une pile de pièces plus grosse que le dû (le retrait
  prend toute la pile) ; au-delà d'environ 2 100 pièces, les 300 ticks de
  l'offre ne suffisaient jamais (aucun deal réglé au-dessus de 2 261
  pièces). `trade_offer` paie désormais une partie de pile en un seul
  Offer-X (`[inv_button5,tradeside:inv]` puis `p_countdialog`, réponse
  `RESUME_P_COUNTDIALOG` au montant exact, séquence de Client-TS) ; une
  pile exacte reste Offer-All. Les objets passent toujours en billets quand
  ils en ont (`withdraw_lots`) : un gros volume = une case, un clic.
- 96 % des shorts : banque F2P pleine (60 types). Le nettoyage D17
  annulait bien les annonces mais ne pouvait rien retirer avec un sac plein
  des objets refusés au dépôt (« still locked » trompeur) : il jette
  maintenant le moins cher non protégé du sac avant chaque retrait.
- 6 % : derrière le péage d'Al Kharid, la remise déposait toutes les pièces
  puis ne pouvait plus passer la porte vers Varrock ouest : le péage reste
  dans le sac (retiré au besoin), chemins payants ouverts pour ce trajet.
Restent à traiter : étiqueter `short`/`no window` de l'échange autrement
que `timeout` (sans les pénalités du `short` vendeur), le refus « I can't
reach that! » à la banque la plus proche (7 %), l'arrêt d'un run pendant
la remise (2 %).

`orchestrator bid-why <compte> <objet>` (daemon : carnet en mémoire) rejoue
pour un bot la réponse aux offres d'achat étape par étape
(`bid_response::explain`) : tour de l'objet (répartition), recette, demande
(meilleure offre, profondeur, part des ventes, alchimie), coût unitaire et
plan, lot absorbé, charge d'entraînement, taux contre le taux propre (sans
marge) et profit contre le minimum. Une offre ignorée dit pourquoi.
L'objet se nomme par nom de debug, billet, nom affiché ou id
(`bid_why::resolve_item`) ; la première ligne dit lequel est lu
(`stringstar = "Unblessed symbol" (id 1716, banknote 1717)`) et, sans offre
sur lui, les offres posées sur ce qu'on en fait ou sur un homonyme (C13,
2026-11-16 : les dix offres « Holy symbol » sont sur `blessedstar` 1718,
béni par Brother Jered à partir de `stringstar` ; aucun id mal mappé).

`orchestrator rares` (daemon, lecture seule, info opérateur : aucun bot ne
le lit, Q8 : les offres restent) classe chaque objet à offres sans aucun
ask (staff exclu) par `planner::rare_items` : productible maintenant (une
jambe du planner que les niveaux et quêtes de la flotte font, chaque
intrant compris), boutique F2P (porte et nombre de bots qui la passent :
Champions' Guild 32 points de quête), hors de portée (niveau, quête ou
intrant manquant, l'écart le plus petit affiché), introuvable (aucune jambe
ni marchand ; voies serveur sans jambe citées, ex. bénédiction de Jered).

## Taux propre d'un bot : profit par run (2026-11-15)

`bid-why` a montré un taux propre de 70 pièces par tick (420 000 de
l'heure) : la ligne de profit d'une méthode additionnait le rendement moyen
de CHAQUE objet jamais vu dans son seau (cuisine niveau 16 : crevettes,
viande, truite, sardines, anchois, une barre d'acier mal attribuée), comme
si un run les produisait tous : 422 083 pièces par 6 000 ticks, et aucun
lot ne battait jamais ce taux. `orchestrator/src/rates_runs.rs` garde les
flux de chaque run (produits positifs, intrants négatifs, par 6 000 ticks,
50 derniers par méthode et palier, persistés avec l'instantané des taux et
reconstruits depuis les rapports en base au démarrage) ; le profit est la
valeur nette du run médian aux prix du jour. Taux propres après correction :
4 à 6,5 pièces par tick. Une récolte sans site F2P n'est plus une jambe
(`obtain_legs` : pas d'érable F2P).

## Valeur du temps : le gain réel mesuré (D1, 2026-11-19)

Constat (plan équilibre, étape 1) : `brain_d17::coin_rate` valait le D17
du bot, la MEILLEURE ligne théorique du guide money à sa portée
(`best_row_in`, chaînes jamais exécutées comprises) : 1,1 à 1,5 pièce par
tick affichées le 2026-11-19 au matin, 10,71 pour tous l'après-midi (la
chaîne `dye:reddye` à 64 259 / 6000), pour ~0,28 réellement créées par
tick de travail. Chaque lecteur surévaluait le temps du bot : les
producteurs refusaient les offres d'achat modestes, les plafonds d'achat
d'intrants restaient bas.

Règle (décision utilisateur D1) : la valeur d'un tick d'un bot = ce que
son travail a RÉELLEMENT rapporté par tick de travail sur une fenêtre
glissante, mesuré dans le store, jamais sous `market_fit::MIN_COIN_RATE`
(0,1) ; un compte sans mesure lit la moyenne mesurée de la flotte.
- Mesure (`store::work_gains`, `Store::work_flows_since`) : les rapports
  contrat 2 (`measure_version` 2) créés depuis 12 h, leurs `work_ticks`
  sommés par compte (pauses exclues) et leurs flux (`task_flows`) nets par
  compte et par objet.
- Valorisation (`orchestrator/src/time_value.rs`) : chaque objet au prix
  courant (`rates_price::price_estimate` : médiane des cinq derniers
  fills bornée par le carnet, sinon le carnet, sinon 1 ; pièces = 1), un
  seul lecteur de prix, aucune nouvelle source. Gain = Σ quantité nette ×
  prix : produits, sous-produits, butin et pièces entrent ; intrants,
  consommables (runes, appât, munitions, nourriture), péages, morts et
  objets jetés sortent ; une vente au marchand PNJ compte ses pièces moins
  l'objet au prix courant, un achat au marchand l'objet reçu au prix
  courant moins ses pièces. Causes NON comptées : `traded` (un échange entre joueurs déplace
  la richesse, il n'en crée pas ; un don de pièces gonflerait le
  receveur) et `unattributed` (flux que rien n'explique, une alerte).
- Taux = gain / ticks de travail du compte s'il a au moins
  `MIN_MEASURED_WORK_TICKS` (6000, une fenêtre du guide : en dessous, un
  seul run d'achat ou de rangement décide) ; sinon la moyenne de la
  flotte = Σ gains / Σ ticks de travail des comptes hors staff et hors
  liste exclue (`economy_guard::excluded_accounts`, règle 11) ; rien de
  mesuré du tout (service marché absent, store en erreur, journalisée) :
  le plancher. Toujours ≥ 0,1.
- Fenêtre 12 h (`WINDOW_SECS`) : un run dure quelques minutes, mais la
  vente d'une production (rangement de banque vendu au marchand, offres
  du marché) arrive par vagues d'heures ; sur 3 à 6 h une seule vente au
  marchand fait varier un compte du simple au triple (live 2026-11-19 :
  ella_quill −0,09 à 0,28 selon la fenêtre), sur 24 h le taux garde le
  souvenir d'un niveau ou d'une activité quittés depuis longtemps. 12 h
  = ~190 rapports par compte, la fenêtre de l'audit du plan équilibre
  (flotte 0,28 pièce/tick sur la copie du 2026-11-19, 74 comptes mesurés).
- Rafraîchi au plus toutes les 300 s (`REFRESH`, la cadence du guide) par
  le premier lecteur après l'échéance (une mesure sous le verrou du
  store, deux requêtes par l'index des rapports par horloge
  `idx_task_reports_clock`, assuré à chaque ouverture du store sans
  changer la version du schéma : 138 ms sur la copie du 2026-11-19, 234
  objets valorisés) ; les autres lecteurs attendent la mesure en cours au
  lieu de la recalculer. Journal : `time value: N accounts measured over
  12 h, fleet X coins/tick …`. Lecture hors ligne d'une copie : test
  ignoré `time_value_of_a_copy` (`LIFESCAPE_CHECK_DB`,
  `LIFESCAPE_CHECK_ACCOUNTS`), fenêtre terminée au rapport le plus récent
  de la copie.

Lecteurs (tous via `brain_d17::coin_rate(compte)`) : réponse aux offres et
coût de fabrication du plafond vendeur (`brain_bids::bot_rate`,
`production_costs_for`), demande dérivée (`brain_market::derived_reserve`),
alchimie (`brain_alch::time_rate`, l'alchimiste toujours à 0), score
d'entraînement (`brain_train::fill_ctx` → `Climb::coin_rate` : pièces par
XP converties à 1 / taux), temps d'un achat (`ReadyCtx::coins_per_tick`
posé par `brain_plan::ready_ctx` : il ne fait qu'ordonner les
alternatives d'un nœud par leurs ticks estimés, jamais les règles
d'obtention), `bid-why` (taux et sa source). La ligne D17 (`best_row`) ne
sert plus qu'à l'affichage (ligne D17 de `bid-why`) ; le classement propre
du guide garde ses profits (`method_profit_in`
des nœuds argent, `kind_profits` des ambitions, le D17 interne du guide
pour sourcer une chaîne et convertir les pièces de ses lignes
d'entraînement, `brain_train::guide_covers`) : rien de ce classement ne
change. La réserve vendeur, le seuil du trajet marchand (`brain_sales`),
le butin laissé au sol, la trousse d'outils et `seller_quote` lisent
aussi ce taux depuis le lot 5 (D2) : `brain_reserve::coins_per_tick`,
second taux (meilleure méthode propre au dernier prix de vente), est
supprimé ; `OwnCosts::load(store, compte, taux)` reçoit le taux lu avant
le verrou du store (sa mise à jour verrouille le store : jamais lu
dessous).

## Arbitrage marchand ouvert à tous (D2, 2026-11-19)

Constat (plan équilibre, étape 5) : ifs en annonce à 1 pièce alors qu'un
magasin général en paie 16 sans limite à son plancher (`shop.rs2`
`calc_shop_value` : `max(100, multiplicateur − écart × delta)` pour mille
de la valeur, 10 % de 160 une fois dix ifs au-dessus de son stock de
base). Le 2026-11-19 (base en lecture seule) : 74 objets, ~138 000 unités
en annonce sous le plancher d'un magasin général, ~1,26 M de pièces
d'écart (ifs 31 226 unités, 9 vendeurs ; saule 84 390 à 1 pour 4 ;
casques de mithril, jupes et jambières d'acier, barres d'argent, thon
cru…).

Règle (décision utilisateur D2) : tout bot, teneurs compris, peut acheter
au marché sous ce qu'un marchand (ou la haute alchimie, s'il la lance)
lui rapporte, net du trajet à SA valeur du temps (D1), et revendre au
marchand : le prix du marché remonte vers l'exutoire par le jeu des
joueurs. Aucun plancher : le marchand est un acheteur réel.

Lot (`planner::merchant_arbitrage::best_lot`, pur) :
- exutoires : chaque magasin F2P ouvert à tous qui achète l'objet, valué
  UNITÉ PAR UNITÉ à son stock probable (`brain_npc_sale::shop_ladder` :
  ventes récentes de la flotte, trajets en vol, lots d'arbitrage des
  AUTRES bots, le lot précédent du bot encore détenu passant devant),
  manutention `SHOP_SELL_TICKS_PER_UNIT` (0,25 tick, dix unités par
  clic), trajet `SHOP_TRIP_TICKS` (1500) ; la haute alchimie d'un
  lanceur (net des runes, `CAST_TICKS` par unité, sans trajet) ;
- unité par unité depuis l'ask le moins cher : une unité entre tant que
  l'exutoire la paie plus que son ask plus sa manutention au taux du
  bot ; les asks montent, l'exutoire baisse : la première qui ne paie
  pas clôt le lot ; aucun plafond d'unités (utilisateur 2026-11-19 :
  les asks, la bourse et ce que paie l'exutoire bornent le lot) ; la
  bourse libre couvre chaque unité à l'ask le plus cher pris
  (l'engagement de l'offre à son ouverture) ;
- prix de l'offre : elle OUVRE à l'ask le plus cher pris ; son PLAFOND
  est ce que l'exutoire paie pour la dernière unité du lot, nette de sa
  manutention et de sa part du trajet (`net_outlet`), jamais sous
  l'ouverture : non servie, elle monte de 10 % par fenêtre jusqu'à lui
  (la marche du marché, `market_reprice`), le prix du marché remonte
  vers l'exutoire ;
- le lot paie une fois la remise à la fontaine (`HANDOVER_TICKS`) et le
  trajet au taux du bot ; proposé s'il rapporte encore `BID_MIN_PROFIT`
  (50 pièces) : son taux bat alors celui du bot (règle des producteurs,
  aucune marge en plus) ; le meilleur exutoire, puis le meilleur objet,
  au profit ;
- exemple (tests) : 100 ifs à 1, magasin à 16, taux 0,28 : lot de 100,
  ouverture 1, plafond 11 (16 − 0,07 − 1 600 × 0,28 / 100), profit
  1 600 − 100 − 1 625 × 0,28 = 1 045 ; à 15 : rien
  (93 pièces de marge, 448 de trajet) ; des asks à 1 puis 15 : les
  unités à 15 entrent une fois le trajet payé par les autres ; magasin
  à son stock de base : le lot s'arrête à la première unité qu'il paie
  ≤ l'ask.

Exécution (`orchestrator::brain_arbitrage::arbitrage_pass`, toutes les
600 s par bot inactif, hors Iron et hors teneur en cotation) :
1. valeur du temps lue d'abord (sa mise à jour verrouille le store) ;
2. (une lecture du store, ordres et deals ; en erreur la passe est
   sautée, jamais une seconde offre à côté d'une offre non vue) chaque lot
   compte ce que son offre a VRAIMENT acheté (ses deals depuis l'offre,
   `bought_since`), jamais la quantité demandée ; une seule offre
   `arbitrage` à la fois, qui monte jusqu'à son plafond et est retirée
   (`arbitrage_resized`) passé l'horizon de son motif ou pour un lot
   d'un autre objet ; retirée sans rien acheter, son lot disparaît (aucune
   unité fantôme au magasin) ;
3. asks publics des AUTRES (billets pliés dans leur objet), objets
   qu'un magasin ouvert achète, hors objets qu'un autre motif du bot
   achète déjà (une offre par objet) ; un magasin dont la prochaine
   unité ne paie pas plus que l'ask le moins cher est écarté en une
   lecture des données de jeu (aucune lecture du store par unité ni par
   objet : l'échelle d'un magasin se calcule en quelques appels à
   `gamedata::shop_sale`, jusqu'à son plancher) ;
4. le meilleur lot vendu à un MAGASIN : un objet dont l'alchimie paie
   mieux est laissé à la passe d'alchimie (`brain_alch::market_pass`,
   qui achète déjà sous le net du sort) et le meilleur lot magasin d'un
   autre objet est pris ; l'offre (motif `arbitrage`, horizon 6000
   ticks, lots entiers vers le bas) ouvre à l'ask le plus cher du lot,
   croise chaque ask, chacun payé à son prix, et monte vers son plafond ;
5. le lot est déclaré (`brain_npc_sale::note_arbitrage`) avec les seules
   unités achetées (lues aussitôt, puis à chaque passe), plus celles du
   lot précédent encore portées ; oublié au départ de son trajet ou après
   `ARBITRAGE_MEMORY_SECS` (2 h) ;
6. une fois livré, la passe de vente (`brain_sales`) envoie au magasin
   les SEULES unités achetées par l'arbitrage (`shop_split`), même en
   surstock, et le trajet les juge sur le PRODUIT ENTIER du magasin (le
   lot a été acheté pour lui), pas sur leur gain sur le marché ; le reste
   du tas suit la règle normale (surstock : le marché ; trajet jugé sur
   son gain sur le marché ; un bûcheron qui détient 5 000 ifs coupés et
   en a acheté 50 n'en exempte que 50) : un teneur qui offre 14, un magasin à 16, 200 ifs font 3 200
   pièces contre 420 de trajet, le lot ne reste jamais en banque ;
   jamais une unité sous ce que paie le marché + 1 ; le concierge porte
   le trajet.

Teneurs (`lifescape_market::maker`, champ `outlet` de `MakerInput`) :
l'exutoire net (`brain_npc_sale::net_shop_outlet` : valeur de la dernière
unité d'un lot au magasin probable, trajet partagé sur ce lot, au taux D1
du teneur ; le lot = ce que ses plafonds de risque laissent détenir,
`market_maker::outlet_units`, 10 % des fonds propres à la valeur
magasin, ≤ 500 unités) est un acheteur à ce prix :
- personne d'autre n'achète : il EST la juste valeur (régime mince, plus
  de descente du bid vers 1) ; sinon la juste valeur n'est jamais
  dessous ;
- bid ≤ exutoire − 1 : le teneur achète tout ask sous l'exutoire (ifs :
  juste valeur 15, bid 14, il croise les asks à 1) ;
- aucun plancher (utilisateur : ni magasin, ni alchimie) : un ask
  invendu baisse de 10 % par passe comme celui de tout le monde, sous
  l'exutoire aussi ;
- mené par l'exutoire, le stock au-delà d'un lot part au magasin
  (`npc_dump`). La valeur brute du magasin (`outside`) n'est pas un prix.

## Registre d'objets : d'où vient et où part chaque objet (2026-11-15)

Le registre de pièces s'étend à tout objet porté
(`sdk/src/client/item_ledger.rs`) : chaque variation du sac est un flux
attribué au contexte de l'action (boutique, échange, frais, ramassage,
alchimie, achat par dialogue, objet jeté par `Bot::drop`), sinon à la
compétence quand l'XP a bougé dans les 8 ticks (produit ou consommé par le
travail), sinon à une mort ; banque ouverte = transfert. Le rapport de
tâche prend ces provenances (`produced`, `consumed`, `shop_bought`,
`shop_sold`, `traded`, `loot`/`ground_spawn`, `lost`, `death`) ; seul un
reste que le registre n'explique pas garde la règle par différence
(2026-11-16 : remplacé, le diff net n'est plus qu'un contrôle, § Rendements).
`orchestrator economy [heures] item <nom>` liste les entrées (+) et sorties
(−) d'un objet par provenance ; sans nom, les principaux flux du monde.

## Stock de la flotte : débouchés et produits des métiers qui consomment (2026-11-20)

Constat (utilisateur 2026-11-20 : « feather, raw chicken, raw beef,
cowhide s'accumulent de façon extrême sans aucune demande. cette demande
doit exister même si c'est pour train le cooking, ou pêcher des truites
car ça rapporte bcp d'XP » ; « pourquoi personne ne fait de
runecrafting » ; « le marché doit s'équilibrer ») : la flotte détenait
1 048 638 plumes (447 000 trois jours plus tôt), 192 000 poulets crus,
193 000 bœufs crus, 161 000 peaux de vache, 124 000 essences ; asks à
1 pièce, aucun bid. Le signal « ce qui s'accumule » ne lisait que les
unités en vente (2 à 4 % du stock) et ne choisissait que le MÉTIER, jamais
le PRODUIT d'un jalon : un cuisinier de niveau 29 visait truite et
saumon, un pêcheur homard et espadon, un artisan des bijoux. Douze
quotas de runier visaient des runes d'eau (la rune la plus demandée)
alors que personne ne détient de talisman d'eau (butin rare de
sorciers, 2/128) : bots bloqués sur `missing:water_talisman`.

- Surplus = STOCK de la flotte (`market_demand::fleet_surplus_from`) :
  dernier point horaire de `holdings_hourly` (sacs, banques, porté ;
  l'annonce reste chez le vendeur jusqu'à la livraison, donc les asks
  sont dedans ; staff et Iron exclus à la capture ; un billet compte
  comme son objet ; pièces exclues) MOINS les unités que les offres
  d'achat ouvertes veulent encore (offres des teneurs exclues : liquidité,
  pas un besoin) ; seuls les objets qui en gardent (> 0). Point relu au
  plus toutes les 300 s ; magasin illisible ou aucun point : surplus vide
  (pas de donnée, pas de décision : les échelles choisissent comme avant).
  Il nourrit le débouché du besoin (`outlet_windows`, inchangé : unités ÷
  ce que la méthode la plus rapide du type brûle par 6000 ticks) et le
  choix des produits ci-dessous.
- Produit d'un palier (`ambition_supply::pick_supplied`, tous les métiers
  producteurs, rien d'écrit à la main) : un PUITS d'abord = un produit de
  la compétence du palier, ouvert au niveau du palier, dont la voie de
  fabrication mange une pile : unités de son intrant en surplus (un
  intrant qu'une voie SANS compétence fabrique compte aussi le surplus de
  ses propres intrants : peaux tannées en cuir) ÷ unités par produit,
  MOINS les unités du produit déjà empilées (`sink_pressure`), au moins
  son quota (son propre quota d'XP, `ambition_ladder::quota`). Cuisinier :
  poulet et bœuf (et tout poisson cru empilé) ; pêcheur : pêche à la
  mouche avec les plumes (truite, saumon ; la canne à mouche est achetée
  à la boutique de pêche par le blocage `missing:fly_fishing_rod` de la
  quête de production) ; artisan : cuir ; forgeron : fonte du minerai
  empilé ; runier : essence. L'XP d'un puits le justifie même quand ses
  pièces par tick sont faibles (les métiers qui consomment sont les puits
  du marché). Les puits sont tirés par la graine, pondérés par leur
  pression (les bots d'un type se répartissent sur les piles ; les runes
  déjà empilées, corps et feu, ne sont pas des puits). Sinon les produits
  du palier qu'on peut faire (offre la plus lourde, sinon la graine,
  `pick_product`), sinon le meilleur produit faisable de la compétence au
  niveau du palier ; aucun : pas de quota à ce palier (le niveau seul).
- Faisable (`product_workable`) : un outil de la voie (talisman, moule,
  canne…) que le bot détient, que la flotte détient au-delà des offres,
  qu'une boutique (ou un dialogue) vend, posé au sol, ou qu'une compétence
  fabrique (`tool_obtainable`). Un butin rare ou une récompense de quête
  unique n'en est pas un : sans talisman d'eau ni d'esprit dans la flotte,
  le runier fait air, terre (et corps, feu quand la flotte en détient au-delà
  des offres). Une offre d'achat dont la voie demande un tel outil ne
  crée aucun jalon de demande (`insert_demand_milestone`).
- La règle s'applique à l'état persisté (`revise_supplied`, à chaque
  passe de lancement dans `brain_ambition::sync_catalog`) : un jalon de
  production ouvert dont les outils sont hors d'atteinte est re-choisi
  (échelle, extension) ou retiré (réponse à une offre) ; un quota
  d'échelle inactif (rien fabriqué, but non en cours) qui ne mange
  aucune pile couvrant son quota passe à un puits quand il en existe un.
  Nouvel identifiant de jalon ; le but en cours d'un jalon retiré se
  ferme comme un jalon que le catalogue retire. Log `brain <acct>:
  milestones … re-aimed by the fleet's supply (piles to eat, tools
  someone can get)`. Tests : `planner/src/ambition_supply_tests.rs`,
  `market_demand::tests::the_surplus_is_the_held_stock_beyond_the_bids`.
- Limite connue : le flux de plumes (≈ 284 000 par jour, butin des mages
  et archers qui s'entraînent sur les poulets) dépasse de loin ce qu'une
  poignée de pêcheurs à la mouche consomme (≈ 300 plumes par 6000 ticks
  et par bot) : la demande existe désormais, l'équilibre demande aussi de
  moins ramasser.


Prix du marché, source unique (2026-11-23) : `rates_price::price_estimate` lit la mémoire du `MarketService` quand le daemon tourne (plus de 5 lectures SQL par objet), la base seulement sans service ; voir `docs/decisions.md`.

## Offres d'échange : avoirs lus une fois (lot 1.1, 2026-11-24)

`brain_trade::publish` (offres 100 % marché, étiquette `trade.publish`) lit les avoirs du bot par `brain_plan::Holdings::of(job)` comme `brain_money::publish_keeping` : l'état vivant et les verrous du marché sont lus une fois, chaque objet n'est compté qu'une fois. Avant, la fermeture `held` appelait `holdings_count` pour chaque objet de chaque ligne du guide (une copie profonde de l'état vivant et 2 requêtes en base sous le verrou commun à chaque appel, 0,13 cœur en moyenne). Les offres sont les mêmes ; preuve : `brain_trade_holdings_tests.rs` (720 scénarios sur les 9 vies réelles de `tests/fixtures/lives`, `Job` à état vivant JSON, `ready_ctx`, `free_coins`, `claimed_by_others`, `ctx.trades` et `ctx.trade_wallet` identiques à l'ancien corps).

## Rétention des ordres annulés (décision 3, 2026-11-24)

Les ordres annulés (1,3 million de lignes sur 1,46) sont purgés au-delà de **14 jours** avec leur journal `order_amends`, lignée entière finie seulement ; ouverts, appariés, réglés, échanges et exécutions restent. Fenêtres de lecture des ordres annulés : apprentissage du vendeur 24 h (`LEARNING_WINDOW_SECS`), issues d'ordres de la page économie 1 h / 24 h / 7 jours / tout, critères marché sur la fenêtre de `economy [heures]` : 14 jours les dépasse (sauf « tout l'historique » et un `economy` de plus de 14 jours, qui voient moins). Détail et commande `orchestrator retention --check` : `docs/orchestrator.md`.
