# Décisions d'architecture

- 2026-11-06 — Registre unique via `lifescape_scripts::names()` : une seule source scripts. Rejeté : double registre orchestrateur (chemins `.py` périmés).
- 2026-11-06 — `dump-transitions` porté en sous-commande Rust fidèle, test de comparaison sémantique. Rejeté : garder le générateur Python (deux codebases).
- 2026-11-06 — Données rapatriées dans `gamedata/data/`, chemins lus via `paths::root()`. Rejeté : laisser le Rust lire le paquet Python.
- 2026-11-06 — Python supprimé, gardés `orchestration/static/` (servi par `web.rs`) et `context/`. Rejeté : suppression totale (casse le dashboard et les notes).
- 2026-11-06 — Std only + `#![forbid(unsafe_code)]` par crate, JSON/HTTP/WS maison. Rejeté : tokio/serde (poids et GC/process inutiles ici).
- 2026-11-06 — Attentes jeu en ticks (`TICK_MS = 20`), garde-fous process en secondes. Rejeté : secondes partout (comportement différent à 20 ms vs 600 ms).
- 2026-11-06 — Parseur JSON unique (`lifescape-json`), gamedata et `devtools_check` branchés dessus. Rejeté : trois parseurs ad hoc (divergence silencieuse).
- 2026-11-06 — `buffer.rs` (Reader/Writer) déménagé dans `lifescape-nav`, le SDK le réexporte : un seul lecteur d'octets. Rejeté : dépendance nav→sdk (cycle) et duplication du lecteur.
- 2026-11-06 — Override 1530 supprimé : live prouve portes 1530 normales (reach suffit), aucune entrée requise ; §7.15 couvert par route `rempart_1530` + ce motif. Rejeté : surcharger sans donnée live.
- 2026-11-06 — Péage PaidOnly synthétique validé : Al-Kharid contournable à pied (détour 220 tuiles via `route`), branche couverte par `paid_only.rs`. Rejeté : or PaidOnly réel (aucun péage isolé en F2P).
- 2026-11-06 — Exemption budget 300 ms pour NoRoute-par-épuisement : `chateau_scell` met 3669 ms à prouver Disconnected (release) ; budget = plans réussis (max 140 ms). Rejeté : borner la preuve d'échec.
- 2026-11-06 — Coûts 10/20/50 gardés : DOOR 10, TRANSITION 20, UNVERIFIED 50 ; calibration live reportée phase 7 (prober). Rejeté : calibrer sans mesures d'arrivée.
- 2026-11-06 — Bornes d'exécution mesurées live : DOOR_SWING_WAIT 23 (swing vu à 17 ticks), RIDE_WAIT 41 (atterrissages 2-9, 26 max en live), CROSS_WAIT 7 (pas 1-4), PRE_OPEN_WAIT 17 (couvercle souvent déjà ouvert, calibration prober phase 7). Rejeté : bornes rondes sans source.
- 2026-11-06 — STALL 13 : 19 jambes live à 0,6-6 ticks/tuile (médiane 2), 13 = silence > 2x pire écart + marge pompe. Rejeté : seuil rond (10/15 sans source).
- 2026-11-06 — Budget temporel cost*4+347 ticks : 4 = 2x médiane marche, 347 = file portes + stalls ; aucun Timeout sur les runs live phase 5. Rejeté : budget fixe (ordres de grandeur différents).
- 2026-11-06 — Prober : premier stand reach-valide (ordre planificateur), mort→skip sans verdict, gate REBUILD 13 ticks anti-cache, runs filtrés fusionnés. 244 ok (pénalité levée), 98 no_move (exclus). Rejeté : multi-stand (un seul stand : garder les lignes non retestées) et réécriture complète (perdrait les lignes non retestées).
- 2026-11-09 — Workers sans carte : la session ne charge ni paquet ni monde ni tables, seul le handle `plan_client` + version épinglée ; le daemon porte l'unique snapshot nav. Rejeté : carte par worker (RSS et double parse par session).
- 2026-11-09 — Retrait du plan local : sans service, `travel_to`/`walk_to` rendent `Error::Travel("nav-down: …")`, jamais de Dijkstra worker-side ; la session reste vivante et les scripts réessaient par leurs boucles. Rejeté : fallback sync (divergence silencieuse entre plan servi et plan local).
- 2026-11-09 — Plan enrichi : le service renvoie par segment porte `open_op`, péage, `stand`/`cross_to`, et le verdict ride ; codec tolérant aux champs absents. Rejeté : lecture du pack en worker pour exécuter (recréerait la dépendance carte).
- 2026-11-09 — Lectures service en batch hors queue (`door_defs`, `tiles_flags`, `static_locs_near`, `in_f2p`, `toll_fence`, `wants`, `diff`, `debug`, `transitions_list`, `probe_targets`, `doors_near`), comptées dans `nav-stats`, 1 resubmit anti-skew puis `nav-down`. Rejeté : tickets d'admission + caps de queue pour ces lectures (pas de calcul, pas de file).
- 2026-11-09 — Dossier d'échec : le worker envoie sa fenêtre live, le service calcule `static_live_diff` (rayon 10) ; `replay-nav` classe toujours A/B/C. Rejeté : diff worker-side (exigeait la carte en worker).
- 2026-11-09 — Gamedata en statiques compilées (`gamedata/build.rs` → modules générés dans `OUT_DIR`, `&'static`, index triés + `binary_search`, `rerun-if-changed` par dump, pages `.rodata` partagées entre workers) au lieu d'un service gamedata. Rejeté : IPC gamedata (RAM résidente + latence + mode panne pour des dumps stables en prod).
- 2026-11-09 — `direct` branche `plan_client` (+ version) comme une session quand le service répond, sinon refuse le run au démarrage. Rejeté : run direct sans handle (rendait `nav-down` à chaque pas, divergent de la session).
- 2026-11-09 — Persistance SQLite confinée (D3) : nouveau crate `lifescape-store`, seul autorisé à dépendre d'une bibliothèque externe (`rusqlite =0.41.1`, fonctionnalité `bundled`, compilé avec le projet, aucun système requis hors `cc`) ; API typée sans fuite SQL, `#![forbid(unsafe_code)]` conservé, WAL, migrations versionnées, un seul ouvreur (le daemon). Rejeté : JSON par compte (pas de requêtes) et SQLite dans chaque crate (dépendance dispersée).
- 2026-11-09 — Base de temps D1 : engagements et budgets en ticks, graphes et historiques en horloge. Rejeté : tout en ticks (graphes incomparables entre dev et prod) et tout en horloge (comportement différent à 60 ms vs 600 ms).
- 2026-11-09 — Invendus au plancher D2 : haute alchimie si rentable (niveau 55/21, runes au prix market), sinon vente au magasin qui paie le plus, sinon jet (D10) pour le non échangeable invendable. Rejeté : détruire sans ordre et garder indéfiniment (banque 60 cases).
- 2026-11-09 — Périmètre F2P uniquement D4 : comptes, objets (`members = false` et `tradeable = true`), recettes, sorts, 18 quêtes du registre, 15 skills, géographie `in_f2p`. Rejeté : contenu membres (monde F2P confirmé, `map_members = false`).
- 2026-11-09 — Market prioritaire D5 : pause inline générique (généralisation du rescue), compteur d'engagement suspendu pendant la pause, retour à la position de départ, rescue d'abord. Rejeté : arrêt + relance (état à reconstruire) et décompte des pauses dans l'engagement.
- 2026-11-09 — Tous les échanges place de Varrock D6, autour de la fontaine (3213, 3429, niveau 0), anneau de cases adjacentes calculé via `tiles_flags`. Rejeté : échanges sur place (pas de liquidité visible, trajets non mesurables).
- 2026-11-09 — Tick D7 : 60 ms en dev, 600 ms en prod, réglé par `NODE_TICK_RATE` (défaut 600). Rejeté : taux unique (dev trop lent ou prod faussée).
- 2026-11-09 — Aucun plafond de pauses market D8. Rejeté : plafond (bot souvent apparié pénalisé sans raison système).
- 2026-11-09 — Équipement gardé D9 : meilleur objet F2P uniquement pour les styles entraînés par le but. Rejeté : panoplies de tous les styles (banque 60 cases).
- 2026-11-09 — Objets non échangeables et invendables devenus inutiles D10 : jetés. Rejeté : conservation (fuite de cases).
- 2026-11-09 — Aucune taxe ni frein à l'inflation D11 : masse monétaire seulement mesurée et affichée. Rejeté : taxe (équilibrage prématuré, hors socle).
- 2026-11-09 — Tout passe par le market D12 : aucun échange hors carnet ; objet sans repli D2 reste au carnet jusqu'à 1 pièce. Rejeté : dons et prêts entre bots (échanges invisibles, non mesurables).
- 2026-11-09 — Wilderness ouverte à tous D13, sans préparation ni détour banque ; pertes gérées par replanning. Rejeté : profil risque et équipement d'expédition (complexité sans gain F2P).
- 2026-11-09 — Graphe de prix en canvas maison D14, dans la lignée de `items.js`. Rejeté : bibliothèque externe (std only).
- 2026-11-09 — Choix market/farm D15 : trait `market_affinity` tiré à la création, fixe, qui pondère les coûts. Rejeté : choix pur coût (tous les bots identiques) et trait changeant (comportement illisible).
- 2026-11-09 — Rendements D16 : tout compte (produits, drops, spawns au sol, ramassés), provenance étiquetée non excluante ; seuls `shop_bought`/`traded` exclus. Rejeté : exclusion des drops (rendements faux en combat).
- 2026-11-09 — Banque pleine d'invendus D17 : jeter des piles entières, moins chère en valeur totale d'abord, ordre annulé. Rejeté : jeter partiel (ne libère aucune case).
- 2026-11-09 — Bots marchands D18 dans le socle : archétype du but « devenir riche », méthode `market:flip`, poste fixe place de Varrock. Rejeté : market sans marchands (liquidité nulle entre bots aux buts dispersés).
- 2026-11-09 — Tendances publiées D19 calculées sur les seules données publiques du market (carnet, exécutions), bonus de rentabilité lissé. Rejeté : signaux sur engagements des autres bots (mémoire partagée déguisée, contraire à D22).
- 2026-11-09 — Kit de comportements D20 : onze briques partagées, six archétypes, activités < 200 lignes, briques < 500. Rejeté : scripts monolithiques (woodcut 1846 lignes de code, décisions de vie dispersées).
- 2026-11-09 — Batterie de tâches D21 : le brain fixe objectif et ressource exacte ; un script ne choisit ni ressource ni palier, il trouve seulement où l'exploiter. Rejeté : choix de palier côté script (replanning impossible).
- 2026-11-09 — Réalisme D22 : aucune mémoire partagée entre bots ; un bot ne sait que ce qu'il voit, vit et ce qui est public (prix, rendements publiés). Rejeté : pénalité de foule et offres en route (connaissance cachée).
- 2026-11-09 — Fabrication et cuisine D23 dans le socle, premier client de la brique `produce`. Rejeté : socle sans fabrication (extensibilité non démontrée).
- 2026-11-09 — Décisions de vie de woodcut D24 isolées dans `legacy/bootstrap.rs` jusqu'au brain, puis supprimées. Rejeté : suppression immédiate (parité live perdue) et conservation (dette).
- 2026-11-09 — Arguments CLI conservés D25 via parseur commun vers `TaskSpec`. Rejeté : nouveau CLI incompatible (tests live et habitudes cassés).
- 2026-11-09 — Contrainte dure D26 : plusieurs centaines de bots dans 20 Go ; enveloppe RAM/CPU par composant, mesure PSS, admission de sessions, chantiers E1-E15. Rejeté : croissance sans enveloppe (effondrement silencieux).
- 2026-11-09 — Cible D27 : 300 bots 24 h/24 sur 8 cœurs / 20 Go / SSD avec serveur, base et dashboard ; grands runs au tick de prod. Rejeté : machine dédiée par composant (hors moyens).
- 2026-11-09 — Aucun plafond de présence à la fontaine D28. Rejeté : quotas de place (file artificielle, rendez-vous manqués).
- 2026-11-09 — Observabilité intégrale D29 : minimap, spectate et outils de debug conservés, optimisables jamais appauvris. Rejeté : suppression d'outils pour gagner du CPU (indispensables au développement).
- 2026-11-09 — Heartbeat espacé D30 en deux flux (léger fréquent, complet en diffs espacé). Rejeté : statu quo 1 snapshot/s/bot (~33 Ko/s/bot extrapolés à 300).
- 2026-11-09 — Plusieurs bots par process D31 acceptés dès gain CPU mesuré ≥ 20 %, groupes de 10 à 25. Rejeté : adoption aveugle (RAM déjà à 8-9 Mo/bot, le gain ne peut venir que du CPU).
- 2026-11-09 — Logs complets D32 : optimisations sans perte seules (buffer, déduplication, rotation). Rejeté : troncature (information perdue pour le diagnostic).
- 2026-11-09 — Pas de sessions humaines D33 : les bots jouent en continu. Rejeté : plages humaines (complexité sans besoin).
- 2026-11-09 — Logs D34 : 100 Mo par bot en rotation (~30 Go à 300) ; ≥ 60 Go libres exigés avant endurance (29 Go libres mesurés : faire de la place). Rejeté : logs non bornés (SSD rempli).
- 2026-11-09 — RAM n'est plus la contrainte D35 : 8-9 Mo PSS/bot mesurés, plafond 20 Mo/bot ; E7 se tranche sur le CPU de prod. Rejeté : multi-process pour la RAM (gain négligeable).
- 2026-11-09 — CPU du daemon contrainte n° 1 D36 : ≤ 0,33 % d'un cœur par bot au tick de prod ; E2, E3, E4, E8, E13, E14 obligatoires avant L5. Rejeté : market et brain avant sobriété (charge ajoutée sur le poste saturé).
- 2026-11-09 — `TICK_MS = 20` remplacé D37 par `waits::tick_ms()` (`NODE_TICK_RATE`, 600 par défaut) ; règle 5 d'AGENTS.md corrigée. Rejeté : constante 20 (dossiers d'échec annotés d'une fausse durée).
- 2026-11-09 — Tests live limités à 20 bots D38 ; tenue à 300 par coûts par bot × 300 + banc E15 à 300 faux workers. Rejeté : live à 300 (risque serveur et SSD, hors moyens).
- 2026-11-10 — L7 planner HTN + brain : nouveau crate `lifescape-planner` (pur, `lifescape-gamedata` en lecture seule) et `orchestrator/src/brain.rs` (vies `run/lives/`, autopilote, `create-user`) ; `market:flip` dans le script market existant ; `legacy/bootstrap.rs` supprimé (D24), woodcut autonome (blocked au lieu de chasser). Rejeté : but en JSON avec table de mapping (mapping en Rust exigé), nouveau script marchand (flip suffit), shop:buy exécutable (magasins = bornes de prix seulement).
- 2026-11-10 — R8 sans compte neuf : tutorial cassé à `chop`, runs depuis comptes post-tutorial existants ; le cerveau démarre au premier idle. Rejeté : debug du tutorial dans L7 (hors périmètre planner).
- 2026-11-10 — L7 livré : planner HTN + brain + `market:flip`/`shopbuy` + suppression `legacy/bootstrap.rs` (D24 close) ; alternatives source-aware (item_sources), couverture market/shop, auto-pick du stock marchand hors équipé, abandon en cascade, mapping method→(script,args) en Rust. Rejeté : shop:buy exécutable sans repli banque, farm des outils, méthodes en JSON.
- 2026-11-10 — Durcissement superviseur (découverte live L7) : un `job.inner` qui ne répond plus ne parque plus rien — try_lock partout sur le chemin chaud (supervise, ingest, convene, brain, describe avec repli `contested`), plus jamais de jobs verrouillé pendant les lectures d'état. Cause racine du verrou fantôme non isolée (verrou à 2 sans détenteur visible, aucun thread fautif identifié par backtraces) ; R8 passe malgré tout (autopilote vérifié sur petits buts, parité R1, shopbuy/flip live). À suivre : traçage du détenteur et test live long (pêche 40 + cuisine 30 + minage 30 + 1 quête).
- 2026-11-10 — L11 durcissement (1/4) market restart D39 : `MarketService::open` recharge les livres depuis le store (`resting_orders` open+matched non dormant, `Book::relist` à rang de création, `order_item` rebâti, matched orphelins rouverts, deals non finaux faillés `daemon restart`). Vérifié live : 2217 ordres / 70 livres rechargés après restart, 3 deals en vol faillés proprement. Rejeté : rejeu via `place` (recréerait fills/deals/executions fantômes).
- 2026-11-10 — L11 durcissement (2/4) ledger alimenté D40 : le contrôle de couverture tournait contre un ledger jamais crédité (tout `place` live refusé `holds 0`) ; chaque tour convene (10 s) reflète inv+banque+porté (ids numériques du snapshot, <30 s) via `sync_account` (SET). Fenêtre de sur-engagement connue entre deux syncs : l'échange physique double-vérifie, donc 0 perte, deals en échec + fiabilité en pénalité seulement. Rejeté : réservation à la pose (nouveau mécanisme, hors durcissement).
- 2026-11-10 — L11 durcissement (3/4) budget mêlée cumulatif : `run_spot` réinitialisait `ticks_limit` à chaque appel `fight` (un par cluster) sans garde externe → dépassement ~2,5× ; délai global `run_started`, reliquat passé à chaque `fight`, garde en tête des deux boucles, helper pur `budget_left` testé. Rejeté : toucher à `fight` (sémantique par appel conservée).
- 2026-11-10 — L11 durcissement (4/4) superviseur : compteur de contention par compte (log à 10 puis tous les 60 tours, nomme le compte coincé) ; cause racine du verrou fantôme toujours non isolée (impasse documentée, pas de contournement supplémentaire). Connu et accepté pour l'endurance : `watchdog_tick` dort 1,5 s + sonde jusqu'à 15 s dans le thread superviseur unique (≤17 s de supervision gelée par wedge), `supervise_once` bloque jusqu'à 5 s + `unload` 40 s par `send_worker` ; les wedges restent rares et le watchdog les résorbe. Rejeté : respawn asynchrone (machinerie nouvelle avant la recette).
- 2026-11-10 — L11 `web.rs` (1629 l., règle 1000 l.) : scission en `web_life.rs`/`web_economy.rs` REPORTÉE après la recette (risque de câblage du dispatch HTTP à la veille d'un run 72 h, fichier stable et endpoints déjà factorisés en fns pures). Rejeté : scission immédiate (churn sans gain d'endurance).
- 2026-11-10 — L11 disque D34 NON TENU : 24-25 Go libres mesurés (< 60 Go exigés) ; endurance 72 h sur SSD BLOQUÉE tant que la place n'est pas libérée (paliers + banc maintenus, recette en attente de disque). Rejeté : run d'endurance quand même (usure SSD + risque de panne).
- 2026-11-10 — L11 tick prod : `NODE_TICK_RATE` est IGNORÉ par cette révision (WorldConfig ne l'applique qu'en migration legacy `.env`, jamais avec `world.json` présent ; rien ne lit `process.env.NODE_TICK_RATE`). Le tick vient uniquement de `engine/data/config/world.json` → `node.tickRate` (60 mesuré, 1,67 t/s après passage à 600). CORRIGE L0/annexe-C et §5.11 (qui affirmaient l'inverse). Serveur relancé en conteneur `lostcity` avec `tickRate: 600` (fichier local non suivi, aucun code serveur touché, règle 10 intacte) ; rollback : remettre 60 + `docker restart lostcity`. Rejeté : variable d'environnement (sans effet).
- 2026-11-10 — L11 paliers prod (idle, tick 600) : P5/P10/P20 → daemon 2,73 % constant (0,13 %/bot), workers 0,07-0,13 % (PSS 3,6-4,8 Mo, 2 threads, RSS ~14 Mo), daemon PSS 62→65 Mo (+0,19 Mo/session), écritures daemon 0,8→1,2→2,3 Ko/s (0,11 Ko/s/bot ≤ 3,5), pushes 0,42-0,58/s/session, serveur thread monde 16,8→16,2→18,6 ms/tick (pente ≈ 0,1 ms/joueur → ~50 ms à 300, marge ×6 sous les 300 ms). Actifs (3 scripts) : workers 0,17-0,23 %, daemon 8,6 % en moyenne 5 min (pics à 13 % sur misses de plans + polls ~16/plan : E3/E14 restent le correctif). Tous les postes tiennent l'enveloppe §5.11 × 300 sauf le daemon actif (0,33 %/bot dépassé : ~2 %/bot actif) — l'admission (recalibrée ci-dessous) refuse avant de dégrader.
- 2026-11-10 — L11 T7 Varrock : 9 bots regroupés autour de la fontaine, aucun delta serveur mesurable (19,6 ms/tick en mouvement vs 18,6 idle) ; snapshots +38 % en volume (joueurs visibles) ; daemon PSS +85 Mo en une fois (paint nav à la demande, `painted` 1→65, nav rss 72→154 Mo) puis pente nulle sur 4 min (saturation, pas de fuite). `walkto` Rimmington→Varrock sans péage reste bloqué au départ (toll fence, comportement nominal non payé).
- 2026-11-10 — L11 E15 : `bench-l2r 300 60` → 25 718 plans (429/s), 100 % L1 (jambes chauffées), 0 refus cap/full/stale, 0 unknown, 25 718 pushes ingérés. Limites : 0 % de misses (chemin calcul non prouvé en charge), ni la pool du daemon ni le market ne sont exercés par le banc — couverts séparément par une rafale directe (1000 ops mixtes res-stats/quote en 0,2 s, p99 17 ms, 0 erreur).
- 2026-11-10 — L11 admission recalibrée D41 : le ratio L0 (10 %/bot en dev) sous-estimait d'un facteur ~20 au tick prod (gate à 47 bots pour un daemon à 2,7 %). Nouveau socle mesuré : 300 unités de trafic/s par cœur (2,7 % à ~9/s idle prod) ; gate à 300 au trafic idle, ~260 au trafic walkto, ~150 à 2/s/bot ; plafond absolu 300 inchangé. Re-tune avec trafic actif (plans+reports) en suspens. Rejeté : statu quo (contredit O9).
- 2026-11-10 — L11 E7/L2m TRANCHÉ : plusieurs bots par process REJETÉ (mesures prod : PSS 3,6 Mo/bot, 2 threads/bot ; le plancher fixe est négligeable, aucun gain CPU ≥ 20 % atteignable). T2 (MALLOC_ARENA_MAX) non refait : RSS 14-15 Mo/bot déjà dans l'enveloppe, valeur marginale. Rejeté : complexité multi-session sans gain mesuré.
- 2026-11-10 — L11 disque : `df` remonté à 49 Go libres (place libérée par un tiers, cause inconnue) — toujours < 60 Go D34 : endurance 72 h BLOQUÉE, paliers + banc maintenus. T8 (tempête open) : doseur E10 (2 s) tient, refus `open-rate` propres aux ouvertures rafale. T13 navigateur : non fait (aucun navigateur ici ; dashboard :200, `/api/lives` OK).
- 2026-11-10 — L11 recette : 20 t-bots + admin en place (17 autopilotes avec vies et buts mélangés dont 2 `rich:merchant`, 3 tutorial-idle en ballast, admin sans vie = diagnostic pur). ÉCARTS À LA SPEC §6.6 : 17 autopilotes au lieu de 20 (comptes t22-t25 et t03/t05/t09 bloqués au tutorial, `chop` cassé, aucun compte neuf viable) et 0 Iron (tout Iron serait un compte neuf). Options : téléporter 3 comptes tutorial sur le continent via `goto` (outil dev autorisé, setup opérateur, zéro code) puis `create-user --iron`, ou recette à 17. En suspens : décision utilisateur. Comportements à surveiller : `market:buy` à 0 coins échoue puis replanifie farm (wart coût L7, préexistant), trajets banque inter-villes longs au tick prod (t19 pêche→banque Varrock-est depuis Lumbridge).
- 2026-11-10 — L11 pêche : le bootstrap enterrait son propre outil (keep `coins` seul → `bank_deposit_all` banque le filet, puis `blocked{missing: net}` sans jamais tenter de reprise ; d'autres skills (cuisine) bancaient aussi le filet, irrécupérable). Correctif scripts (périmètre bugfix) : keep = coins + `FISH_SPEC` connus, puis `restore_banked_tool` avant achat/blocage (miroir du bootstrap minage) ; nouveau `restore_banked_tool` (retrait rang, sans réassemblage manche/tête — les filets sont unitaires), `restore_from_bank` y délègue pour les outils entiers. Pas de test unitaire (chemin live-only, comme `restore_from_bank`) : vérification live (reprise pêche + log `ok net restored`). Rejeté : toucher à `restore_from_bank` en place (risque hache/pioche) et au keep cuisine (le banking inter-skill est sain dès que la reprise marche).
- 2026-11-10 — L11 amorçage : 13 filets distribués via `giveother` admin (outil dev autorisé, setup opérateur, zéro code) aux bots ruinés sans outil (t01,t02,t04,t06,t07,t08,t14,t15,t16,t18 + joe,t19,olivia) ; impact économie ~65 pièces (négligeable, traçable en holdings). Cause : impasse bootstrap planificateur (broke+toolless, aucune voie de revenu sans outil — dette L7/planificateur, hors périmètre L11) + bug pêche ci-dessus. Ouvert : revente par le flip marchand de son propre outil (`hors équipé` n'exclut pas le porté — politique stock L13/planificateur), sorts 72 h à décider (re-subvention vs laisser caller).
- 2026-11-10 — L11 vérification pêche (20 min live, 12 bots actifs) : zéro `blocked{missing: net}` après correctif (contre boucle dominante avant), t16 cuisine ses prises (chaîne fish→cook attestée), marchands t07/t08 en `market flip` continu. Reste ouvert : revente par le flip de son propre outil (politique stock, planificateur), olivia_king coincée > 90 min en `rescue: tower` (rescue à examiner), écritures daemon 6,2 Ko/s à 12 scripts actifs (~0,3-0,5 Ko/s/session active).
- 2026-11-10 — P0.2 interfaces gelées (PRD 2, vague 0) : `sdk::provenance` passe à 10 valeurs (`death`, `unattributed` ajoutées, `picked` retiré du contrat D45) ; `planner::catalog` gèle `Activity` (id, skill, niveau, arch R/P/S/T/I/C/M/Q, époque P1/P2, prérequis, intrants, produits, poste, xp/action) ; `kit::chain_spec` ajoute `TaskSpec.chain: Option<ChainSpec>` (maillons, ticks totaux, xp par skill, valeur finale) sans toucher au CLI v2 ; `orchestrator::api_shapes` gèle les JSON market/rates/lives/holdings ; `sdk::client::travel_hook` gèle le rappel entre tronçons (Continue/RandomEvent/Fled/Dead) + `is_no_route` sur `Error::Travel` ; `nav::walk_costs` gèle l'op multi-cibles N1 (un Dijkstra, arrêt à toutes cibles, `Null` si inatteignable). Écarts assumés : `rates_service::is_farm_provenance` accepte encore `"picked"` (tolérance legacy, P1.4 la retire) ; bougies servies sans `n` (P1.3 l'ajoute depuis les exécutions) ; index lives et holdings actuels remplacés par les formes gelées (P1.5 + migration store). Rejeté : dupliquer la provenance dans un nouveau fichier (deux sources de vérité) et modifier `web.rs`/`brain.rs`/`daemon.rs`/`nav/service.rs` (splits P0.1 en cours).
- 2026-11-10 — P3.6 XP source unique : tous les priors XP des chaînes sont du dump brut / 10 (recettes, `extra_recipes`, `methods`, `spells`) ; un seul test (`chain_priors_match_dump_tenths`) épingle les taux par famille. Les rendements publiés (rates, mesurés dès n ≥ 3) remplacent les priors à froid, jamais l'inverse. Rejeté : XP codée par famille sans source (divergence silencieuse).
- 2026-11-10 — P3.6 mapping en Rust, jamais en JSON : `planner/src/mapping.rs` est le contrat méthode → (script, args) pour les 13 familles P3 (`smelt/smith/cook/tan/fire/spin/pottery/jewelry/runecraft/pick/mill/fill/essence`) plus inventaire (`string/alch/superheat/enchant`), styles (`fight:ranged|magic`), collecte (`gather:sheep|wheat`) et `craft:` routé (cuir → leatherwork, reste → cook). Conventions : ressource positionnelle d'abord (chaque script la lit en premier), `--node/--budget` après ; suffixes documentés (`bake:bread` → `bake_bread` sans positionnel, `spin:` résout l'intrant laine depuis le dump, `cook:` résout le cru, `pottery:/mill:/essence:` sans positionnel). Échec typé seulement si script absent : map `None` ou script inconnu au registre → nœud `Failed{no-script:…}` (plus de spin silencieux). Rejeté : table de mapping en JSON ou en lifestore (mapping en Rust exigé, D64).
- 2026-11-10 — P3.6 D64 strict : `usable_chains` EXCLUT les P2 simples (ni déblocage ni produit du but) au lieu de les déférer ; P1 gagne les égalités XP/tick (test d'égalité dédié). Filtre comparé au vrai produit de la chaîne. Rejeté : P2 toujours joignable (dépenses hors-but hors-ère).
- 2026-11-10 — P3.6 couverture 1→99 : chaque skill F2P a une méthode dump par tranche de 10 (`best_method` épinglé 1→99), chaque palier du brain émet une méthode mappée, chaque étape de chaîne est mappée, et les chaînes tiennent au volume (1000 unités) au-delà du dernier palier §8. Chaînes ajoutées : `enchant` (amulette → sort), `bury` (vaches → os, enterrement en boucle de combat, pas de script autonome), `lesser_alch` (démons mineurs → rune_med_helm → alchimie ; drop non garanti : makes 1.0 = borne haute, rates mesurés priment). Rejeté : chaînes P2.5 retouchées au-delà du renommage natif (`craft:gold_ring` → `jewelry:`, `craft:pot` → `pottery:`, `alch:high` → `alch:<objet>`, `string:` aux vrais noms non-enfilés).
- 2026-11-10 — P3.6 5e four STATUÉ (revue P2.1) : la tuile (3081, 9496) est le four de l'île du tutoriel (transitions `newbieladder`, zone tutoriel uniquement, inatteignable après) ; les 4 sites du catalogue §5.7 tiennent (Al-Kharid, Falador, Lumbridge, Wilderness), test `four_mainland_furnace_sites_plus_tutorial`. Renvoyé P2.1/nav : exclure les stations du plan tutoriel des requêtes F2P ou barrer les transitions retour (un bot continental ne doit pas reroutrer vers le tutoriel). Rejeté : compter un 5e site continental (aucun) et supprimer la tuile du dump (traçabilité).
- 2026-11-10 — P3.6 revues absorbées : `wilderness_legs` durci en `==` exact (2830 ticks) ; amulettes câblées aux sorts (`string:unstrung_*` réels, `enchant:` résolu par `enchant_for`, chaîne `enchant`). Renvoyés (hors périmètre P3.6, fichiers gelés) : durcir les `>=` des tests gamedata en `==` (P2.1, stations/spawns), dettes P2.4 restantes ci-dessous, affichage dashboard N8 ci-dessous. Rejeté : toucher gamedata/scripts/web depuis P3.6 (périmètres exclusifs des vagues).
- 2026-11-10 — P3.6 dette P2.4 SOLDÉE côté planner, RESTE côté scripts/SDK : les méthodes inventaire (`fire/string/alch/superheat/enchant`) sont mappées (petit : fait). Restent, avec échec typé `Usage` au run (constaté, pas contourné) : op `spell-cast` SDK manquant (`alchemy`, `superheat`, `enchant_teleport` résolvent puis échouent loud), grille du tanneur non vérifiée (`leatherwork` tan → `Usage`, jamais pressée à l'aveugle). Dossier motivé : l'exécution de ces jambes attend l'op SDK + la grille, le planificateur les propose déjà correctement. Rejeté : fallback silencieux ou mapping contourné (règle 7).
- 2026-11-10 — P3.6 dette N8 dashboard AJOURNÉE (dossier motivé) : le relais CLI existe (`nav-stats` expose `detour(sum/max/plans)`, alerte > 1,2 en place côté service), mais l'affichage dashboard exige `web_*`/`orchestration/static` (hors périmètre : seuls `brain*.rs` ouverts côté orchestrateur). Proposition au front : colonne Détour dans lives ou panneau nav-stats (somme/max/plans + alerte), alimentée par l'endpoint existant. Rejeté : toucher au front depuis P3.6 (churn hors périmètre) et dupliquer la métrique côté brain (une seule source : le service nav).
- 2026-11-10 — P3.6 écarts connus : `equip:*` reste sans exécuteur (le nœud échoue désormais typé au lieu de tourner silencieux ; l'équipement via quêtes/scripts reste à câbler, vague ultérieure) ; `tan:*` échoue typé tant que la grille P2.4 n'est pas mappée ; les chaînes `lesser_alch`/`bury` portent des priors de drop/dégâts à remplacer par les rates mesurés ; `brain` ne choisit pas encore ses jambes via `CHAINS` (choix XP/argent/objet au niveau méthode : `rank_money_method` + jitter, `best_for_*` testés en pur) — sélection par chaînes entières en vague ultérieure. Rejeté : câbler la sélection par chaînes dans `resolve_ready` (jambes multi-maillons ≠ nœuds unitaires, conception due).
- 2026-11-11 — Convention exit-code TRANCHÉE + grilles cuir vérifiées : tout script supervisé sort `Ok(0)` (but), `Ok(2)` (budget) ou `Err` (session `failed` sinon) — `equip`/`alchemy`/`superheat`/`enchant_teleport` rendaient `Ok(compte)` et marquaient `failed` à chaque succès ; les comptes restent dans le log. Grille tanneur vérifiée (`tanner.rs2` : soft 96/95/93, hard 101/100/98) et grille `leather_crafting` vérifiée (`leather.rs2` : gants 116/115/114, bottes 119/118/117, vambraces 122/121/120, chaps 125/124/123, cowl 131/130/129, armure 113/112/111) : `leatherwork` presse le x1 vérifié quand les options restent sourdes, dossier admin (modale 2311 → `if_button` 8638 → gants +1, cuir 5→4). Spawns boot imprenables exclus du F2P (`UNREACHABLE_OBJ_SPAWNS` : hache 2970,3376,1 + pioche 3009,3342,0 ; pioche confirmée `Disconnected` hors ligne, hache à confirmer live). Garde pêche : `structurally_dry` échoue loud et nommé (hint `toll` si la clôture bloque) au lieu d'attendre 16 repicks dans un pit sans eau.
- 2026-11-12 — PRD3 D-A (utilisateur) : « productible en F2P » = recette, récolte de skill, mélange, sort ou script d'objet-sur-objet dont tous les intrants sont eux-mêmes obtenables en F2P (point fixe, `gamedata::obtain`) ; drops et spawns au sol ne comptent pas. Achat chez un marchand PNJ autorisé seulement pour un objet F2P non productible (`merchant_buy_allowed`), appliqué au planner (jambes `shop:buy`, porte d'outils) et au kit (`buy_stock` → `Blocked`). Inventaire figé : `prd/PRD_3_inventaire_boutiques_f2p.tsv` (217 objets en boutique F2P, 82 achetables). Rejeté : recettes seules (le minerai resterait achetable au marchand).
- 2026-11-12 — PRD3 D-B (utilisateur) : objet productible sans vendeur au carnet → offre d'achat permanente posée par le cerveau ET graphe de production lancé ; le premier abouti ferme le nœud et annule l'autre (`brain_market::cancel_open_buys`). Ordre de résolution (`planner/resolve_obtain.rs`) : ask couvert → production faisable → marchand si D-A → offre au repos → blocage typé `missing:level:<skill>:<n>` | `missing:<outil>` | `missing:coins:<n>` (nœud `have_coins`, gagné par la méthode d'argent la plus rentable).
- 2026-11-14 — Prix courant (décision utilisateur) : la VWAP 24 h ne décide plus rien ; prix = médiane des 5 derniers fills (tout âge) bornée par le carnet, sinon carnet, sinon 1 (règles d'ouverture). Anneau mémoire par objet + lecture indexée `LIMIT 5`, jamais de scan (CPU). Le % 24 h de la page reste un affichage.
- 2026-11-12 — PRD3 prix : un objet jamais échangé vaut 1 pièce (référence : VWAP 24 h → dernier print → milieu du carnet → 1) ; le prix magasin n'ancre plus rien. La bande ×5/×0,2 ne s'applique qu'à une référence issue de vraies transactions (sinon personne ne pourrait enchérir au-dessus de 5). Cotation ZIP proportionnelle (`market::step_toward`, 5 %/pas, ≥ 1 pièce, patience 200 ticks, `market_reprice`) bornée par plafond (acheteur) / plancher (vendeur). Validé hors ligne (`market::sim_prd3`) : objet rare et demandé 5 → ~75, objet abondant reste à 1, jamais au-dessus du plafond acheteur.
- 2026-11-12 — PRD3 jamais de vente aux PNJ : `sell_for_target`/`general_store` supprimés, repli D2 = alchimie si rentable sinon jet ; le cerveau liste lui-même le surplus échangeable des bots inactifs toutes les 600 s (`brain_sales`), hors pièces, nourriture ≤ 100, keep-list, intrants du skill entraîné, outils, porté, envies. Achats `market:buy` posés côté daemon (plus de script worker : l'ordre est de la comptabilité, la livraison reste la convocation).
- 2026-11-12 — PRD3 générateurs : `../lostcity/engine/tools/lifescape-dump.mts` modifié avec accord explicite (D-C) — prérequis d'équipement par table de labels `levelrequire` (distance/magie, ordre des arguments, verrous de quête), params `levelrequire`/`rangebonus`. `gamedata/tools/dump_plan.mts` + `drop_rates.mts` : taux de drop F2P évalués depuis les sources RuneScript (bones `death_drop` inclus), `shop_access.json` (boutiques ouvertes en F2P par handler, varps de quête), ventes par dialogue, dons scriptés, recettes de config. Rejeté : tables codées à la main par objet.
- 2026-11-12 — PRD3 limites connues : `file_quests` est un indice grossier (fichier entier) réservé au choix d'équipement (Silverlight) ; 16 objets F2P sans aucune source en rev 274 figés par nom (`obtain_tests::NO_F2P_SOURCE`) ; arcs saule/érable members en 274 (meilleur arc F2P : chêne) ; pioches non forgeables en 274 (achat marchand autorisé).
- 2026-11-12 — Rates : le tutoriel ne nourrit plus les rendements (règle utilisateur) — `rates_service::is_unrated_method`, filtré à l'ingestion et au rechargement du snapshot (purge des anciens compartiments au prochain rapport).
- 2026-11-12 — Marché PRD3 sans aucun échange (constat live 16:00 UTC : 125 ventes ouvertes, 13 achats, 0 exécution depuis le 11/11, `ctx coins=0` pour tous les bots alors que les sauvegardes montrent 25 à 427 pièces, toutes en banque). Cause racine : le serveur cesse de transmettre la banque à chaque fermeture (`inv_stoptransmit(bank_main:inv)`), le SDK la retirait de `world.inv`, le snapshot publiait une banque vide → cerveau à 0 pièce (ni `market:buy`, ni offre D-B, intrants bloqués : `missing logs` alors que 22 bûches étaient à 1 pièce) et registre du market à 0 (toute offre refusée). Correctif : banque connue conservée (`World::inv_closed`, relogin, amorçage sauvegarde), heartbeat et registre la lisent. Secondaires : intrants manquants obtenus par charge d'inventaire (`need_count`, avant : 1 unité, abandon au 4ᵉ blocage), blocages remis à zéro par la progression, `have_coins` passe d'abord par les drops de pièces (hommes, gobelins). Rejeté : réservation de pièces à la pose, vente aux PNJ (interdite PRD3), achat marchand des haches (D-A : la hache de bronze reste productible, la demande attend un forgeron).
- 2026-11-12 — Redémarrage daemon sans pénalité : un worker restauré lit `idle` avant que son script ne rapporte ; pendant 120 s après la première supervision d'un compte par ce daemon, un nœud actif sans rapport repasse `ready` sans échec compté (`brain::daemon_warming`, par compte : la restauration de 14 workers dure ~90 s). Constaté live : chaque redémarrage coûtait un échec par nœud actif (trois redémarrages = nœuds abandonnés). Compteurs gonflés corrigés à la main (pénalités loggées 15:51-15:55 retirées, dépendants rétablis).
- 2026-11-12 — Graphes bloqués à vie (bh99tw2f, bbkjz2vk : « graph stuck … operator decides » puis « no goal left »). Causes : (1) jambes `farm:ball_of_wool` / `farm:bronze_pickaxe` figées dans le fichier de vie par le planner pré-PRD3 (`farm:` dès qu'une source drop existe : diablotins, nains) que `map_method` refuse (aucun spot ne chasse ces PNJ) ⇒ `no-script` ; le planner actuel dérive filage / marché+marchand D-A, mais les vies persistées gardaient l'ancienne liste ; (2) trois « no report » causés par redéploiements opérateur (16:48 : `open` qui remplace le job, le rapport `stopped` poussé juste avant part avec l'ancien job ; file du cerveau pleine qui jetait le rapport drainé) ont abandonné `have_coins` n20, et la cascade a emporté n19/n18/n14… en gardant leurs anciens `Blocked: missing …` (cause masquée) ; relance manuelle de n20 seul ⇒ dépendants restés abandonnés ; (3) un but atteint à côté d'un vieux nœud abandonné était classé `stuck` (pêche 15 faite puis jamais retirée) ⇒ toutes les compétences « stuck » ⇒ plus aucun but ; (4) la ligne « stuck » + deux entrées d'historique se répétaient à chaque passe. Correctifs : `normalize` re-dérive les jambes mortes d'un `obtain` ouvert ; la cascade écrit `dependency nX abandoned` ; `open` excuse l'arrêt (comme `unload`/`close`, effacé au lancement suivant) ; rapport remis en attente si la file est pleine ; but `done` si les niveaux live l'atteignent ; période de blocage notée une fois (`brain_stuck.rs`). Politique (règle de cycle de vie, pas un repli) : après 6000 ticks de blocage sans but à tirer, `lifecycle::revive_stuck` relance chaque nœud abandonné (budgets neufs, jambes re-dérivées, cascade comprise), au plus 3 fois par nœud, puis `graph final` et l'opérateur décide. Rejeté : relance immédiate ou illimitée, relance silencieuse sans trace (`history: graph revived`), compter les arrêts opérateur comme des crashs.
- 2026-11-12 — Budget de plan typé `BudgetExhausted` (handovers marché « square unreachable ») : le daemon debug (4 threads pool) coupait Falador/Draynor → fontaine de Varrock au `PLAN_BUDGET` 3000 ms (même jambes : 3,7-6,2 s de boucle sous charge, 2 s à vide) et la coupe répondait `Disconnected closest=` près du départ, mise en cache L1. Désormais : coupe (visites ou mur) = `BudgetExhausted` jamais caché, C/D sautés après une coupe de A (seul le péage B reste), budgets A 20 s + diagnostic 8 s (< `SERVICE_WAIT_MAX` 30 s), pire jambe mesurée 11,5 s (Varrock est → ferme Falador, 183k visites). Rejeté : garder Disconnected sur coupe (faux verdict caché), budget visites seul (25 s+ de CPU par NoRoute exhaustif).

## 2026-11-12 — Nettoyage de l'économie empoisonnée (règle 13)

Constat : `cheat giveother` depuis `admin` avait injecté 10 000 pièces à t03
(11/11 00:20Z) et 1 000 à t99 (11/11 11:11Z) ; 100 pièces étaient passées à
t01 (deal 26), et `admin` avait vendu au marché des objets trichés (deals
22, 24, 27). Décision utilisateur : plan complet.
- Sauvegarde `backup/poison-2026-11-12/` (base, `.sav`, `run/lives`, users).
- Ordres 5932/5934 de t03 annulés ; comptes t03 et t99 supprimés (`.sav`,
  `run/lives`, `run/users`) ; lignes de base gardées comme trace d'audit.
- `.sav` hors ligne édités (inventaires ré-encodés, CRC recalculé, connexion
  vérifiée) : t01 −100 pièces, t02 −1 bûche de saule, t06 −5 plumes ; t18
  avait déjà consommé sa crevette.
- Historique `holdings_*` des pièces : −10 000 du 11/11 01:00 au 11:00,
  −11 000 du 11/11 12:00 au 12/11 20:00, −100 au 12/11 21:00 (courbe
  continue : 757 avant et après l'injection).
- Code : `economy_guard.rs` refuse `giveother` (call et setup `verify`) ;
  la liste d'exclusion des totaux devient `run/economy-excluded.txt`
  (admin et bite toujours exclus).
Second passage (validé par l'utilisateur) : tous les autres `giveother`
historiques retirés des `.sav` hors ligne (sauvegarde `sav2/`), plafonnés à
ce que le compte détient encore : filets (t01, t02, t04, t06–t08, t14–t16,
t18, t19, joe_cooper, olivia_king), outils, runes, appâts, seaux, grain…
de t01/t05, clé de b9htjtfz ; t40 : 278 crevettes cuites et 74 brûlées
(dérivées des 588 crevettes crues trichées) et 2 cisailles. Ordre 5926 de
t08 (filet triché en vente) annulé. Connexions de contrôle t01/t40 OK.
Reste inexpliquée : la bosse +375 pièces du 11/11 08:00.

## 2026-11-13 — Échanges fiables : protocole de remise, verrous, audit des carnets

Constat (nuit du 12 au 13) : 620 deals, 63 conclus. Causes mesurées dans les
journaux des deux parties : sac plein au retrait (refus serveur ignoré),
stock fantôme vendu sur plusieurs deals, paires à 6–7 deals traités chacun
dans son ordre (`mismatch` puis `timeout`), convocation tardive (point sûr)
avec une échéance déjà consommée, retraits en billets cassés (la banque était
cherchée avec l'id du billet).
Décisions (règles utilisateur) :
- Remise : tout déposer à la banque la plus proche (outils gardés), retirer
  les lots exacts à Varrock ouest (billets dès qu'ils existent), puis la
  fontaine. Un seul échange par partenaire et objet (`market_lots.rs`),
  deals pris dans l'ordre croissant des deux côtés.
- Un côté qui ne peut produire ses lots rapporte `short` : ses ordres sur
  l'objet sont annulés, le côté honnête garde sa priorité.
- Passé son échéance, un bot attend tant que le daemon garde le deal ouvert
  (plafond 3000 ticks) ; le balayage couvre cette attente.
- Verrous : ce que les ordres ouverts et deals promettent (objets du vendeur,
  pièces de l'acheteur) est poussé au worker toutes les 10 s ; tout retrait
  bancaire est plafonné hors de la procédure d'échange (`client/locks.rs`).
- Audit : toutes les ~60 s, chaque ordre est pesé contre sac + banque du
  compte (sauvegarde hors ligne) moins ses deals en cours ; les non couverts
  sont annulés (`market_audit.rs`). Premier passage : 222 ordres annulés.
- Un ordre partiellement rempli (`matched`) reste annulable.
- Intégrité des carnets (revue du 13) : le livre en mémoire fait foi. Annuler
  ou amender retire d'abord l'ordre du livre (verrou moteur seul), puis écrit
  le carnet (verrou store seul) ; un ordre absent du livre (rempli, en vol)
  n'est jamais « annulé », et une ligne finale (`settled`/`cancelled`) ne
  bouge plus. La fusion des fragments se fait dans livre + carnet sans repasser
  par les gardes de placement (bande de prix, couverture). Au redémarrage, les
  deals en vol échouent et leurs lots reviennent aux deux parties (comme un
  `nav_down`). Verrous et audit comptent un ordre sur billet sur l'objet de base.

## 2026-11-13 — Cœur du planner : montée depuis le niveau live, bannissements temporaires

Constat (audit lecture seule de la flotte) : 40 % des ticks de montée
mêlée (2,74 M sur 6,90 M) rejouaient des tranches déjà atteintes
(`expand_goal` partait toujours du niveau 1 ; b8jxrdd2 « attack 10 » à
attaque 45 : 18 015 ticks sur des poulets) ; 12 bots sur 25 avaient toutes
leurs compétences bannies à vie (`stuck:<compétences>` lu sur tout
l'historique) et restaient inactifs (`graph: final`) ; un graphe fini sans
but à tirer ré-écrivait `done:` à chaque passe.
Décisions (règles utilisateur) :
- Les buts se déplient depuis le niveau live (`expand_goal_from`,
  `append_goal`, `record_block_from`) ; un nœud de montée que le niveau
  live atteint déjà est clos sans lancement ; toute tranche part avec
  `--level` (récolte et combat).
- Un but bloqué bannit ses compétences 6000 ticks seulement, cause typée
  écrite et loggée (`stuck:<s>@6000:<classe> (node <id>, <erreur>)`),
  expiration loggée une fois (`unban:<s>`). Anciennes entrées sans tick =
  expirées : les bots inactifs retrouvent un but au premier passage du
  nouveau binaire. Le tirage est retenté à chaque passe, `final` compris.
- Discipline de cycle de vie : plus aucun statut écrit hors
  `lifecycle.rs` côté daemon (`complete_node`, `retry_uncounted`,
  `end_engagement`, `insert_ready`, `reached_live`). `brain.rs` découpé
  (`brain_launch.rs`). Dette connue : le planner écrit encore `Blocked`
  au résolveur (`expand`, `resolve_obtain`) et `replan_node` change des
  statuts (appelé via `lifecycle`).
Rejeté : bannissement à vie (bots inactifs sans recours), relance
immédiate sans délai (même échec en boucle), bannir sur un manque
d'outil/intrant/pièces (sous-tâches existantes), repartir du niveau 1 en
comptant sur le script pour s'arrêter (budget de 18 000 ticks brûlé).

## 2026-11-13 — Page Erreurs : journal centralisé persistant (table `error_events`)

Besoin : toutes les erreurs au même endroit, identifiables (compte, tâche,
nœud, coordonnées, zone), agrégées par type et par signature, avec KPIs.
Décision : migration 3 de `lifescape-store`, table `error_events` alimentée
par un seul thread du daemon (`errors_ingest.rs`) :
- poussées (canal borné, jamais bloquant, pertes comptées et loguées) :
  événements `script_error` (`ingest_push`), rapports de tâche `failed` /
  `blocked` (repliés sur la ligne de l'événement de la même panne : une
  panne = une ligne), lignes `brain …` du journal du daemon (abandon de
  nœud, graphe/but bloqué, ban de skill, plafond de relance) captées dans
  `logln!` même, sans relire le fichier ;
- tirées toutes les 30 s : dossiers `run/failures/*.json` (par mtime) et
  deals `failed` (table `deals`), clé unique `source_ref` ⇒ rescans et
  redémarrages sans doublon, rattrapage des 72 h au premier passage.
Signature = message sans nombres/coordonnées/listes `[…]`/nom du compte/
chat `; last game:`. Rétention 72 h (purge horaire) : les dossiers nav
seuls font 500–1400 lignes/h (~650 o). Mesuré sur les données réelles :
36 700 dossiers + 790 deals rattrapés en ~15 s, résumé 24 h en ~0,25 s.
Taux d'échec par tâche lus de `task_reports` (échecs / runs), taux d'échec
des deals de `deals`. Rejeté : agrégation à la requête sur les sources
brutes (52 000 dossiers, 445 Mo, journal sans date) ; anneau mémoire +
instantané JSON (filtres et fenêtres à recoder, perdu entre deux
instantanés) ; analyse du fichier `orchestrator.log` (heures sans date,
rotation).

## 2026-11-13 — Équipement par paliers, prix par l'offre et la demande

Constat (audit 2026-11-13) : envies d'équipement sur la meilleure pièce
absolue (plastron noir/mithril, amulette de puissance), plafonds 7–105
pièces ouverts à 1 et jamais servis (l'offre était annulée et reposée
toutes les 600 s : sa marche repartait de la référence), jamais
transformées en nœuds ; personne ne forge ; 564 asks presque tous au
plancher 1 (17k bûches de saule, 11k plumes) ; masse ≈ 2 340 pièces,
entrée ≈ 1 660/24 h par les seuls drops mêlée.
Décisions (règles utilisateur) :
- Équipement = sous-but réel, palier suivant seulement (bronze → fer →
  acier → mithril → adamant → rune, F2P, niveaux du bot : attaque pour
  l'arme, défense pour l'armure), arme d'abord puis corps, jambes,
  casque, bouclier (`planner::gear_ladder`, `brain_gear`). Achat au
  marché seulement (D-A, aucune exception pour l'armure), plafond 50 % du
  portefeuille (choisi : un palier à la fois porte tout le budget
  d'équipement, l'autre moitié reste aux intrants et outils ; il monte
  avec les pièces) ; vendeur présent → nœuds obtain + equip_best lancés
  en priorité, ask trop cher → `have_coins` (2× l'ask) ; pas de vendeur →
  offre D-B permanente qui attend un producteur sans bloquer le bot. Un
  palier sans vendeur à la résolution ou abandonné est retiré du graphe
  (`lifecycle::withdraw_gear_step`) ; les ids retirés restent réservés
  (l'historique compte dans `next_id`).
- Prix : 1 pièce = amorçage seulement. Pas de 5 % par fenêtre de 200
  ticks dirigé par les exécutions (vente servie ↑, vente au repos ↓,
  achat au repos ↑ jusqu'au plafond, achat servi ↓) ; ouverture des
  ventes à la référence (fin de la marge +10 %) ; aucun plancher lié au
  coût des intrants (réserve = moitié d'une référence échangée, 1 sinon).
  Les ordres partiellement servis continuent de marcher ; une annonce
  sans bornes est réadoptée par la passe de ventes (hors marchands) ;
  une offre permanente garde sa marche, seul son plafond suit le
  portefeuille (`keep_bid`).
- Producteurs : leurs produits (barres, forgé, artisanat, cuisine) sont
  vendus, sauf ceux qu'une autre méthode ouverte consomme.
- Crochet de production pour les ambitions : `planner::profit::chain_profit`
  (recettes gamedata, prix marché, rendement mesuré), erreurs typées.
- Un `obtain_items` déjà couvert par les avoirs (sac, banque, porté) est
  clos sans lancement (`already_held`).
Rejeté : plafond lié au coût des intrants (contraire à la règle), viser
la meilleure pièce d'un coup (jamais servie), palier en attente active
d'un vendeur (bloquait le worker jusqu'à 6000 ticks par essai), achat
magasin pour l'armure, plafond = portefeuille entier (plus rien pour les
intrants).

## 2026-11-13 — Ambitions par bot, couverture de flotte, demande du marché

Constat : la succession tirait toujours la compétence la plus basse ; tous
les bots finissaient sur les mêmes activités (poulets, crevettes, bûches),
le marché n'offrait qu'une poignée d'objets et aucune offre d'achat ne
déclenchait de production.
Décisions (règles utilisateur) :
- Chaque bot a une ambition long terme (catalogue de 12 groupes F2P, la
  mêlée comptant pour UN groupe, + marchand) qui tire ses buts par jalons
  (niveaux, quotas de production listés, équipement, pièces).
- Couverture : au moins un bot par groupe et un marchand (groupe
  primaire), affectés aux bots dont les niveaux s'y prêtent le mieux ;
  au-delà, tirage au hasard pondéré par la demande et √adéquation (la
  règle `levels:<groupe>` qui figeait un spécialiste a été retirée le jour
  même : 9 des 12 bots hors couverture devenaient guerriers). La
  couverture ne compte que les comptes ayant un job dans le daemon (hors
  `admin`/`bite`), jamais les vieilles vies de `run/lives`. Les comptes
  existants reçoivent leur ambition au premier passage, loggée.
- (Remplacé par A2 du 2026-11-21, `docs/plan-progression.txt` : plus de
  changement facultatif toutes les 72 000 ticks, plus de retirage après
  3 blocages. Une ambition ne change qu'une fois atteinte ; un jalon
  bloqué 3 fois est mis de côté puis repris après 72 000 ticks quand rien
  d'autre n'est tirable, voir `docs/planner.md` § Ambitions par bot.)
  Ancienne règle : changement facultatif au plus une fois toutes les
  72 000 ticks ; un jalon bloqué 3 fois ⇒ nouveau tirage immédiat.
- Bannissements (6000 ticks) respectés : les jalons d'une compétence
  bannie sont sautés, jamais forcés.
- Offres d'achat ⇒ production : une offre ouverte qu'une ambition sait
  servir devient un jalon `produce` (entraînement et achat d'intrants
  compris) ; le poids des tirages suit la demande (offres × âge) et les
  profits (chaînes D58 aux prix marché, profits mesurés).
- `GoalKind::Produce` : production seulement, jamais d'achat du produit
  (sinon le quota serait « rempli » au marché).
- Plus-bas-skill réservé à l'ambition explicite `generalist` ; sans
  ambition, aucun but (erreur typée), jamais de repli silencieux.
- `farm:blankrune` → `essence_run` (l'essence n'avait aucune jambe de
  production : un runier ne pouvait que l'acheter).
Rejeté : une ambition par stat de mêlée (12 groupes, pas 15) ; changement
libre à chaque jalon (bots instables, marché erratique) ; garder le
plus-bas-skill en repli (masque une ambition manquante) ; remplir un quota
par achat.

## 2026-11-13 — Aucun bot inactif : but d'appoint, attente de fill parquée (D-SIDE)

Contexte : 5 min après le déploiement des ambitions, 12 bots sur 25
inactifs. Deux causes : (A) tous les jalons ouverts tombaient sur des
compétences bannies (`every open milestone trains a banned skill
(cooking,woodcutting)`) et le bot attendait l'expiration du ban (6000
ticks) ; (B) un nœud `market:buy` gardait le verrou pendant l'attente du
fill (jusqu'à 6000 ticks), worker inactif (offres à 1 pièce, plafonds
6–13 sur amulet_of_power, iron_platebody/legs, amulet_of_magic, raw_pike).

Décision (application de la règle utilisateur « aucun bot inactif ») :
- (A) But d'appoint temporaire (`planner::side_goal`) quand tous les
  jalons ouverts sont bannis, sans toucher l'ambition ni ses jalons :
  1. la plus lourde demande du marché à marge > 0
     (`market_demand::demand_items_with`, `chain_profit`) que le bot
     produit avec une compétence NON bannie, niveau atteint, quantité pas
     déjà détenue → `GoalKind::Produce`, origine `side:demand:<objet>` ;
  2. sinon une méthode d'argent (`GoalKind::MakeMoney`, origine
     `side:money`) ; toute résolution argent/pièces est détournée des
     compétences bannies (`steer_off_bans`, mêlée = un groupe).
  Log `brain X: side goal <but> while <skills> banned`. L'origine ne
  nomme aucun jalon : la clôture ne touche rien, le tirage suivant revient
  à l'ambition dès qu'un jalon redevient tirable. Rien de possible (Iron
  aux compétences d'argent toutes bannies) : log typé comme avant, jamais
  de repli silencieux.
- (B) Un `market:buy` posé est PARQUÉ (`lifecycle::park_for_fill`) : prêt,
  méthode gardée, sans verrou, historique `awaiting_fill`. L'offre reste
  au carnet (la livraison se fait aux points sûrs du worker, boucle de
  convocation). Chaque passe règle les attentes (`brain_filler::
  settle_parked` : rempli, partiel, échéance — mêmes règles qu'avant) ;
  le worker lance le nœud prêt suivant hors attentes
  (`next_ready_except`), sinon un REMPLISSAGE : une fenêtre d'argent de
  1500 ticks (hors compétences bannies ; depuis le plan équilibre étape 3,
  2026-11-19, tirée du guide d'argent comme un nœud d'argent, voir
  docs/economy.md, Remplissage ; avant : spots à pièces d'abord), nœud
  `fill-<id>` hors graphe (rien compté sur le graphe). Son rapport est lu
  (`brain_filler::fold_filler_report`, 2026-11-14) : un remplissage en
  échec ou fini sans travailler (0 tick, erreur) écarte sa compétence des
  remplissages suivants pendant `FILLER_RETRY_TICKS` (500) — avant, « report
  for unknown node, ignored » relançait le même `melee men` à 0 tick toutes
  les 10 s pendant une heure. Une attente
  verrouillée par un ancien daemon est parquée au premier passage.
- Équipement mêlée : un but `EquipBest{melee}` (jalon `equip` des
  ambitions guerrier/prêtre) ne développe plus le set niveau 1 en
  obtentions marché (source des amulet_of_power / iron_platebody à 1
  pièce) : l'échelle (`brain_gear`) achète la mêlée hors graphe, le but ne
  fait que porter le meilleur possédé. Les vieux fichiers perdent leurs
  obtentions ouvertes de ce set (`gear_ladder::withdraw_melee_set`, offres
  annulées). Distance/magie gardent leur set (amulet_of_magic : jalon
  `equip magic` du mage).
Rejeté : laisser le bot attendre l'expiration du ban (contraire à la
règle) ; changer l'ambition pour un ban temporaire (l'ambition ne change
qu'aux règles 72 000 ticks / 3 blocages) ; annuler l'offre pour libérer
le worker (perte de priorité, demande jamais servie).

## 2026-11-13 — Les outils se vendent

Règle utilisateur : les outils sont des marchandises comme les autres.
L'ancienne porte D52 (toute hache, pioche, filet, canne, tinderbox… jamais
vendue, par aucun bot) et son extension du jour (marteau, ciseau, aiguille,
cisailles, couteau, appât + annulation de toutes les annonces d'outils)
sont retirées. Un bot garde UNE unité du meilleur outil qu'il détient dans
chaque famille dont son travail a besoin (méthodes des nœuds ouverts,
récolte et combat compris, et compétences des jalons ouverts de son
ambition), plus les piles entières des consommables de ces méthodes
(appât, plumes, flèches, runes) ; tout le reste se vend (copies en trop,
paliers inférieurs, outils d'autres métiers) — `brain_tools.rs`. Une
annonce n'est retirée que si elle verrouille la dernière copie libre d'un
outil de travail (cas b3gybcev : son seul marteau en vente).
Rejeté : interdire la vente de tout outil (prive le marché d'une classe
entière d'objets) ; garder toute la pile d'un outil de travail (24 seaux
pour une traite).

## 2026-11-13 — Château de Lumbridge : ouvert par sa porte

Décision utilisateur : le château a une vraie porte (doubles portes
1516/1519 en (3217,3218)/(3217,3219), mur droit angle OUEST) ; le portail
des remparts est toujours ouvert, cosmétique, pas une loc. Les overrides
`one_way_doors` 1516/1519 (`passable_from: west`, posés le 2026-11-11 sans
appui serveur) sont retirés : `doubledoors.rs2` n'a aucun contrôle de côté
et reachWall1 angle OUEST accepte le stand nord sans BLOCK_NORTH, soit la
tuile du battant voisin, marchable depuis l'est. La golden `chateau_scell`
devient `chateau_entree` (+ `chateau_sud_interieur`, `chateau_draynor_men`).
L'exemption de budget NoRoute (2026-11-06) reste, sa mesure de référence
`chateau_scell` est historique. Rejeté : garder le château scellé (NoRoute
exhaustif 3-9 s, ~50/h pour men/dark_wizards).

## 2026-11-13 — Carnet jamais croisé (bronze axe 1351)

Constat live : `Book::relist` réinsérait sans apparier ; après le deal
1068 échoué (lara_lane × bmzvbp5u à 20), le bid de lara_lane revenait à
20 au-dessus d'asks tiers à 16 et le carnet restait croisé (buys
[20,12,4], sells [15,16,16,18,19]) ; un vendeur entrant servait ensuite
le bid à 20. Second défaut : `place` s'arrêtait sur son propre ordre au
lieu de le sauter, laissant le reste croisé contre des tiers.
Règle (utilisateur) : tout ordre qui (ré)entre — placement, amend,
relist après échec, fusion, réinsertion au boot — est TAKER et s'exécute
au prix de l'ordre opposé déjà au repos (un acheteur paie le meilleur
ask), quel que soit le `seq` conservé pour le rang. Guérison d'un carnet
déjà croisé (`Book::uncross`) : le taker est la dernière (ré)entrée
(estampille d'arrivée du livre ; au boot, ordre de `updated_clock`, les
relists de deals morts au redémarrage datés du boot). Exceptions : un
compte ne s'apparie jamais avec lui-même ; les deux comptes d'un deal
échoué (toute raison) ne s'apparient plus ENTRE EUX pendant
`PAIR_COOLDOWN_TICKS` = 3000 ticks (`live_tick_ms`, restauré au boot
depuis `failed_deals_since`), libres avec tout autre. `uncross_books`
tourne au boot et à chaque tour de convocation. Chaque appariement passe
par le chemin normal (`merge_fills`, `record_fill`, `refresh_order_rows`) ;
moteur puis store, jamais imbriqués.
Rejeté : relist sans appariement (carnet croisé à vie) ; prix du `seq`
le plus ancien (lara aurait payé 20 avec une hache à 16) ; interdire tout
rappariement des comptes d'un deal échoué (bloquerait des tiers).

## 2026-11-13 — Volume d'achat / volume de vente (graphique /market)

Demande utilisateur : deux volumes par bougie, « quand un mec achète il
consomme des ordres de vente, et inversement pour les vendeurs ». Volume
d'ACHAT = quantité dont le taker (ordre qui entre ou ré-entre et consomme
le carnet, règle du carnet jamais croisé ci-dessus) est un acheteur ;
volume de VENTE = taker vendeur. `Fill::taker` porte ce côté ; il suit le
deal (`deals.taker_side`), puis l'exécution écrite au règlement
(`executions.taker_side`, seuls les deals réglés impriment), les bougies
(`candles.buy_volume`/`sell_volume`, reconstruites depuis les exécutions)
et les prints live (`s`). Migration 4 du store : colonnes ajoutées
seulement (une transaction), anciennes lignes = côté inconnu NULL, compté
dans le volume total `v` seulement. API `history` : bougies `vb`/`vs`,
trades `s` ("buy"|"sell"|null). Front : vert (achat) au-dessus d'une ligne
de base au milieu du panneau volume, rouge (vente) en dessous, même
échelle ; l'inconnu s'empile en gris au-dessus du vert. Rejeté : deviner
le côté des anciennes exécutions (prix vs bougie précédente) ;
recalculer `vb`/`vs` à chaque requête au lieu du cache de bougies.

## 2026-11-14 — Prix courant borné par les prix d'impact

Constat : le prix courant (médiane des 5 derniers fills bornée par le
meilleur bid / meilleur ask) se laissait fixer par une poussière : une
unité listée à 1 pièce ramenait à 1 le prix d'un objet échangé par lots
de 100, pour tous les bots (cliquet à 1 pièce). Pratique des vraies
places : le dernier prix seul n'est qu'un AFFICHAGE ; le « nominal
price » de HKEX = dernier prix borné dans [meilleur bid, meilleur ask] ;
le « mark price » des dérivés (BitMEX, Binance, OKX) lit des prix
d'IMPACT (le prix pour remplir une taille significative) et des
médianes, précisément pour qu'un ordre minuscule ne bouge pas la
référence. Le nôtre : médiane des 5 derniers fills bornée par les prix
d'impact, taille d'impact N = médiane des quantités de ces 5 fills
(1 ≤ N ≤ 1000, jamais échangé → 1) ; un côté de profondeur < N ne borne
pas ; jamais échangé, règles inchangées (milieu, sinon un côté, sinon
1). Bande ×5/×0,2 et drapeau `traded` inchangés. CPU : anneau mémoire
(prix, quantité) par objet, une passe sur les quelques meilleurs ordres
du carnet mémoire ; côté store une lecture indexée des meilleurs ordres
(`LIMIT 64`, arrêt dès N couvert). Rejeté : meilleur bid/ask (poussière
souveraine) ; VWAP de profondeur sur tout le carnet (scan, et une
profondeur lointaine n'est pas le prix du moment) ; ignorer le carnet
(un vrai ask profond plus bas EST le prix du moment) ; filtrer les
ordres sous un seuil de quantité fixe (un objet échangé à l'unité serait
aveugle à son carnet).

## 2026-11-14 — Rentabilité de tout le marché, demande dérivée, tableau des commandes

Contexte : demande utilisateur « évaluer la rentabilité en fonction de
toutes les dépendances et des rates, pour tout le marché » ; seuls les
bids `pot_flour` étaient servis, aucune barre ni minerai n'était demandé
au prix que justifient les armes.

Décision :
- Le moteur de réponse aux offres évalue chaque objet de valeur (bids,
  prix courant avec volume, plancher d'alchimie du lanceur), coût
  récursif avec tous les intrants, sites réels (site du brain au niveau
  de combat, marche entre étapes, péage, bateau, outils achetés une fois,
  remise à la fontaine) ; le forfait de 800 ticks par réponse est retiré.
- Revenu = ce que le marché absorbe (bids au-dessus du coût, 50 % du
  volume 24 h au prix courant derrière les asks déjà là, moins offre en
  route, stock propre et réclamations) ; moitié par producteur.
- Entraînement amorti : coût net des produits vendus pendant la montée,
  nul si l'ambition monte déjà la compétence, un lot sur 4 sinon.
- Demande dérivée : l'offre permanente d'un intrant (D-B) est plafonnée et
  ouverte par la réserve dérivée du produit (80 % de sa valeur moins
  temps et autres intrants).
- Réclamations publiées sur un tableau public (unités par objet, sans
  nom) : l'équivalent des commandes d'artisanat d'un vrai jeu. D22 (aucune
  mémoire partagée) tient car l'information est publique et anonyme ; le
  rejet D22 visait des « offres en route » lues dans l'état caché des
  autres bots.
- Poids d'ambition : un type sert toute demande que sa compétence
  primaire fabrique à n'importe quel palier, ses intrants à moitié par
  étape ; l'échelle du forgeron va jusqu'à l'adamant.

Rejeté : garder le forfait de trajet (pénalise les petits lots proches) ;
imputer toute la montée au lot (personne ne monte jamais) ; offres
d'intrants au prix courant seulement (une barre à 2 ne fait bouger
personne) ; lire les buts des autres bots (connaissance cachée, D22).

## 2026-11-14 — Cache de routes central, rapports de taux différés

Constat (VPS 13:00) : daemon ≈ 19 % d'un cœur, dont `plan-query` 6 %
(`walk_costs`) et `plan-pool` 5,8 % (Dijkstra des ratés) ; 17 Mio/min
écrits sur disque, dont ~15 par `run/rates-snapshot.json` (790 Ko
réécrits à chaque rapport). L'ancien L1 (1024 plans sous la clé complète,
préfixe/suffixe par balayage JSON de tout le LRU, danger ignoré) servait
~55 % des requêtes ; les options fragmentaient les clés (tags de pièces,
péage) alors que le plan trouvé n'en dépend pas.

Décision :
- Un cache de routes unique dans le service, lié à la version du
  snapshot (vidé au `reload-nav`), réutilisation PROUVÉE : dominance
  d'options (tags, péage, bans, danger : règles de sous-graphe), sous-
  chemins entre points de coupe re-tarifés pas à pas (exacts), épissures
  par marches locales servies seulement si le surcoût est prouvé ≤
  `max(4, 6 %)` par une borne inférieure (inégalité triangulaire sur le
  chemin optimal en cache). Négatifs sous la clé complète, TTL 60 s.
- Mêmes gains hors cache : mémo des poches scellées par version, lecture
  du monde sous verrou partagé, arrêt de Dijkstra au plancher de rang
  pour les destinations bloquées (réponse identique), horizon de
  `walk_costs` (64 + 4 × distance), réveil des attentes `plan` par
  condvar, ligne `cpu-profile nav` par minute.
- Snapshot des taux : marqué sale à chaque rapport, écrit au plus une
  fois par minute (`rates-flush`) et à l'arrêt propre. Perte possible au
  crash / SIGTERM : la dernière minute d'agrégat (pas de gestionnaire de
  signal sans `unsafe`) ; les lignes brutes du store restent.

Rejeté : clés normalisées à l'aveugle (servir un plan à des options qu'il
ne valide pas) ; épissure acceptée sur un simple « jambes courtes » (2 ×
jambes est une borne trop lâche : elle refusait presque tout, ou alors
il fallait accepter un surcoût non prouvé) ; A* (heuristique admissible
cassée par les rides/bateaux, risque sur les goldens) ; TTL sur les plans
positifs (le monde statique ne change qu'au reload) ; écrire le snapshot
à chaque rapport en asynchrone (même volume disque).

## 2026-11-14 — Chemin court prouvé, coût fixe des plans

Constat : après le cache de routes, nav ≈ 7-8,5 s CPU/min ; 52 % des plans
≤ 3 cases, 77 % ≤ 8, chacun payant le planificateur complet ; profil par
étape : le `DangerMap` (≈ 180 carrés live, HashSet de ~50 k cases, ~7 ms)
reconstruit par Dijkstra, par `analyze` et par `walk_costs` dominait tout.

Décision :
- `DangerMap` en bitmap dense par niveau (même réponse par case).
- Sauts courts (même niveau, Chebyshev ≤ 8) répondus sur `plan-query` par
  un Dijkstra de marche fenêtré aux règles du planificateur, servi
  SEULEMENT si l'égalité de coût est prouvée (bornes des arêtes sautées :
  portes, bord, rides) ; sinon le planificateur. Distance nulle évitée
  dans le SDK.
- Coût fixe restant : danger trié, comparaisons de listes sans tri,
  cache F2P par zone, `walk_costs` en hachage identité + borne de but
  admissible, poches sans relecture des portes, codec sorti de `service.rs`.
- Compteurs `fast_hits` / `fast_zero` / `fast_declined`.

Rejeté : heuristique « court donc ligne droite » (non prouvée, portes et
clôtures) ; mettre les sauts courts en cache (8 k entrées pour des plans de
1-3 cases, et la clé contient la liste de danger) ; trame binaire pour les
options (JSON ~60 µs, gain marginal, compatibilité des workers) ; abaisser
le plafond des poches ou l'horizon `walk_costs` (changerait les réponses).
Rejeu : 73,3 s → 10,0 s CPU (−86 %, danger live), 9,9 → 7,0 s (ancien
profil) ; prévision live ≈ 1,1 s/min.
## 2026-11-14 — Géants des collines sans clé, Wilderness à la ligne moteur

Constat live : aucun bot `melee ladder` n'allait aux géants (george_97,
combat 75, chassait les gardes ; log `gate BrassKey closed`). Quatre causes :
(1) le ladder exigeait la clé en laiton, jamais obtenue (spawn (3131,9862)
souterrain, donc aucune jambe `ground:`) ; (2) la nav répondait
`NeedsRequirement` dès que le chemin levé passait la porte à clé 1804,
sans chercher le détour sans clé (trappe d'Edgeville, portails 1558/1557
du donjon : 260 contre 171) ; (3) `danger::in_wilderness` lisait tout
z ≥ 3520 comme Wilderness, souterrains compris : chaque chasseur de
donjon était agressif à vie, aucun camp souterrain voisin n'était sûr ;
(4) aucune échelle de cave ne remontait (`dump-transitions` sautait
`ladder_from_cellar`, en-tête commenté) : un bot descendu ne pouvait plus
banquer. Décisions : la nav relance une recherche stricte bornée par le coût
(`2 × levé + 64`) avant `NeedsRequirement` ; Wilderness = test moteur
`Player.isInWilderness` (z 3520..6400 et 9920..12800, x 2944..3391) ; les
géants sont `Gate::Open`, la clé possédée ne sert que de raccourci
(`Rung::shortcut_key`, gardée à chaque voyage) ; un camp souterrain est
refusé si un chasseur de l'approche (boîte trappe→camp ± 50) qui
attaquerait ce niveau de combat brise la ligne de repas en deux coups
(`approach_threat`, même règle que `burst`). Rejeté : faire obtenir la
clé (inutile, le donjon y mène) ; exiger la passivité de tous les
chasseurs du trajet (hobgoblins armés : combat 85).
Restent hors ladder : géants moussus (salle derrière la toile à trancher
`bigweb_slashable` (3146,9898), aucune arête nav), donjon des glaces
(pas de banque F2P à `BANK_TREK_LIMIT` de Mudskipper Point).

## 2026-11-14 — Aucun bot inactif (2) : achat plutôt que combat, ban traversé, passes enchaînées, détecteur

Constat live (60 bots) : ryan_mason (mage épinglé, 0 pièce) inactif 30+ min,
un nœud toutes les ~1,5 min, `obtain airrune` bloqué `missing:combat:43`
(sites du sol/drop sûrs seulement à 43) puis `reach_combat 43` (style magie)
bloqué faute de runes, en boucle ; aucune méthode d'argent lancée. Ailleurs :
1,5–2 min sans décision après chaque nœud clos sans lancement (owen_wood,
lily_brook, jim_ellis : pièce d'équipement déjà détenue, enchère parquée) ;
remplissage refusé tant que toutes les méthodes d'argent sont bannies
(george_97 « no filler … (strength) »).

Décisions :
- Une obtention dont les jambes de terrain exigent un combat que le bot n'a
  pas, alors qu'un achat la vend (marché, boutique, vendeur de dialogue,
  jambe chiffrée), bloque sur les pièces de l'achat (`have_coins`), jamais
  sur le niveau de combat (`resolve_obtain::prefer_purchase_over_combat`).
  Sans jambe d'achat (Iron, non échangeable), le combat reste le blocage.
- Filet : un blocage `combat:N` dont un `reach_combat ≥ N` attend déjà le
  nœud bloqué est un cycle : abandon typé immédiat (`cycle: …`), jamais un
  jumeau neuf (`lifecycle::cycle_twin`). Objets et niveaux exclus (une
  montée bloquée sur les barres du palier suivant reste normale).
- Fenêtre d'argent obligatoire (remplissage, nœud pièces, but `side:money`) :
  hors bans si possible, sinon la mieux classée travaille À TRAVERS son ban
  (`side_goal::steer_for_work`, log `through the <skill> ban`), jamais à
  travers un remplissage qui vient d'échouer. Un ban ne laisse jamais un bot
  sans rien faire (règle utilisateur).
- Tick simple du cerveau sur l'horloge (`PLAIN_TICK_SECS` = 3 s) et non plus
  « une passe superviseur sur 6 » (balayage de ~8 s à 60 bots : un tick par
  50–90 s). Une passe qui a changé la vie sans rien lancer est suivie d'une
  autre aussitôt, jusqu'à `brain_chain::CHAINED_PASSES` (6).
- Détecteur (`brain_idle`) : un worker piloté par le cerveau (fichier de
  vie), connecté, ni en pause ni tenu par l'opérateur, sans script depuis
  5 min écrit `brain <compte>: idle <N>s without a script: <3 dernières
  décisions>` → ligne `idle_bot` de la page Erreurs ; répété toutes les
  15 min tant que ça dure.
Rejeté : entraîner 39 niveaux de combat pour une rune à 1 pièce ; attendre
la fin du ban ; un remplissage générique sans attente parquée (non demandé :
le détecteur rend visible tout autre cas).

## 2026-11-14 — Trousse permanente et équipement complet (utilisateur)

Décision utilisateur, pour TOUS les bots (non combattants compris ; Iron :
sans marché) :
- Un bot garde ses outils quand il change de but. La garde des ventes
  (`brain_tools::kept_tools`) ajoute la trousse (`planner::tool_kit`) au
  travail en cours : par famille la meilleure hache / pioche détenue (même
  au-dessus du niveau) et la meilleure qui travaille à son niveau (pioche :
  niveau de minage, `pickaxe_checker.rs2` ; hache : toute hache détenue,
  `woodcutting_axe_checker` sans niveau en 2004), 1 marteau, 1 tinderbox.
  Paliers inférieurs et copies en trop : surplus vendu. Même garde pour le
  concierge de banque (`space:cleanup --keep`, avec l'équipement gardé) et
  l'alchimie.
- Trousse permanente : hache, pioche, marteau, tinderbox. Achat
  (`tool_kit::kit_purchase`, passe `brain_tool_shop` de 60 s, banque
  diffusée, aucun pas d'équipement ouvert, avant le plan d'équipement) :
  d'abord la trousse de base (marteau, tinderbox, pioche, hache manquants),
  le meilleur palier ≤ 25 % (`TOOL_SHARE_PCT`) du portefeuille libre, sinon
  le palier le moins cher ≤ 50 % (`KIT_BASE_SHARE_PCT`) ; puis les
  améliorations : meilleur palier au-dessus du palier qui travaille, ≤ 25 %.
  Palier hache : niveau de bûcheronnage (règle utilisateur) ; le niveau
  d'attaque ne compte que pour manier (le serveur coupe avec la hache dans
  le sac). Prix : coût de l'objet (Bob, Nurmof ; magasins généraux 1 pièce).
- Exception D-A (haches de la trousse, `obtain::kit_shop_route`) : Bob's
  Brilliant Axes vend bronze, fer, acier. Le pas d'équipement d'une hache
  porte `market:buy` puis `shop:buy` : un ask couvert d'abord, sinon la
  boutique ; jamais une offre au repos que personne ne remplit. Les
  obtentions du graphe gardent D-A (leur hache attend un forgeron). Mithril
  et plus : marché seul (liste d'envies).
- Équipement complet : le plan d'équipement (`gear_plan`) garde un
  emplacement VIDE tant qu'une amélioration d'un emplacement déjà équipé peut
  céder (budget court) ; jamais vendu (`kept_gear`). Iron : plan restreint
  aux pièces de boutique (`plan_gear_from`, `merchant_route`), au prix
  boutique, déposé en pas d'équipement.
- Pas d'obtention d'équipement close par un autre membre de la famille :
  un pas qui veut `bronze_pickaxe` ne se ferme pas sur une pioche de rune
  au-dessus du niveau (`brain_launch`, `is_gear_obtain` → compte exact).
Rejeté : offre marché à 1-2 pièces sur une hache de base ; achat du palier
maximal sans budget ; garder tous les paliers (le surplus finance le reste).
Non fait : ramassage des spawns au sol pour un bot à 0 pièce (la trousse
attend qu'il gagne ses 2 à 32 premières pièces).
- 2026-11-15 — Admission de sessions retirée (E1 enveloppe, E10 pas d'ouverture 2 s) sur décision utilisateur : tout `open` passe immédiatement ; `admission.rs` → `disk_guard.rs` (avertissement D34 seul). Rejeté : garder le pas d'ouverture (création de comptes refusée à la suite).

## 2026-11-16 — Rendement = bilan de flux signé, seule mesure (plan rendements, R0-R1)

Décision utilisateur (plan `docs/plan-rendements.txt`, D1-D20 et §8) :
on ne mesure qu'une chose, le RENDEMENT d'une activité, bilan de flux
SIGNÉ par 6000 ticks de travail : ce qui entre (+) et ce qui sort (−),
mesurés de la même façon. Tout le reste en est dérivé, jamais mesuré à
part :
- XP/6000 = Σ rendement(unité porteuse d'XP) × XP de l'unité (dump / 10,
  `method_way::action_xp`) ; unités : P produit réussi, C intrant consommé
  (bûche brûlée, os enterré, objet alché ou enchanté, essence), S lancer
  de sort payé, K kills / dégâts par type de PNJ (combat.rs2
  `give_combat_experience` : dégâts × 10 dixièmes × 4 selon le style
  (contrôlé 1,33 × 3, longue portée 2 + 2, magie 2) × `combat_xp_multiplier`
  du PNJ, PV × 1,33). L'XP observée n'est qu'un contrôle (D4, alerte > 5 %).
- Profit/6000 = Σ flux signés × prix courant (médiane des 5 derniers fills
  bornée par le carnet, D12) + flux de pièces (péages, alchimie).
- Guides money making et entraînement GÉNÉRÉS (une ligne par méthode fine
  × site × palier d'outil × tranche de 5), lus par les bots et affichés au
  dashboard (D1, D2), jamais écrits à la main.

Résumé D1-D20 : D1 guides bots = dashboard ; D2 clé méthode fine + site +
outil + tranche ; D3 combat = kills par PNJ ; D4 XP observée = contrôle ;
D5 recette sur stock au prix de vente ; D6 classement profit/6000, trajets
et marché comptés ; D7 déclin par ticks de travail (demi-vie ~60 000) ;
D8 mesures v1 purgées (confirmation à l'exécution) ; D9 prérequis +
confiance, ni capacité ni risque ; D10 tirage pondéré ≤ 15 % du top ;
D11 guide public seul ; D12 prix courant ; D13 traits marché ↔ autarcique
et rapide ↔ économe ; D14 exploration ~5 % sous 3 mesures ; D15 100 %
market au prix courant ; D16 chaînes = lignes à part ; D17 pièces → temps
au profit de la meilleure ligne accessible ; D18 tous les sorts F2P
méthodes du planificateur ; D19 unités comptées par le registre par action
du SDK + compteurs d'événements, diff net = contrôle ; D20 quêtes = lignes
raccourci du guide d'entraînement.

§8 (consommation de tous les skills) : chaque sortie d'objet d'un run a une
cause ; `lost` et `unattributed` sont des alertes à zéro visé.

R1 (fait) :
- Contrat de rapport 2 (`report_contract.rs`) : méthode fine du
  planificateur transmise par la jambe (`--method`, drapeau de session
  retiré avant le script, `report_meta.rs` ; sans méthode transmise :
  `method_source = "none"`, rien d'inventé), site, cible, outil/arme,
  style de combat, niveaux de tous les skills au départ, `work_ticks` et
  `pause_ticks`, bilan `flows` [{name, cause, qty}], `units`
  {product, input, cast, kill, damage}, `alerts`. Les champs v1 (`items`
  aux provenances D45, `activity`, `ticks`) restent dérivés des causes :
  l'agrégation actuelle lit le même rapport jusqu'à R2.
- Causes (`flow_causes.rs`) : product, byproduct, input, ammo, rune, bait,
  supply, food, discarded, loot, ground_spawn, fee, death, shop_bought,
  shop_sold, traded, unattributed. Registre SDK (`item_ledger.rs`) : sac +
  équipement porté observés ensemble (porter ne sort rien, une flèche tirée
  sort du carquois) ; actions ciblées par objet et par signe (manger,
  enterrer, jeter, ramasser, lancer un sort) ; banque ouverte ou fermée
  depuis < 2 ticks = transfert ; pertes < 30 ticks après une mort = mort ;
  XP par stat dans la fenêtre. Compteurs `run_events.rs` : lancers payés
  (XP de magie dans les 12 ticks), dégâts et kills sur la cible (masques
  NPC_INFO 0x1/0x10 décodés : dégâts, type, PV, PV max ; le serveur
  n'envoie pas l'attaquant).
- Diff net (sac + porté + banque) = contrôle de cohérence seul : un écart
  avec la somme des flux d'un objet est une alerte `residual`, jamais un
  rendement.
- Store schéma 5 : colonnes de contexte de `task_reports`
  (`measure_version` 1 = ancien rapport, 2 = contrat 2), tables
  `task_levels`, `task_flows`, `task_units`, `task_alerts`. Purge des
  mesures 1 préparée, NON exécutée : `orchestrator purge-measures-v1`
  (simulation) puis `--confirm`, daemon arrêté (un daemon schéma 4 refuse
  un fichier schéma 5).
Rejeté : garder le diff net comme source des flux (il efface ce qui est
produit puis consommé dans le même run : os ramassés puis enterrés, coupe +
feu, fonte + forge, poterie façonnage + cuisson) ; mettre la méthode fine
dans `method` (changerait la clé de l'agrégation actuelle avant R2).

## 2026-11-15 — Achats aux marchands (remplace D-A pour l'achat)

Règle utilisateur : tout objet F2P qu'un marchand F2P stocke peut lui être
ACHETÉ, fabricable ou non (`gamedata::obtain::merchant_buy_allowed`,
planner.md § Achats aux marchands) ; `resolve_obtain` passe par la
boutique quand elle ne coûte pas plus que le marché et que le
portefeuille paie. Le prix du marchand plafonne le marché et retire des
pièces du monde. D-A (2026-11-12, achat réservé aux objets non
productibles) ne vaut plus pour l'ACHAT ; la vente aux PNJ reste
interdite jusqu'à la vague 2 du plan marché (Q3 ci-dessous). Rejeté :
garder D-A (offres que personne ne sert sur des objets en boutique, C12).

## 2026-11-16 — Modèle de marché : lignée, motif, besoins persistants (plan marché, vague 1 A)

Décisions utilisateur (`docs/plan-marche.txt` §9), elles priment sur les
recommandations du plan :
- Q0 : tick réel 60 ms (`world.json`, environnement accéléré, 600 ms un
  jour) ; tout horizon s'exprime en ticks, 2000 ticks = 2 min aujourd'hui.
- Q1 : un amend garde sa lignée par une colonne `replaces`, statut
  inchangé (la ligne remplacée reste `cancelled`, `cancel_reason =
  'amended'`).
- Q2 (vague 2, M3) : concession en temps vers la limite PROPRE de
  l'ordre, `p(t) = ouverture + (limite − ouverture) × (t/H)^(1/β)`,
  horizon H par motif, vitesse β réglée par `price_patience` × urgence ;
  retour ZIP sur les fills publics conservé. Le pas de 5 % reste en
  vague 1.
- Q3 (vague 2) : vente au magasin PNJ des invendables quand le marché
  paie moins que le marchand (exception à D-A, comme un joueur ; la
  monnaie créée est suivie par `orchestrator economy`).
- Q4 (vague 2) : ordre arrivé à sa limite sans contrepartie : le vendeur
  est retiré à H, l'acheteur reste au carnet tant que son besoin existe.
- Q5 (différé, après plan-rendements R2/R4) : stock-cible d'intrants sur
  la tranche en cours et la suivante, plafonné par `market_affinity` et
  le budget.
- Q6 (vague 3) : teneurs de marché DÉDIÉS (nouveaux comptes `create-user`,
  phase de jeu jusqu'au capital cible, puis cotation à profit selon le
  stock autour de la fontaine de Varrock, informations publiques
  seulement, règle 13) ; `market:flip` SUPPRIMÉ en vague 3.
- Q7 : achats boutique rares (Champions' Guild, Lundail) permis à tous les
  bots, routes vérifiées d'abord (vague 1 B, M9).
- Q8 : les bids sur objets introuvables sont laissés tels quels (une
  demande comme une autre, ni filtrés des signaux ni retirés).

Fait en vague 1 A (M0 + M1 + M2) :
- Store schéma 6 (`lineage.rs`) : colonnes `replaces`, `root_id`,
  `root_clock` (t0), `motive`, `cancel_reason` ; la migration reclasse
  l'historique : une ligne `cancelled` remplacée par la ligne suivante du
  même compte, objet et côté créée à ≤ 1 s de son annulation est un
  amend (live : 306 949 amends sur 353 553 annulations). Une transaction,
  échec = schéma 5 intact.
- Motifs (`market_lineage.rs`) : `need` (nœud bloquant, offre D-B),
  `gear`, `tool`, `stock` (alchimie), `surplus`, `loot` (réserve `Found`),
  `flip` ; vide = non dit (ordres de worker). Horizons §3.5 : need 6 000,
  gear/tool/surplus/flip 36 000, stock/loot 72 000 ticks. `QuoteBounds`
  porte lignée, t0, motif, horizon, ouverture ; l'adoption après
  redémarrage les relit en base (`QuoteBounds::for_row`).
- Âge de la demande (`market_demand`) = âge de la lignée (C1).
- Besoins persistants (C3) : `place_obtain_bid` reprend l'offre au repos
  du compte sur l'objet (lignée `need` d'abord, `keep_bid_from`) au lieu
  de l'annuler et de la reposer au prix de mémoire ; l'échéance de 6000
  ticks termine la JAMBE marché du nœud (échec compté, replanification),
  jamais l'offre ; l'offre se ferme quand le besoin est servi
  (`need_met`) ou disparu (`need_gone`, balayage
  `brain_market::release_orphan_needs` : aucun nœud ouvert ne veut plus
  l'objet).
- Plan d'équipement tenu (C2, `brain_gear_hold.rs`) : budget lissé
  (25 % de chaque lecture), un emplacement garde sa pièce tant que son
  plafond reste ≥ 70 % du plafond initial, replanification complète au
  plus une fois par 36 000 ticks ou sur gain de palier (palier de niveau
  de combat 1/5/10/20/30/40/50/60, pièce acquise ou perdue).
- Séquestre (C4) : les pièces engagées étaient déjà soustraites du
  portefeuille des obtentions (`ctx.coins` libre) et verrouillées en
  banque (`set_locks`) ; l'audit de couverture BAISSE désormais une offre
  découverte au prix que la bourse couvre (amend, la lignée continue) au
  lieu de l'annuler, et classe les lignées par t0.
- Crédibilité (C5, §3.6) : aucune offre d'outil, d'équipement ou D-B dont
  le plafond est sous le plancher public de l'objet (valeur de basse
  alchimie, ou prix courant échangé / 4, au moins 1) ; une offre de
  souhait devenue non crédible est retirée (`credibility`). Les achats
  bloquants (`market:buy`) n'y sont pas soumis (le planner choisit déjà
  la jambe sur le portefeuille).
- Annulations motivées (`cancel {reason}`) : `amended` (réservé),
  `gear_plan`, `audit`, `need_met`, `need_gone`, `credibility`.
- Mesure : `orchestrator economy` imprime la section marché = critères
  §6 (`Store::market_criteria`).
- Un carnet par objet, billet compris (constat M9 2026-11-16 : Gold bar
  ask 51 sur 2357, bid 59 sur son billet 2358, jamais croisés, ~40
  objets coupés en deux) : `op_place` range un ordre posé sur un billet
  dans le carnet de l'objet de base (`market_audit::book_item`) ; au
  démarrage, les ordres au repos sur un billet passent au carnet de base
  (`rebase_note_orders`, idempotent : la correspondance billet → objet
  vient de gamedata, que le store ne lit pas, d'où ce pas au boot plutôt
  que dans la migration SQL). Le deal nomme l'objet de base ; la remise
  porte des billets (`market_client::trade_id`) et le vendeur retire la
  forme que sa banque tient : avant, un deal sur l'id du billet faisait
  retirer le billet lui-même de la banque, qui ne tient que des objets
  de base.
Rejeté : statut `amended` (Q1 b retenu, l'existant garde son statut) ;
annuler les offres non crédibles des besoins bloquants (vague 2, avec la
courbe) ; garder l'échéance sur l'offre (remise à zéro de la marche une
fois sur deux, §1.2).

## 2026-11-16 — Concession, ordres au marché, vendeurs, vente aux PNJ (plan marché, vague 2)

M3 (Q2) : le pas de 5 % par fenêtre est remplacé par une courbe de
concession par lignée vers la limite propre de l'ordre (plafond acheteur,
plancher vendeur) sur l'horizon du motif (`lifescape_market::concession`,
`market_reprice`) : `p(t) = ouverture + (limite − ouverture) ×
(t/H)^(1/β)`, β = 2^(1 − 2 × `price_patience`) × urgence (`need` ×2,
`stock`/`loot` ×0,5), bornée [0,25 ; 4] ; `price_patience` lu dans la vie
du bot (le 0,5 du store n'est plus écrit). Retour ZIP : fill propre →
recul de 5 % et courbe relancée ; prix courant public (hors fill propre)
du côté concédé → tiré de moitié. Amend seulement ≥ 1 % (≥ 1 pièce) ou
pour poser la limite ; fenêtre H/12 dans [500 ; 2000] ticks, phase par
hash compte/objet. M4 : un ordre pressé (`need`, banque pleine `urgent`)
prend le meilleur prix opposé dans sa limite ; tout ordre prend celui que
sa courbe atteint à la fenêtre suivante. Q4 : vendeur à son plancher
après H sans fill retiré (`horizon`), stock gardé un horizon ; acheteur
gardé à sa limite. M5 : `found_open` rejoint le meilleur ask (fin de la
cascade à 1), sous-cotation relative (1 %) et frappe du bid réservées au
vendeur pressé ; plancher = valeur de garde `max(coût propre, prix
boutique (Q3), net d'alchimie, 1)` ; filtre de ramassage par valeur
(`brain_loot`, `--skip-loot` : pile < 20 ticks du taux du bot).

Simulateur `sim_lifecycle` (20 acheteurs / 20 vendeurs, limites 60-140 /
50-130, 2 unités, patiences 0,05-0,95, arrivées sur 18 000 ticks, H 36 000,
5 graines ; même carnet, mêmes arrivées) :

| critère (5 graines)            | concession        | ancien pas 5 %    |
|--------------------------------|-------------------|-------------------|
| fills / paires compatibles     | 1,08 – 1,33       | 1,00 – 1,30       |
| prix final vs équilibre        | ≤ 7,0 %           | ≤ 17,0 % (g. 33)  |
| inversions du prix courant     | 4,5 % (≤ 15,4 %)  | 0 – 15,4 %        |
| prix d'ask/fill le plus bas    | 81 – 96 (> 1)     | 74 – 97           |
| attente moyenne d'un acheteur  | 2 269 – 17 578 t. | 2 468 – 10 700 t. |
| vendeurs retirés à H (Q4)      | 3 – 8             | 0                 |
| butin 50 vendeurs / 3 acheteurs: plus bas ask | 5 (= garde min.) | 1 (cascade) |

(fills > paires : l'enchère continue fait aussi des échanges hors
équilibre ; la concession attend davantage : les patients concèdent tard,
c'est voulu.)

Q3 (décision utilisateur, EXCEPTION ASSUMÉE À D-A) : un objet que le
marché paie MOINS qu'un marchand F2P (meilleur bid et prix courant
échangé ; rien pour un objet jamais échangé sans bid,
`outlets::npc_sale_beats_market`) est vendu à la boutique, comme un joueur
qui vide son butin au magasin général. Valeur serveur `calc_shop_value`
(`shop.rs2`, `shop_sale.rs` : coût × multiplicateur d'achat / 1000 au stock
de base, puis − delta par unité tenue ; le dump n'a pas `shop_delta`, le
script minore avec 30, le plus fort du contenu). Jamais une unité vendue
≤ ce que paie le marché (MIN = marché + 1, vérifié par unité). Le voyage
part avec le nœud janitor (`SpaceCleanup`) quand le gain dépasse 1500
ticks au taux du bot ; la boutique qui paie le plus, gardien le plus
proche. La monnaie créée est suivie : provenance `shop_sold` du registre
de pièces, ligne « npc shop sales » de `orchestrator economy`. Le
plancher de toute vente ne descend jamais sous ce prix boutique (option
extérieure). Rejeté : alchimie seule (magie 21/55, runes de nature non
productibles F2P) ; puits sans pièces seul (aucune valorisation).

Petits ajouts : plan d'équipement et Iron achètent chez Scavvo/Valaine
dès 32 points de quête (`gear_plan::shop_route_open`) ; migrations du
store dans UNE transaction `BEGIN IMMEDIATE` avec relecture de
`user_version` sous verrou et `busy_timeout` 30 s (course live
`migration 6: duplicate column name: replaces`) ; `resolve_obtain`
bloque sur `missing:coins` (`have_coins`) quand le plafond d'un
`market:buy` est sous le plancher public de crédibilité (§3.6).

## 2026-11-16 — Teneurs de marché dédiés, suppression de la revente marchande (plan marché, vague 3, Q6)

Décision utilisateur Q6 (`docs/plan-marche.txt` §9) : des comptes DÉDIÉS
cotent tout l'univers F2P ; la revente des marchands tirés (~10 %, méthode
de revente, op de cotation, archétype `merchant`, ambition et rôle de
couverture `merchant`, `rich:merchant`) est SUPPRIMÉE : plus aucune
ressource ne lui est allouée (aucune référence restante, test
`no_merchant_flip_reference_remains`). Migration au chargement des vies
(`planner::market_maker::migrate_merchant`, testée) : archétype →
producteur, but `get_rich` producteur, jambe de revente retirée des
nœuds (le nœud se résout à nouveau), ambition `merchant` retirée (le
cerveau en assigne une de flotte).

- Univers = `gamedata::f2p::market_universe` : 1128 lignes F2P
  échangeables − 552 billets − pièces = 575 objets (un carnet chacun).
- Capacité = (banque 60 + sac 28 − 20 cases gardées) × 80 % = 54 ;
  N = ⌈575/54⌉ = 11 comptes ; au plus 49 types de tranche détenus à la
  fois (strictement sous la ligne du concierge : 55 − pièces − trousse 4 − 1).
- Tranches : hachage rendez-vous plafonné (⌈575/11⌉ = 53), objets par id
  croissant : couverture totale, sans recouvrement, déterministe, stable
  à l'ajout d'un objet.
- Capital cible = point fixe Σ min(lot_i, 10 % × T) (lot = 1000 pièces à
  la valeur boutique, ≤ 500 unités), arrondi au millier : 60 000 à
  290 000 selon la tranche.
- Cycle de vie : `create-user --role market_maker` → tutoriel → phase de
  jeu (ambition opérateur `market_maker`, échelle de pièces, méthodes
  productrices) → bascule définitive au capital cible (achats et annonces
  de tranche annulés `role`, nœuds abandonnés `role: market maker`, but
  `MakeMarket`, poste `market:make` sur l'anneau de remise de la fontaine
  de Varrock).
- Cotation (`lifescape_market::maker`) : v = prix courant, sinon milieu
  des autres, sinon (découverte) min(valeur boutique, meilleur ask) /
  (1 + h) ; r = clamp((stock − lot)/lot, −1, 1) ; p = v(1 − h r) ;
  bid = ⌊p(1 − h)⌋ ≤ v − 1, ask = ⌈p(1 + h)⌉ ≥ v + 1 et > prix boutique
  de reprise ; h = 4 / 8 / 10 % (liquide / mince / découverte, quart de
  lot sans relèvement) ; sans demande (aucun achat d'un autre ni bid
  depuis 72 000 ticks) : bid −5 % par passe vers 1, stock au-delà d'un
  lot vendu au PNJ (Q3). Plafonds : 10 % des fonds propres par objet
  (stock à max(valeur, coût) + bid), 500 unités, 25 % d'un côté. Ordres à
  prix fixe (motif `market_make`), jamais sur la courbe de concession ;
  bids de teneur exclus des signaux de demande.

Simulateur (`sim_maker`, 40 objets façon constat §1.1 : 60 % carnets de
butin, 20 % deux côtés clairsemés, 20 % acheteurs seuls ; même graine,
même carnet, avec / sans teneur ; capital 100 000 ; débouché PNJ Q3 de
la vague 2 pour TOUS les vendeurs dans les deux runs,
`sim_lifecycle::run_with_outlet`) :

| graine | deux côtés vague 2 | vague 3 | écart médian vague 2 | vague 3 |
|--------|--------------------|---------|----------------------|---------|
| 11     | 6,0 %              | 81,4 %  | ×1,475               | ×1,369  |
| 22     | 4,7 %              | 66,5 %  | ×1,472               | ×1,301  |
| 33     | 5,6 %              | 79,5 %  | ×1,443               | ×1,170  |
| 44     | 4,7 %              | 81,7 %  | ×1,373               | ×1,136  |
| 55     | 2,1 %              | 85,8 %  | ×1,333               | ×1,160  |

Critère (inchangé) atteint sur les 5 graines. Lecture honnête : sans Q3
dans le simulateur, la graine 22 échouait (×1,301 contre ×1,274). Avec
Q3, les chiffres de la vague 3 ne bougent pas : le prix échangé que le
teneur a imprimé reste au-dessus du prix boutique, la boutique ne prend
rien. C'est la référence vague 2 qui change : ses carnets jamais
échangés et sans bid partent au magasin, la part à deux côtés tombe et
son écart médian s'élargit. L'hypothèse « les asks quittent les carnets
sans demande du teneur » est donc infirmée ; le critère passe parce que
la vague 2 du simulateur porte enfin sa règle Q3. P&L du teneur sur ces
40 objets : −65 à −3 837 pièces (pertes sur le butin sans demande, bornées par les
plafonds). Objet en chute 100 → 10 : perte 5 932 à 6 090 pièces sur
100 000 (≤ 10 %), stock max 137 (≤ 500).

Rejeté : liste d'objets écrite à la main ; tranches contiguës par id
(un objet ajouté décale tout) ; capital cible fixe sans lien avec la
tranche ; ordres de teneur sur la courbe de concession (le teneur
recote lui-même selon son stock) ; garder la revente marchande en
parallèle (décision Q6).

## 2026-11-16 — Teneurs de marché : tranches équilibrées par capital, une cible commune

Constat utilisateur (« pourquoi les market makers n'ont pas les mêmes
target ? c'est débile ») : les 11 tranches (hachage rendez-vous plafonné
au NOMBRE d'objets) ignoraient la valeur des objets ; besoin propre par
tranche 60 000 à 290 000 pièces (tranches 0 à 10 : 60, 155, 95, 88, 72,
109, 98, 88, 130, 90, 289 milliers) : certains teneurs auraient joué 5×
plus longtemps avant d'être utiles.

- Partition (`lifescape_market::partition`) équilibrée par capital :
  coût d'un objet = son lot plafonné à 10 % du capital équilibré
  (`balanced_capital`, point fixe Σ min(lot_i, 10 % T) / 11, arrondi au
  millier : 100 000) ; objets lourds (une unité > un lot) puis légers,
  chacun par id croissant vers sa tranche de plus haut poids rendez-vous
  qui a de la place (≤ 54 objets) sous le plafond de l'étape (capital
  placé / 11 arrondi au millier, + un lot pour les légers), sinon la
  moins chargée. Résultat : besoin 98 312 à 102 590 par tranche (écart
  4,2 % de la cible), 49 à 54 objets par tranche ; au plus 49 types
  détenus (garde-fou inchangé).
- Cible commune (`market_maker::common_capital_target`) : plus petit
  millier T ≥ capital équilibré couvrant le besoin de chaque tranche à T
  = 103 000 pièces pour les 11 teneurs (épinglée par test : un univers
  qui change la fait voir).
- Stabilité retenue (documentée, testée) : un objet léger ajouté après
  les autres ne déplace rien ; un objet ajouté n'importe où déplace
  médiane 3, au plus 26 des 575 objets (< 5 %, test sur l'univers réel,
  seuils : médiane < 2 %, maximum ≤ 10 %).
- Migration au chargement (`market_maker::migrate_role`, idempotente,
  testée sur des vies fabriquées) : indice de tranche, phase,
  `capital_at_switch` et `switched_at` gardés ; cible → commune, nombre de
  tranches → courant ; contenu de la tranche = nouvelle partition. Les 11
  vies existantes sont en phase de jeu : rien d'autre ne change. Teneur
  déjà en cotation (aucun aujourd'hui) : réassigné au redémarrage, sans
  perte de stock : ses cotations `market_make` sur les objets sortis de
  sa tranche sont annulées à la passe suivante (`stale_quotes`), ce stock
  part par la passe de vente comme tout reste hors tranche.
- `orchestrator economy` : en tête la cible commune, l'étendue des besoins
  et des tailles de tranche ; par teneur, objets et besoin de sa tranche.

Rejeté : cible propre par tranche (le constat) ; plus grand des besoins
de l'ancienne partition comme cible commune (290 000 : 3× trop pour la
plupart) ; LPT (le plus lourd d'abord vers la moins chargée : écart 0,5 %
mais un objet ajouté déplace jusqu'à 90 % des autres) ; hachage
rendez-vous plafonné au capital sans étape lourde (tranches pleines en
nombre avant d'être équilibrées : écart 37 à 47 %) ; tranche figée pour un
teneur en cotation (garder l'ancienne partition en double pour un cas
qui n'existe pas).

## 2026-11-16 — Guides : prix mince borné au volume échangé, achat au moins au meilleur ask

Décisions utilisateur (prix des guides, `planner::guide_engine`,
`docs/economy.md` § Rendements) :
- Prix mince : un prix courant posé sur moins de 5 fills ne vaut que pour
  le volume réellement échangé (Σ quantités de ces fills,
  `Quote::fill_units`) ; au-delà, la ligne vend aux bids restants pour
  leur profondeur, puis au PNJ (Q3), sinon 0, comme un objet jamais
  échangé (Leather chaps : 1 fill d'1 unité à 15 411 ne vaut plus
  15 411 pour 300 unités).
- Prix d'achat : un intrant coûte au moins le meilleur ask : achat =
  max(prix courant, asks au repos parcourus pour le volume) ; au-delà de
  la profondeur des asks, la boutique F2P (Q7), sinon ligne bloquée,
  objet échangé compris (Uncut emerald : médiane 7, ask le moins cher 35
  → achat à 35).
Rejeté : la médiane d'un ou deux fills appliquée à toute une fenêtre ;
acheter sous le meilleur ask au motif que la médiane y est.

## 2026-11-16 — Guides : consommables produits, stock boutique fini, chaînes au moins coûteux, une ligne par clé

Décisions utilisateur (`planner::guide_*`, `docs/economy.md` § Rendements) :
1. Consommables en mode AUTONOME (runes, plumes, appât, fil,
   nourriture) : produits quand une activité les fait au niveau, dérivé
   des sources du guide (jambes de production, drops, sous-produits ;
   `guide_chain::sourceable` + `choose` sous `Sourcing::Farm`), leur temps
   compté comme celui d'un intrant, récursivement ; seuls ceux qu'aucune
   activité ne fait restent achetés ; péages et pièces jamais produits.
2. Stock boutique FINI (`gamedata::shop_buy`) : par fenêtre de 6000 ticks,
   stock de base unité par unité au prix serveur du stock restant
   (`calc_shop_value(coût, shop_delta, multiplicateur, stock − base)`,
   ≥ 1), puis réassort (1 unité / `rate` ticks, `World.ts`) ; asks et
   boutiques parcourus ensemble du moins cher ; au-delà, ligne bloquée.
   `shop_delta` dumpé hors ligne (`gamedata/data/shop_haggle.json`,
   `orchestrator::dump_shop_haggle`). Boutiques : F2P atteignables sans
   quête (comme la vente Q3) ; `merchant_price` (cerveau) inchangé —
   depuis le 2026-11-19 (plan équilibre, étape 7) il suit les mêmes
   gardiens que `purchase_steps` (plus de prix pour les 71 objets
   échangeables qu'aucune boutique F2P ne vend).
3. Chaînes (D16 révisé) : chaque intrant (et consommable) par la voie la
   MOINS COÛTEUSE : farmer (ticks × prix D17 du bot − autres flux de la
   source) ou acheter (prix au volume) ; égalité = farmer ; prix D17 =
   meilleure ligne accessible HORS chaînes (coupe la boucle) ; voie de
   chaque intrant publiée (`routes`, JSON et page).
4. Une ligne par clé (méthode, style, site, outil, tranche, mode) : un
   site mesuré n'a de ligne que si SA clé exacte porte la mesure
   (lecture `Exact`) ; une clé listée deux fois, une ligne.
5. Table des gemmes du minage : `mining_gems` dans `action_odds.json`
   (jet 1/256, `mining_gem_table` sur 128), relue de `mining.rs2` par le
   dumper et par un test gamedata ; plus aucune constante épinglée.
Rejeté : liste écrite à la main des consommables productibles ; boutique
à profondeur infinie ; « une source l'emporte toujours » ; seuil de
rareté inventé pour écarter un drop.

## 2026-11-16 — Guides : boutiques à condition, drops rares, objet plutôt que nom affiché

Décisions utilisateur (`planner::guide_*`, `gamedata::shop_buy|shop_sale`,
`docs/economy.md` § Rendements) :
1. Boutiques à condition (Q7, plan marché §9) : toute boutique F2P qu'un
   non-membre atteint (`obtain::shop_reach`) est dans la fenêtre
   d'achat ET parmi les débouchés PNJ des guides, avec sa condition :
   quête F2P de l'ouvreur (Oziach : Dragon Slayer) ou points de quête de
   la porte (Champions' Guild : 32). La ligne qui y achète ou y vend en
   porte la condition en prérequis (`Prereqs::quests`, nouveau
   `Prereqs::quest_points`, comparé aux points des quêtes faites).
   Inaccessibles en F2P, exclues : Magic Guild (membres), Lundail (Mage
   Arena hors carte F2P). Remplace « boutiques F2P atteignables sans
   quête » (entrée précédente, §2). Le cerveau (vente PNJ Q3) ne garde
   que les boutiques ouvertes à tous (`npc_sale_shops` : ni quête ni
   points ; la Champions' Guild y figurait sans ses points).
2. Mode AUTONOME : tout drop compte comme productible, même rare (loi sur
   les hobgobelins, nature sur les gobelins), aucun seuil de rareté ; la
   ligne montre honnêtement la lenteur (ticks du combat par unité), le
   mode marché les achète. Comportement déjà en place, épinglé par
   `guide_sourcing_tests::a_rare_drop_is_farmed_in_autonomous_mode_however_slow`.
Correctif (même jour) : les prix du guide se lisent sur l'OBJET (id du
store), jamais sur le premier objet d'un nom affiché, et les flux d'une
activité se relisent dans les objets de sa voie (`rates_names::debug_in`).
Cause du 1,24 M/6000 de « enchant strung_sapphire_amulet (market) » au
niveau 30 : « Sapphire amulet » désigne l'amulette enfilée et la non
enfilée ; la ligne achetait la non enfilée (150 asks à 540) au lieu de
l'enfilée (1 ask à 805, aucune boutique F2P), donc n'était pas bloquée.
Rejeté : condition de boutique ignorée (achat ouvert à tous) ; boutique
à condition exclue du guide ; seuil de rareté d'un drop.

## 2026-11-17 — Guides : prix borné au volume récent, ligne marché des consommables

Décisions utilisateur (`planner::guide_engine|guide_training`,
`docs/economy.md` § Rendements) :
1. Prix borné au volume : le prix courant (médiane des fills) ne vaut que
   pour le volume réellement échangé récemment, QUEL QUE SOIT le nombre
   de fills. « Récemment » = les fills qui forment la médiane : les 5
   derniers fills de l'objet (`PRICE_FILLS`, quel que soit leur âge, la
   fenêtre de D12) ; volume = Σ de leurs quantités (`Quote::fill_units`).
   Au-delà : bids au repos pour leur profondeur, puis PNJ (Q3), sinon 0.
   Le seuil « < 5 fills » ne décide plus de la profondeur, il ne marque
   que la confiance (`thin`, aussi posé quand le volume dépasse le
   volume échangé). Côté achat, inchangé et cohérent : le prix courant
   est un plancher (max(prix courant, ask)), jamais une profondeur ;
   seuls asks et boutiques en ont. Cas réel : Leather cowl, 5 fills d'1
   unité vers 462, fixait D17 au niveau 30 (454 324/6000) en vendant 988
   unités à 462 ; copie de la base du 2026-11-17 : D17 niveau 30 passe de
   342 632 (craft:leather_vambraces, chaîne, 988 unités à 349 sur 5
   fills d'1 unité) à 11 675 (string:unstrung_sapphire_amulet, chaîne).
2. Ligne MARCHÉ des méthodes à consommables seuls (téléports,
   malédictions, munitions, appât ; enchant, alch et bananes ont un
   intrant de stock et l'avaient déjà) : en plus de la ligne autonome,
   une ligne où chaque consommable est acheté au volume disponible
   (asks, boutiques ; bloquée au-delà), pièces converties via D17, même
   règle que les autres lignes marché (`guide_money::market_row`).
   Aucune ligne marché quand la ligne autonome achète déjà tout (rien
   n'est produit : ce serait une copie).
Tests : `guide_volume_tests` (5 fills d'1 unité sur 988, aucune
profondeur d'achat par le prix courant, téléport avec lois achetées,
ligne bloquée sans loi au volume, pas de copie).
Rejeté : « 5 fills = prix valable pour tout volume » ; fenêtre en temps
pour « récemment » (la médiane n'en a pas) ; ligne marché identique à
l'autonome.

## 2026-11-17 — Meilleur outil disponible, financé quand il paie (utilisateur)

Constat live : jim_ellis (allumeur, bûcheronnage 86, forge 1, 24 pièces)
coupait des ifs depuis des jours à la hache de bronze puis de fer : la
trousse n'achetait qu'en boutique (≤ acier, 25 % du portefeuille) et la
liste d'envies visait la hache RUNE (`best_tool`, palier absolu) que
personne ne forge, alors que des haches mithril reposaient au carnet
(312) et que Bob vend l'acier. Décisions :
1. Cible = meilleur palier OBTENABLE MAINTENANT et utilisable au niveau
   (`tool_upgrade::ToolOffer` : boutique Q7 `kit_price`, meilleur ask du
   carnet pour 1 unité, Iron exclu ; à défaut de vendeur, production
   propre si le niveau ouvre une recette, intrants au prix courant, sa
   jambe ajoutée au pas), palier par palier. Le bid
   patient sur les paliers introuvables reste tel quel (Q8) ; la liste
   d'envies ne double plus un objet qu'un pas obtient déjà.
2. Financement : gain = Σ unités de travail planifiées (nœuds ouverts :
   obtention dont la méthode verrouillée utilise l'outil, reste =
   count − progress ; montée bûcheronnage/minage, XP restante / XP de
   l'unité de tranche) × (ticks par unité avec l'outil qui travaille −
   avec le candidat), ticks par unité = 6000 / produit du prior
   (`method_rate::method_prior`). Coût = prix / pièces par tick du bot
   (`OwnCosts::coins_per_tick`, plancher 0,1). Gain > coût : achat
   immédiat si le portefeuille libre a le prix, sinon pas `financed` :
   l'obtention du pas d'outil dépense le portefeuille libre entier
   (`tool_kit::step_coin_share`, plus la moitié du plan d'équipement),
   bloque sur `missing:coins:<prix>`, un `have_coins` du prix le précède
   (méthodes d'argent du cerveau, ventes de surplus toujours actives),
   puis achète. Gain ≤ coût : aucun financement (le quart du
   portefeuille reste la règle d'achat sans gain). Un pas d'outil qui
   attend ses pièces et que la règle ne nomme plus (vendeur parti, gain
   tombé) est retiré avec son pas d'argent (`waiting_kit_step`).
Cas jim : mithril (ask 312) économise ~123 000 ticks sur 4 291 ifs
contre 3 120 ticks de pièces : pas d'argent de 312, puis achat.
Pioche idem (Nurmof) : 2 000 charbons au niveau 41 financent l'adamant,
jamais la rune à 32 000.
Rejeté : palier absolu ; financer un outil qui ne paie pas ; viser deux
fois le prix (part de 50 % du plan d'équipement).
- 2026-11-17 — Nourriture : les boissons alcoolisées (catégorie serveur `alcoholic_drinks`, vin compris) ne sont jamais de la nourriture ; un spot ordonné (fillers compris) exige de la nourriture sauf vaches, poulets et spots inoffensifs (max hit du PNJ < 5 % des PV de base du bot, `kit::ladder::HARMLESS_HIT_SHARE`). Rejeté : fillers toujours sur vaches/poulets ; vin réadmis.
- 2026-11-17 — Interblocage argent ↔ nourriture (jim_ellis, utilisateur) : (1) la nourriture d'un combat bloqué se PRODUIT quand elle ne s'achète pas (`food_gate::obtainable_food` : meilleur poisson abordable, sinon le comestible que le bot fait lui-même, le plus de PV par étape) ; (2) tout choix de méthode prend d'abord une méthode faisable maintenant (`ready_now` : nourriture en main sur un spot qui mord), puis le profit publié ; `have_coins` : les drops de pièces ne font plus que départager (remplace « `have_coins` passe d'abord par les drops de pièces » du 2026-11-12, quand rien ne se vendait) ; (3) détection générique de cycle dans `record_block_from` (`lifecycle_cycle`) : cassé au nœud le plus extérieur, chaîne retirée, méthode bloquante exclue du nœud (`Node::excluded`), logué `cycle broken`. Remplace l'abandon typé du cycle de combat (ryan_mason) par une alternative. Rejeté : liste de méthodes interdites à la main, abandon du pas d'outil.

## 2026-11-17 — Plan d'erreurs de la flotte : décisions D1-D4 (utilisateur)

Source : `docs/plan-erreurs.txt` (causes R01-R18, plan P1-P18).
1. D1 quarantaine : re-test AUTOMATIQUE au déploiement. Après
   `restore_jobs`, le daemon lance `check-method admin <méthode> 5
   --if-idle` pour chaque méthode en quarantaine (`quarantine_retest.rs` :
   8 au plus, la plus ancienne d'abord, aucune déjà testée sur ce
   binaire, admin occupé = sauté) ; un succès la lève. Une quarantaine
   n'est jugée qu'avec >= 3 comptes en échec, un échec identique répété
   par le même compte compte une fois (`method_health::MIN_ACCOUNTS`).
2. D2 guildes : PLUS DE PRIORITÉ ; une guilde est un site comme un autre
   (distance depuis son entrée en surface + affluence), un site plein
   (`combat::site_full` : bots >= nœuds de ressource) n'est choisi que si
   tous le sont.
3. D3 danger des sites de récolte : les PNJ agressifs comptent dans
   l'exigence (déjà `danger::site_requirement`, figé par test) ET un
   récolteur blessé (< moitié des PV) banque, se soigne (repas) et revient
   (`survival::hurt_return`, 2 fois au plus d'affilée).
4. D4 contention : BLOCAGE SANS BAN. `Blocked contended:<x>,<z>,<niv>`
   (d'autres joueurs travaillent le site) refroidit méthode@site pour ce
   bot (`brain_cool`), aucun échec, blocage, santé de méthode ni ban ; le
   prochain resolve choisit un autre site.
Rejeté : priorité de guilde soumise à capacité (D2 a) ; levée manuelle seule
(D1 c) ; contention comptée comme échec avec seuil plus haut (D4).

## 2026-11-17 — Stock futur : offres patientes des deux prochaines tranches (plan marché M6, Q5)

Décision Q5 (2026-11-16) appliquée : chaque bot (non Iron, hors teneur de
marché qui cote) pose à l'avance des bids patients, motif `stock`
(horizon 72 000 ticks, β 0,5), pour ce que sa tranche en cours ET la
suivante vont consommer (`planner::stock_target`, pur ;
`orchestrator::brain_stock`, passe de 600 s après l'alchimie).
- Tranches de travail : nœuds ouverts `reach_level` (la courante démarre
  au niveau live, la suivante où finit la précédente du même skill),
  `make_money` (engagement tiré, sinon la moyenne du tirage, 12 000) et
  `have_coins` (sa fenêtre de 6000) ; l'active d'abord, puis l'ordre du
  graphe ; 2 au plus. `reach_combat` exclu (pas de cible par skill).
- Quantité : consommation /6000 (flux signés sortants input, ammo, rune,
  bait, supply, food du rendement publié de la méthode au niveau et à
  l'outil du bot, `rates_read::estimate` : mesure n ≥ 3 mélangée au
  prior, sinon le prior) × durée de la tranche (XP de la tranche ÷ XP
  dérivée /6000 × 6000) ; nourriture mangée convertie en PV puis en la
  nourriture que le bot s'offre (`affordable_food` sur `food_to_ask` de
  ses PV, la même règle que la porte de nourriture) ; cible × part
  d'affinité ; moins le détenu libre (sac + banque hors annonces et
  ventes en vol) et les achats en vol.
- Affinité (D13) : part achetée = (affinité − 0,25) / 0,75 bornée
  [0, 1] : sous 0,25 aucun bid (le bot farme : ses obtentions de tranche
  le font), 1 = toute la cible.
- Réapprovisionnement (s, S) : sous la moitié de la cible, un bid pour
  le reste de la cible ; au-dessus, attente ; à la cible, le bid au
  repos est retiré (`need_met`). Un bid au repos est gardé (sa marche
  continue, son plafond suit) : jamais d'annulation-repose.
- Prix limite : prix courant échangé, sinon meilleur ask, jamais
  au-dessus du marchand F2P le moins cher (au-delà, la boutique) ;
  aucun prix public ou sous le plancher public (§3.6) = aucun bid.
- Budget : 50 % du portefeuille libre (pièces − achats au repos − deals
  en vol), la tranche en cours servie d'abord.
- Un objet qu'un autre motif enchérit déjà (besoin, équipement, outil)
  reste à ce bid ; les objets du stock ne sont jamais mis en vente
  (`brain_stock::kept`, et l'appât d'une récolte planifiée, plumes
  comprises, est gardé par `working_keep`).
- Retrait : un bid `stock` dont l'objet a quitté le plan (méthode
  changée, besoin disparu, affinité nulle) est annulé `need_gone` ; ceux
  de l'alchimie (`brain_alch::claimed` : runes de nature d'un lanceur,
  objets achetés pour alcher) et un objet qu'un nœud d'obtention ouvert
  veut (son besoin reprend la lignée) ne sont jamais touchés.
Lecture seule des rendements (prior mémoïsé, deux estimations par
passe), jamais un guide reconstruit.
Rejeté : tout le plan de l'ambition (Q5 c) ; une part continue dès
l'affinité 0 (un autarcique ne pose rien) ; le seuil de réappro en
urgence « normale » (le motif reste `stock`, un nœud d'obtention prêt
reprend la lignée en besoin) ; budget = tout le portefeuille libre
(péages et boutiques restent payables).
Défauts à calibrer en live : 0,25, 0,5, 50 %.
## 2026-11-17 — Exécution 100 % market : méthode `trade:craft/<recette>` (plan rendements R5)

Contexte : le guide money (R4) publie la famille market (D15 : intrants
achetés au prix courant, craft, vente) ; aucun bot ne l'exécutait.
Décision :
1. Méthode du planificateur `trade:craft/<recette>` (`planner::trade_craft`),
   la recette étant l'activité d'une ligne market du guide
   (`smelt:bronze_bar`, `cook:trout`, `jewelry:gold_ring`…). Les données
   du jeu la lisent par sa recette (voie, sites, quête, activité mesurée :
   le rendement du craft entre dans le seau de la recette) ; script =
   celui de la recette, lot en `--want <produit> <lot>`. Aucune logique
   de craft nouvelle.
2. Sélection : le cerveau lit le guide PRÉCALCULÉ
   (`guides_store::current()`, vue money de la tranche du bot dans le
   skill de la recette, lignes market seules), jamais un calcul à la
   demande ; une offre par méthode (lignes non bloquées, profit > 0,
   produit ≠ pièces, tout intrant acheté au MARCHÉ — une ligne qui achète
   en boutique n'a pas de jambe `market:buy`), classée avec les autres
   méthodes d'argent sur son profit/6000 du guide. Point d'extension R7 :
   `trade_craft::pick_offer` (tirage pondéré D10/D14 à venir).
3. Lot = min(volume d'une fenêtre de la ligne — ce que le guide a coté —,
   profondeur des asks de chaque intrant + unités détenues, bourse libre
   = pièces − ordres et deals engagés) ; achats au moins au prix courant
   (D15, comme le guide).
4. Séquence : blocage `missing:<intrants>` → obtentions à jambe
   `market:buy` SEULE (dimensionnées sur le lot, échecs de recette
   comptés) → intrants détenus : le lot acheté est crafté d'abord, quel
   que soit le classement du moment (aucun stock échoué) → un run qui finit
   ses intrants avec des produits faits clôt le lot (brûlés et ratés ne
   rachètent jamais) → vente par défaut, motif `trade` (horizon d'un
   surplus).
5. Ironman exclu partout (aucune offre, aucune méthode, `iron_may_use`).
6. Rapport : lot en mémoire de vie (`memory.trades`, 20 derniers : prévu
   du guide, achats planifiés, produits faits, ticks du craft) ; réalisé =
   ventes − achats tirés des deals du compte depuis le verrou (plafonnés
   aux unités du lot) : `orchestrator economy` et page economy.
Rejeté : alchimie d'objets achetés dans cette méthode (pas de produit à
vendre : question ouverte) ; achats en boutique des intrants (pas de jambe
market) ; un nouveau script « trade ».
Vérification live : `check-method admin trade:craft/<recette> N` ne teste
que le craft (le staff ne commerce jamais, règle 13) ; la séquence achat →
craft → vente se lit sur la flotte après déploiement (page economy).
## 2026-11-17 — XP dérivée partout (R3.3), guide d'entraînement par profil (R6)

Plan rendements, lots R3.3 et R6 (D13, D17) :
1. R3.3 : temps et XP d'une montée lus d'un RENDEMENT (`planner::
   work_rate::WorkRate` : actions, XP dérivée des unités, flux signés par
   6000 ; mesure passée par l'appelant, sinon prior du jeu
   `prior_rate`), jamais de constantes du planificateur. Supprimées :
   `SMITH_PRESS_TICKS` 5, `SMELT_TICKS` 5, `FIGHT_CAST_TICKS` 7,
   `BANK_TRIP_TICKS` 60, `LOAD_SLOTS` 27 (`training`), `action_ticks` par
   famille (`training_production`), `TELEPORT_TICKS` 5, `CURSE_TICKS` 25,
   `BANANA_TICKS` 63 (`training_spells`), `HIT_ODDS` 0,6 (`sizing`), et
   `ticks_each`/`xp_each` des étapes de chaîne D58 (`chains`). `sizing`
   somme XP par action, durée (`tranche_ticks`) et consommation niveau
   par niveau ; `est_ticks` des tranches `ReachLevel` = durée du
   rendement ; une chaîne dont une étape n'a pas de rendement (moulin)
   n'est pas cotée (`ChainEval::unrated`). Le prior distance/magie suit
   les jets du serveur (`npc_defence_roll_specific` : `rangedefence`,
   magie + `magicdefence` du PNJ, ajoutés au dump `npc_combat.json` ;
   style précis +3, magie +1) au lieu de `HIT_ODDS`. Restent, toutes du
   serveur : cadences d'action, bonus de style, force de la flèche de
   bronze (7) quand la clé ne nomme pas de munition.
2. R6 trait rapide ↔ économe : `Profile::thrift` ∈ [0, 1] (0 rapide,
   1 économe), tiré de la graine (`model::draw_thrift`, splitmix64,
   sel 103) à la création ; migration : une vie sans le trait reçoit le
   MÊME tirage au chargement (déterministe, sauvé à l'écriture suivante),
   une valeur stockée est gardée. Tests sur des vies construites en
   mémoire, jamais lues depuis run/.
3. R6 score d'une ligne du guide d'entraînement pour un bot
   (`planner::train_score`, plus bas gagne) : ticks propres par XP
   + (0,5 + thrift) × pièces par XP × ticks par pièce (D17 : 6000 /
   profit de la meilleure ligne money making accessible au bot) ; ligne
   marché ×(1,5 − market_affinity), même poids que
   `choose_market_or_farm` (score négatif divisé : même ordre) ; ligne
   bloquée, inaccessible, sans XP, ou marché pour un Iron : aucun score.
4. R6 cerveau : `brain_train` choisit la méthode d'une tranche cotée à la
   résolution (forge, magie dès confuse, cuisine, artisanat, feu,
   prière) dans le guide d'entraînement PRÉCALCULÉ
   (`guides_store::current()`, aucune construction à la demande), lignes
   que la montée lance, meilleur score (`train_score::choose`, point
   d'extension du tirage pondéré R7) ; ses consommables manquants pour
   une action (`training::missing_inputs`) bloquent la tranche comme
   avant. Pas de guide publié ou aucune ligne jouable : méthode statique
   de la tranche, loggé. Le prix à la demande (`training::best_pick`,
   stock propre à alcher, asks bon marché) n'est plus appelé par le
   cerveau.
Tests : `work_rate_tests`, `sizing_tests` (lecteur mesuré qui pilote
durée et consommation), `method_rate_server_tests::ranged_and_magic_hit_
the_server_rolls`, `chains::every_chain_step_reads_its_yield`,
`expand_tests::reach_tranches_carry_their_yield_duration`,
`model::thrift_is_drawn_from_the_seed_and_migrated`, `train_score_tests`
(if : marché achète, autarcique coupe ; pioche rune : tous achètent ;
rapide vs économe), `brain_train_tests` (choix lu dans un `GuideSet`
construit en mémoire, verrou du résolveur).
Rejeté : garder `HIT_ODDS` comme constante de modèle ; mélanger
l'expérience propre du bot au score (D11) ; recalculer le guide pour le
choix d'un bot.

## 2026-11-17 — Guides : plus aucune ligne bloquée, faisabilité par bot (plan rendements D22, utilisateur)

Contexte : 641 des 1028 lignes money du catalogue étaient « blocked »
(385 recettes sur stock « held 0 », toute l'alchimie faute d'asks de runes
de nature, runite_bar, adamantite_bar…) et, à l'inverse, la chaîne
`smith:rune_axe` paraissait accessible (123 393/6000) alors que son minage
n'a aucun site à portée de banque (`danger::NEVER`, « combat 255 ») : le
catalogue (sans niveau) ne jugeait que les quêtes.
Décision (D22, D21 sans objet) :
1. Le guide ne bloque plus rien. Chaque ligne garde son économie au prix
   courant ; un achat au-delà des asks et des boutiques coûte le prix
   courant d'un objet échangé, jamais moins que la dernière unité
   parcourue (`guide_engine::walk`) ; un objet que rien ne cote (jamais
   échangé, aucun ask, aucune boutique) laisse la ligne NON COTÉE
   (`priced` false : profit/coins 0 et `null` à l'API, classée après les
   lignes cotées), jamais un prix inventé. Une chaîne n'achète au-delà
   du carnet que si rien ne farme l'intrant (sinon elle farme, comme
   avant).
2. Exigences portées par la ligne (`Prereqs`, liste structurée
   `guide_feasible::conditions`) : niveaux, combat, site (`NoSite` =
   aucun site à portée de banque, IMPOSSIBLE aujourd'hui pour tous),
   quêtes, points de quête, outils (boutique ou non), stock d'un lot
   (recette sur stock), capital d'un lot, pas d'Ironman, disponibilité de
   CHAQUE objet acheté (`MarketNeed` : unités/6000, unités par lot, asks,
   flux récents = unités des derniers fills affichées jamais comptées,
   boutiques, coté ou non), sources manquantes (`SourceGap` : intrant
   sans source autonome, rien ne le farme ni ne le cote : impossible
   aujourd'hui). Même règle pour farm, recipe, chain, market et
   training autonome/marché.
3. Une fonction pure unique `guide_feasible::feasible_for(ligne, bot)`
   (niveaux, combat, quêtes, outils détenus/achetables, stock libre,
   bourse libre, asks du moment) rend `Feasible` | `AfterPrereqs(liste :
   niveau, combat, quête, points, outil à acheter/obtenir, pièces d'un
   lot)` | `Infeasible(raisons)` (site, source, stock < un lot, objet
   acheté dont détenu + asks + boutiques < un lot, objet non coté non
   détenu, Ironman sur le marché). Lot = un paquet de 28 objets non
   empilables que la ligne consomme, sinon la fenêtre.
   `Feasibility::within_reach` (faisable, ou après un outil ou des pièces
   seulement) remplace l'ancien drapeau `accessible` chez ses lecteurs.
4. Usages : prix D17 (`best_profit_in`, `best_profit_outside_chains` :
   meilleure ligne cotée à portée du bot du filtre) ; offres 100 % market
   du cerveau (`trade_craft::eligible` → `feasible_for` sur le bot live :
   niveaux, combat, quêtes, avoirs, bourse libre, asks du cycle du jeu de
   guides) ; API (`conditions` et `feasibility` de chaque ligne pour le
   profil `level`, `levels`, `quests`, `held`, `coins`) ; front (colonnes
   conditions et faisabilité, filtre « faisable maintenant / après
   prérequis » au lieu de « accessible only »). Règle de choix finale
   inchangée (R7 à venir) ; brain_plan/brain_train ne lisent pas encore
   les guides.
5. Supprimés : `MoneyRow::blocked`/`accessible`, `TrainingRow::blocked`/
   `accessible`, `Engine::unavailable_reason`, `ChainUnit::missing`
   (→ `gaps`), clés JSON `blocked`, `accessible`, `prereqs` (→
   `conditions`) ; aucune vue dérivée de compatibilité (seul lecteur : le
   front des guides, mis à jour).
Coût (copie du 2026-11-17, 4 mesures alternées, hôte chargé) : cycle chaud
3,32-3,76 s CPU (avant 3,30-3,64 s, +3 % dans le bruit) ; résident +10 Mio ;
JSON des 42 vues 81 Mio (avant 61).

## 2026-11-17 — Découverte du prix d'un objet jamais échangé (plan marché M7, §3.8)

Contexte : un objet sans aucun fill n'avait pas de prix courant ; un
acheteur ouvrait au prix de référence (1 pièce sur un carnet vide) et
concédait ; un vendeur ouvrait à 2 × son coût propre ; le teneur de
marché cotait `min(valeur boutique, meilleur ask) / (1 + h)`. Avec la
vente PNJ (Q3), un vendeur qui ne voit aucun bid va au magasin : un
acheteur posé à 1 ne découvrait jamais rien.
Décision : les ouvertures d'un objet JAMAIS échangé s'ancrent sur des
références PUBLIQUES (D22/D11), `lifescape_market::discovery` (pur) :
- ancrages : offre d'une boutique F2P ouverte à tous (`calc_shop_value`
  serveur, `shop_sale::npc_sale_value`) ; net d'une alchimie (le
  vendeur : son propre sort, haute ou basse selon sa magie,
  `brain_alch::alch_floor` ; acheteur et teneur, qui ne savent pas qui
  lance : la basse alchimie, magie 21, runes au prix courant) ; coût de
  production publié par les guides (`planner::guide_cost` : ligne cotée
  recette, chaîne ou 100 % market la moins chère, `cost_6000 / produit
  par 6000`, mise en cache par jeu de guides publié) ; prix de vente
  d'une boutique F2P ouverte à tous (ni quête ni points) ;
- plancher vendeur = max(coût propre, offre boutique, net d'alchimie)
  (`seller_floor`, tout objet) ; ouverture vendeur d'un objet jamais
  échangé = coût publié × (1 + marge), à défaut la règle existante (2 ×
  plancher ; butin : sa valeur de haute alchimie), jamais au-dessus du
  prix de vente boutique, jamais sous le plancher, un bid plus riche est
  pris (`listing_open`, `loot_anchor`) ;
- ouverture acheteur = valeur d'usage × (1 − marge) (gear : prix
  attendu ; besoin dérivé : réserve dérivée ; sinon le coût publié,
  sinon le prix boutique), jamais au-dessus du coût publié, au moins le
  plancher public des vendeurs, jamais au-dessus du prix boutique ni du
  plafond (`bid_open`) ; un ask couvert reste pris tel quel ;
- marge = marge du profil `0,05 + 0,15 × price_patience`
  (`discovery::margin_of` = `Profile::margin`) ;
- teneur (régime Discovery) : juste valeur = coût publié, bornée pour
  que le bid attire un vendeur (≥ plancher : offre boutique + 1, net
  de basse alchimie) et que l'ask reste sous le plafond (valeur boutique,
  meilleur ask des autres) ; sans coût publié, la règle de la vague 3 ;
- sans aucun ancrage : comportement existant (prix choisi par le bot),
  aucun prix inventé ; les guides ne changent pas (un objet que rien ne
  cote reste « non coté »). Après le premier fill, l'objet est échangé :
  prix courant, courbe de concession et recul ZIP reprennent la main.
Simulateur `sim_discovery` (objet neuf, 5 vendeurs à coûts 20-40 et 5
unités, 5 acheteurs à valeurs 30-90 et 3 unités, arrivées sur 6000
ticks, offre du magasin général 25 et vente PNJ Q3 pour tous les
vendeurs, coût publié 30, fenêtre 2000 ticks), 5 graines :
  sans teneur : avant (ouvertures vague 2) AUCUN fill sur les 5 graines
  (acheteurs posés à 1, tout vendeur part au magasin) ; après, premier
  fill à 33-37 en 1-2 fenêtres sur les 4 graines où un vendeur arrive
  après un acheteur (la 5e : tous les vendeurs avant tout acheteur,
  partis au magasin) ;
  avec teneur : avant, premier fill 40-62 en 1-2 fenêtres ; après, 33-34
  en 1 fenêtre ; aucune vente sous 25 ni hors des limites des parties.
Câblage : `market_seller::plan_sale` (FoundMarks.discovery, .margin),
`sale_decision` (+ net d'alchimie propre, aussi pour le script `market
sell`), `market_reprice::keep_bid_from` et `brain_market::
place_standing_bid` (bids), `market_maker::quote_pass` (anchors lus
seulement pour un objet jamais échangé), `market_discovery` (lecture des
ancrages). Sans live (aucun déploiement).
## 2026-11-17 — Les bots choisissent dans les guides : tirage pondéré et exploration (plan rendements R7)

Plan rendements R7 (D10, D13, D14, D17, D22 ; décisions utilisateur
2026-11-17 (a)-(e)). Une seule règle pour chaque choix lu dans les
guides précalculés (`guides_store::current()`, jamais de calcul à la
demande, asks du cycle ≤ 300 s, (e)) :
1. Candidats = lignes du guide de la tranche du bot, jugées par
   `guide_feasible::feasible_for` sur son état LIVE (niveaux, combat,
   quêtes, stock libre, bourse libre, asks du cycle). Classes, la
   première non vide tire (`guide_pick::class_order`) : 0 faisable
   maintenant (pour l'argent : `food_gate::ready_now` en plus, priorité
   gardée comme premier critère), 1 après un prérequis obtenu seul
   (pièces d'un lot, nourriture), 2 après un outil à obtenir (le nœud
   bloque sur lui, `missing:<outil>`) ; jamais : quarantaine,
   refroidissement, cycle (`excluded`), quête manquante, combat hors
   portée, `sick()`.
2. Tirage pondéré D10 (`planner::guide_pick::draw`) : bande = lignes à
   ≤ 15 % du meilleur score (`BAND_SHARE`, `score >= best − 15 % ×
   |best|`) ; poids = score × profil : argent `merit_money` (profit/6000,
   ligne marché ÷ (1,5 − market_affinity)) ; entraînement
   `merit_training` (1 / score de `train_score`, qui contient déjà
   thrift et market_affinity ; −score pour une ligne qui rapporte plus
   que son temps). Bande et score de l'entraînement : sur le score
   `train_score` (plus bas gagne).
3. Exploration D14 : les lignes HORS bande à moins de `MEASURED_RUNS` (3)
   runs mesurés et de poids positif se partagent `EXPLORE_SHARE` (5 %)
   des tirages, uniformément ; 5 % AU TOTAL, jamais par ligne (au début
   des mesures presque tout est non mesuré : 5 % chacune ferait tout le
   tirage). Aucune telle ligne : tout va à la bande.
4. Graine : `guide_pick::seed_for(profil.seed, nœud, LifeMemory::draws)`
   (splitmix64, sel 104) : déterministe et testable ; le compteur avance à
   chaque choix enregistré (le tirage suivant du même nœud en est un
   autre). Collant : un nœud qui a bloqué sur l'outil de son choix
   précédent (`blocked_by`) le reprend dès qu'il est faisable (jamais un
   outil acheté pour rien) ; le lot trade acheté reste crafté d'abord
   (`trade_craft::sticky`).
5. Où : argent (make_money, have_coins, financement d'outils = un
   have_coins) : `orchestrator::brain_money` mappe chaque ligne vers la
   méthode lancée (farm : sa méthode si un nœud argent la lance ;
   market : le lot `trade:craft/<recette>` quand le bot a l'offre ;
   recette sur stock : `alch:` seulement ; chaîne : jamais), une par
   méthode, cotée et rentable, `ReadyCtx::money_guide` ;
   `planner::money_pick` tire (remplace le classement statique et
   `trade_craft::pick_offer`, supprimé). Entraînement : TOUTE montée
   (`brain_train`, plus seulement les compétences cotées : récolte et
   combat aussi, (c)) ; `train_score::pick` remplace `choose` (renommé
   `best`, l'ordre du score seul). Sans guide publié ou sans ligne
   tirable : méthodes statiques comme avant R7, loggé.
6. (a) Le guide d'entraînement lit le stock PROPRE du bot
   (`GuideFilter::held` : stock libre moins ce qu'il garde, équipement,
   outils, intrants du plan) : chaque recette de la vue money dont il
   détient le stock devient une ligne `stock` (`Supply::Stock`,
   `guide_training::stock_rows` : économie de la fenêtre pleine, intrants
   au prix de vente D5, D17 du bot) ; lot = son stock (alchimie de ses
   objets). Seulement pour un lecteur qui détient du stock (le bot, l'API
   avec `held`).
7. (b) Le planificateur lit la MESURE : `planner::plan_read::PlanRead`
   (lecteur de rendement + oracle du guide) passé aux variantes `*_with`
   (`expand_goal_with`, `append_goal_with`, `record_block_with`,
   `reach_chain_with`, `need_count_with`, `missing_inputs_with`,
   `tranche_*_with`) ; côté cerveau `brain_plan_read::measured_rate`
   (estimateur `rates_read` : n ≥ 3 mélangé au prior, sinon le prior
   lui-même ; actions = actions du prior × XP mesurée / XP du prior : une
   action paie l'XP du jeu) ; chaînes de `market_demand` par
   `eval_chain_with`. `bid_response` et `market_fit` restent au prior.
8. (c) Squelette : une tranche que le guide choisira (`guide_trains` :
   une ligne à portée du bot à son niveau de départ dans le dernier jeu)
   ne dépose ni outil ni consommation de la méthode statique (comme la
   magie dès confuse) ; le choix au lancement bloque sur ce qui LUI
   manque. Sans guide : dépôts statiques inchangés.
9. (d) D22 Q1 : un profil donné (`GuideFilter::has_profile` : niveau,
   niveaux, quêtes, stock, pièces), les lignes faisables d'abord, puis
   après prérequis, puis infaisables, ordre du guide gardé dans chaque
   état (`guide_feasible::feasible_first`, API ; `visibleRows` du front).
10. Mesure : chaque choix loggé (`brain <compte>: nX money|training pick
    <méthode> (score, class, k in band of n, exploration, previous pick
    again)`) et gardé (`LifeMemory::picks`, 40 derniers, `draws`) ;
    section « bot choices » d'`orchestrator economy` (répartition des
    méthodes, part d'exploration, candidats moyens, staff exclu).
11. Supprimés : jitter ±2 % (`brain_plan::rank_money_diverse`, celui de
    `chains::best_for_money`), `trade_craft::pick_offer`.
Coût CPU (bench ignoré `brain_picks::bench::brain_choice_bench`, jeu de
guides construit des priors, 7 bots de 5 à 95) : décision d'entraînement
(forge) 1,74 → 1,94 ms ; décision d'argent 1,74 (classement statique) →
2,59 ms ; une montée de magie ~20 ms (même lecture qu'en R6, ~1000 lignes
d'alchimie) ; oracle du squelette 26 ms pour 15 tranches.
Rejeté : 5 % d'exploration par ligne ; exploration des lignes de la
bande ou sans valeur ; recalcul du guide par bot ; relecture du carnet au
moment de décider ; recettes sur stock autres que l'alchimie en nœud
argent (question ouverte).

## 2026-11-17 — Guides : la condition de niveau d'une ligne est la porte de l'activité, jamais la fin de la bande (constat live R7)

Constat (déployé a8b6237, journal 15:1x UTC) : des montées retombaient sur
la méthode statique, « attack 72->80: no attack line within reach (17
lines read) », « woodcutting 88->90 », « strength 69->70 », « magic
9->10 », « mining 62->70 », « fishing 69->70 »… Sur 400 choix récents,
les tirages réussis tombaient tous à un niveau de fin de bande (5, 10,
… 90), les échecs jamais. Hypothèse vérifiée hors ligne (jeu de guides
des priors, `feasible_for` ligne par ligne) : une vue de bande est
construite au DERNIER niveau de la bande et `guide_prereq::prereqs_of`
posait `max(porte, niveau de bande)` comme condition de la compétence de
la ligne (attack 75 pour un bot à 72) : `Pending::Level` sur TOUTES les
lignes, jamais un prérequis d'approvisionnement, donc aucune classe. Même
effet sur les lignes d'argent (`brain_money` : hors de portée) et sur les
étapes amont des chaînes (plumes de la truite : attack 65 exigée).
Correction : la condition est la porte de l'activité (`gate_level`) quelle
que soit la bande lue (un bot de la bande la travaille aux taux de la
bande, docs `guides_store`) ; le palier d'outil reste celui de la bande.
Test : `guide_feasible::tests::a_band_row_asks_the_activity_gate_not_the_band_end`
(échouait : attack 75 demandé à 72). Reste après correction : un outil de
palier non détenu (arme de mêlée de la bande, hache, pioche) classe la
ligne en 2 (outil à obtenir), comme avant.

## 2026-11-17 — Suite R7 : recettes sur stock en argent, lecture mesurée des bids et de `reach_combat`, rapide ↔ économe hors argent

Décisions prises (coordinateur, suites de R7), sans live :
1. Recettes sur le stock propre AUTRES que l'alchimie = méthodes d'argent
   (question ouverte de R7 close). Un bot qui détient du stock (poisson
   cru, minerai, barres, laine, peaux, gemmes brutes, argile molle,
   essence…) peut tirer « transformer son stock et vendre », par le même
   tirage R7 (`money_pick`). `brain_money` : toute ligne `recipe` dont le
   script se lance en lot (`stock_lot::stock_inputs` + `map_method`)
   est réévaluée sur le stock libre (seulement si le bot détient chaque
   intrant), mappée vers sa méthode ; lot = actions que le stock libre
   couvre (`stock_lot::lot_of`, intrant le plus rare) → `GuideLine::lot`
   → `node.batch` → `--use <intrant> N` (`mapping`, nœuds argent seuls ;
   un lot trade garde `--want`). Les candidats du nœud argent lui-même
   ne réservent plus son stock contre lui (`brain_alch::kept_except`,
   `brain_sales::working_keep_except`) ; les autres nœuds, si.
   Arrêt vérifié famille par famille AVANT branchement : les scripts de
   transformation finissaient `Blocked{intrant}` à sec (cuisson, fonte,
   forge, filage, couture, poterie (`clay`), taille, bijoux, enfilage,
   runes, remplissage, teinture, traite, repas, pain) ; superheat et
   enchantement finissaient `ok` à sec seulement sans but ; le tannage
   ignorait tout lot. Correction universelle côté kit
   (`scripts::kit::stock_use`) : `--use <objet> N` est un objectif ; fin
   `goal_reached` à N consommés (l'intrant compte, brûlés compris) ou
   quand un pas bloque alors qu'un objet du lot est épuisé après en avoir
   consommé (`cycle::run`, `spell_load::run_casts`) ; tannage borné par le
   lot. Bloqué sans rien consommer : le blocage reste. Alchimie,
   téléports, bananes, malédictions gardent leur compte de lancers
   (`CAST_COUNTED`), lot 0 en argent comme avant.
   Tests : `stock_lot::tests::*` (200 truites crues → lot 200, bronze
   borné par l'étain), `brain_money::tests::a_recipe_on_its_own_stock_is_a_
   money_line_with_its_lot`, `money_pick::tests::a_recipe_on_its_stock_
   runs_its_lot` (`--use raw_trout 200`, ni `--want` ni `--level`),
   `kit::stock_use::tests::*` (fin `goal_reached` à épuisement, blocage
   sans stock gardé, poterie).
2. Lecture MESURÉE pour la réponse aux bids et `reach_combat`, même
   lecteur que R7 (`brain_plan_read::measured_rate`) :
   `bid_response::Producer::rate`, mémoïsé une fois par (méthode, niveau)
   et par passe (`brain_bids::with_bot_state`) : l'entraînement d'un lot
   (`training_rows`) se dimensionne par `sizing::tranche_*_with`. Les
   unités/6000 d'une jambe lisaient déjà l'estimateur (n ≥ 3 mélangé au
   prior, à l'outil du bot) : gardé. `market_fit::coin_rate` lit les
   profits publiés du snapshot (mesurés) ; `own_use_items` ne lit que des
   noms : prior gardé (la mesure ne change pas l'ensemble des intrants).
   `reach_combat` : tire son combat du guide d'entraînement
   (`brain_train::fill_ctx`, `combat_climb_skill` : compétence du style,
   mêlée la plus basse d'attaque/force/défense, tranche de 5 niveaux),
   verrouillé par `expand::lock_training_pick` ; sans choix, la méthode
   statique (poulets). Tests : `bid_response::tests::a_bids_training_
   reads_the_measured_yields`, `expand::tests::a_combat_level_climb_
   locks_the_guides_pick`, `brain_train::tests::a_combat_level_climbs_
   its_styles_lowest_skill`.
3. Le trait rapide ↔ économe (`thrift`) ne pèse PAS sur l'argent : pas
   tant que la mesure live ne montre pas de manque. Rien à coder :
   `merit_money` = profit × affinité marché (ligne market) seule.
Rejeté : `--want <produit> N` pour un lot sur stock (un brûlé ou un fer
raté ne l'atteint jamais : le run finirait bloqué) ; réservation du stock
par les candidats du nœud qui le juge.
Limites : `--use` est relu entre deux charges (une charge commencée finit,
comme un sac plein) ; une unité gardée par un autre nœud peut être
entamée par la dernière charge.

## 2026-11-17 — Entraînement marché plus fréquent : poids continu, achat de la tranche, ambitions selon le trait

Constat live (après R7) : 293 ordres d'achat (~16 000 unités) contre
2 141 ventes (~993 000) ; 44 bots sur 76 coupent ou minent. Décision
utilisateur : levier « entraînement marché plus fréquent » (les profils
marché achètent leurs intrants pour monter), SANS toucher aux autres
leviers (vente au volume absorbé, M6, puits).

Hypothèse écrite avant le code : les montées de transformation
n'atteignent presque jamais le tirage, et quand elles l'atteignent leurs
intrants sont produits ; le poids du mode marché et les ambitions ne
dépendent presque pas du trait. Preuves (lecture seule : `run/lives`,
`run/orchestrator.log` de l'heure R7 15:10-16:13, base copiée, guide
publié en GET, rebuild hors ligne `rates-rebuild --guides-store` sur une
copie) :
- C1 exécution (principale) : les obtentions d'intrants d'une montée
  passent par `resolve_obtain` production d'abord (ask couvert + bot
  producteur → produire avec un bid à l'ask ; pas d'ask → produire avec
  un bid « beside production » borné par le portefeuille, ex. owen_wood
  `standing bid 17/7143 mithril_bar`, puis minage de 7 143 minerais).
  Vies : 64 montées de transformation (60 en attente, 4 actives) ; leurs
  obtentions résolues : 12 par production (7 `farm:`, 5 `ground:`), 1 au
  marché ; 12 bots occupés à produire l'intrant d'une montée (5
  allumeurs coupant 8 619 à 103 398 bûches, 3 prêtres ramassant des os,
  3 mages des runes, 1 forgeron du minerai) contre 4 montées actives.
  Heure R7 : 85 bids « beside production » contre 66 achats purs ;
  choix `trains by` : forge 0, artisanat 0, feu 0, cuisine 2 (stock),
  prière 2 sur 107.
- C2 guide : la ligne marché d'entraînement payait l'attente mesurée
  (1 224 ticks) + l'aller-retour Varrock PAR SAC de 28, plafond ~110
  intrants/6000 ticks : feu de saule marché 11 280 XP/6000 contre coupe
  + feu 42 594 (eva_dale 75) ; fonte de fer marché 510 XP/6000. Part de
  tirages marché simulée (63 bots × 7 compétences, guide hors ligne du
  même instant) : feu 0,23 (0,00 sous 0,4 d'affinité), prière 0,00 ;
  cuisine, forge, artisanat, runes, magie déjà 1,00 (la ligne autonome
  attend un outil : classe 2).
- C3 poids : 1,5 − affinité (×3 d'un bout à l'autre) : part marché
  0,70 / 0,71 / 0,78 selon l'affinité < 0,4 / 0,4-0,6 / ≥ 0,6.
- C4 ambitions : indépendantes du trait : 27 types de transformation sur
  60 producteurs, 44 % sous 0,3, 53 % entre 0,3 et 0,6, 44 % à partir de
  0,6.
- D17 : non prohibitif : médiane 0,39 tick par pièce (p10 0,20, p90 0,65).
  Traits : 26 bots ≥ 0,6, 21 < 0,4 sur 63.

Correctifs (universels, aucune liste de compétences) :
(a) `train_score::buy_weight` = 2^(2 − 4 × affinité), continu,
    décroissant (×1 à 0,5, ×0,76 à 0,6, ×0,44 à 0,8, ×3 à 0,1) sur le coût
    d'une ligne MARCHÉ d'entraînement ; un D17 élevé rend la ligne
    autonome. Le guide money (`merit_money`) et
    `cost::choose_market_or_farm` gardent 1,5 − affinité.
(b) `ambition_catalog::transform_share` (part des activités du catalogue
    des guides de la compétence primaire nourries par des intrants
    achetables, des données du jeu) et `ambition_fleet::affinity_tilt` =
    2^(1,5 × (2a − 1) × (2s − 1)) sur le tirage et le score de couverture,
    dans le catalogue existant.
(c) `TrainPick::buys_inputs` → `Node::buys_inputs` (vie, remis à zéro à
    chaque résolution) : les obtentions d'intrants d'une montée marché
    n'ont que `market:buy`, au volume de la tranche (bid `need` borné par
    le portefeuille) ; outils : jambes habituelles. Le guide compte un
    trajet et une attente par tranche achetée (`band_slots`, au moins un
    sac ; la ligne 100 % market du guide money garde un sac).
Tests : `train_score::tests::{the_buy_weight_follows_the_trait_
continuously, a_market_profile_buys_its_bars_while_its_coins_allow_it}`,
`guide_money::tests::market_lot::*`, `replan::market_climb_tests::*`,
`ambition_fleet::market_tests::*` (flotte fabriquée de 76 profils :
transformation 20 % / 53 % / 74 %), `brain_train::tests::a_market_
profile_climbs_smithing_on_bought_bars`.
Attendu (simulation hors ligne, vies réelles et guide reconstruit du
même instant, 63 bots × 7 compétences de transformation) : part des
tirages en mode marché 0,73 → 0,78 (affinité ≥ 0,6 : 0,78 → 0,84) ; feu
0,23 → 0,54 (≥ 0,6 : 0,54 → 0,94) ; forge, cuisine, artisanat, runes,
magie 1,00 inchangé ; prière 0,00 inchangé (aucun os aux asks : D21,
disponibilité d'un sac aux asks, non modifiée). Ambitions de
transformation des profils ≥ 0,6 : 44 % → ~74 % aux prochains tirages ;
et chaque tirage marché ACHÈTE désormais (avant : 1 obtention sur 13 au
marché). Vérification live attendue : `trains by smith:…|fire:…|cook:…
(market` puis `bid N/M <intrant> … placed` avec M = intrants de la
tranche (centaines à milliers), ordres `need` au carnet sur barres,
bûches, poisson cru, runes ; plus de `farm:`/`smelt:` sous une montée
marché.
Hors périmètre, signalés : obtentions de squelette des graphes d'avant
R7 (eva_dale, isaac_hart : bûches farmées) ; ordre des classes (une
ligne de forge derrière l'achat du marteau, classe 2, perd contre une
fonte faisable, classe 0).
## 2026-11-17 — Une seule source de profits : le guide money (plan rendements D12, D17, R4, R7)

Constat : l'ancienne table `rates_profit` (`rates_service::cached_profit_
rows`, rentabilité par activité × tranche calculée avant les guides, avec
ses aberrations : `enchant:strung_sapphire_amulet` à 21,8 M/6000) pesait
encore sur les DÉCISIONS en parallèle des guides : taux de pièces de la
réponse aux bids (`brain_bids::rate_rows` → `market_fit::coin_rate`), de
l'alchimie et de la demande dérivée ; `method_profit` des nœuds argent
(`brain_market::fill_ctx`, × `saturated_profit`) ; `ReadyCtx::coins_per_
tick` (meilleure ligne de toute la table, la même pour tous les bots) ;
poids des ambitions par type (`market_demand::kind_profits` = table +
`chain_profits`).
Décision : chaque lecteur lit le guide money précalculé
(`guides_store::current()`, jamais un calcul à la demande) par
`brain_d17`, sémantique R7 :
1. D17 d'un bot (`bot_d17`/`best_row`) = meilleur profit/6000 des lignes
   cotées et gagnantes de SES vues (`brain_money::bot_rows` : vue de bande
   de son niveau dans chaque compétence) à sa portée (`feasible_for(..).
   within_reach()`, jugé comme `guide_read::best_profit_in` : sans stock,
   sans bourse, asks du cycle ; Ironman : jamais une ligne marché). Test :
   un bot au même niveau partout lit exactement le D17 de `brain_train`
   (jeu des priors, niveaux 1 à 99, avec et sans quête).
2. [Remplacé par D1 (plan équilibre, 2026-11-19) : gain réel mesuré, voir
   l'entrée du 2026-11-19.] Taux de pièces (`coin_rate`, `brain_bids::bot_rate`) = D17 / 6000,
   plancher `MIN_COIN_RATE` (aucun jeu ou aucune ligne : le plancher) :
   bids (`choose` prend le taux), `production_costs_for`, `bid-why` (ligne
   « D17 : famille méthode tranche profit »), alchimie, demande dérivée.
3. [Remplacé par D1 (plan équilibre, 2026-11-19) pour `coins_per_tick`,
   posé par `brain_plan::ready_ctx`.] `coins_per_tick` = ce taux, posé par `brain_market::guide_coins` (dans
   `fill_ctx`) pour tout nœud ; `method_profit` = meilleure ligne cotée de
   l'activité de la méthode dans les lignes du bot. Plus de saturation par
   méthode : le guide valorise déjà le volume absorbé (D12).
4. `kind_profits` = meilleure ligne du catalogue par type d'ambition
   (cotée, sans condition impossible pour tous, type de sa compétence de
   bande, chaînes comprises).
Supprimés : `rates_profit.rs` (`profit_rows`, `cached_profit_rows`,
`ProfitRow`, `PROFIT_TTL`, `trend_score`, `profit_per_6000`), `TREND_WEIGHT`,
`brain_bids::rate_rows`/`realizable_rows`/`REALIZABLE_TTL_SECS`,
`Snapshot::yield_rows`/`YieldRow`, `brain_market::saturated_profit`/
`money_product`, `brain_plan::rate_key`, `market_demand::chain_profits`/
`ChainProfit`, `market_fit::coin_rate`/`script_skill`/`RATE_WINDOW_TICKS`,
le champ `profit` de `/api/rates/table` (le front ne l'affichait pas) et
`api_shapes::ProfitRowShape`. Un test interdit tout retour d'un lecteur de
l'ancienne table dans `orchestrator/src`.
Coût CPU (bench ignoré `brain_picks::bench::profit_reads_bench`, copie du
store et du snapshot live du 2026-11-17 17:34) : avant, la reconstruction
de la table 58,8 ms à chaque invalidation (chaque rapport ingéré, au plus
tard 10 s), la table réalisable 2,4 ms par 60 s, `chain_profits` 1,1 ms
par pesée d'ambitions, un taux 0,02 ms ; après, aucune reconstruction (le
jeu de guides est déjà construit par le thread `guides`, ~9-10 s CPU sur
cette copie toutes les 300 s, inchangé), un D17 0,12 à 0,63 ms selon la
tranche (moyenne 0,55 ms, 7 bots de 5 à 95), `guide_coins` d'un nœud
argent 0,07 à 0,71 ms, `kind_profits` 0,9 à 1,2 ms par pesée.
Constat à suivre (guide, pas ce lot) : sur cette copie, le D17 d'un bot
de 80 vient de `smith:adamant_axe` (chaîne, 0 mesure) à ~151 000/6000,
soit ~25 pièces/tick ; à 50, `smelt:mithril_bar` (ligne market, capital
non jugé dans le D17 comme dans R7) à ~56 600. Ces lignes du guide
fixent désormais le prix du temps des bots (bids, alchimie) : une
aberration du guide s'y propage comme elle se propageait déjà au D17 de
l'entraînement.
## 2026-11-19 — D1 : la valeur du temps d'un bot est son gain réel mesuré (plan équilibre, étape 1)

Constat : `brain_d17::coin_rate` = D17 / 6000, la meilleure ligne
théorique du guide money à portée (chaînes jamais exécutées comprises) :
10,71 pièces/tick pour tous les bots le 2026-11-19 (`dye:reddye`), pour
~0,28 réellement gagnées par tick de travail (mesure de la flotte sur
12 h). Chaque lecteur surévaluait le temps du bot : producteurs qui
refusent les offres d'achat modestes, plafonds d'achat d'intrants bas.
Décision utilisateur (D1) : la valeur d'un tick d'un bot = ce que son
travail a réellement rapporté par tick de travail sur une fenêtre
glissante (rapports contrat 2 du store, flux valorisés au prix courant /
ticks de travail), jamais sous `MIN_COIN_RATE` ; sans mesure propre, la
moyenne mesurée de la flotte.
Mise en œuvre : `store::work_gains` (requête), `orchestrator::time_value`
(valorisation par `rates_price::price_estimate`, causes `traded` et
`unattributed` exclues, 6000 ticks de travail minimum pour une mesure
propre, fenêtre 12 h, rafraîchie toutes les 300 s), lue par
`brain_d17::coin_rate(compte)` : réponse aux offres, demande dérivée,
alchimie, score d'entraînement, `coins_per_tick` d'un nœud (qui n'ordonne
que les alternatives par ticks estimés). La ligne D17 (`best_row`) ne
reste qu'affichée (`bid-why`) ; `bot_d17` et `rate_of` sont supprimés.
Index `idx_task_reports_clock` assuré à chaque ouverture (sans changer la
version du schéma : un binaire plus ancien ouvre toujours le fichier, un
retour arrière du lot reste possible). Détails : `docs/economy.md`
§ « Valeur du temps : le gain réel mesuré ». La réserve vendeur
(`brain_reserve::coins_per_tick`) restait hors de cette décision ; le
lot 5 (D2, ci-dessous) l'a unifiée sur ce taux.

## 2026-11-19 — D2 : l'arbitrage avec les marchands, ouvert à tous (plan équilibre, étape 5)

Constat : ifs en annonce à 1 pièce (31 226 unités, 9 vendeurs au
2026-11-19 ; 74 objets, ~138 000 unités sous le plancher d'un magasin
général) alors qu'un magasin général en paie 16 sans limite à son
plancher (`shop.rs2` `calc_shop_value` : 10 % de la valeur une fois dix
unités au-dessus de son stock de base).
Décision utilisateur (D2) : tout bot, teneurs compris, peut acheter au
marché sous ce qu'un marchand (ou la haute alchimie, s'il la lance) lui
rapporte, net du trajet compté à SA valeur du temps (D1), et revendre au
marchand : le prix du marché remonte vers l'exutoire par le jeu des
joueurs ; aucune règle de plancher (le marchand est un acheteur réel, pas
un prix imposé).
Mise en œuvre :
- planner `merchant_arbitrage` (pur) : lot unité par unité depuis l'ask
  le moins cher, tant que le marchand (prix au stock probable, baisse par
  unité détenue) paie plus que l'ask plus la manutention ; trajet (remise
  à la fontaine + `SHOP_TRIP_TICKS`) payé une fois au taux D1 ; proposé
  s'il rapporte encore `BID_MIN_PROFIT` (50) ; l'offre ouvre à l'ask le
  plus cher pris et monte de 10 % par fenêtre (la marche du marché)
  jusqu'à ce que l'exutoire paie pour la dernière unité, net du trajet ;
  au plus 1000 unités, la bourse couvrant chaque unité à l'ouverture. `net_outlet` : ce qu'une unité rapporte net d'un lot entier
  (valeur de la dernière unité, trajet partagé) pour les teneurs ;
- orchestrator `brain_arbitrage` : une passe toutes les 600 s par bot
  (hors Iron, hors teneur en cotation), une offre d'achat à la fois
  (motif `arbitrage`, nouveau, horizon 6000 ticks), retirée à son horizon
  ou pour un lot d'un autre objet ; un objet dont l'alchimie paie mieux
  est laissé à la passe d'alchimie (`brain_alch`, qui achetait déjà pour
  alcher), le meilleur lot magasin d'un autre objet est pris ; le lot
  déclaré (`brain_npc_sale::note_arbitrage`) ne compte que les unités
  vraiment achetées (deals de l'offre) : les AUTRES bots les lisent comme
  déjà vendues à ce magasin (jamais deux bots sur le stock de base d'un
  même magasin) ; la passe de vente envoie au magasin les seules unités
  achetées par l'arbitrage quel que soit le surstock et les juge sur le
  produit entier du magasin, le reste du tas suit la règle normale
  (`brain_sales`, `shop_split`) ;
- teneurs (`lifescape_market::maker`, champ `outlet`) : l'exutoire net
  (magasin au stock probable, trajet partagé sur ce que leurs plafonds de
  risque laissent détenir, à leur valeur du temps) est un acheteur à ce
  prix : sans autre demande il EST la juste valeur (plus de descente du
  bid vers 1), sinon la juste valeur n'est jamais dessous (pour
  ACHETER) ; aucun plancher sur l'ask (utilisateur : aucun plancher, ni
  magasin ni alchimie ; la baisse de 10 % vaut pour tous) ; mené par
  l'exutoire, le stock au-delà d'un lot part au magasin. La valeur brute
  du magasin (`outside`) n'est toujours pas un prix.
Une seule valeur du temps : `brain_reserve::coins_per_tick` (meilleure
méthode propre au dernier prix de vente, un second taux) est supprimé ;
`OwnCosts::load` reçoit le taux D1, lu AVANT de verrouiller le store
(sa mise à jour verrouille le store : risque d'interblocage) ; ses
lecteurs (réserve vendeur, trajet marchand de `brain_sales`, butin laissé
au sol, outils de la trousse, `seller_quote`) lisent tous
`brain_d17::coin_rate`.
Rejeté : un plancher de prix au niveau du magasin (contraire à « aucun
plancher ») ; un but `Obtain` dans le graphe (une jambe de production
aurait pu couper des ifs au lieu d'acheter, et le plafond d'achat
suivait la bourse, pas l'exutoire). Détails : `docs/economy.md`
§ « Arbitrage marchand ouvert à tous ».

## 2026-11-17 — Financement des teneurs par dons en jeu (`fund-makers`)

Demande utilisateur : « force les users les plus riches à donner de
l'argent aux market makers pour qu'ils atteignent leur target et
commencent leur travail ». Décision : commande opérateur ponctuelle et
idempotente `orchestrator fund-makers [--dry-run]` (procédure dans
`orchestrator.md`), exécutée par de VRAIS échanges en jeu.
1. Plan pur (`funding_plan`) : manque d'un teneur en jeu = cible commune
   − capital live (sac + banque, la lecture de la bascule) − dons en vol ;
   donateurs = flotte hors staff admin/admin2, bite, liste d'exclusion,
   teneurs et Iron ; chacun garde une réserve nommée (pièces engagées
   dans ses bids et deals acheteurs, prochain achat d'équipement et
   d'outil, marge 10 % ≥ 5 000, dons déjà dus) ; glouton : plus grand
   manque d'abord, servi par le plus riche restant. Pas de don < 1 000.
2. Exécution : un don est un deal de son propre genre (coins, prix 0,
   vendeur = donateur, acheteur = teneur, id ≥ 10^12) injecté dans la
   machine d'état des deals du daemon : convocation place de Varrock,
   départs échelonnés par ETA, partie absente ouverte, `market deliver`
   (donateur : les pièces dans la fenêtre ; teneur : rien ; double écran ;
   « Accepted trade. »), balayage. Pas de ligne `deals` en base : ni
   exécution, ni bougie, ni print, ni registre, ni fiabilité, ni relist au
   redémarrage (un don en vol perdu au redémarrage est marqué `lost`,
   `fund-makers` replanifie). Vérification : le teneur rapporte les pièces
   gagnées par son sac (`received`), journalisées `received ok` ou
   `MISMATCH`. Échec typé retenté une fois puis `abandoned`.
3. Journal `run/funding.jsonl` (une ligne par événement) + log daemon
   `funding: gift …` + section « funding » d'`orchestrator economy`.
Pourquoi pas un ordre au marché : un ordre achète un bien, le don n'en
a pas ; détourner le carnet fausserait prix, volumes et critères §6.
Pourquoi pas une ligne `deals` en base : prix 0 refusé par le store, et
chaque lecture des deals (positions des teneurs, demande, resync des
exécutions, relist au démarrage) aurait dû l'exclure.
Bascule vérifiée : `maybe_switch` lit `holdings_count(job, "coins")` =
sac + banque + porté de l'instantané live (la banque fermée reste dans
l'instantané) ; banque non streamée : capital sous la cible, jamais de
fausse bascule. Test `funding_cmd::tests::switch_reads_pack_plus_bank`.
Le rapport `economy` (section market makers) qui affichait 0 avant la
bascule est corrigé à part (autre lot), pas la bascule.
Tests : `funding_plan_tests` (répartition, réserves, exclusions,
idempotence), `funding_gifts_tests` (convocation des deux parties,
`my_deals`, règlement vérifié sans trace marché, `no_show` retenté puis
`mismatch` abandonné, journal), `market_lots::tests::a_gift_is_paid_
from_the_purse`.

## 2026-11-20 — Camps de haut niveau : démons, glaces, mort acceptée

Constat : 47 bots sur 74 ont un combat ≥ 60, 15 ≥ 80, et rien n'existait
au-dessus des géants des collines (niveau 28) ; distance et magie restaient
aux vaches. Décisions (utilisateur 2026-11-20) :
1. Catalogue (`combat_spots`) : plus de dragons verts (PNJ membres, jamais
   apparus sur ce monde F2P : `world.json` members false, `GameMap.ts`) ;
   démons mineurs = volcan de Karamja (corde (2856,3168) → (2856,9568),
   bateau 30 pièces chaque sens, banque Draynor route 114 depuis le quai),
   les six atteignables seulement (les cinq derrière `dragonsecretdoor`
   exigent Dragon Slayer) ; démons majeurs = Wilderness profonde
   (3280-3304, 3872-3894), à pied, sans bateau ; nouveaux camps mixtes
   `ice_dungeon` (guerriers et géants des glaces sous Mudskipper Point,
   Draynor route 209) et `wild_ice`. Barreaux ajoutés à l'échelle
   (`melee_ladder::RUNGS`), `Gate::Boat` (60 pièces au sac).
2. Un site de combat sans banque à `BANK_TREK_LIMIT` est un seul voyage
   jusqu'à la fin de la nourriture (`danger::fight_site_requirement`,
   `cluster_requirement`), son aller-retour compté `FAR_BANK_TRIP_TICKS`
   = 1200 ; le danger reste une exigence de combat. Camp à risque (ennemis
   ≥ 45) : exigence = niveau des ennemis − 2 (démons mineurs dès 80,
   majeurs dès 90, `combat_spots::risk_floor`).
3. Mort acceptée sur un camp à risque : le camp reste dans le run, le bot
   se rééquipe à la banque et revient ; garde : 3 morts en 3000 ticks
   écartent le camp, deux morts d'affilée sans progrès restent fatales
   (`kit::survival::DeathTally`). La mort détruit ce qui tombe
   (`death.rs2` : 3 objets gardés, 0 si skull) : un puits voulu.
4. Distance et magie montent la même échelle dès 10 (`Offense` dans
   `melee_math` : jets serveur de `player_combat_stat.rs2`, le PNJ répond
   en mêlée ; formules partagées avec le prior `method_rate_fight`).
Rejeté : drapeau « risque » écrit à la main par camp (règle tirée du niveau
des ennemis) ; corriger ici l'espérance de pièces des tables à plusieurs
lignes de pièces (`drops.json` n'en garde qu'une, min–max : démon mineur
158 estimées contre 66 réelles, simple départage de l'échelle) : à
refaire dans le dump.

## 2026-11-20 — Site épuisé : attendre la repousse ou changer de site

Décision utilisateur : « pour l'adamantite, ça dépend du temps de marche
pour accéder à un autre site, si c'est plus long que l'attente, alors on
attend ». Généralisée à toute ressource dont les nœuds se vident et
repoussent (roches de tous les minerais, arbres).
1. Attente ici = repousse restante du nœud le plus proche (taux du
   serveur moins le temps depuis qu'il a été vu vidé ; inconnu : le taux
   entier).
2. Autre site = celui que le cerveau choisirait ensuite (mêmes règles :
   sûr, portes, pas plein, pas refroidi), joint au lancement
   (`--alt-site`) ; coût = marche planifiée + sa propre attente s'il est
   vu vidé.
3. Attente ≤ coût de l'autre site : attendre sur place ; sinon
   `Blocked depleted:<site>,<ticks>`, le site refroidi `<ticks>` pour ce
   bot, sans échec ni ban, le cerveau envoie le bot à l'autre site.
Rejeté : plafond fixe de l'attente (300 ticks, l'ancien guet) ; échec
compté quand le site est vide au lancement ; refroidissement doublé comme
la contention (les nœuds reviennent d'eux-mêmes).

## 2026-11-20 — Magie : xp/coût à l'entraînement, meilleur sort au combat

Décision (utilisateur 2026-11-20) : « pour la magie, si le bot veut
s'entraîner alors il faut privilégier l'xp/coût et s'il veut combattre
alors le meilleur sort dispo avec les runes dispo » ; étendue à la
distance (flèches).
1. Entraînement (`reach_level`, `reach_combat`) : un combat paie ses
   runes et flèches quel que soit son butin
   (`train_score::fight_consumables_per_xp`), au prix d'achat actuel.
2. Marchand vidé : un objet échangé au-dessus du prix le plus cher de
   tous ses marchands prouve leurs étagères vides (un bot achète au
   marchand dès que les asks coûtent plus, `resolve_obtain` règle 0) ;
   ils ne comptent alors aucune unité dans les guides
   (`shop_drain::keepers_sold_out`, `Engine::shop_steps`). Les données
   serveur ne donnent que le stock de base, jamais ce que la flotte a
   laissé. L'obtention garde le marchand : son script lit l'étagère
   réelle (179 flèches d'acier achetées chez Lowe alors que le marché
   les échangeait à ~300 : l'indice n'y est pas une preuve).
3. Combat (tout autre nœud) : `--best-spell`, sort le plus fort payé par
   les runes, repli vers le suivant, banque, puis blocage typé.
4. Un run de magie ne clique jamais Attaque (le serveur frapperait au
   bâton) ; il lance son sort dès l'approche.
Rejeté : relire le stock live des marchands (aucune lecture serveur hors
d'une boutique ouverte, et l'état partagé changerait à chaque achat) ;
liste de sorts « chers » écrite à la main.
Tests : `guide_money::tests::magic::*`, `train_score::tests::a_training_
fight_pays_its_runes_whatever_its_drops`, `shop_drain::tests`,
`mapping::tests::a_magic_fight_for_combat_casts_its_best_spell_a_climb_
its_own`, `kit::strike::tests::{a_combat_run_falls_back_to_the_best_
spell_its_runes_fund, a_climb_never_swaps_its_spell}`.

## 2026-11-20 — Ligne marché : un achat que le carnet couvre n'attend pas

Constat live : 44 568 poulets crus, 6 737 bœufs crus, 2 910 peaux de vache
offerts à 1 pièce sans acheteur ; la cuisine fait 0,3 % du temps de la
flotte. arthur_hart, cuisine 11->20 : toutes les lignes marché de cuisine
du guide valaient 4 231 XP/6000 (1,42 tick/XP : poulet, anchois,
crevette à égalité ; recette sur stock 32 458), le tirage a pris les
anchois (53 offerts, bid de 144 jamais rempli, mise de côté au bout de
90 s). Cause : `guide_money::market_row_with` faisait payer à CHAQUE
achat l'attente mesurée du marché (1 213 ticks, la livraison d'un fill
arrivé plus tard), que les offres couvrent l'achat ou non. Correctif : un
achat dont chaque intrant de stock est tenu par les offres et les
boutiques (`Engine::buy_at(...).available` à son volume) se remplit à
l'instant et ne paie que l'aller-retour à la place ; un achat que le
carnet ne tient pas garde l'attente. Même règle pour la ligne 100 %
marché du guide money (par sac). Mesuré hors ligne (copie de la base et
des taux, profil affinité 0,41, économe 0,9, 300 tirages) : cuisine
11-20 1,42 → 0,49-0,54 tick/XP ; 31-40 saumon/truite/hareng (65/63/174
offerts) → bœuf 107, tourte 92, poulet 89 ; prière os de géant 1-10
2,52 → 0,15 ; feu bûches 1-10 1,45 → 0,37, 11-20 1,14 → 0,27 ; artisanat
cuir 11-20 1,02 → 0,14. Les consommables empilables (plumes, runes) ne
formaient aucun sac : jamais touchés. Tests :
`guide_money::tests::market_lot::a_purchase_the_asks_cover_pays_no_wait`,
`full_market_counts_trips_waits_and_capital` (carnet mince : l'attente
reste). Rejeté : plancher de prix, liste d'objets abondants à la main.

## 2026-11-20 — Une réponse « en attendant » se fait avec les niveaux acquis

Une réponse tirée sur tout le marché pendant que l'ambition attend un achat
(`brain_wait_answer`) ne doit pas entraîner un niveau hors du métier du bot
(`bid_trade::waiting_answer_fits`) : le choix prend le meilleur lot qui se fait
avec les niveaux tenus. Une réponse déjà tenue qui grimpe encore un niveau
hors métier est rendue (`off_trade_answer`), l'ambition reprend. Dans son
propre métier, l'entraînement pour un lot reste permis. Live 19:37-20:37 CET :
cinq cuisiniers mis de côté pour un achat d'anchois entraînaient la forge de
1 à 62 pour quelques boucliers en mithril ; la cuisine restait à 0,3 % du
temps de la flotte et 45 000 poulets crus à 1 pièce sans acheteur.

## 2026-11-21 — Entraînement : une ligne très en avance passe devant le « faisable maintenant »

Constat live 2026-11-20 22:09 -> 23:09 UTC : tous les artisans sans
aiguille montaient l'artisanat à la poterie (1,1 XP/tick) alors que le
cuir (6 à 8,5 XP/tick au guide) attendait en classe 2 (outil à obtenir) ;
162 000 peaux en banque. R7 §1 tirait dans la première classe non vide :
une ligne faisable battait toujours une ligne derrière une aiguille, un
burin, un moule ou de la nourriture, quel que soit l'écart (déjà signalé
hors périmètre le 2026-11-17 : forge derrière le marteau).
Règle (`train_score::drawn_class`) : la classe tirée est la première de
`class_order` dont la meilleure ligne est dans la bande D10 (15 %) de la
meilleure ligne toutes classes confondues ; le faisable garde sa place
tant qu'il reste proche, une ligne loin devant fait obtenir son outil
(ou sa nourriture, ou les pièces du lot) d'abord. Le choix précédent
(collant) se compare aussi à la meilleure ligne toutes classes
(`brain_train`). Les montées en cours se revoient au prochain tirage.
Hors périmètre : le choix d'argent (`money_pick`) garde l'ordre strict.

## 2026-11-21 — Marché : valeur propre, enchère groupée, ancrage au prix moyen (lot 3, B1 à B5)

Constat live 2026-11-21 : 9 700 ordres créés et 9 000 annulés par heure pour
689 échanges ; 21 % des échanges à 1 pièce sur 24 h ; 66 offres « gear » sur
l'amulette de pouvoir de 1 740 à 2,6 M, montées jusqu'au portefeuille.
Décisions (aucun plancher ni plafond de prix de référence : l'offre et la
demande seules ; la limite B1 est la valeur PROPRE de l'acheteur) :
- B1 : plafond d'un équipement = `min(part de portefeuille du plan,
  own_value)` ; `own_value = taux de travail (pièces/tick, valeur du temps
  D1) × hausse relative du score de style × GEAR_VALUE_HORIZON_TICKS`
  (360 000 ticks, la moitié de la fenêtre de 12 h de mesure du taux). Un
  intrant garde sa réserve dérivée (`derived_demand::obtain_ceiling`,
  déjà en place) ; le portefeuille ne borne plus que ce que les pièces
  libres paient. Le plafond persisté est réécrit à chaque passe du
  propriétaire (`set_order_ceiling`).
- B3 : mode enchère quand le temps moyen entre deux échanges (8 derniers,
  max avec le temps depuis le dernier) dépasse 2 000 ticks (la fenêtre de
  marche la plus lente) ; retour en continu à 1 000 ticks ou moins (deux
  fois plus fréquent) ; entre les deux, le mode reste (hystérésis). Moins de
  deux échanges connus : enchère.
- B2 : toutes les 6 000 ticks (trois fenêtres lentes, l'ancienne attente de
  fill) un prix unique par objet en enchère : celui qui échange le plus
  d'unités, le milieu (arrondi bas) de l'intervalle des prix qui atteignent
  ce maximum ; priorité prix puis ancienneté ; jamais un compte contre
  lui-même ni une paire en refroidissement. Entre deux enchères le carnet de
  l'objet n'apparie rien (`Book::set_batch`) ; la marche de 10 % ne joue
  qu'une fois, juste après une enchère, pour les ordres restés au carnet.
- B4 : la marche s'ancre sur le prix moyen pondéré par le volume des
  échanges réglés des 36 000 derniers ticks (au plus 50, ceux du compte
  exclus), à la place du dernier prix échangé (tirage à mi-chemin gardé).
- B5 : pas = écart relatif au prix moyen arrondi au pour cent supérieur,
  borné [1 % ; 10 %] ; sans prix moyen 10 %.
Rejeté : seuil brut d'échanges par heure ; plafond de marché sur les
offres ; déplacer les ordres pendant l'attente d'une enchère.

Revue du lot 3 (même jour) : (1) en enchère l'écart se mesure en paires
servies par enchère (période / paires, 4 dernières enchères, 2 au moins),
même seuils que le continu : sinon l'objet ne pouvait jamais en sortir ;
(2) un ordre `need` ou `urgent` sur un objet en enchère déclenche une
enchère immédiate, même prix unique ; (3) l'apport d'une pièce est un
flottant, une valeur propre sous 1 pièce ne pose aucune offre (journalisé,
l'offre d'équipement existante est retirée) ; (4/5) l'équilibre et
l'appariement de l'enchère portent sur les mêmes paires permises (flot
maximal) ; (6) le mode d'un objet jamais mesuré est fixé au premier ordre ;
(7) l'ancre exclut les échanges du compte dans la requête et une erreur de
base est journalisée ; (8) `market_service.rs` découpé
(`market_reference.rs` : prix courants, `quote`, `book`) ; (9) le plafond
persisté est dans l'unité du carnet (par lot), comme la colonne.

## 2026-11-22 : annulations d'ordres à zéro (schéma 12)

Constat sur 6 h : 35 737 lignes `cancelled` pour 3 546 `settled`, dont
31 945 `amended` (un reprice = annuler + insérer). Décisions :
(1) un reprice réécrit la même ligne (`Store::amend_order_in_place` :
prix, reste, plafond, limite de vente, `updated_clock`), l'identifiant ne
change plus ; l'historique du pas est dans `order_amends` (schéma 12, lu
par `market_criteria` : prix d'ouverture, nombre d'amends) ; `amended`
n'existe plus que sur les lignes d'avant le schéma 12 ; (2) la fusion de
fragments (`merged`) et le regroupement d'une pile en un lot
(`regrouped`) ont une raison propre ; `BOOKKEEPING_REASONS` (amended,
merged, regrouped) = comptabilité, jamais un échange retiré ; (3) le plan
d'équipement ne retire que ses propres offres (motif `gear`), et
seulement après 30 min sans que la pièce soit voulue
(`brain_gear_stale`) : 1 818 des 2 501 retraits « gear_plan » de 6 h
étaient des offres d'arbitrage (vie moyenne 6 s) ; la signature du plan
ne compte plus que les pièces gardées (`kept_gear`), plus le stock
d'arbitrage en sac.

## 2026-11-23 : compaction du store (schéma 13)

Constat sur la copie de 643 Mo : `orders` 1,45 M de lignes dont 99,9 %
terminales, `task_levels` 4,6 M de lignes dont 0,8 % changent d'un rapport
au suivant, 6 index que aucune requête n'utilise, et `resting_orders`
(212 ms par appel, sous le verrou unique du marché) qui lisait toute la
table. Décisions :
(1) migration 13 (une transaction, `levels.rs`) : suppression des index
inutilisés (`idx_task_yields_item`, `idx_task_flows_item`,
`idx_orders_replaces`, `idx_task_reports_planner|method|measure`) et de
`idx_orders_item_status` / `idx_orders_account` ; index PARTIELS pour le
carnet vivant : `idx_orders_open_book` (`status = 'open'`, pour les
requêtes du carnet qui disent `status = 'open'`),
`idx_orders_live_book|live_account|live_clock` (`status IN
('open','matched')`), `idx_orders_horizon`, `idx_deals_live` ; SQLite
n'utilise pas un index partiel `IN (...)` pour une requête `= 'open'`,
d'où deux familles ;
(2) `task_levels` en delta SANS perte : une ligne seulement quand le
niveau diffère du dernier niveau stocké du même compte et du même métier
(ou métier nouveau pour le compte), clé `(account, skill, report_id)`,
`WITHOUT ROWID` ; `task_reports.levels_mode` dit comment relire : 0 = les
lignes du rapport SONT ses niveaux (ancien format, rapport sans niveau,
sous-ensemble de métiers), 1 = pour chaque métier, la ligne du compte au
`report_id` le plus grand non supérieur. Un rapport dont les métiers ne
couvrent pas ceux déjà connus du compte reste en mode 0 (jamais deviné) ;
un rapport qui arrive après un plus récent du même compte fige d'abord les
plus récents en mode 0. `report_measure(id).levels` rend exactement les
mêmes valeurs que l'ancien format : preuve sur les 219 092 rapports de la
copie réelle (0 écart, 4 600 764 lignes -> 37 673), test
`levels_tests::real_data_levels_check` ;
(3) `task_units` reconstruite `WITHOUT ROWID` (son autoindex doublait la
table) ;
(4) test `hot_queries_never_scan_a_whole_table` : EXPLAIN QUERY PLAN de
chaque requête chaude, échec sur un `SCAN orders|deals|task_reports` nu ;
(5) le `VACUUM` ne peut pas tourner dans la migration : commande
opérateur `orchestrator store-compact` (daemon arrêté, place disque ≈ la
taille de la base), jamais automatique. Sur la copie : 643 Mo -> 287 Mo ;
(6) connexions longues : `orchestrator::store_pool::open` rend une
connexion gardée par fil et par fichier (migrations une fois par
processus, ensuite `Store::open_migrated` = vérification de version
seulement) au lieu d'un `Store::open` par appel ; l'ingestion d'un rapport
(`jobs::ingest_report_into`) écrit rapport + lignes + mesure dans UNE
transaction (186 ms -> 21 ms par rapport : un sync disque par instruction
auparavant) ; `prepare_cached` partout dans le store.
`PRAGMA synchronous` n'est pas touché (durabilité) : `NORMAL` en WAL serait
une option, au prix de perdre les dernières transactions sur coupure de
courant (jamais la cohérence).

- 2026-11-23 — Budget golden des plans réussis porté de 300 à 400 ms : `bateau_draynor_homard` dépassait (315 ms) sous charge machine depuis 7 jours, sans régression du planificateur. Le `budget_ms=` par route reste prioritaire.

- 2026-11-23 — Une seule source de prix : la mémoire du marché. `rates_price::price_estimate` lisait 5 fois la base par objet (nom, cinq dernières exécutions, carnet côté achat, côté vente, dernière exécution), en boucle (N+1). Dans le daemon (`market_service::shared()` présent) il lit maintenant la mémoire du `MarketService` : table nom -> id chargée à l'ouverture (même règle que `Store::item_id_by_name` : nom exact sensible à la casse, plus petit id), anneau des dernières exécutions, carnets, horloge de la dernière exécution, puis la même `current_price_at` (`reference_lot_at`, prix exact par lot divisé par `lot_of`, jamais le `reference()` arrondi). Le chemin SQL reste pour les commandes séparées (`rates-rebuild`, tests sans service). `rates_price::price_of(objet)` est la variante sans magasin (passe de lancement : `brain_plan::ready_ctx` n'ouvre plus de connexion par passe). Preuve : `rates_price_tests` (mémoire == SQL : dernières exécutions, carnets, lots, jamais échangé avec/sans carnet, noms inconnus, « coins », ordres dormants) et test `#[ignore]` sur copie de la vraie base (`LS_REAL_DB`). Seul écart connu : un ordre en échange en cours (`matched`) reste dans le carnet de l'engine mais pas dans la lecture SQL (`status = 'open'`) ; la mémoire est la vérité du moteur. Piège : ne jamais appeler le chemin mémoire en tenant `lock_store()` (verrou non réentrant) : `time_value::measure_in` et le kit d'outils le respectent.

- 2026-11-23 — Lot 5 de la refonte du cerveau, passes de marché : les neuf appels de `steps::market_passes` forment la liste nommée `COMMERCE_STEPS` (`brain_commerce.rs`), au même point de la passe, même ordre, mêmes libellés `cpu_profile` et mêmes lignes de journal, mêmes gardes (maker en cotation / non) ; aucun nouveau calendrier (neutre, la flotte n'est mesurée qu'après tous les lots). Règle de l'utilisateur écrite en code et en test : le commerce ne préempte jamais le jalon actif de l'ambition (invariant `brain_commerce_tests` sur les vies réelles croisées avec des instantanés générés : ni `life.goal`, ni ambition et jalons, ni statut/genre/méthode d'un nœud existant ne changent ; seuls ajouts permis : pas d'outils du kit permanent et d'équipement, et la comptabilité des ordres de marché).
- 2026-11-23 — Marque D3 et rééquilibrage A4 sortis de la boucle de passe : état réel (74 vies, marqueur `a4c`) = 0 vie à marquer, 71 lignes A4 sur 71 appliquées, 0 en attente ; plus de relecture du marqueur à chaque passe de chaque bot. `orchestrator migrate-lives [--check]` (démon arrêté) applique la marque D3 hors ligne et rapporte les lignes A4 en attente (A4 lit la flotte et les niveaux vivants : non applicable hors ligne). Équivalence prouvée sur le harnais du lot 4 : (migration puis boucle sans règles) == (ancienne boucle), première passe et suivante.
- 2026-11-23 — `market_audit::base_of` n'est plus une copie : il appelle `lifescape_planner::base_of` (même sémantique, prouvée par un test contre l'ancien corps sur tous les identifiants d'objets du dump, billets compris).
- 2026-11-23 — Compilation incrémentale pour les tests en release (profil `release-test`, hérité de `release` avec `incremental = true`, lancé par `cargo test --profile release-test`) : une petite modification ne recompile plus les 77 000 lignes de l'orchestrateur. Le binaire livré (`--release`) est inchangé.
- 2026-11-23 — Découpage de la crate `orchestrator`, phase A (dans la crate, sans changement de comportement) : les dépendances remontantes sont supprimées une à une pour que la phase B puisse déplacer des fichiers dans de nouvelles crates sans cycle. Couches (de bas en haut) : `core < world < fleet < market < stats < {session, brain} < web < daemon < bin`; un module ne dépend que de sa couche ou d'une couche plus basse. Contrôle : `layering_check.py` (63 références fautives au départ, 0 à l'arrivée).
- 2026-11-23 — Helpers remontés au plus bas, avec `pub use` pour que les appelants ne changent pas : `clock::now_secs` (ex `jobs`), `client::{send_command, WORKER_TIMEOUT}` (ex `cli`/`daemon`), `paths::{lives_dir, life_path, engine_dir, push_socket_path}` (ex `brain`/`session`/`push_hub`), `log_markers` (balises lues par `errors_model`, ex modules `brain_*`), `api_shapes::position_of`, `method_health::registry_path`, `errors_model::RETENTION_SECS`; `session_report` appelle `lifescape_planner::base_of`.
- 2026-11-23 — `res_stats::snapshot_json(plan)` reçoit les stats du service de plan en argument (le démon passe `plan_service::stats_json()`), le coeur ne connaît plus la couche `world`.
- 2026-11-23 — `rates_ingest.rs` (écriture en base d'un rapport de tâche, ex `jobs.rs`) passe dans la couche stats, tests compris; le modèle du rapport (`TaskReport`, `FlowLine`, `Units`, `Alert`) passe de `session_report` à `report_contract` (`session_report` les ré-exporte).
- 2026-11-23 — `guides_model.rs` (constructeurs purs des guides argent/entraînement et formes JSON de leurs lignes, ex `web_guides.rs`) : `guides_store` et le cerveau ne lisent plus la couche web; `web_guides` ne garde que `read_guide` et `guides_api`.
- 2026-11-23 — Trait `Fleet` (`fleet.rs` : table des jobs, drapeau d'arrêt, `proc_alive`, `send_worker`, `run_job`, `open_job`) implémenté par `Orchestrator`; cerveau, agents de marché et services de stats prennent `&Arc<dyn Fleet>`. Le registre de supervision et `live_of` passent dans `jobs.rs`, `merge_light` aussi. Trait d'extension `MarketHost: Fleet` (`market_host.rs`) à la place des blocs `impl Orchestrator` de `market_audit`/`market_convene`; `orch.start_market_convene()` devient `market_convene::start_convene_loop(orch.clone())`.
- 2026-11-23 — `logln!` n'appelle plus `errors_ingest` : il passe par `log_sink::emit`; `main` enregistre `errors_ingest::observe_log_line` (`register_log_sink`) avant tout thread et vérifie l'enregistrement (`assert_registered`), un test prouve que `logln!` alimente les raisons d'inactivité de `brain_idle`.
- 2026-11-23 — Inversion de politique du marché : trait `AccountFacts` (`market_facts.rs` : `is_maker`, `price_patience`, `public_anchors`), enregistré par le cerveau (`market_maker::register_account_facts`) en tête de `main`, avant toute requête de marché; sans enregistrement les réponses sont celles d'aujourd'hui pour un compte sans vie (pas teneur, patience 0,5, pas d'ancre). `account_margin` passe dans `market_reprice`. Écart au plan : les ancres publiques passent par le même trait (et non en paramètre de `buyer_open`), car `keep_bid_from` a trop d'appelants.
- 2026-11-23 — Classements de phase A8 : `rares_cmd`, `funding_cmd`, `funding_plan` côté démon; `market_maker*`, `market_seller`, `market_demand`, `market_discovery`, `bid_why`, `method_health`, `par_harness` côté cerveau; `migrate_life` déplacé dans `brain_ambition` (`migrate_cmd` le ré-exporte); les tests de `brain_trade` (`method_check::plan`) et de `market_reprice` (`bought_since`) rejoignent le module qu'ils testent; le test `brain_d17_tests` qui interdit d'anciens noms parcourt `orchestrator` et les crates `orch-*`.
- 2026-11-23 — Phase B, étapes B1 à B5 : les couches `core`, `world`, `fleet`, `market`, `stats` deviennent les crates `lifescape-orch-core`, `-world`, `-fleet`, `-market`, `-stats` (`rs/crates/orch-*`), sans changement de comportement. L'orchestrateur les ré-exporte (`pub use`), les chemins `crate::...` et `crate::logln!` ne changent pas; `pub(crate)` devient `pub` seulement pour les symboles qui franchissent une crate. Les anciens fichiers sont réduits à un commentaire `// moved to <crate>` (à supprimer par l'utilisateur).
- 2026-11-23 — Aides de test partagées entre crates par la fonctionnalité `test-support` (au lieu de `cfg(test)`, invisible d'une crate à l'autre) : `market_test_support`, `market_units::lots_on_for_this_test`, premier ordre continu et patience 0,5 du marché, `rates_service::snapshot_from_json`. Le nombre de tests reste 2 986 (aucun perdu).
- 2026-11-23 — `market_facts` en test ne retombe plus sur les faits du cerveau (la crate marché ne peut pas le nommer) : un double `market_facts::test_support` (mêmes ancres publiques : gamedata + planificateur, runes à 1 pièce, pas de coût de fabrication) est enregistré par le test qui cote un objet jamais échangé.
- 2026-11-23 — Rattrapage de la phase A (oublié par le contrôle de couches, qui ne compte que les chemins) : le bloc `impl MarketService` de `market_seller` (cerveau) ne peut plus vivre hors de la crate du type. La mémoire du vendeur sur le moteur (`public_view`, `remember_fill`, `own_sell_fill`, `own_buy_price(_lot)`, `seller_learning`, `unsold_horizons`, `overstocked`) passe dans `market_own` (crate marché); la politique reste au cerveau : trait `SellerPolicy::sale_decision` et fonction `market_seller::seller_quote`, branchée à l'opération `seller_quote` du service par `AccountFacts::seller_quote` (même enregistrement que les autres faits, en tête de `main`; sans enregistrement : réponse d'erreur explicite).
- 2026-11-23 — `web_rates.rs` (sous-module de `rates_service` par `#[path]`) est rangé côté stats; le test `web_serves_the_cached_snapshot_and_the_page` (hiscores, passe par `web::handle_get`) devient `hiscores_web_tests.rs`, resté dans l'orchestrateur jusqu'à B8; `market_impact_tests` rejoint `orch-stats` (il teste `rates_price`).
- 2026-11-23 — Phase B, étapes B6 à B10 : `session*`/`push_conn`/`heartbeat_flows` (`lifescape-orch-session`), le cerveau avec les agents de marché, `bid_why`, `method_health`, `par_harness` et `tests/fixtures/lives` (`-brain`), `web*` (`-web`), le démon avec `supervise`, `push_hub`, `errors_ingest`, `rares_cmd`, `funding_*` (`-daemon`, porte `Orchestrator` et `impl Fleet`) deviennent des crates; `orchestrator` garde `main`, `cli`, les commandes hors ligne et un `lib.rs` de ré-exports, avec le binaire unique `orchestrator`. Sans changement de comportement : mêmes journaux, mêmes libellés `cpu_profile`, même ordre de démarrage; seule visibilité élargie (`pub(crate)` vers `pub`) pour ce qui franchit une frontière. Contrôle de couches : 0.
- 2026-11-23 — `web` dépend de `session` (`heartbeat_flows::light_value`/`merge_light` dans `web_ws`), arête permise par les couches (web au-dessus de session). `migrate_cmd_tests` lit les fixtures de vies dans `../orch-brain/tests/fixtures/lives`.
- 2026-11-23 — Étape C (trait `Autopilot`) non faite : elle touche les appels du démon et du web vers le cerveau, plus d'une douzaine de sites, pas une étape petite et neutre; laissée en travail futur.

- 2026-11-23 — Les tests ne touchent plus jamais `run/` : `cfg!(test)` n'est vrai que pour la crate testée, donc depuis le découpage `orch-core` rendait les chemins réels aux tests des autres crates (base migrée en v13, dossier `failures` écrit). Remède : feature `test-isolation` (`orch-core`, `sdk`, `store`), activée dans les `[dev-dependencies]` de chaque crate; `run_dir()`/`store_db()` pointent alors un répertoire temporaire par processus (sauf `LIFESCAPE_ROOT` explicite vers une copie), et toute ouverture ou écriture dans le vrai `<dépôt>/run/` panique (`Store::open`, `write_json`, file de staging, dossiers d'échec). Le binaire release n'a pas la feature (résolveur 2).
- 2026-11-23 : `LaunchInputs` — `gather` renseigne maintenant `now`, `tick_ms`, `levels`, `market_up`, `filler_ticks` (oubliés au lot 3 : historique daté 0, attentes d’achat expirées d’emblée) ; l’horloge est relue avant chaque décision et dans `gather_market` ; test garde `brain_launch_inputs_tests`.

- 2026-11-23 — L'attente d'un achat marché (6000 ticks) est suspendue pendant l'arrêt du démon : 38 achats avaient expiré d'un coup après 7 h d'arrêt (échec x3, nœud abandonné, but tiré à nouveau). `run/downtime.json` (dernier vivant, début, 64 derniers intervalles) ; attente = mur moins arrêt chevauchant ; sans fichier, repli sur le plus récent `ended` des vies (pas la base : ses lignes survivent aux vies restaurées). Même pause pour la mise de côté d'un jalon en attente et l'offre rendue après blocage ; cooldowns/bans/relances ne font que libérer, inchangés. Rejeté : allonger l'échéance, ignorer les attentes plus vieilles que X heures.
- 2026-11-23 — Les bots se connectent au conteneur lostcity en direct (`LIFESCAPE_SERVER_HOST=172.19.0.2` au démarrage du daemon) au lieu de `127.0.0.1:43594` : le relais `docker-proxy` recopiait chaque paquet en espace utilisateur (8 à 17 % d'un cœur). Rejeté : `userland-proxy: false` (redémarre tous les conteneurs de la machine), `network_mode: host` (plus d'isolation).
- 2026-11-24 — Retour au relais `docker-proxy` (`127.0.0.1:43594`) : en direct sur le conteneur, les désynchros de protocole passent de 0/h à ~83/h (code d'opération inconnu, trame tronquée) et font monter échecs et abandons. Le chemin direct reviendra quand la lecture des trames du client sera corrigée.
- 2026-11-24 — Désynchros en connexion directe : la lecture des trames du client n'est PAS en cause. Le banc `decoding_is_independent_of_segmentation` (`connection_frame_tests.rs`) rejoue un flux synthétique (zones, `LOC_ADD_CHANGE`, `IF_SETCOLOUR`, `MESSAGE_PRIVATE`, corps vides, longueurs 255/256, `PLAYER_INFO` 1 200 octets) coupé en lectures de 1 octet, de 2 à 1460 octets, aléatoires et en un seul bloc : trames identiques partout; la table des tailles du client égale celle du moteur (`ServerGameProt.ts`, `ServerGameZoneProt.ts`) et celle de Client-TS, 0 écart. Cause probable côté serveur : `NetworkPlayer.writeInner` encode chaque paquet dans le tampon unique `client.out` (`buf.pos = 0`) puis `TcpClientSocket.send` fait `socket.write(subarray)` sans copie; Node garde la référence de la part non écrite quand le tampon d'envoi du noyau est plein, et le paquet suivant l'écrase (reproduit en local avec un script Node nu : 135 paquets sur 200 corrompus face à un lecteur lent). Le relais `docker-proxy` vide la socket du serveur tout de suite, ce qui masque le défaut. Remède côté moteur (lecture seule ici) : `this.socket.write(Buffer.from(src))` (copie) dans `TcpClientSocket.send`. Le chemin direct ne doit revenir qu'après ce correctif.
- 2026-11-24 — Lot 0.1 : la référence de mesure et le relevé CPU par groupe de fils vivent dans le dépôt (`tools/baseline.py`, `tools/cpu_sample.py`, lecture seule : base en `?mode=ro`, `/proc`), documentés dans `docs/orchestrator.md`.
- 2026-11-24 — Lot 0.2 : profil complet du démon, une ligne `cpu-profile threads` par minute (tous les groupes de fils, `exited` = fils morts, plus rien de non attribué), lignes `tally` (appels `locked_items`, copies de `live`, ticks du cerveau), `supervise` (durée d'un tour et d'un `supervise_once`) et `fold` (délai rapport → prise en compte) ; phase `resize_session_inputs` ajoutée au profil du cerveau. Les compteurs ont leur propre ligne : à zéro CPU ils tomberaient de la ligne `brain` (12 genres par CPU). Aucune décision modifiée.
- 2026-11-24 — Lot 1.1 : `brain_trade::publish` lit les avoirs une fois (`Holdings::of`) comme `brain_money` ; offres identiques sur 720 scénarios des vies réelles (`brain_trade_holdings_tests`). Seule différence : l'état vivant et les verrous sont lus au début de la publication, plus à chaque objet (même lecture que `brain_money`, déjà acceptée).
- 2026-11-24 — Lot 1.2 : la liste des bots du tableau de bord vient de la commande `job_list` (`Job::list_row`, champs utiles seulement, sans `describe()` ni copie de l'état vivant), partagée 500 ms entre les onglets ; rafraîchissement inchangé à 1 s (décision 2). Trame identique octet pour octet à l'ancienne sur 8 bots (test). La trame d'un onglet est jusqu'à 0,5 s plus ancienne quand plusieurs onglets sont ouverts.
- 2026-11-24 — Lot 1.3 : octets des battements comptés sur la ligne reçue (plus de re-sérialisation), `holdings-sampler` ne décrit les bots que lorsqu'un point est dû, `clear_event_if_gone` lit l'instantané sans le copier ; compteurs `res-stats` identiques (tests sur trames d'ouvrier).
- 2026-11-24 — Lot 1.4 : le démon n'écrit plus `run/lifescape-staging.jsonl` (module `store_queue` supprimé ; aucun lecteur : recherche des noms du fichier, de la variable `LIFESCAPE_STAGING_DIR` et du module dans tout le dépôt, références Repowise complètes). Le fichier (661 Mo) reste à supprimer à la main au déploiement (notes de `docs/orchestrator.md`). Les rapports restent en base.
- 2026-11-24 — Lot 1.5 : l'état vivant d'un job est un `Arc<Value>` ; les lecteurs prennent le pointeur (`live_shared`, `live_or_null`) au lieu de copier 35 à 85 Ko, le battement complet déplace son arbre dans le job, le léger fusionne en copie sur écriture. Mêmes valeurs lues ; la ligne `cpu-profile tally` compte les lectures partagées et les copies profondes restantes.
- 2026-11-24 — Rétention (décision 3) : tâche horaire du démon et commande `orchestrator retention [--check]` ; `run/failures/*.json` > 7 jours, ordres annulés > 14 jours avec `order_amends` (lignée entière finie, lots de 2 000) ; ouverts, appariés, réglés, échanges, exécutions gardés. Plus longue fenêtre de lecture des annulés : 7 jours (page économie), 24 h pour l'apprentissage vendeur `horizon` ; 14 jours les dépasse. Non neutre par construction : la page économie « tout l'historique » compte moins d'annulés.
- 2026-11-24 — Règles de banc (analyse 5.3) : `LaunchInputs` sans `Default` (constructeur nommé de test `blank_for_tests`), `gather` et `ready_ctx` écrits champ par champ (plus de `..Default` ni de base `ReadyCtx::blind` en production) ; bancs de lancement et d'entretien refaits depuis un monde brut (`Job` à état vivant JSON, `MarketService` de test branché par `market_daemon::test_service`, foule de flotte) qui appellent `gather`, `gather_market`, `ready_ctx`, `build_ctx`, `LiveUpkeepFx::{clock,level_of,coins,orders,facts,stamp}` ; garde-fou à 25 champs sur 25. Preuve : 3 000 scénarios de lancement et 11 700 d'entretien/graphe identiques sur les neuf vies committées ; 38 250 de lancement et 144 300 d'entretien/graphe identiques sur 74 vies réelles (copie temporaire de `run/lives`). Perte assumée : le cas « annonce sans verrou » du banc de lancement (le magasin ne le produit pas).
- 2026-11-24 — Lot 3.1 (vue de passe) : `Store::account_orders` et `open_deals_for_account` servis par une copie numérotée par `change_stamp` (lignes changées + `data_version`), au lieu de « lire au début, relire aux points `// lot 3:` » : même valeurs à chaque lecture, requêtes seulement après un changement. Écart au plan assumé (relecture sur changement réel, pas aux points fixes) ; preuve : 400 étapes aléatoires copie == base, bancs de production, compteurs `account_view_stats` ; bancs de production sur 74 vies réelles (copie temporaire) : 38 250 scénarios de lancement et 144 300 d'entretien/graphe identiques, copie == base à chaque lecture.
- 2026-11-24 — Lot 3.2 (vue du marché partagée) : `brain_market_view` publie les carnets en `Arc` numérotés (nombre de carnets + somme de `Book::version`) et copie les exécutions d'un jour par `Store::executions_stamp` ; l'exclusion des offres du bot reste par bot (`view_for`), le volume est sommé à l'horloge de l'appel (fenêtre exacte). Seule différence : l'ordre des prix égaux suit l'identifiant d'objet au lieu d'une table de hachage. Preuve : vue == ancien calcul sur 400 étapes aléatoires, volume == `volume_between` à 6 horloges, choix de lot identique (18 choix des vies committées ; 444 choix sur 74 vies réelles, dont 348 avec un lot).
- 2026-11-24 — Lot 3.3 (tirage retenté sur changement) : `brain_redraw_gate` empreint les entrées du tirage (vie, interdictions et refroidissements par état, bot, marché, guides/taux, flotte) et saute une relance dont l'empreinte égale celle de la dernière tentative sans résultat (moins de 120 s). Livré en mode `shadow` par défaut (`LIFESCAPE_REDRAW_GATE=shadow|on|off`) : l'ancien code décide, la porte compte ce qu'elle aurait sauté et journalise toute DIVERGENCE (saut permis mais but tiré ou vie modifiée) ; on passe à `on` après une heure en vrai à zéro divergence. Écart de forme à signaler : la borne d'âge de 120 s est ajoutée à l'empreinte pour les entrées non nommées. Preuve hors ligne par `brain_succession::redraw` sur mondes bruts qui changent entre deux passes (8 passes par scénario, 40 scénarios par vie) : vies committées 2 391 relances, 489 sauts permis, 0 divergence ; 74 vies réelles : 19 484 relances, 4 196 sauts permis, 0 divergence.
- 2026-11-24 — Lot 3.4 (mémos purs) : choix des lignes du guide d'argent mémorisé par (jeu de guides, niveaux) (`bot_rows`, `guide_coins` ne lit les lignes que pour un nœud d'argent), sortie rapide de `resize_session_inputs` (`has_open_climb_inputs`), registre de vérifications de `quarantined()` relu seulement quand le fichier change. Preuve : mémo == sans mémo (1 200 lectures de lignes, 576 graphes pour la sortie rapide dont 40 redimensionnés, 5 états du fichier).
- 2026-11-24 — Lot 3.5 (BrainDeps), 1/3 : `brain_deps::BrainDeps` (marché, taux, guides, foule, horloge, lus une fois à l'ouverture de la passe, `LaunchPass.deps`) ; `gather`, `gather_market`, `refresh_clock`, `locked_items_in`, `LiveFx` lisent par ces poignées (plus de `market_service::shared()`, `site_crowd::others/seats`, `live_tick_ms` dans `brain_launch_inputs`) ; les bancs donnent des doubles (foule `TestCrowd`, horloge fixe, marché de test) et n'écrivent plus la table de foule globale.
- 2026-11-24 — Lot 3.5 (BrainDeps), 2/3 : le contexte de résolution lit les taux, le marché et les guides par les poignées de la passe (`ready_ctx_in`, `fill_ctx_in`, `guide_coins`) et l'entretien de la vie ses ordres, ses annulations et ses faits de route (`LiveUpkeepFx.deps`) ; les enveloppes `ready_ctx` et `fill_ctx` (poignées du démon) servent le remplisseur et les mesures de l'orchestrateur ; le banc d'entretien donne ses poignées de test à `LiveUpkeepFx`.
- 2026-11-24 — Lot 3.5 (BrainDeps), 3/3 : les publieurs de contexte (`brain_trade::publish`, `brain_money::publish_in`/`publish_keeping`, `brain_train::fill_ctx`) et le remplisseur (`window_ctx_in`, `publish_window_in`, `launch_filler`) lisent guides, marché et foule par `BrainDeps`. Bilan : `market_service::shared()` 49 -> 44, `guides_store::current()` 8 -> 6, foule 5 -> 5, horloge 13 -> 12, statiques 126 -> 136 (état du démon, pas des poignées ; +10 de ce plan) ; le reste est dans des passes sans poignées (tirage de but, matériel, alchimie, agents de marché) listées dans `docs/orchestrator.md`.
- 2026-11-24 — Lot 4.1 (un fil lecteur bloqué par connexion de battement) : `push_hub` remplace le balayage de 20 ms (`push-read` unique, lectures non bloquantes) par un fil `push-read` par ouvrier, bloqué dans `read` (pile de 512 Kio, std seul, aucun `tokio`), qui ne se réveille que sur des octets et finit à l EOF ; une reconnexion du même compte remplace l ancien flux (arrêté) sans que l ancien lecteur retire son successeur. L objection de E8 (un fil de sondage par compte à 500 ms) ne s applique pas : ces fils ne sondent pas, ils dorment dans le noyau. Neutre : mêmes trames, même ordre par compte (un seul lecteur par compte) ; l appel `dispatch` est désormais concurrent entre comptes (état partagé déjà derrière des verrous). À surveiller : le groupe `push-read` de `cpu-profile threads` (74 fils, CPU attendu inférieur à l ancien fil unique qui se réveillait 50 fois par seconde).
- 2026-11-24 — Lot 4.2 (phase et statut lus dans les trames) : constat de départ corrigé, les trames de battement ne portaient pas la phase (la trame légère portait `status`, la trame pleine ni l un ni l autre) ; l ouvrier ajoute maintenant `phase`, `status` et `sent` à l enveloppe de la trame pleine (hors de l arbre `snapshot`, non copié) et `phase` à la trame légère. Le démon les lit (`Job::note_frame`, `JobInner.frame`/`phase_at`) : vue de trame gardée, phase et statut appliqués si le job est supervisé et si la trame est plus récente que la dernière réponse `status` / commande / mort (`phase_at`). L appel `status` reste et s applique comme avant, mais sa réponse est d abord comparée en silence aux trames (`frame_check::observe`) : compteurs par fenêtre de 60 s, ligne `supervise frames (60s): compared= same= diverged= (young= old= phase= status=) raced= stale= no_frame=` dans `run/orchestrator.log`, et trace des 20 premières divergences (`supervise <compte>: frame/status divergence`). `young` = trame de moins de 1,5 s (transition plausible), `old` = vrai écart ; `raced` = une trame est arrivée pendant l appel. Non strictement neutre : la phase est connue jusqu à ~8 s plus tôt (frame au lieu du balayage). Octets par trame +~40 (compteur `res-stats`).
- 2026-11-24 — Lot 4.3 (le rapport réveille le cerveau) : NON NEUTRE, les décisions arrivent plus tôt. Un rapport de tâche reçu sur le canal des battements (fil `push-read` du compte, `Orchestrator::ingest_push_and_wake`) prend l indicateur `report_pending` aussitôt (`Job::take_report`, indicateur et rapport sous le même verrou du job) et le remet à la boîte du fragment de cerveau du compte (`brain::on_report_push`), au lieu d attendre le prochain balayage du superviseur (8 à 11 s en vrai). La boîte devient typée (`Mail::{Tick, Report, Wake}`), un fragment traite les messages d un compte dans l ordre. Le drainage du superviseur reste en secours ; le premier qui prend l indicateur gagne, l autre ne trouve rien (preuve : test de concurrence, 600 rapports, 3 lecteurs de chaque style, chacun traité exactement une fois). Le rapport arrivant avant la phase `idle` de la trame suivante, le réveil de phase (lot 4.4) rattrape le lancement. À surveiller en vrai : `cpu-profile fold` (délai rapport -> prise en compte, 8,5 s en moyenne avant, visé sous 1 s) et la part du compteur `wake_report` dans `cpu-profile supervise`, `idle_bot` (pas d augmentation attendue), rapports/h, XP/h.
- 2026-11-24 — Lot 4.4 (tick de sécurité cadencé par le cerveau) : NON NEUTRE (réveils sur événements). Le tick simple ne passe plus par le balayage du superviseur (`on_supervise` ne porte plus que le rapport drainé en secours, plus `brain_idle::watch`) : un fil `brain-clock` (1 par démon) bloque sur `wake_hub` (module de la couche flotte : `post(compte, Idle|Fill)`, ensemble dédoublonné, condvar) et met aussitôt un message `Wake` dans la boîte du compte ; une fois par seconde il met un `Tick` dans la boîte de chaque compte supervisé dont la dernière passe (tick, rapport ou réveil) a 10 s (`SAFETY_TICK_SECS`, cadence observée en vrai : un balayage de 8 à 11 s portait un tick). Événements : phase passée à `idle` lue dans une trame (`FrameEffect::became_idle`) et ordre apparié (`market_convene::record_fill`, acheteur et vendeur) ; un seul passage en attente par compte (même dédoublonnage que le tick). Une passe d événement remet à zéro le délai de sécurité. Preuve CPU hors ligne (`brain::tests::the_brains_own_pacing_does_not_add_passes`) : 74 comptes sur 1 h, 5 rapports et 5 appariements par compte-heure, passes du cerveau nouvelle cadence ≤ ancienne (≈ 370 contre ≈ 405 par compte-heure). Aucune hausse d `idle_bot` attendue. À surveiller : `cpu-profile supervise` (compteurs `wake_report`, `wake_idle`, `wake_event`), `cpu-profile threads` groupe `brain-clock` (négligeable) et `brain-tick`, ticks de travail, `idle_bot`.
- 2026-11-24 — Lot 4.5 (`status` seulement sur silence) : `status_poll::plan` (fonction pure) : appel `status` si le bot est silencieux (aucune trame depuis 5 s, N choisi sur la cadence des battements : au moins 1 par seconde, `HEARTBEAT_WALL_SECS`, contre 45 s pour le chien de garde), si une trame montre une transition (un appel au plus par 2 s) ou toutes les 60 s ; un processus suivi mort est traité sans appel. Le tour du superviseur ne bloque plus en régime normal. `worker-connect` : `bounded_call` réutilise ses fils auxiliaires (jusqu à 8 en attente, un fil par appel n existe plus) ; un connect coincé ne retarde aucun autre compte. Chien de garde (`daemon_watch::watchdog_verdict`) extrait en fonction pure, testé : ouvrier gelé (relance après 45 s, parqué après 3 relances en 5 min), en reconnexion (ignoré), tué (`Plan::Death`). Lignes ajoutées : `supervise status (60s): calls= silent= transition= backstop= skipped=`. Docs : `docs/orchestrator.md`, section phase 4 (canal des battements, réveils, ce qu on regarde pendant l heure en vrai).
- 2026-11-24 — Lot 3.5 achevé (BrainDeps, suite) : les passes qui lisaient encore les singletons prennent `deps: &BrainDeps` (tirage de but, entretien d'ambition, porte de tirage et son empreinte, matériel, effets de marché, alchimie, agents de marché, verrous de `Holdings::of`, `rates_price::price_of_in`) ; les points d'entrée lisent les singletons une fois (`handle_report`, passe de lancement, rappels du moteur de marché, commandes du démon). `market_daemon::test_service` (surcharge de fil du marché) est supprimée : les bancs passent par `RawWorld::deps`. Bilan (brain, hors tests) : `market_service::shared()` 44 -> 2, `guides_store::current()` 6 -> 1, `live_snapshot()` 5 -> 1, `site_crowd::others/seats` 5 -> 2 (`FleetCrowd`), `live_tick_ms()` 12 -> 5 (`WallClock` et quatre feuilles pures). Neutre : mêmes valeurs lues, mais marché, taux et guides sont pris à l'ouverture de la passe/du rapport au lieu de chaque appel (précédent déjà accepté aux lots 3.5 1 à 3). `BrainDeps`, `Clock`, `Crowd` deviennent publics.
- 2026-11-24 — Lot 5.1 (phase et statut en énumérations) : `job_state::{Phase, Status}` dans `JobInner`, `FrameView`, `LastPoll` ; le texte reste sur le fil (`parse` infaillible, mot inconnu gardé en `Other` et réécrit tel quel, `as_str` pour la sortie, `describe`/`list_row` inchangés). Preuve : aller-retour texte -> énumération -> texte sur les 10 statuts et 3 phases du code, et sur tous les mots vus en base (`error_events` : `stop`, `kind`, lecture seule `mode=ro`) et dans `run/orchestrator.log` (`restored <compte> (<statut>)`, `task_report stop=`) : `idle`, `running`, `failed`, `blocked`, `stopped` sont des variantes, le reste passe en `Other` sans perte (`job_state_tests.rs`). Le journal du démon actuel ne porte pas la phase (il précède le lot 4.2). Neutre : mêmes comparaisons, mêmes textes.
- 2026-11-24 — Lot 5.2 (trames de battement typées) : `frame_codec` (orch-fleet) : un type par trame, `decode` à la porte du démon et `encode` côté ouvrier, mêmes réponses d'erreur et même ordre de contrôle (compte, session, type). Preuve : aller-retour décodage -> encodage égal à la ligne d'origine sur 7 lignes enregistrées (`snapshot` avec et sans enveloppe du lot 4.2, `snapshot_light` avec et sans phase, `task_report`, `event` et `script_error`), égalité de `LightFrame::merge_into` et de `merge_light` sur les mêmes lignes, et test côté ouvrier : chaque encodeur d'`orch-session` relu par le décodeur redonne sa trame. Deux normalisations sur des trames qu'aucun ouvrier n'envoie : une `position` qui n'est pas trois entiers est ignorée dans une trame légère ; un événement sans `script`, `args`, `message` ou `at` en gagne la valeur vide. Neutre : mêmes valeurs en mémoire, mêmes lignes de journal, mêmes octets comptés (la ligne reçue).
- 2026-11-24 — Lot 5.3 (commandes ouvrier et erreurs d'appel typées, table de commandes) : `CallError` / `Refusal` remplacent les préfixes de texte (`busy:`, `refused`, `no socket`) ; `Refusal::parse(..).never_ran()` remplace `refusal_never_ran` (le test P2-5 `a_refused_launch_...` et l'ancien test de la fonction passent inchangés) ; `WorkerCommand` écrit les requêtes du démon vers l'ouvrier ; `dispatch` est une table `OperatorCommand`. Preuve : tests du lancement refusé (P2-5) et suites existantes du démon, du cerveau et du marché inchangées ; `worker_command_tests` (12 requêtes enregistrées, mêmes clés et mêmes octets que celles que le démon écrivait) ; `worker_call_tests` (lecture des refus, texte inchangé) ; `daemon_commands_tests` (les 28 mots, le cas `fund_makers` et `logs` par défaut, les chaînes d'un `call`, réponses sans ouvrier identiques : commande inconnue, `open`, `scripts`, `status`, `accounts`, absence de session). Neutre : mêmes textes d'erreur, mêmes réponses. Non fait ici : la boucle de commandes de l'ouvrier garde ses clés (elle change avec le canal durable, lot 5.9).
- 2026-11-24 — Lot 5.10 (configuration typée) : `Config` (orch-core) lue une fois dans `main`, imprimée au démarrage (réglages d'environnement avec leur origine, puis les constantes de délais et de cadences lues sur les constantes) et passée à la porte du tableau de bord, à la porte de tirage, au fichier des taux et à `Orchestrator` (qui donne l'adresse du serveur de jeu aux ouvriers). Mêmes variables, mêmes défauts, même repli sur le défaut. Preuve : `config_tests` (défauts = `127.0.0.1`, `43594`, `8765`, `shadow`, valeurs fixées, valeurs illisibles, mots de la porte) et `startup_config` (le bloc imprimé par défaut = 11 lignes aux valeurs d'aujourd'hui : 40 s, 150 s, 10 s, 5/60/2/5 s, 45/300/3). Neutre sauf deux détails : `LIFESCAPE_REDRAW_GATE` et `LIFESCAPE_RATES_PATH` ne sont plus relus à chaud par un processus qui n'est pas le démon (les outils d'une seule commande n'en ont pas besoin) ; le démon donne toujours à ses ouvriers l'adresse du serveur, même quand la variable est absente de son environnement (c'est la valeur par défaut qu'ils auraient prise).
- 2026-11-24 — Test instable corrigé (`trades_are_identical_on_the_real_lives_through_the_production_readers`, demande de lingots de bronze 130 contre 150) : cause = le tableau public des réservations (`market_claims::board`, un global de processus agrégé par objet) que d'autres tests de la crate remplissent avec de vrais noms d'objets pendant que celui-ci lit deux fois (référence puis production). Correctif : en build de test (`cfg(test)` ou feature `test-support`, déjà activée par les `dev-dependencies` des crates aval) le tableau est PAR FIL (un test = un fil), production inchangée (un seul tableau). Preuve : suite `orch-brain` 10 fois de suite avec `RUST_TEST_THREADS=6`, 351/351 à chaque fois. Autres globaux agrégés entre comptes lus par des tests (non isolés, à surveiller) : `site_crowd` (sites/places, `others`/`seats`), `guides_store::SLOT`, `rates_service` (instantané), `brain_market_view` (caches des carnets), `market_demand` et `brain_value`/`brain_money` (mémos). Les autres tables globales sont indexées par compte et les tests utilisent des noms de compte uniques.
- 2026-11-24 — Lot 5.4 étape C : trait `Autopilot` (orch-fleet) implémenté par le cerveau et enregistré dans `main` avant tout fil ; `orch-daemon` et `orch-web` ne dépendent plus d'`orch-brain` (5 commits, une méthode chacun, plus les crochets du collecteur d'erreurs). `funding_cmd`, `funding_plan`, `rares_cmd`, `web_brain*`, `web_job_lives` déménagent dans `orch-brain`. Preuve : 0 violation de couches (`layering_check.py` mis à jour, contrôle des `Cargo.toml` ajouté), mêmes tests, recompilation après une ligne de `brain_*.rs` de 7,8 s à 4,5 s. Rejeté : laisser les deux crates dépendre du cerveau (chaque ligne du cerveau recompilait web et démon).
- 2026-11-24 — Lot 5.5 étape D : `orch-stats` coupée en `orch-stats-model` (rapports, causes de flux, analyse, estimateur, erreurs : pur) et services ; `orch-session` ne dépend plus que du modèle. Chemins ré-exportés inchangés. Preuve : compilation, 0 violation de couches, tests inchangés (modèle 55 + stats 90 + session 55). Rejeté : déplacer `rates_service` (cyclique avec l'estimateur, global de processus) dans le modèle.
- 2026-11-24 — Lot 5.8 : écrivain unique de la base (`orch-core::store_writer`), `synchronous=FULL` inchangé. Une connexion qui écrit sous verrou, un fil qui valide les groupes (une synchronisation par groupe), des lecteurs sur leurs connexions (le `Mutex<Store>` du marché ne couvre plus les 66 lectures converties). Écriture acquittée seulement après le `COMMIT` ; un `COMMIT` en échec est annoncé aux écrivains du groupe et journalisé. Les écritures imbriquées passent par des points de sauvegarde. Preuve : mêmes lignes en base (`table_digest`) en direct, par l'écrivain et en lot. Écart déclaré : la validation seule est portée par le fil (les instructions s'exécutent chez l'appelant). Rejeté : file de fermetures vers un fil (emprunts du moteur, pas de `unsafe`).
- 2026-11-24 — Lot 5.9 : canal ouvrier durable. Le flux des battements porte aussi les commandes du démon (`cmd`/`reply` par `id`, annoncé par `durable` dans le `hello`) ; l'ouvrier les sert depuis sa boucle de service (repos coupé par une condvar), pas depuis le fil lecteur, pour qu'une boucle bloquée reste détectable par les délais d'appel ; chemin par appel conservé en repli, jamais rejoué après l'envoi. Ouvriers à redéployer. Rejeté : servir les commandes depuis le fil lecteur (un ouvrier à pompe bloquée répondrait encore, le chien de garde ne le verrait plus).
- 2026-11-24 — Correction du lot 5.8 : le collecteur d'erreurs tenait le verrou de l'écrivain unique pendant le balayage des dossiers d'échec (fichiers, analyse), bloquant les écritures du marché. Balayage, lecture et analyse sans verrou ; l'écrivain pris seulement pour les insertions (`StoreAccess`, `prepare`/`apply`). Audit des autres utilisateurs : `ingest_report_persisted` analysait sous verrou (maintenant avant, une fois), `op_history` lisait et construisait le JSON sous verrou (maintenant lecture sur le pool, écrivain pour `continuous_candles` seulement) ; rétention, avoirs, `settle_print`, placement d'ordres et refus-relance : base seule, rien à déplacer. Test de preuve par tube nommé, condensat de relecture identique.
- 2026-11-24 — Lot 6.1 : `publish_tick` ne copie plus la trace de déplacement à chaque battement de pompe ; copie unique à l'instantané complet (contenu identique). 1 700 à 180 ns par battement avec 3 000 positions.
- 2026-11-24 — Lot 6.2 : cache de banque et entrées des registres reconstruits seulement quand les inventaires changent (`World::inv_rev`, numéro unique par changement). Résultats identiques à la reconstruction complète (tests d'équivalence). Banque fermée : 18 381 à 202 ns par battement ; `observe_ledgers` inchangé : 4 139 à 1 007 ns par trame.
- 2026-11-24 — Lot 6.3 : lectures de la prise par blocs et `available()` sans basculement du mode à chaque contrôle (mode non bloquant gardé, remis bloquant pour attendre ou écrire). Mêmes trames pour tout découpage. `available()` calme : 2 100 à 400 ns ; rafale de 48 trames : 80 à 55 µs.
- 2026-11-24 — Navigation N0 : `nav_meter.rs` compte, par type de requête, le nombre, le CPU de fil et les cases visitées (segment ` | ops …` de la ligne `cpu-profile nav`, ajouté en fin de ligne), et les recherches finies sans atteindre toutes les cibles. Mesure du rejeu : 97 % du CPU de navigation est celui des plans calculés, les `walk_costs` pèsent 1 %.
- 2026-11-24 — Navigation N1 à N3, octet pour octet : un lecteur du monde (`reader.rs`) et une vue des portes (`search.rs`) pour le planificateur, les coûts, le saut court et les poches ; grille dense immuable par carré et niveau derrière ce lecteur (`grid.rs`, `OnceLock`, sans `unsafe`, ancienne lecture gardée comme oracle : 0 écart sur 7,9 M de cases) ; `dist`/`prev` denses (`dense.rs`). Empreinte du rejeu de 8 740 requêtes réelles identique avant et après chaque lot ; CPU du rejeu −58 % (36,5 à 37,2 s → 15,5 s).
- 2026-11-24 — Un carré dense est construit APRÈS la peinture de ses 8 voisins : une loc d'un carré voisin peint des cases de celui-ci, et l'ancienne lecture répondait une valeur incomplète tant que le voisin n'était pas peint (386 cases sur 33 carrés échantillonnés, jusqu'à 2 cases du bord). La grille sert toujours la valeur finale ; seul écart assumé au contrat « mêmes réponses » (rejeu et goldens identiques). Rejeté : rejouer l'ordre de peinture de l'ancien lecteur (grille invalidée à chaque peinture d'un voisin, lecture vérifiée à chaque case).
- 2026-11-24 — Navigation N4 : cache de routes, verdicts de poches et carrés peints écrits à l'arrêt propre (`run/nav-state.json`) et relus si le format (`nav_state::FORMAT`) et la version des données sont les mêmes, ignorés sinon ; fichier temporaire puis renommage ; négatifs non gardés. À monter avec tout changement de planificateur qui garde les données. Rejeu : −14 % de plans calculés, −20 % de CPU `plan-pool` sur la partie mesurée.
- 2026-11-24 — Navigation N5 (composantes connexes) NON faite : après N2 et N3, les recherches finies sans atteindre la cible pèsent 6,3 % des cases visitées (0,1 % pour `walk_costs`), sous le seuil de 20 % du plan.
- 2026-11-24 — Navigation N6 : `Service` découpé en `Counters`, `Caches`, `Admission` et lectures groupées (`service_reads`), chacun testable sans socket. Cache `walk_costs` supprimé (1 % de succès en direct, clé à case de départ exacte ; 22 % sur le rejeu mais ~45 ms économisés sur 16 s, autant que la clé coûte) ; compteur `walk_costs_hits` gardé à 0 dans `stats`.
- 2026-11-24 — `reach_wall` : test de caractérisation de 200 lignes tirées de `ReachStrategy.reached` du moteur, fonction non restructurée.
- 2026-11-24 — Lot 5.6 : opérations de navigation typées (`nav::service_ops` : `NavOp`, `PlanRequest`, réponses typées, un seul codage des trames, JSON seulement à la socket ; trames inchangées) et de marché typées (`scripts::market_ops::MarketOp`, 20 opérations : `MarketService::handle` répartit sur l'énumération, le client ouvrier `market_call` et les appelants du cerveau/marché posent `MarketOp::X.field()`/`frame()` au lieu de chaînes). `market_eta` appelle le service de navigation du processus (`Service::plan_in_process`) au lieu de la socket de son propre processus. Empreinte du rejeu inchangée (`plans=41ede8cd5e5bafe3 walk_costs=f98ca99051466f72`). Écart assumé : les réponses du marché et les requêtes en mémoire des appelants du marché gardent la forme JSON (`Value`), seul le nom d'opération est typé ; une requête de plan sans compte mais valide reste servie par le saut court, comme avant.
- 2026-11-24 — Lot 5.7 (1/3), `dijkstra` : découpée en `StopRule`, `walk_step`/`walk_onto_door`, `door_step`, `rides`, `customs` (module `nav::dijkstra`), même ordre de lecture et de `relax` ; empreinte du rejeu inchangée (`plans=41ede8cd5e5bafe3 walk_costs=f98ca99051466f72`), goldens verts. Écart au plan assumé : une seule règle d'arrêt (celle du plan) est isolée ; `costs`, `fast_hop` et `pocket` gardent leurs boucles.
- 2026-11-24 — Lot 5.7 (2/3), `handle_get` : table de routes (`orch-web::web_routes` : pages, routes d'API et préfixes `<zone>[/<nom>]`, un matcheur et un gestionnaire par ligne ; les sous-routeurs `errors` et vues de taux restent des crochets) ; mêmes réponses (statut, type, cache, corps) sur 46 chemins épinglés par `web_routes_tests` depuis l'ancienne chaîne, aucune paire de lignes ne réclame le même chemin.
- 2026-11-24 — Lot 5.7 (3/3), `handle_report` : découpée en `intake` (filler, nœud inconnu ou retiré, nœud déjà déplacé), `Run::goal_state` (but atteint par type de nœud), `Run::record_method` et un gestionnaire par verdict (`on_done`, `on_blocked` avec ses trois sorties épuisé/disputé/verrous propres, `on_contract`, `on_travel`, `on_failure`) puis `finish` ; mêmes lignes de journal, mêmes écritures. Preuve : banc différentiel jetable (ancien contre nouveau repli sur les 9 vies committées × 40 tirages de rapports : arrêts, erreurs typées, manques `locked:`/`level:`/`depleted:`/`contended:`) : 360 vies enregistrées identiques à la seconde d'horodatage près, tous types de nœuds sauf `ReachCombat` ; non conservé (l'ancien code vit dans l'historique git).
- 2026-11-24 — Icônes d'objets et de compétences dans le tableau de bord : source = le rendu du client lui-même (`ObjType.getSprite` de Client-TS lancé hors navigateur sous bun sur le cache rev 274, sprites `staticons` du `media`), pas d'images dessinées ni de dump tiers ; une planche par sorte (`items.png` 32×32, `skills.png` 25×25) + `index.json`, découpées côté client en `background-position`, générées par `gamedata/tools/icons.mts` et non committées (~1 Mo, reproductibles, comme la carte statique) ; nouvelles routes `/icons.js` et `/icons/*` (redéploiement du démon requis), pages tolérantes à leur absence.
- 2026-11-24 — Courbe d'Item holdings : les trous laissés par un arrêt du démon sont comblés par un segment droit entre les relevés qui les bordent (y compris un trou qui coupe le bord gauche, interpolé depuis le dernier relevé d'avant la fenêtre) ; option `bridgeGaps` de `chart.js` réservée à cette page, les autres courbes gardent leurs trous.
- 2026-11-24 — Spectate : Inventory et Skills deviennent les onglets sac, équipement et stats du client rev 274 (mise en page, sprites, polices et calques de survol lus dans le cache par le générateur d'icônes, rien de dessiné à la main), tracés sur canvas à taille fixe. Le battement porte l'emplacement de chaque objet (`slot`) et les points de quête ; sans eux (ouvrier ancien) l'équipement se place par wearpos et le sac se tasse. Bonus d'équipement non affichés (pas dans le snapshot). L'ancienne liste texte et le tableau des compétences sont retirés.
- 2026-11-24 — Ressources d'une ambition (règle utilisateur : « c'est évident que si une ambition nécessite des ressources le bot les utilise ») : ce que les achats en attente d'un jalon mis de côté apportent est au jalon, jamais à une réponse au marché. Constat en direct (nathan_t, owen_wood, forge 85, jalon « 73 haches runiques » = forge 86) : jalon mis de côté sur un achat de barres d'acier, réponse « produire 63 barres d'acier » ; l'achat rempli tombait en banque, l'obtention de la réponse comptait ces 99 barres comme son produit (« n3263 holds 99 steel_bar, done without launch »), le marché les prenait et les tirages suivants répondaient d'autres lots d'acier pendant que la montée 85 → 86 restait sans barres. Règle (`planner::ambition_reserve`, `brain_wait_answer::resume_when_filled`) : à la mise de côté on note le stock des objets des achats posés (`wait_held:<objet>=<n>` dans l'historique) ; tant que la réponse est le but courant, toute unité au-dessus de ce stock est au jalon. À la prochaine prise de nœud au repos (jamais en plein nœud : un nœud en cours finit son budget) la réponse est fermée, ses nœuds abandonnés, et le tirage suivant ignore toute réponse de marché (offres et alchimie) pour revenir au jalon. Même objet que la réponse (le fondeur fait lui-même les barres dont le jalon a besoin) : elles servent aussi le jalon, la réponse se ferme à la première unité de plus. Limite connue : la consommation par un nœud de réponse en cours (forger avec les barres de la banque) n'est pas protégée par une liste de conservation ; elle est évitée parce que la réponse se ferme avant de lancer un nœud dès que la ressource est là.
- 2026-11-24 — Plus de limite de distance à la banque pour une récolte (utilisateur : « je trouve cette limite douteuse »). `BANK_TREK_LIMIT` (250 cases de route) venait d'une limite de 150 Manhattan gonflée « pour garder les mêmes sites » : aucune décision ne la justifiait, et elle rendait impossible tout le minerai runique (deux seuls rochers F2P, Wilderness niveau ~45, 418 cases d'Edgeville) alors que 74 offres d'achat de haches runiques restaient ouvertes. Désormais `danger::site_route` donne la banque de la route la moins chère, aussi longue soit-elle ; `NEVER` seulement sans aucune route. L'économie décide : le taux d'un site paie l'aller-retour à la banque (`method_rate_trip::bank_walk_tiles` lit le coût de route de la table, plus le vol d'oiseau) et le choix de site pèse cette marche par charge ; aucun seuil de prix. Wilderness toujours ouverte (le danger reste une exigence de combat). Table `site_banks.json` recalculée : plus de pré-filtre Chebyshev dans la recherche (il écartait toute la mine des nains, 6400 lignes sous la carte), borne de calcul `ROUTE_SEARCH_BOUND` 3000 sans rôle de refus ; chaque ligne porte aussi la plus haute exigence de combat rencontrée sur la route (`risque`, recherche qui contourne les chasseurs, 20 cases autour de la banque exclues), mais `site_requirement` reste max(site, banque) : le risque de route est stocké à titre informatif, aucun appelant n'en fait une exigence (décision du coordinateur après mesure en direct 2026-11-24 : 73 bots ont minéralisé 20,7 M de ticks dans la mine des nains, scorpions rois à l'arrivée de l'échelle, quasi aucune mort ; 11 bots sur 72 sous le niveau 65 auraient perdu la mine ; traverser un carré agressif quelques ticks n'est pas le danger que modélise l'exigence). Conséquences mesurées : le runique est exigé niveau 69 (site) ; la marche réelle d'un site de la guilde (145 cases) remplace l'estimation à vol d'oiseau. Rejeté : un seuil « seulement si le produit est cher » (interdit : pas de bande de prix) ; compter la route d'un combat (ses chasseurs sont ses propres cibles).
- 2026-11-24 — La richesse devient de l'XP (utilisateur : « concernant la richesse, code le 1 » ; précision : « il doit acheter en prio pour son ambition »). Constat (`run/lifescape.db`, vies) : 131 M de pièces dans la flotte (+16 à 24 M par jour), les riches sont des récolteurs dont la compétence d'ambition ne consomme rien d'achetable (runiers, mineurs) pendant que firemaking, cuisine, magie restent bas et que la flotte vend chaque jour aux magasins les bûches et poissons crus qu'un joueur brûlerait ou ferait cuire. Ordre strict de dépense. (1) L'AMBITION D'ABORD : une tranche d'entraînement de l'ambition dont les achats sont couverts par les pièces en main (`spend_goal::tranche_funded`, coût par XP de la ligne × XP jusqu'à la fin de la bande) ne pèse que son temps (`train_score::score_row_funded` : pièces comptées zéro, levier d'affinité de marché `buy_weight` levé) ; le bot achète au lieu de produire dès que c'est plus rapide, même un bot autarcique (`brain_train::pick_from_guide`). (2) PUIS LE BUT DE DÉPENSE : à un tirage de but (`brain_succession::draw_next_with`, après les réponses d'offre et l'alchimie, jamais en plein jalon : ambition avant marché) `brain_spend::spend_goal_for` calcule l'excédent = pièces (sac + banque) − besoin de l'ambition − réserve de travail. Besoin = jalon de pièces (son montant), jalon de niveau (achats de sa ligne la plus rapide, par niveau), jalon de production (`production_cost` du cerveau × unités restantes, temps compris : chiffre prudent) ; équipement non chiffré. Réserve = une fenêtre de guide (6000 ticks) du gain mesuré par tick du bot (`WORKING_RESERVE_WINDOWS` = 1, seule constante de l'excédent). Si l'excédent est positif, parmi `SPEND_SKILLS` (prière, firemaking, cuisine, magie, distance, forge, artisanat : celles qui détruisent des intrants achetables) hors compétences de l'ambition et bannies, la compétence dont la meilleure ligne MARCHÉ (faisable maintenant, score en temps) est la plus rapide gagne ; niveau visé = jusqu'où l'excédent porte cette ligne niveau par niveau, borné à 99 et à `SPEND_MAX_LEVELS` = 10 niveaux par but (borne le temps hors ambition ; le reste se dépense à un tirage ultérieur). Origine `spend:<compétence>`, une ligne de journal par tirage (excédent, ligne, niveaux, coût estimé) ; l'entraînement d'un but de dépense ne prend que des lignes de marché. Un seul but de dépense à la fois : le tirage qui suit un `spend:` est celui de l'ambition (`spend_goal::may_draw`), donc un but bloqué ne boucle pas (en plus des bannissements de compétence existants). Vies existantes : la règle lit l'état vivant à chaque tirage, aucune migration. Ironman : jamais. Aucune bande de prix : seuls le score d'entraînement et la trésorerie bornent. Même règle pour les obtentions de l'ambition (`resolve_obtain`, drapeau `ReadyCtx::ambition_funded` = le but courant porte une origine de jalon `mN`, jamais Ironman) : un achat que le portefeuille couvre (`prix × quantité <= pièces libres`) ne pèse que l'aller-retour au lieu du grind du prix au gain par tick ; le bot achète (essence, minerai, barres, bûches) plutôt que de les produire dès que c'est plus rapide. Hors règle : réponses d'offre, alchimie, buts d'appoint, choix d'argent (`merit_money`, `trade:craft`). Les climbs de forge et de magie (`priced_at_resolve`) passent tous par le choix du guide (`fill_ctx` → `ctx.training`) ; `training::best_pick` ne sert que les réponses d'offre : la règle financée et le « marché seulement » du but de dépense les atteignent donc (test pour la forge et la magie). Comptabilité : le besoin d'un jalon de production reste le `production_cost` du cerveau (chemin le moins cher en pièces + temps) ; un achat financé peut dépenser plus que ce chiffre, la différence manque alors à l'ambition qui produit le reste elle-même (comportement d'avant), jamais un échec ; pas de double compte : le but de dépense ne se tire qu'entre deux buts et chaque achat revérifie les pièces du moment. L'équipement n'est pas chiffré dans le besoin.
- 2026-11-24 — Correctifs du but de dépense après les premières 20 min en direct (13 buts tirés). (1) Les buts de dépense s'enchaînaient (luke_hill : crafting 29->30, 30->31, puis forge 52->62) : `may_draw` lisait `life.goal_origin`, que la clôture du but prend (`on_goal_closed`), donc vide au tirage suivant. Il lit maintenant l'historique : le dernier `next:<libellé>` porte l'origine `(spend:…)` ; quel que soit la fin (fait, bloqué, rendu), le but suivant est celui de l'ambition (test de la séquence réelle). (2) La règle « financé, les pièces ne pèsent rien » est celle de l'ambition SEULE : un but de dépense note ses lignes au score normal (temps + pièces converties au gain par tick du bot, économie, affinité ; lignes de marché seulement), au choix de la compétence comme à l'entraînement (`pick_from_guide`), si bien que les intrants abondants et bon marché gagnent sauf si une ligne chère vaut ses pièces (constat : taille de gemmes, 600 000 pièces pour un niveau). La taille du niveau visé par l'excédent est inchangée. Règle financée de l'ambition inchangée.
- 2026-11-24 — Un tas au sol nourrit un seul ramasseur par zone (régression en direct après la levée de la limite de distance : 252 rapports `ground_pickup` bloqués dans l'heure, 67 bots sur le tas de runes du chaos en 3021,3640, 250 à 1200 ticks perdus chacun puis 500 ticks de repos, un autre bot arrivait). Cause : `combat::site_capacity` ne connaissait pas `ground:` (capacité absente, donc `site_full` jamais vrai, `same_resource_seats` vide pour ces lignes) ; seul `spawn_share::crowd_factor` divisait le gain par (bots + 1) sur la zone la moins occupée, ce qui laissait un produit cher (runes du chaos) en tête du choix d'argent du filler pour toute la flotte. Le « contended » n'était appris qu'après un trajet raté, bot par bot (repos par compte), jamais lu avant le choix. Règle : une zone de tas (rayon `CROWD_RADIUS`) a UN siège (`site_capacity` = 1 pour `ground:`) ; les sièges comptés sont ceux des bots sur la même ligne (`same_resource` : même méthode `ground:`), enregistrés au lancement (`site_crowd::note`) comme les mines et fermes. Le taux d'une ligne reste celui de `method_rate` (le réapparition du tas y est déjà : `deplete`) ; `crowd_factor` vaut 1 tant qu'une zone libre existe, 0 quand toutes les zones ouvertes ont leur ramasseur (la ligne disparaît du choix d'argent) ; le choix de site (`pick_site_weighed`) renvoie `Full` dans ce cas et le nœud passe à une autre méthode. Pas de limite de distance rétablie, Wilderness ouverte, aucun seuil de prix. Tests : `spawn_share_tests` (un siège, un bot servi ; 67 bots ne remplissent que les zones), `brain_money_tests`.
- 2026-11-24 — L'ambition avant le marché à chaque tirage (utilisateur : « oui » ; règle du 2026-11-22 : « hors de question sinon les bots vont se mettre à travailler pour le marché plutôt que pour leur xp »). Constat en direct (nathan_t, owen_wood, forge 85, jalon « 73 haches runiques » = forge 86, ~430 k d'XP à faire) : à chaque frontière de but l'historique ne montre que `next:produce <objet> N (bid:<objet>)` + `bid_rule:planned_milestones` (lingots, jambières d'acier, barres de mithril, d'or, d'argent…) : le jalon n'était plus jamais tiré, l'ancienne règle du « point 7 » (une offre publique rentable qui vaut deux fois le temps du bot passe avant le jalon) l'emportait. Nouvel ordre (`brain_succession::draw_next_with`, `brain_draw_order::answered_first`) : (1) le but de dépense s'il est permis (`spend_goal::may_draw`, un seul entre deux buts d'ambition, l'ambition financée d'abord) ; (2) le jalon tirable ; (3) seulement ensuite la réponse au marché (offre, puis alchimie d'un non-alchimiste), puis le résultat du planificateur (but d'appoint si tous les jalons sont bannis). La séquence est donc jalon, au plus un but de dépense, jalon… ; le marché ne passe que si le jalon est impossible maintenant (tous bannis ou au repos, aucun jalon, ambition sans jalon comme le généraliste) ou mis de côté sur un achat (`brain_wait_answer`, tirage `whole` : marché d'abord, ordre d'avant, avec la réserve `ambition_reserve`). L'alchimiste garde son alchimie d'abord, le teneur de marché son poste, les remplissages d'attente inchangés. Le marché n'est pas évalué quand le jalon est tiré (une réponse d'offre pose des réclamations au carnet). Vies existantes : un bot dans un but `bid:` le finit (aucune interruption), son tirage suivant suit le nouvel ordre ; aucun état persistant ne force les offres (`bid_rule:planned_milestones` ne marque qu'un but déjà tiré, `wait_answer:` ne marque que les réponses de mise de côté), aucune migration. Tests : `brain_draw_order_tests` (jalon contre offre rentable, jalon mis de côté, tous bannis ou aucun, alchimiste, dépense une fois).
- 2026-11-24 — Les bots « overall » visent la première place du classement et n'utilisent le marché que comme raccourci (utilisateur : « leur objectif est d'être 1er au highscore donc ils n'utilisent le marché que pour prendre des raccourcis c'est tout : payer un skill, ou faire une activité très lucrative maintenant, ou alors viser une activité lucrative possible en entraînant un skill […] mais si le prix redescend en cours de route et que ça vaut plus le coup, reprioriser la première place en cherchant à monter des lvls ; et si tout est à 99, monter de l'xp le plus rapidement »). Constat en direct : sans jalon, le tirage de l'ordre jalon-d'abord ne s'applique pas à eux et répondait au marché en pièces seulement (Zezima ~12 h de lots de runes d'air à 1,0 pièce/tick, Yogosun des lingots de fer, d'acier, de mithril, d'adamantite). Monnaie commune (`planner::overall_goal`) : progression du classement par tick = niveaux par tick tant qu'une compétence est sous 99 (le total des niveaux passe d'abord), XP par tick quand tout est à 99. Les pièces valent ce qu'elles ACHÈTENT dans cette monnaie (`buy` : les pas de niveau les moins chers en pièces, sur les lignes d'entraînement du marché, avec le temps de cet entraînement acheté), sans seuil de prix ni barre « lucratif » : « rapporter beaucoup » = les pièces d'un lot, converties, battent la montée directe du bot. Candidats à chaque frontière de but (`brain_overall::draw_goal`, appelé par `brain_succession::draw_next_with` à la place de l'ordre jalon-d'abord, pour l'ambition `overall` seule) : (a) la montée directe, le niveau le moins cher du guide (ticks du score normal de la ligne, `direct_climb` ; plus seulement la compétence la plus basse), origine `overall:climb` ; (b) le but de dépense existant (`brain_spend::spend_plan_for`, sans jalon l'excédent = pièces − réserve), valeur = niveaux achetés sur le temps de sa ligne ; (c) le meilleur lot du marché entier (`brain_bids::ranked_lots`, 12 premiers) et (d) un lot dont une compétence est à entraîner d'abord (`unit.train` non vide, « vers » une activité, ex. forge 86 pour des haches runiques) : valeur = niveaux de l'entraînement (au temps des lignes directes) + niveaux achetés avec les pièces nettes de tous les lots que cet entraînement sert (`TRAINING_AMORTIZE_LOTS` = 4), sur le temps total (`lot_worth`). Le meilleur taux gagne, la montée directe à égalité ; une ligne d'entraînement manquante rend un lot non pesable (jamais pris). Origines : `overall:climb`, `spend:<compétence>`, et pour un lot `bid:<objet>` (les rendus de lots bloqués, hors métier et hors portée continuent de le garder) plus l'entrée d'historique `overall:market:<objet>` ou `overall:toward:<objet>` ; une ligne de journal par tirage (`overall draw (levels|xp): direct … ; spend … ; lot … ; chosen …`) avec les taux comparés. Réévaluation : un but d'argent est repesé au prochain choix de nœud au repos (`brain_overall::review_money_goal`, point sûr de `resume_when_filled`, tous les 1 200 ticks) avec les prix du moment ; s'il ne bat plus la montée directe (prix redescendu, enchères comblées, lot irréalisable) son travail est abandonné (`abandon_goal_work`, sans bannissement, entrée `overall:abandoned:<objet>`), le but se ferme et le tirage repart aux niveaux. Vies existantes : Zezima, Yogosun et N0valyfe suivent la règle dès leur prochain tirage, un lot en cours est repesé à la prochaine revue, aucune migration. Limite connue : tout à 99, la montée en XP n'a aucun type de nœud (`ReachLevel` plafonne à 99) : un lot qui bat le taux d'XP est pris, sinon le résultat du planificateur suit comme avant (question ouverte). Tests : `overall_goal_tests` (monnaie, montée la moins chère, achat, lot à 1 pièce/tick contre lot très lucratif, plan « vers » repris puis abandonné quand les pièces tombent, tout à 99, étiquettes d'historique), `brain_overall_tests` (montée, dépense, tout à 99, autres ambitions, revue).
- 2026-11-25 — La revue des bots « overall » couvre tous leurs buts (utilisateur : un but tiré par l'ancienne règle ou un lot qui ne paie plus doit revenir aux niveaux). Voir la section du 2026-11-25 ci-dessous.

## 2026-11-24 : un outil achetable ne relègue plus sa ligne, un outil d'une meilleure ligne ne se vend plus

Décision utilisateur « oui ». Vu en vrai : Zezima a monté runecraft 35→45 sur des runes d'air alors que le corps (3 803 XP / 6 000 ticks contre 2 771 au niveau 35, 7 267 contre 2 994 au 63) était bien plus rapide ; chaque ligne runecraft attend un talisman, et les talismans de corps traînaient à 1-2 pièces au carnet (24 offres). Deux causes. (1) `brain_train::class_for` rangeait toute ligne qui attend un outil en classe 2, achetable ou non : avec un talisman d'air en main, l'air seul était en classe 0 et les lignes rapides ne se comparaient que par l'exception de `train_score::drawn_class`. (2) Le même bot a vendu ses talismans de corps à un marchand (`shop_sold` le 2026-11-19 et le 2026-11-24) : `brain_tools::work_needs` ne garde que les outils des méthodes du graphe et des compétences d'ambition (`skill_tools`), jamais ceux d'une meilleure ligne du guide.

Règle 1 : un outil manquant qui s'obtient maintenant (`Pending::Tool { buyable: true }` : une boutique en vend, ou une offre au carnet du cycle) est une étape de la ligne, pas une raison de la reléguer. `class_for` : outil non vendu, classe 2 (inchangée, talisman de l'esprit) ; sinon pièces à gagner, classe 1 ; sinon classe 0. La ligne entre donc dans le tirage de la classe 0 avec les lignes travaillées maintenant, au score habituel (temps, pièces au taux du bot). Valable pour toute compétence (aiguille, burin, harpon…), et pour le but de dépense (`brain_spend` lit la même fonction). Hors champ : le tirage d'argent (`money_pick::class_of`) garde sa classe 2 (son contexte ne connaît pas le carnet).

Règle 2 : `brain_line_tools` (données du guide, aucune liste à la main) garde, pour chaque compétence que le bot entraîne ou peut entraîner (but, nœuds ReachLevel ouverts, jalons d'ambition, compétences de dépense si le tirage est permis), les outils tenus des lignes à portée dont le score est au plus celui de la meilleure ligne qu'il travaille déjà (la sienne comprise). Branché sur la passe de surplus (`brain_sales::maybe_list_surplus`, `wished`), la liste du concierge (`brain_launch_fx::cleanup_facts`) et le retrait de la tournée marchand. Tests : `brain_train_tests` (`a_tool_on_the_book_does_not_relegate_its_line`), `brain_line_tools_tests`.

## 2026-11-25 : la revue overall couvre tous les buts, un lot pris reste pesé

Deux défauts vus en direct. (A) Le but de Zezima `ranged 50` (sans origine, tiré avant le code overall) tournait à 0,08 XP/tick avec 692 k pièces en banque : `review_money_goal` rendait la main dès que l'origine n'était pas `bid:`, le tirage overall n'avait donc jamais lieu pour lui. (B) N0valyfe a rendu un lot de harengs bruts 2 minutes après l'avoir pris (« not makeable or no longer paid »).

Règle A : `brain_overall::review_goal` (ex `review_money_goal`), au même rythme (1 200 ticks), pour un bot overall au repos : un but `overall:climb` n'est jamais repesé (il vise déjà le palier de 5 niveaux suivant, repeser ferait rebondir entre compétences) ; un but `spend:<compétence>` est repesé sur la ligne achetée de la compétence à son niveau du moment (pas sur le portefeuille, qui baisse en achetant) et rendu quand son taux ne bat plus la montée directe (« le prix a monté, retour aux niveaux ») ; un lot `bid:` + étiquette overall est repesé comme avant ; tout autre but (ancien tirage) est rendu UNE fois, sans bannissement (même chemin : travail abandonné, marque d'historique `overall:abandoned:legacy:<origine>`, `close_goal`, `draw_next_with`), à condition que le tirage overall ait une montée à offrir (niveaux sous 99 et une ligne) ; tout à 99 il reste, pas de rebond. Aucun seuil ni bande de prix.

Règle B : la première revue vient 1 200 ticks après le tirage d'un lot ou d'une dépense (`stamp_review` dans `decide`), plus au premier choix de nœud au repos.

Cause de B : la revue cherchait le lot dans `brain_bids::ranked_lots`, le classement DU TIRAGE, qui applique des portes faites pour choisir un NOUVEAU lot : la fenêtre d'étalement `bid_response::answers_now` (une fenêtre de 6 000 ticks sur 2 par bot et par objet, `bid_response.rs` `ranked_opportunities`), le seuil `preempts` (taux au moins égal au taux propre du bot), les objets écartés `shunned` / `unworkable_lots` (`brain_bids.rs` `ranked_lots`). Un lot déjà pris en sort dès qu'une porte change (fenêtre tournée, taux propre recalculé, entrée en cours d'achat), donc « introuvable » = « ne paie plus ». Les revendications du bot lui-même ne sont pas en cause : `claimed_by_others` / `purchases_by_others` les excluent déjà, et c'est voulu (son offre propre n'est pas un rival). Le déclencheur exact du cas vu en direct n'a pas pu être rejoué hors ligne (pas de carnet figé).

Correctif : `brain_bids::held_lot` pèse l'objet que le bot tient avec les mêmes carnets, revendications d'autrui et chemin de fabrication que le tirage (`bid_response::opportunity`) mais sans aucune porte de tirage. Tests : `brain_overall_tests.rs` (but ancien rendu une fois, gardé à tout 99, dépense rendue / gardée, montée jamais repesée, première revue après la période), `bid_response_tests.rs` (un lot pris reste pesé quand sa fenêtre tourne).

## 2026-11-25 : un blocage « coins:N » d'un rapport suit la règle du résolveur (thorn_vera, 187 relances)

Constat (thorn_vera 23:28-23:31) : un achat en boutique rapporte `Blocked(["coins:10440"])`. Le rapport déposait un nœud `have_coins` de 10440, que le lanceur fermait aussitôt (« holds 70746 coins >= 10440, done », le test compare les pièces TENUES, banque comprise) ; le nœud d'achat repartait, bloquait pareil. Le chemin résolveur appliquait déjà `coin_need_lift` / `coin_need_met` (david_clay 2026-11-23), pas le chemin rapport (`brain_fold::on_blocked`).

Règle : le besoin d'un rapport passe par `launch_leaf::report_block_needs(besoins, tenues, engagées)`. Un besoin que le portefeuille libre (tenues moins engagées) couvre n'est pas un manque : il n'est pas déposé, le blocage compte (`blocks`, abandon au-delà de `MAX_BLOCKS`). Sinon il est relevé des pièces engagées, pour que le `have_coins` libère vraiment N. Aucun seuil de prix.

Non confirmé : le compteur `blocks` retombait à 0 par intermittence (1, 1, 2, 1…), donc une remise à zéro par progrès (`note_progress`) entre rapport et relance ; cause non établie, non corrigée ici.

## 2026-11-25 : pêche, minage et vente en boutique coupés par une pause marché (scripts, bots à redéployer)

Constat (8 h, error_events + journaux de bots) : (1) `fish failed at (3239,3253)` ×21 / 12 bots : une pause marché pendant la marche vers Lumbridge dépose tout le sac (`bank_deposit_all keep=0`) ; le bot arrive sans canne ni plumes, clique deux fois sans réponse et échoue (« load cut by a market pause », repris). `work` ne vérifiait l'équipement qu'AVANT la marche. Correctif : `fish_gear::pack_geared` relit le sac à l'arrivée, `fish::work` rééquipe puis remarche (2 tours au plus). (2) `mining ran 1500 ticks … 0 items` / `no coal mined … last game: You manage to mine some coal` : ce n'est pas une détection manquée. Après la banque d'Edgeville, les rochers de charbon de Barbarian Village (55 cases, hors du flux du client) restent lus « épuisés » d'une vue périmée ; le bot attendait la repousse au guichet pendant 1500 ticks (le « dernier message » est celui de la charge précédente). Correctif : `mine::nearest_far_rock` (> 14 cases) envoie le bot vers les rochers avant toute attente. (3) `smelting consumed nothing at (3275,3187)` : même cause que la pêche (minerai déposé en route par la pause), déjà repris par `cycle::run` (« taking it again »), laissé tel quel. `shopsell … 2 market pauses already broke the trip` : plafond voulu (`PASS_PAUSE_RESTARTS`), attendu sous forte activité marché, laissé tel quel. `1 attackers still alive after 600 ticks` : danger de la Wilderness (exigence de combat, jamais un refus de zone), attendu. Bug réel : `trade with noterazzo failed again at (3185,3436)` : une pause pendant la réouverture de la boutique déposait les lots et déplaçait le bot à Varrock, `sell_lot_reopening` échouait au lieu de rendre la main à la boucle de vente ; `shop_reopen::reopen_failure` reprend désormais la vente quand une pause l'explique.

## 2026-11-25 - Climb overall : même jugement que le choix de méthode, talisman sans vendeur

Constat (en direct depuis 01:35 UTC) : `market order for N water_talisman unfilled after N ticks` à la racine de 15 buts bloqués (`mind_talisman` : 8) et `goal stuck -> next goal runecraft 55 (overall:climb)` 8 fois sur 2 bots overall. Cause : `brain_spend::fastest_line` (la ligne que lit `overall_goal::direct_climb`) jugeait la ligne avec les avoirs bruts du bot et sans écarter les méthodes en quarantaine ou refroidies, alors que `brain_train::fill_ctx` juge avec les avoirs libres des verrous du marché (famille d'outils comptée) et écarte les méthodes malades. Le climb retenait donc une ligne de classe 0 que le choix de méthode jugeait ensuite hors d'atteinte ; il retombait sur la seule ligne restante, classe 2 (talisman sans boutique ni offre : `Pending::Tool { buyable: false }`), qui attend un achat que personne ne remplit. Un but bloqué faute de marché ne bannit aucune compétence (règle utilisateur 2026-11-22, `brain_succession` : cause d'approvisionnement, et `supply_lifted_bans` lève ces bans aussitôt) : `skill_banned` ne s'applique donc pas à `overall:climb` dans ce cas, et le même climb était retiré indéfiniment.

Décision : `brain_spend::with_lines` utilise le même jugement que le choix de méthode (avoirs libres des verrous, famille d'outils, méthodes en quarantaine ou refroidies écartées avant le classement). `fastest_line` ne retient toujours que la classe 0 : une ligne dont l'outil manquant n'a ni boutique ni offre sur le livre n'est jamais comptée par le climb overall ; le choix tombe sur une autre compétence ou une autre ligne tenue en main. Aucun seuil de prix. Farm de drops pour un outil : le planificateur sait déjà produire un talisman par une jambe de production (`tranches::talisman_obtainable`, `obtain_legs::production_legs`, `combat::drop_farm_fit`), mais `ambition_supply::tool_obtainable` compte un drop rare (eau : magiciens, 2/128) pour rien ; rien de nouveau construit. Tests : `brain_overall_tests` (outil sans vendeur écarté, outil sur le livre compté, méthode refroidie écartée).

## 2026-11-25 : un achat marché non rempli retombe sur le marchand ; le cuir ne relance plus avec quelques bobines (planner, orch-brain, scripts)

Constat : depuis 01:35 UTC, 126 buts bloqués sur 51 bots, surtout `market order for N <objet> unfilled after 6000 ticks` pour des objets qu'un marchand vend (airrune, deathrune, thread, raw_beef, bronze_arrow). Cause : `resolve_obtain` (planner/src/resolve_obtain.rs, branche 0 et branche 4) n'envoie chez le marchand que si la fenêtre du marchand (stock + réassort, `shop_window_units`) couvre tout le besoin et si aucun achat n'est moins cher ; sinon l'ordre posé reste (branche 4, enchère en attente) et l'échec « non rempli » (`market_failed`, lu dans `last_error`) n'était jamais relu : trois échecs, but bloqué. Correction : un nœud dont la jambe marché est restée non remplie prend le marchand (`shop:buy`, mêmes données d'accès et de prix) quelle que soit la fenêtre ou l'offre ; il ne reposte plus d'enchère (`market_spent`), le reste est replanifié. Aucun seuil de prix ajouté.

Cuir : le portail d'entrées (`brain_input_gate::gate_inputs`) exigeait 1 bobine ; le script la consomme (1 pour 5 pièces), donc une relance avec 1 à 6 bobines bloquait `missing: thread` quelques minutes plus tard et redéposait le même achat (unastorm : 107 blocages). La bobine compte maintenant pour une charge de sac (`leatherwork::threads_for_load`) : en dessous, l'entrée est manquante, le nœud attend son achat au lieu de relancer.

Tests : `an_unfilled_market_leg_falls_back_to_the_keeper` (planner/src/expand_tests.rs), `spells_fills_and_crafts_gate_on_their_consumables` étendu (orch-brain/src/brain_input_gate.rs). Bots à redéployer pour en profiter.

## 2026-11-25 : bateau de Karamja, péage d'Al Kharid, autel de la terre (sdk, scripts ; bots à redéployer)

Constat (error_events nav depuis 01:35 UTC) : (1) `NeedsRequirement coins:60` ×28 / 7 bots et `RideDidNotMove ... never sailed` ×8 ; (2) `door loc 2882 never swung` ×26 / 18 bots ; (3) `Disconnected` vers l'autel de la terre (2657,4839) ×10, un seul bot (amber_moore) ; (4) `random event between legs` ×25.

(1) Le plan exige `coins:60` dans le SAC (aller + retour, règle voulue) ; `walk_checked` rapporte le manque (`Error::missing_coins`) et `fetch_fare_coins` retire la somme à la banque. `Bot::approach` (éventail de cases autour de la cible) avalait ce NoRoute typé dans `Unreachable("no progress toward ...")` : l'appelant perdait `missing_coins` et rien n'était retiré (cas bellarhodes 07:04, nettoyage vers Karamja). Désormais `approach_guarded` laisse passer l'erreur typée (`approach::fare_shortfall`), dès la marche exacte et dans l'éventail. Beaucoup d'événements restants sont le rapport avant retrait (le NoRoute est écrit, puis le retrait et la marche réussissent : owen_wood 06:35 `goal_reached`). `never sailed` : 2 clics sur le même marin sans dialogue ouvert en 25 ticks, bot immobile en (3028,3218) ; le message « You pay 30 coins » lu dans l'erreur est celui du trajet retour précédent (tick 483901 contre échec 484129). Cause exacte du dialogue muet non prouvée ; `exec_custom_fare` change de marin à chaque essai (`pick_sailor`) et journalise le marin visé et sa case.

(2) `border_gate.rs2` ne lance le dialogue que si un garde (`borderguard1/2`) est à 1 case du joueur (`npc_find(coord, borderguard, 1, 0)`) : sans garde adjacent le clic sur 2882 reste muet, la porte 2883 une case plus loin répondait (journal jane_95 00:35). `exec_door` parle maintenant au garde le plus proche (`talk_toll_guard`, `opnpc1,borderguard` → même dialogue et même passage) quand le clic sur un péage n'ouvre aucun dialogue.

(3) Aucune transition « ruines → temple » n'existe pour aucun rune (l'entrée est un clic talisman sur les ruines, `use_item_on_loc`) : l'autel de la terre n'est pas particulier. Le NoRoute vient d'une pause marché qui ramène le bot sur la place de Varrock en plein temple : `craft_at_altar` marchait vers les cases d'appui de l'autel depuis l'extérieur. Garde `altar_in_reach` : hors de la salle, échec typé `Failed` (la pause coupe la charge, le cycle la reprend) sans interroger le routeur.

(4) `random event between legs` est le rapport voulu du crochet entre jambes (`check_legs` : « jamais un NoRoute silencieux, jamais un replan ») ; `walk_checked` le traite (rescue ou fuite). Le classement `NoRoute` d'error_events vient du type `Unreachable`. Laissé tel quel.

Tests : `an_approach_lets_a_fare_shortfall_through` (sdk/actions_tests.rs), `a_retry_talks_to_another_sailor` (sdk/travel_custom.rs), `the_nearest_border_guard_takes_the_toll` (sdk/travel.rs), `the_altar_is_in_reach_only_inside_its_room` (scripts/runecraft_temple.rs). Code bot (sdk + scripts) : redéploiement des bots nécessaire.

## 2026-11-25 : le ramassage au sol ne remplace plus un filler interdit qui rapporte bien plus (planner, orch-brain)

Plainte : « les bots font du ground pickup pour des items de merde ». Mesure sur 6 h : 678 tâches `ground_pickup`, 1,54 M de ticks (≈ 5 % de la flotte), 109 ticks par chaosrune, 45 par waterrune, 160 par fil.

Cause (mesurée, pas un taux optimiste) : le guide valorise bien les lignes `ground:*` sur le taux mesuré de la table des rendements (rapports `ground_pickup`, décès compris : `RATED_CAUSES`) ; la ligne waterrune vaut 229 par 6000 ticks, le charbon 12 965. Elles ne sont pas tirées : c'est `side_goal::steer_for_work` qui, quand le tirage tombe sur une compétence interdite (échecs récents de mine/pêche), déplaçait le filler sur la première alternative non interdite et faisable, quel que soit son gain. Un ramassage au sol n'entraîne aucune compétence, donc il n'est jamais interdit : il devenait l'échappatoire de toute interdiction (log « no money guide line a window works now (58 kept): static money method ground:… », message trompeur, reformulé). Le repli statique (`resolve_obtain::profit_of`) ne lisait en plus que les rendements publiés : une ligne du guide absente de `method_profit` comptait comme non mesurée (égalité à 6000).

Règle : une interdiction reste évitée tant que la voie hors interdiction gagne à peu près autant que la voie à travers (même bande que le tirage, `guide_pick::in_band`, 15 %) ; une voie hors interdiction qui rapporte nettement moins perd contre le travail à travers l'interdiction (`ThroughBan`, jamais à travers un filler en échec récent `strict`). Aucun seuil de prix, aucune liste d'objets : le gain par tick vient des `est_ticks` des alternatives (profit du guide). Le repli statique lit le profit de la ligne du guide quand aucun rendement n'est publié.

Limite connue : si la compétence interdite échoue pour une raison réelle, le filler à travers l'interdiction échoue une fois puis entre dans `failed` (exclusion stricte) et la voie hors interdiction revient. Le prix du chaosrune (1 700 à 3 200 pièces, 8 477 échangés en 24 h entre bots) est celui du marché : cette ligne reste en tête du guide à juste titre (inflation bienvenue).

Tests : `a_poor_ground_line_loses_to_working_through_a_ban` (planner/side_goal_tests.rs), `the_static_ranking_reads_the_guides_profit_of_a_ground_line` (planner/resolve_obtain.rs), `a_poor_ground_line_never_replaces_a_better_banned_filler` (orch-brain/brain_filler_tests.rs). Code brain : redémarrage du démon nécessaire (non fait).

## 2026-11-25 : un intrant acheté « marché seul » passe d'abord par le marchand quand il vend moins cher (planner)

Constat (journal et base du jour) : `bid 127/127 chaosrune @ 1045` (ryan_park 08:19, hana_91), 393 échanges de chaosrune en 24 h entre 10 et 3 193 pièces, alors qu'Aubury (`runeshop`) et `magicshop` en vendent 15 pièces (stock 1 000, fenêtre de 6 000 ticks > 1 000 unités). Les enchères `need` montent à 3 193, les enchères `stock` restent à 15 (plafond = prix du marchand, `brain_stock::stock_ceiling`) : le chemin stock n'est pas en cause.

Cause : `replan::replan_node_with` (replan.rs, branche `buys_by_market` / `trade_craft::buys_input`, « les profils marché achètent leurs intrants », 2026-11-17) crée l'obtain d'un intrant avec la seule jambe `market:buy` ; de même `lifecycle::retarget_market` et les fichiers de vie déjà gelés. `resolve_obtain` ne regarde le marchand que si `shop:buy` est dans les jambes (`shop_listed`, resolve_obtain.rs) : le marchand n'était jamais comparé à la demande (ni fenêtre, ni prix mal lu : `purchase_steps("chaosrune")` donne bien 15 pièces et plus de 1 000 unités). Le repli `market_spent` du matin ne joue qu'après un ordre marché non rempli, donc après 6 000 ticks d'enchère à 1 045.

Règle : `resolve_obtain` ajoute la jambe `shop:buy` à tout obtain qui achète (jambe `market:buy` présente, hors Iron) quand un marchand F2P vend l'objet (`expand::source_flags`), nœuds déjà existants compris. La branche 0 existante tranche : marchand d'abord quand l'offre la moins chère du marché est au moins à son prix (ou absente) et que sa fenêtre couvre le besoin. Nouveau : une fenêtre trop courte vend quand même sa part d'abord (le reste part au marché au resolve suivant) si la part économise plus que le trajet (`unités × (offre − prix marchand)` ≥ `trip_ticks × coins_per_tick`) ; une miette (deux saphirs) reste au marché. Après un trajet « shopbuy … sold none » (fenêtre statique vidée par d'autres), pas de second trajet : le marché reprend. Aucun plafond ni plancher de prix : le prix du marché baisse tout seul parce que les acheteurs se servent au marchand (les pièces quittent le monde).

Limite connue : la fenêtre est statique (pile + réapprovisionnement), pas le stock vivant ; un achat partiel peut donc faire un dernier trajet à vide avant le repli marché.

Tests : `a_market_only_input_buys_at_the_keeper_when_the_ask_is_above_its_price`, `a_partial_window_sells_its_part_when_it_pays_the_trip` (planner/expand_tests.rs).

## 2026-11-25 : porte de la guilde des mineurs (2112) : un clic perdu par passage d'un autre mineur est rejoué, pas un seul (sdk ; bots à redéployer)

Symptôme : 4 `door loc 2112 at (3046,9756,0) never swung` en une heure (nina_87, tim_thorn x2, pia_brown), le bot sur la tuile de la porte (9756) ou juste derrière (9757), message du jeu inchangé.

Cause : la porte est une porte à téléportation (`open_and_close_door`, `open_and_close_doors.rs2` : `p_teleport` puis `loc_change(inviswall, 3)` sur la tuile). Un clic reçu pendant le mur invisible d'un autre mineur est perdu. `exec_door` (sdk/src/client/travel.rs, boucle de veille) ne rejouait qu'UN clic après avoir vu le mur (`reclicked: bool`) ; avec les passages enchaînés des mineurs, ce clic tombait sur le mur suivant (pia_brown-61142 : clics à t=61108 et 61111, puis 23 ticks immobile sur la tuile, pas de pas final accepté).

Règle : `travel_door_watch::door_reclick` : un clic de plus pour chaque passage vu depuis le dernier clic, porte revue fermée, dans la limite de `DOOR_RECLICKS` (4) ; la veille repart à chaque clic. Une porte qui bat ou sans mur vu garde le clic unique (jamais de bascule refermée).

Test : `each_traverse_seen_earns_a_reclick_within_the_budget` (sdk/src/client/travel_door_watch.rs). Correctif côté bot : redéploiement requis.

## 2026-11-25 : un run qui a travaillé puis manqué d'une entrée finit `input_exhausted`, plus `blocked` (démon seul ; aucun changement bot)

Constat : sur 3 h, 1112 rapports `stop='blocked'`, dont ~75 % étaient des fins ordinaires (smelt 287/300 avaient produit, smith 150/151, cook 50/50, mining 121/141...) : le run avait tout fondu et s'arrêtait sur `Blocked(["coal"])`. L'indicateur « blocked » cachait les vrais blocages (site disputé, roches vides, marché, outil manquant).

Règle : à l'entrée du démon (`daemon.rs`, trame `task_report`), `errors_model::classify_stop` réécrit `blocked` en `input_exhausted` quand `is_stock_out` est vrai : manque d'objets simples (ni `level:`, `coins:`, `contended:`, `depleted:`... ; `locked:x` compte), ET unités produites ou lancées dans le run (`worked_units` : flux `product` ou `units.cast`). Piloté par les données du rapport, pas par une liste de scripts. Un run sans travail avec une entrée manquante reste `blocked`. `missing` est conservé.

Effets en aval (tout lit le rapport déjà réécrit) : le cerveau replie `input_exhausted` comme l'ancien blocage de stock (`verdict` -> `Blocked(missing)`, `needs_replan` -> `Blocked` : une sous-tâche d'obtention par entrée, relance), sans bloc compté (`record_made`), sans échec, sans ban ; pas de ligne `error_events` (déjà le cas pour `is_stock_out`) ; mesure des cadences (`rates_measure::admit`) : le run est maintenant un échantillon noté (avant : `Failed`) ; un remplissage (`filler_worked`) qui a travaillé est « worked ». Les tables `task_reports.stop` portent la nouvelle valeur ; les vues `blocked` (errors_aggregate, web) ne la comptent plus.

Tests : `classify_stop_splits_a_stock_out_from_a_block` (orch-stats-model), `an_exhausted_input_refetches_like_a_block` (orch-brain/brain_fold), `failed_filler_sits_out_its_skill`, `rates_measure_tests` (admit), `lifecycle_moves_tests` (0 bloc compté). Démon seulement : pas de redéploiement des bots (le démon doit être relancé pour la prendre en compte).

## 2026-11-25 — Magie : réserve minimale de runes au lancement ; magasin d'abord, le marché pour le reste

Constat (3 h) : `magic` terminé `blocked` 168 fois, `curse` 57 (airrune, deathrune, mindrune...). Deux causes. (1) `brain_input_gate::gate_inputs` ne demandait qu'UN lancer de runes : un bot avec une douzaine de runes lançait la jambe et se bloquait quelques minutes plus tard. La taille de l'obtention était déjà une session de 6000 ticks (`replan::need_count_with` -> `sizing::session_need_with`). (2) Un achat au magasin partiel (stock vidé par d'autres bots) laissait le noeud rouvert ; le résolveur renvoyait au même magasin (180 -> 92 -> 84 -> 79... deathrune, leo_king) puis à l'autre magasin de runes après `contended`, sans jamais passer au marché.

Règle : une jambe de sort (`fight:magic/…`, `curse:…`) ne part qu'avec `sizing::MIN_LEG_CASTS` (25) lancers de runes (`leg_floor_actions`, lu par la porte `gate_inputs`), et l'obtention demande au moins ce plancher (`need_count_with`, jamais moins que ce que la porte attend : pas de boucle). Les flèches (ranged) gardent leur taille par session (la porte ne les contrôle pas).

Magasin d'abord, marché pour le reste (règle utilisateur) : `lifecycle::end_engagement` d'un obtain `shop:buy` resté ouvert pose `last_error = bans_scope::shop_part_error` (achat partiel) ; `resolve_obtain::shop_drained` = `shop_fell_short` (vendu rien ou partie) OU un site de magasin vendant l'objet refroidi pour ce bot (`shop_site::any_keeper_cooled`, après un `contended`) et le marché est possible : le reste va au marché (achat/enchère), jamais un second trajet vers un magasin vide ; l'étape 3 (« marchand quand rien d'autre ») respecte aussi `shop_drained`. Si l'enchère du marché reste sans preneur, `market_spent` renvoie au magasin comme avant. Pas de réservation entre bots.

Tests : `a_spell_leg_needs_a_minimum_run_of_runes` (brain_input_gate), `a_spell_leg_obtain_covers_the_launch_floor` (session_resize_tests), `a_shop_trip_ending_open_leaves_the_part_sold_marker` (lifecycle_moves_tests), extension du test shop-first de `expand_tests` (partiel, contended, sans offre). Code cerveau/planner seulement : pas de changement scripts/SDK, pas de redéploiement des bots, le démon doit être relancé.

- 2026-11-25 — Pêche à Karamja : `bank_withdraw Coins x60` refusé (« 139875 locked by open market orders ») chez luke_hill, dont la banque valait exactement ses offres d'achat ; la barque (`coins:60`) devenait inatteignable (12 NoRoute + 3 échecs par heure). Le mécanisme de frais (`kit::toll`, réserve gardée au déposer, retrait au guichet) existait déjà ; la cause était le verrou. Règle : le verrou d'argent laisse toujours `FARE_MARGIN` (100 pièces : péage et barque, aller-retour) retirables hors procédure d'échange (`locks::coin_cap`). Si la banque est vraiment vide, le blocage typé `coins:N` reste. Rejeté : exempter tout retrait de pièces du verrou, ou une réserve côté démon (le verrou resterait exact au quart près).

## 2026-11-25 - Superheat demande aussi le niveau de Forge de la barre

`superheat:<barre>` lance le sort (Magie 43) ET fond la barre : le robot doit
avoir le niveau de Forge de `smelt:<barre>` (adamantite 70, etc., lu dans la
voie de fonte, aucune table de plus). Vu en direct : sean_lane (Forge < 70)
a échoué 8 fois sur `superheat:adamantite_bar`. Le planificateur écarte
désormais la voie (`method_feasible`) et bloque sur `missing:level:smithing:N`
quand rien d'autre ne sert ; les lignes d'entraînement de magie
(`guide_prereq`) lisent la même porte (`planner/src/superheat_gate.rs`).

## 2026-11-25 - Remplissage : le tirage ne porte que sur les lignes où le robot peut se placer

Vu en direct : 10 219 des 15 086 fenêtres de remplissage tirées dans le guide
n'ont pas tenu (« filler pick … not kept ») : la ligne tirée (mithril,
adamantite, argent) n'avait plus aucun site libre (mines pleines, places de
ramassage prises), le placement la refusait et la fenêtre retombait sur la
première ligne placeable de l'ordre statique, parfois un ramassage au sol
(rune d'eau, rune du chaos) loin du gain mesuré. Règle : `window_works` exige
aussi un site (`combat::pick_site_for_loads`, mêmes charges que le placement) ;
le tirage se fait donc parmi les lignes placeables et son choix tient
(`from_guide`). Le classement statique reste celui du gain mesuré du guide
(`resolve_obtain::profit_of`). Rien n'est plafonné ni planché ; le prix gonflé
de la rune du chaos venait des offres orphelines (voir ci-dessous).

## 2026-11-25 - Un besoin qui part avec sa méthode ferme son offre (`need_gone`)

Vu en direct (ryan_park, ida_reed, leo_king, hana_91) : une montée de magie
bloquée sur des runes du chaos dépose un achat « besoin » qui grimpe jusqu'à
1 713 la pièce ; la montée re-choisit un sort sans rune du chaos, l'achat
reste ouvert (son nœud d'obtention est encore une dépendance ouverte) et se
remplit, la rune montant à ~1 000 au marché. Règle : un nœud d'obtention
d'intrant dont tous les nœuds en attente sont des montées de niveau dont la
méthode choisie ne brûle plus l'objet (rendement connu, compétence connue) est
abandonné (`planner::need_withdraw`, cause `need_gone`) ; le balayage des
besoins orphelins ferme alors l'offre avec la même raison, sauf si un autre
nœud ouvert veut encore l'objet. Méthode inconnue, taux inconnu, nœud sans
attendant ou en cours : le besoin reste. Aucun plafond de prix.

## 2026-11-25 - Un intrant coûte le moins cher de l'achat ou de sa propre production

Vu en direct (paul_rhodes, ambition rune_axe, 0 pièce libre : ses pièces sont
déposées dans l'offre d'achat de la hache) : 889 lingots de fer résolus en
`ground:iron_bar` (28 passages, 185 338 ticks, ~13 lingots par 6000 ticks)
plutôt qu'en fonte. Cause : la fonte comptait son minerai comme un achat
seulement (prix / gain de pièces par tick du robot, très grand pour un robot
pauvre), alors que le robot mine ce minerai. Règle : dans
`brain_plan::leg_costs`, chaque intrant d'une méthode coûte le plus petit de
l'achat et du travail du robot lui-même (ses méthodes de récolte ou de butin
sans intrant, au niveau et au rendement mesuré, `brain_input_make`). Une ligne
au sol au rendement mesuré faible perd donc contre la production. Les pièces à
0 sont correctes (réservées par l'ambition d'abord). Aucun plafond ni plancher.

## 2026-11-25 — Une montée n'attend pas un lingot que personne ne vend

Vu en direct (nathan_t, ambition forge 90, forge 86 -> 88, 1 326 lingots de fer
en banque) : après un redémarrage, sans guide d'entraînement publié, la tranche
statique a choisi `smith:rune_dagger` ; achat de 976 lingots de rune sans aucun
vendeur, puis une heure de remplissage (bûcheron, mine). Deux règles.
1) `brain_static_pick` : sans guide (ou sans ligne à portée), la tranche
statique de forge regarde d'abord ce que le robot détient (au moins dix
pressées de lingots ; la dernière méthode du nœud reprise tant que le stock
dure), puis un métal que quelqu'un vend (boutique, offre, échange récent) ou
que le robot fond ; la méthode statique seulement si elle est elle-même à portée
ou si rien d'autre ne l'est.
2) `brain_await` : un achat de marché qui alimente une montée et dont l'objet n'a
aucun vendeur (ni offre, ni échange récent, ni boutique) libère la montée après
un dixième de la phase marché : l'achat est clos avec ce qui est détenu, la montée
reprend sa méthode à zéro (le choix est relu), l'ordre d'achat reste sur le
carnet. Entraîner la compétence de l'ambition passe avant tout remplissage.

### 2026-11-25 (suite) — La chaîne d'intrants sous une montée

Le correctif du matin ne libérait pas nathan_t : la montée n3551 attend les
lingots de rune (n3566), qui attendent le minerai de rune (n3568) ; seul le
minerai était sans vendeur, et il n'est pas un intrant direct de la montée.
Après les 6000 ticks, le « sauvetage par la production » le faisait miner dans
la Wilderness. Trois règles.
1) `planner::climb_release` : `climb_above` remonte la chaîne des dépendants
jusqu'à la montée de niveau ; `release_climb` clôt les obtentions de la chaîne
(Done, les ordres d'achat restent sur le carnet), fait lâcher sa méthode à la
montée (nouveau choix) et réveille ce que son abandon avait entraîné.
`brain_await` l'applique à tout achat sans vendeur placé n'importe où sous une
montée.
2) `upkeep_graph::market_rescue` : avant de produire un intrant dont l'achat
n'a pas été servi, si la montée au-dessus peut s'entraîner sur ce que le robot
détient (`RescueReader::climb_alternative`, côté cerveau `climb_on_stock` :
zéro tick d'intrant contre des ticks de production), la montée est libérée et
l'intrant n'est pas produit.
3) `brain_static_pick::sweep_stale` (quantités : dix pressées, jamais une unité ; un échange ne compte que dans la dernière phase marché ; un achat parqué sur le carnet n'est pas un ouvrier), à chaque passage : une méthode de forge
persistée dont les lingots ne sont ni détenus ni vendus, alors que le stock
entraîne la même compétence, est abandonnée (chaîne close, nouveau choix) ; une
chaîne avec un ouvrier actif attend la fin de son passage.

### 2026-11-25 — L'équipement se choisit sur le vrai combat, sans plafond de revenu

Décision de l'utilisateur : « un bot doit chercher à avoir la meilleure armure et
arme ; la force uniquement ne suffit pas, y'a aussi l'attaque, le type de dégât en
fonction de l'ennemi ». Constat : le plan d'équipement classait les pièces par une
somme plate (défenses + 2 × force + meilleure attaque), la même contre tous les
ennemis, et plafonnait chaque offre à « revenu du bot × durée × gain » : un
combattant qui gagne peu mais qui a des millions ne misait presque rien, et les
armures de haut niveau n'étaient jamais voulues.
1) `planner::gear_target` : le bot a des cibles, les camps que l'échelle de combat
(`melee_ladder::rate`, le même choix que la boucle de combat) lui fait chasser :
le meilleur camp qu'il tient aujourd'hui (poids 2) et le camp juste au-dessus qu'il
ne supporte pas encore (poids 1, celui vers lequel il monte). Contre chaque cible,
une tenue vaut les points d'expérience par tick (`melee_math::estimate`, jets
d'attaque contre les défenses poignard / taille / écrasement de l'ennemi, coup
maximal) moins 8 points par point de vie perdu par tick (nourriture, morts, camps
plus durs à portée). Corps à corps, tir et magie utilisent le même modèle.
2) `planner::gear_choice` : pour chaque emplacement, chaque pièce portable est
essayée à la place de celle que le bot porte, et son gain est la différence de
valeur ; les pièces classées par gain décroissant. L'arme suit donc la faiblesse
de l'ennemi (une masse contre un ennemi faible à l'écrasement, une lame contre un
ennemi faible à la taille) et une armure qui encaisse mieux est voulue même sans
force. Sans cible connue, l'ancien score plat sert de repli.
3) Plafond : une offre d'équipement monte jusqu'à sa part du budget d'équipement
(50 % du portefeuille, répartie au prorata des prix attendus), rien d'autre. Plus
de `own_value` ni de `own_ceiling`, aucun prix plancher ni plafond de boutique ou
d'alchimie. L'escalier de budget (la pièce la plus chère descend d'un cran
jusqu'à ce que la somme tienne) est inchangé (`gear_budget::step_down`).
4) Règle sur l'existant : le passage `gear_pass` annule déjà les offres
d'équipement que le plan ne veut plus (`cancel_stale_bids`, délai de grâce) et
réajuste le plafond des offres encore voulues (`keep_bid_from`) ; les nouvelles
envies sont posées dans la même passe. Les outils (`tool_kit`) ne changent pas.
Limites : les cibles supposent les portes ouvertes et la nourriture disponible
(comme `rung_fit`) ; les pièces d'un emplacement sont évaluées une à une contre
la tenue déjà portée, pas en ensembles complets.

- 2026-11-25 (suite, mesure en direct) : la vie perdue compte en dégâts bruts, jamais nets de la régénération. Nette, elle valait zéro dans la plupart des camps travaillés et l'armure ne valait plus rien : la flotte ne voulait plus qu'une masse en rune et une amulette de force.

- 2026-11-25 — Les malédictions complètent le combat, elles ne sont plus une méthode d'entraînement de la magie. Cause : une quinzaine de bots lançaient `curse` sur les mêmes vaches ; le serveur refuse une seconde malédiction sur un monstre tant que sa statistique n'est pas remontée (1 point tous les 100 ticks), donc tous les monstres étaient vite « pris » et 150 à 240 séances par heure finissaient bloquées (`contended`).
1) Combat (mêlée et distance, `kit::foe_curse`, appelé par `kit::fight` juste avant le premier coup sur un nouveau monstre) : si le bot a le niveau de magie et les runes dans le sac, il lance UNE malédiction sur ce monstre puis l'attaque. Le choix suit la plus forte statistique du monstre : confusion (attaque, niveau 3), affaiblissement (force, 11) ou malédiction (défense, 19) ; à monstre inconnu, la plus haute accessible ; l'entrave n'est jamais lancée (elle immobilise, donc plus de combat). Jamais deux fois sur le même monstre, jamais sur un monstre déjà abaissé ou tenu par un autre joueur. Pas de niveau, pas de runes, éclaboussure ou refus (« déjà abaissé », « déjà attaqué ») : on passe simplement au coup, jamais de blocage ni d'arrêt. L'expérience de magie est payée à chaque lancer.
2) Charge : le passage à la banque d'un combat (`kit::combat_bank`) garde et complète au sac les runes de 40 lancers (`foe_curse::load_runes`) quand le bot a le niveau ; ce qui manque en banque n'arrête rien. Le cerveau n'achète pas de runes pour les combats : seuls les bots qui en ont déjà (but de magie, stock) en profitent.
3) Retrait : plus aucune méthode `curse:` n'est proposée (liste des sorts, guide, options de magie, runes gardées). La méthode reste lisible (`spell_way`) pour les anciennes statistiques. Les autres sorts (frappes, alchimie, enchantement, superchauffe, téléportations, télékinésie) ne changent pas.
4) Règle sur l'existant : un nœud dont la méthode ou une alternative est une malédiction la perd au prochain passage de lancement (`spell_methods::withdraw_retired`, appelée par `brain_launch_node::build_ctx` et par `resolve_ready`), repasse en attente et est résolu de nouveau (tirage du guide pour une montée de niveau) ; `method_feasible` refuse toute méthode `curse:`.
Limite : l'expérience de magie gagnée en combat n'entre pas dans le débit estimé par le planificateur (la montée de magie ne voit pas le combat comme une source) ; c'est un bonus, le modèle de débit par compétence n'étant pas fait pour un combat qui paie deux compétences.

## 2026-11-25 : CPU du daemon, le calcul « marché entier » d'un bot qui attend un achat est partagé entre ses lots

Constat (utilisateur : « on enc… autant de CPU »). Le daemon brûle environ un cœur pour 74 bots. Mesure sur l'heure (`cpu-profile brain`, minute par minute) : un bot dont le but d'ambition attend un achat lance « répondre à une demande de n'importe quel métier » (`wait_answer`). Ce calcul pèse tout le marché (278 carnets sur le banc, plus en vrai) : 450 à 850 ms de CPU par bot au banc, 1,2 s en moyenne et jusqu'à 3,5 s en vrai, 11 à 26 fois par minute, soit environ 15 s de CPU par minute (un quart du cerveau). Le résultat est déjà gardé 60 s par bot ; c'est le calcul lui-même qui est cher. Cause : pour chacun des ~140 lots, le prix d'un objet (acheter ou fabriquer, entrées comprises, 250 µs l'appel), le choix du site et l'entraînement nécessaire (51 méthodes comparées par palier de forge) sont recalculés depuis zéro alors que ce sont les mêmes questions d'un lot à l'autre.

Décision : une mémoire valable le temps d'UN balayage (`planner::scan_memo`, par fil, effacée à la fin) garde trois réponses : le coût d'un objet (objet, quantité, profondeur, entraînement permis, lieu de livraison), le site d'une jambe (méthode, lieu) et l'entraînement d'une compétence (compétence, de, vers). Pendant un balayage le bot, le carnet et les taux ne changent pas : la première réponse est donc la bonne, les décisions sont identiques. Hors balayage rien n'est gardé. Appliqué à `ranked_opportunities` (donc `choose_in`, `best_opportunity`, `ranked_lots`, le choix du marché entier et de son propre métier) et à `production_costs_for` (plafonds de vendeur). Banc (`brain_wait_bench_tests`, ignoré par défaut) : 450-850 ms devient environ 100-250 ms par bot. Gain attendu : 8 à 11 s de CPU par minute en moins, soit 15 % à 18 % d'un cœur.

Preuves : `scan_memo_tests` (le classement d'un balayage est identique à celui des lots pesés un par un sans mémoire, sur 40 graines ; une compétence n'est évaluée qu'une fois par balayage ; la mémoire est vide après ; deux balayages imbriqués n'en font qu'un). Rien dans `scripts` ni `sdk` : pas de redéploiement par bot, seulement le daemon.

Examiné et non changé : (1) les ~970 recherches « coûts de marche » par minute du service de navigation (18 s de CPU, 19 ms et 20 000 sommets chacune). Une mémoire côté service a déjà été essayée puis retirée (1 % de réussite : la clé contient la tuile de départ exacte) et chaque bot garde déjà sa mémoire côté client ; les appels viennent donc de départs tous différents. Le gain demande de savoir QUI appelle (compteur par appelant) ou de borner les listes de cibles dans `scripts`/`sdk` (redéploiement), à décider avec des mesures. (2) `filler.launch` (~250 ms par lancement, 16 par minute) est un vrai lancement, pas un retour à vide ; les refus sont déjà espacés.

## 2026-11-26 : les runes de malédiction suivent le combat (achat d'avance, une charge gardée)

Constat (heure du 25 novembre, 22 h-23 h UTC) : 33 séances de mêlée et 6 de distance, zéro lancer. Le cerveau n'achetait aucune rune pour un combat, et les runes déjà en banque étaient verrouillées par les propres ventes du bot (ida_reed : « 559 locked by open market orders »).

Décision : on réutilise le circuit des consommables d'avance (`brain_stock`, le même que la nourriture et les munitions), sans nœud bloquant. (1) Un bot dont la tranche courante ou suivante est un combat de mêlée ou de distance et dont la magie est au moins 3 compte les runes d'une charge (`foe_curse::load_runes`, 40 lancers) parmi ses besoins ; elles sont achetées d'avance (offre `stock`, plafond sous le prix de la boutique) quelle que soit l'affinité marchande (une rune ne se fabrique pas). Pas de runes ou magie sous 3 ou combat de magie : rien. (2) Le vendeur de surplus retient une charge de ces runes (`brain_debuff_runes::reserve`, via la réserve déjà lue par `withhold_reserved` et `release_for_quests`, qui libère donc les annonces qui les verrouillaient) ; ce qui dépasse la charge reste vendable. (3) Sans runes le combat ne change pas : pas de lancer, et `kit::fight` écrit une ligne par séance (« no debuff runes in the pack, fighting without curses »). Scripts modifiés : redéploiement par bot nécessaire pour la ligne de journal ; le reste est dans le daemon.

## 2026-11-26 : les achats d'avance suivent le marché, la boutique passe en premier

Constat (mesure du 25 novembre, 23 h-0 h UTC) : les runes de terre coûtent 4 à la boutique d'Aubury et 13 à 20 au marché. Le plafond d'une offre d'avance (`stock_ceiling`) était le plus petit des deux : les offres restaient à 3-4 et ne se remplissaient jamais, les combattants ne lançaient toujours aucune malédiction. Seules les runes de corps (marché à 1) se remplissaient. Et rien dans le circuit d'avance n'allait à la boutique.

Décision (règles : pas de bande de prix, boutique puis marché, l'inflation est bienvenue) : (1) le prix de la boutique n'est plus jamais un plafond ; le plafond est le dernier prix échangé, sinon la meilleure vente, et le prix boutique ne sert de référence que si le marché n'a aucun prix. (2) Un objet d'avance qu'une boutique vend part d'abord à la boutique (`brain_stock_shop`) : une course sans dépendant (nœud `obtain_items` libre, `shop:buy` puis `market:buy` pour ce que la boutique n'a pas pu vendre, la même voie `market shopbuy` que les autres achats), jamais une condition du combat. Tant qu'elle est ouverte, pas d'offre marché pour cet objet ; une fois finie ou morte, le reste va à l'offre marché au prix du marché. Une course par objet et par heure. Pas de réservation entre bots.

Preuves : `brain_stock_tests` (plafond sans coiffe boutique, runes à 15 contre 4) et `brain_stock_shop_tests` (routage boutique, attente, marché, délai). Crates touchées : orch-brain seulement (daemon), rien dans `scripts` ni `sdk` pour ce changement.

## 2026-11-26 — Runes de malédiction : fourniture permanente

Mesuré en direct (00:34–01:34 UTC) : les runes de malédiction n'étaient achetées que pour un combat prévu dans les deux prochaines étapes du plan ; or la plupart des combats sont des tâches d'appoint (hommes de Falador, échelons, butin) que le plan ne prévoit pas : 26 combattants sans runes, 3 sorts lancés. Désormais tout bot dont la magie ouvre une malédiction (niveau 3) garde une charge (40 lancers) comme le reste de son équipement permanent : achat d'avance (magasin d'abord, puis marché), retenue face au vendeur de surplus. Une rune déjà stockée par les étapes du plan n'est pas commandée deux fois.

## 2026-11-26 — Une pièce d'équipement introuvable ne bloque plus l'ambition

Règle utilisateur : « ne pas bloquer la magie si une pièce d'équipement est introuvable ». Constat (journal et vies du 25-26 novembre) : tom_king, mage à 13 M de pièces, magie 57, jalon m1 « équiper le meilleur magic » sur une offre de black_robe que personne ne remplit (21 ventes en tout, 3 bots en demande), puis m2 magie 60 et m3 magie 70 en attente. `brain_wait_answer` mettait m1 de côté pour une réponse marché, puis le tirage suivant revenait à m1 (le premier jalon tirable) qui attendait de nouveau : 12 mises de côté, 0 niveau de magie en 24 h ; lily_north, même boucle sur m7 (17 fois).

Décision : un jalon Equip (magie et distance, qui achètent encore leur set ; la mêlée achète hors graphe par `brain_gear`) mis de côté sur un achat réellement posté (1) laisse l'offre sur le carnet (la priorité est gardée, l'annuler a été rejeté) ; (2) écrit un marqueur d'histoire `equip_wait:<jalon>|<objet>=<stock>` (`planner::equip_buy_wait`) ; (3) tant que le marqueur tient, le tirage saute ce jalon comme un jalon refroidi (`draw_goal_origin_held`), et le tirage de mise de côté (`brain_succession::draw_next_with`) pèse le prochain jalon non-équipement (niveau ou production) AVANT toute réponse marché, sans test de lot (« l'ambition avant le marché » est gardée) ; (4) la réponse marché (marché entier) ne vient que si aucun autre jalon n'est tirable : comportement d'avant ; (5) le marqueur tombe quand le bot détient plus de l'objet qu'au marqueur (`resource_in_hand` : le but d'équipement est retiré et porte la pièce) ou quand l'offre n'est plus sur le carnet (le but la reposte). Sans autre jalon tirable ou sans achat posté, le chemin d'avant (réponse marché) est inchangé. Les vies déjà écrites en profitent à leur prochaine mise de côté (l'état est relu, aucune migration).

Non touché, refusé fermement : les buts de dépense à lignes sans coût, et la façon dont `ambition_need` compte les jalons bloqués.

Preuves : `planner/equip_buy_wait_tests` et `orch-brain/brain_wait_answer_tests` (cas tom_king : jalon équipement sur une offre black_robe, magie 60 en attente : le tirage suivant est magie 60, l'offre reste posée). Ligne de journal à chercher : « equip milestone m1 waits on a buy that stays on the book ».

## 2026-11-26 : une seule arme de mêlée pour l'achat, la montée et le port (vitesse, ennemi, style) (gamedata, planner, orch-brain, scripts ; bots à redéployer)

Demande de l'utilisateur (25 nov.) : les bots de mêlée achètent, portent ou forgent des armes adaptées à leurs ennemis et à leur style. Précision du 26 nov. : « il faut prendre en compte le dps de l'arme et si elle est adaptée au monstre qu'on va buter et au style de combat sélectionné ».

Constat en direct : environ 25 des 73 bots de mêlée portaient une hache de bataille en adamantite ; kevin_ellis (attaque 80) possédait une masse en rune et gardait la hache ; le cerveau achetait des masses en rune (jim_ford) que le script ne portait jamais. Cause : le simulateur du 25 nov. (`melee_math::estimate`) ne servait qu'à l'ACHAT (`gear_choice::plan_for_frame`) ; ce qui est PORTÉ se décidait par deux formules plates sans ennemi ni vitesse : le script (`kit::gear::gear_score` : bonus de la touche pressée + 2 × force, fois `style::weapon_weight`, un coefficient écrit à la main) et le cerveau (`gear_keep::unworn_upgrade` et `kept_gear`, par `gamedata::gear::score` : meilleur bonus + 2 × force). Et le simulateur comptait 4 ticks par coup pour toute arme et prenait le meilleur des trois types de dégât.

Règle. (1) La vitesse vient des données du jeu : `equipment.json` porte maintenant `attackrate` (param du serveur, défaut 4 : hache de bataille 6, masse et épée longue 5, épée à deux mains 7, cimeterre et dague 4), lu par `Wearable::attackrate` ; le script de dump `lostcity/engine/tools/lifescape-dump.mts` l'écrit, et le fichier a été complété depuis les configs `.obj` (le dump complet ne tournait pas ici, `node-forge` introuvable). (2) Le style : `gamedata::melee_style` est la table unique (bouton pressé = contrôlé quand la catégorie en offre un, sinon la compétence la plus faible ; type de dégât du bouton ; bonus invisible : précis +3 attaque, agressif +3 force, défensif +3 défense, contrôlé +1 partout). `Fighter::wearing` en tire la vitesse, le type de dégât et le bonus ; `estimate` ne juge plus que le type de dégât pressé contre la défense de l'ennemi pour ce type (poings : écrasement). Effet réel : une masse en contrôlé pique (la catégorie « spiked » offre le contrôlé), un cimeterre en contrôlé pique aussi. (3) UN classement, `planner::gear_weapon::rank_weapons` / `best_set` : valeur de l'arme = `Frame::worth` (xp par tick moins dégâts subis) contre les ennemis que le bot combat ou vise (les mêmes que l'achat), le reste de la tenue étant la meilleure pièce par emplacement. Un deux-mains ne passe qu'en l'absence de une-main ; les outils ne comptent jamais ; ranged et magie gardent le score plat. Il sert à : la ligne de base de l'achat (`gear_choice::worn_set`), `gear_keep::unworn_upgrade` (ordre `equip_best` du cerveau) et `kept_gear` (l'arme choisie n'est jamais « surplus »), et le script (`kit::gear::gear_plan` trie les armes dans cet ordre ; `gear_score` et `weapon_weight` supprimés pour la mêlée ; `gear_plan` ne prend plus les rappels `fight_weapon_style`/`style_damage_key`). (4) L'état existant se corrige seul : une hache déjà portée avec une masse mieux classée en poche déclenche `equip_best` au prochain passage du cerveau (60 s) puis le script la change ; aucune édition à la main. (5) Forge : `planner::gear_smith` pèse la fabrication contre l'achat pour une ARME : si le niveau de forge du bot ouvre une voie de forge, l'arme coûte ses barres manquantes (prix attendu des barres) et le cerveau ouvre l'étape d'obtention lui-même quand c'est moins cher que l'offre (ou sans vendeur), au lieu d'attendre un forgeron de la flotte ; l'obtention elle-même (fonte des barres, enclume) reste celle du graphe existant.

Limites : le classement juge contre les cibles de l'échelle (maintenant et prochain palier), pas contre le camp exact choisi à l'instant ; les cibles se calculent avec la meilleure tenue au score plat (cycle arme/ennemi évité) ; les quêtes ne filtrent pas le côté script (requis de niveau seulement). Aucune arme de mêlée écrasante n'est jouable en F2P hors poings (les marteaux sont membres) : le gain réel vient surtout de la vitesse et de la touche pressée.

Preuves : `gamedata/melee_style` et `melee_math` (`the_wielded_weapon_sets_speed_style_and_damage_type`), `planner/gear_weapon_tests` (vitesse lue des données, kevin_ellis masse contre hache de bataille, ennemi faible à l'estoc ou au tranchant, style choisi, plan achat = arme portée, hache portée remplacée), `planner/gear_smith_tests`, `scripts/kit/gear` (`melee_plan_wears_the_ranked_weapon`). Lignes de journal à chercher : `weapon ranking:` (script, par bot), `gear step <arme> (... smithed by the bot ...)` et `equipped ... (slot 3)`. Les workers changent : chaque bot doit être redéployé (`redeploy`), pas seulement le démon.

- 2026-11-26 — Retour à la connexion directe au conteneur (`LIFESCAPE_SERVER_HOST=172.19.0.2` au démarrage du démon, puis `redeploy` des 74 comptes) en gardant Docker. Le correctif serveur des écritures partielles (`TcpClientSocket.ts`) est en place. Mesure sur 1 h (13:00-14:00 UTC) : 0 désynchro de protocole (0 aussi par le relais avant), `docker-proxy` à 0 tick CPU (contre 8 à 17 % d'un cœur), échecs 18 contre 16 l'heure d'avant, délais dépassés 0 contre 15, NoRoute 3 contre 19. Rejeté : héberger lostcity hors Docker (plus de travail pour un gain déjà obtenu).

## 2026-12-01 — Guide d'argent : une chaîne n'est listée que si elle bat ses propres étapes (planner, orch-stats, front ; démon redéployé)

Demande de l'utilisateur : « wtf les money guide » ; après mesure : « je déteste les rustines, je veux un système générique accurate » ; plan validé (« oui »).

Constat (guide en ligne du 1er décembre) : une chaîne farme ou achète chaque intrant par la voie la moins chère au prix du temps du bot ; quand la source est elle-même une activité lucrative, la chaîne l'absorbe : « tailler un rubis » = tuer des géants des collines environ 13 h par rubis en vendant tout leur butin. Au niveau 45 : géants seuls 363 681/h, tailler un rubis 363 686, diamant 363 675, bague en diamant 363 581. 85 à 95 % des chaînes ne faisaient pas mieux qu'une de leurs étapes faite seule (lingot d'argent 46 533 contre minerai vendu brut 79 684 ; truite cuite contre crue ; armure en cuir dur contre cuir tanné vendu). Vue par défaut : 17 des 20 premières lignes étaient des chaînes. Le coût de fabrication publié par une chaîne (ancre de la découverte de prix) ne comptait que ses achats : lingot d'or 0,07 pièce, armure en cuir 1 pièce.

Règle. (1) Une chaîne n'est listée que si elle bat chaque plan plus simple fait de ses propres étapes, au même niveau et avec les mêmes choix d'approvisionnement : chaque source farmée de la chaîne (sous-sources comprises, `ChainUnit::upstream`) exécutée seule et vendue à son étage (le combat avec tout son butin, ou la chaîne arrêtée à un produit intermédiaire), lue par la même mécanique que la ligne (`guide_chain_row::chain_flows`). Égalité : le plan simple gagne. La ligne 100 % marché et les autres approvisionnements sont des alternatives, jamais des plans simples : elles restent listées. (2) Une chaîne sans chiffre (non cotée, ou sans volume parce que personne ne vend ce qu'elle achète) ne prouve aucun gain : pas de ligne ; sa ligne marché dit ce qui manque, et elle revient dès que le marché lui donne un chiffre qui gagne. Un plan simple sans chiffre n'est pas un concurrent. Rejeté : lister la chaîne sans volume sans gain (117 chaînes à 0/h au niveau 75) ; comparer son 0 (gardée face à une étape perdante, retirée face à une étape gagnante : artefact). (3) Chaque chaîne listée porte son meilleur plan simple (`MoneyRow::simpler`) ; le front affiche « +X/h over <activité> alone » dans la liste et dans le détail. (4) Coût de fabrication d'une chaîne = ce qu'elle abandonne pour une unité hors le travail du dernier étage : ticks amont au prix du temps du bot, achats et frais, nets des autres butins (`ChainUnit::make_cost`), publié seulement s'il est > 0 (`guide_cost::unit_cost`), comme les lignes recette et marché qui ne comptent pas non plus le travail de fabrication.

Mesuré après déploiement : vue par défaut 122 → 9 chaînes, 1 272 → 1 161 lignes, construction du guide 11,4 s (14,1 s avant) ; par niveau 5 : 23 → 6, 20 : 45 → 5, 45 : 70 → 8, 75 : 149 → 9, 99 : 129 → 10. Restent les vraies chaînes (tanner les peaux : +39 000 à +103 000/h sur tuer des vaches seul ; lingots de rune : +22 755/h sur le minerai vendu ; teinture rouge ; cruches remplies) et deux quasi-clones légitimes (tailler rubis ou émeraude : environ +30/h sur les géants seuls), affichés avec ce gain. Aucun effet sur ce que font les bots (ils ne lancent jamais une chaîne ; le prix du temps est calculé hors chaînes) ; seul l'ancrage de coût de fabrication change.

Preuves : `planner/guide_simpler_tests` (chaîne battue par sa ferme seule et égalité, chaîne qui ajoute de la valeur, sources imbriquées, étage intermédiaire, chaîne sans volume puis avec vendeurs, coût = temps de farm).

- 2026-12-01 — Connexion directe au conteneur par défaut (orch-core ; démon redémarré, 74 comptes redéployés). Sans `LIFESCAPE_SERVER_HOST`, le démon lit l'IP du conteneur `lostcity` une fois au démarrage (`docker inspect`) et la passe à ses ouvriers ; `127.0.0.1` (relais `docker-proxy`) seulement si la résolution échoue, et la ligne de démarrage le dit (`default: container lostcity not found, via the docker relay`). La variable posée garde la priorité. Cause : malgré la décision du 2026-11-26, trois redémarrages du démon le 1er décembre sans la variable avaient remis le relais (16 % d'un cœur) ; l'utilisateur l'avait déjà demandé deux fois. Mesuré après coup : relais à 0 % d'un cœur, 74 connexions directes sur 172.19.0.2:43594, 0 sur 127.0.0.1, 74 redéploiements sans échec, démon relancé sans variable : `config LIFESCAPE_SERVER_HOST=172.19.0.2 (container lostcity)`.

- 2026-12-01 — Serveur lostcity sous Bun 1.4.2 (`oven/bun:1.4.2-slim`, `exec bun src/app.ts`) au lieu de Node 24 + `tsx` ; demande de l'utilisateur (« tu passeras le serveur lostcity en bun aussi »), gardé après mesure (« reste sur bun »). Bun est le processus principal du conteneur : `docker compose stop` déclenche l'arrêt propre du moteur (chaque joueur déconnecté et sauvegardé, `stop_grace_period: 90s`) ; sous Node, bash en tête ignorait SIGTERM et Docker tuait tout au bout de 10 s. Banc à vide (même copie) : tick moyen 8,1 → 6,5 ms, mémoire 1,1 → 0,55 Go. En charge (73 bots, une heure) : processeur 43,7 % d'un cœur contre environ 45 % sous Node (référence de 3 relevés seulement : écart dans le bruit), mémoire du conteneur 889 → 743 Mo. Bascule : 55 s d'arrêt, flotte revenue en 4 min. Vagues de coupures côté serveur (« server closed the socket ») : déjà présentes sous Node (5 à 8 bots, vers hh:02-hh:04 le 1er décembre), une de 36 bots sous Bun à 20:02 UTC, 2 à 21:01 ; cause non trouvée. Retour possible : image `lostcity-server:node-backup`, conteneur arrêté `lostcity-node-old`.

- 2026-12-01 — Un alchimiste ne garde plus que les runes que ses propres sorts brûleront (orch-brain ; démon redémarré, sans redéploiement). Constat : les 17 363 runes de nature de la flotte dormaient chez 49 bots de magie 21+, toutes protégées par nom (`caster_means`, ajouté le 2026-11-15) ; 8 d'entre eux n'avaient lancé aucune rune en 7 jours et en gardaient 9 822 (oscar_cole, archer, 4 019 ramassées en combat) ; aucune vente ouverte, 13 offres d'achat jusqu'à 17 064, prix passé de 1 555 à environ 15 300 en deux jours. Règle : le vendeur réserve en QUANTITÉ (`brain_alch::reserve_means`, comme la charge de runes de malédiction) les runes des sorts de son stock à alcher (unités des objets qu'il garde pour l'alchimie × runes du sort ; pas de rune de feu avec un bâton de feu, un bâton gardé) ; le reste est un surplus ordinaire. Les autres usages de la même rune s'additionnent. Le ménage (`cleanup_facts`) garde toujours runes et bâton par nom : jamais jetés ni vendus à un magasin. Ce que le plan consomme reste protégé par `working_keep`. Mesuré la première heure (22:05-23:05 UTC) : 6 118 runes mises en vente par les dormeurs, 770 échangées (contre 0 l'heure d'avant), prix de vente le plus bas descendu de 15 056 à 10 734, runes lancées 40 (38 l'heure d'avant : les alchimistes lancent toujours). Erreurs 106 contre 66, sans lien avec la règle : 27 viennent d'une boucle de noah_hill (lecture ponctuelle de 0 pièce, déjà vue 1 à 2 fois par jour), le reste d'ordres d'achat non remplis (minerai d'adamant, lingots d'acier). Preuves : `orch-brain/brain_alch_reserve_tests`.

- 2026-12-04 — Équipement : acheter ce qui existe, commander ce qu'un fabricant peut atteindre (utilisateur « oui, fix et deploy » ; planner + orch-brain, démon redémarré à 23:28 UTC le 2026-12-03, sans redéploiement des bots). Constat : aucun bot ne dépassait forge 90 (4 à 90, 3 à 89, 9 de 85 à 88) ; 0 offre d'achat et 0 échange en 7 jours sur les pièces rune de forge 91 à 99, alors que les 74 bots ont la défense 40, 44 ont plus de 600 000 pièces et aucun ne possède d'armure rune. Interblocage : l'échelle d'un producteur s'arrête à 90 (règle D3 du 2026-11-19 : au-delà, seule une offre d'achat le fait monter, dans les 10 niveaux au-dessus du sien) ; et depuis le 2026-11-18 (felix_rook) le plan d'équipement ne veut que des pièces obtenables maintenant (vente, magasin, ou fabricant qui a DÉJÀ le niveau). Règle : comme les outils (2026-11-17), un bot achète d'abord le meilleur disponible ; un emplacement qu'il ne peut plus améliorer tout de suite COMMANDE la meilleure pièce qu'un fabricant de la flotte atteint dans la même fenêtre de 10 niveaux (`DEMAND_REACH_LEVELS`, partagée avec `insert_demand_milestone` ; `gear_plan::orderable`, `brain_gear_orders`), avec l'argent que le plan laisse libre ; une offre seulement, jamais un pas. L'échelle n'est pas prolongée. Le plastron rune n'est commandé que par les bots qui ont fait Dragon Slayer (condition de port). Mesuré la première heure (23:28-00:28 UTC) : 180 commandes ouvertes par 61 bots (cotte 61, bouclier rond 56, jambières 51, bouclier carré 10), meilleures offres montées de 30 000-38 400 à 46 544 (cotte), 50 640 (bouclier rond), 59 574 (jambières) au pas normal de 5 % ; aucun forgeron ne les prend encore : l'offre doit d'abord couvrir les 3 barres (barre 56 642, minerai 28 337). Santé : erreurs 90 contre 91, échanges 1 271 contre 1 249, rapports 1 587 contre 1 676 (redémarrage dans la fenêtre ; 1 658-1 851 les heures précédentes), offres d'équipement annulées 7 contre 7 ; 6 commandes refusées faute d'argent au moment de poser, comme les offres d'équipement ordinaires (75 dans le journal précédent). Mesuré à 4 h 30 (02:58-03:58 UTC) : la boucle est fermée. Meilleures offres 256 780 (cotte), 279 368 (bouclier rond), 328 659 (jambières), au-dessus du coût de 3 barres ; 7 forgerons de 88-89 (nina_rhodes, paul_rhodes, ryan_mason, tim_ford, jane_95, lara_lane, ella_quill) ont répondu 25 fois à ces offres, chaque réponse portant la montée de forge jusqu'au niveau de la pièce (88→97, 89→96, 89→99) ; lily_brook (86) a adopté un jalon « 66 cottes rune » ; une quinzaine de forgerons de 65 à 89 valorisent désormais leur entraînement par cette montée (8 à 12 pièces par tick au lieu de 0,1 à 7). Aucune pièce fabriquée ni échangée encore : la montée 89→99 demande environ 280 000 ticks (≈ 47 h d'entraînement). Les réponses sont souvent refermées quand le jalon d'ambition en attente reçoit sa ressource (règle « l'ambition avant le marché ») ; la forge monte des deux côtés. Les bots à 90 (eva_dale, owen_wood, fiona_swift, nathan_t) sont sur des ambitions d'autres compétences. 28 commandes rune retirées par leur acheteur quand son plan ne les voulait plus depuis 30 min (règle d'annulation ordinaire des offres d'équipement), 22 reposées dans l'heure. Santé : erreurs 85, rapports 1 777, échanges 1 428. Preuves : `planner/gear_plan_tests` (`orderable`), `orch-brain/brain_gear_orders` (4 tests).
- 2026-12-04 — Équipement : commandes qui tiennent, une seule mesure de la meilleure pièce, un seul budget (utilisateur « oui, fix et deploy » ; orch-brain + planner, démon redéployé à 10:25, 11:35 et 12:41 UTC, sans redéploiement des bots). Quatre frictions trouvées en mesurant la boucle des commandes rune. (1) Commandes retirées : 246 en 10 h 40, 170 en même temps que les autres offres d'équipement du bot (changement de style de combat de l'objectif, creux d'argent qui ramenait le budget des commandes à zéro). Chaque style garde ses commandes (`brain_gear_orders::order_key`), un creux passe par le lissage du plan tenu. (2) Boucle achat-revente des amulettes et des gants (~233 pas par heure) : le plan classait les pièces au modèle de combat, le script d'équipement et la protection contre la vente au score à plat ; le plan ne propose plus qu'une pièce qui bat au score à plat celle que le bot a (`gear_choice::plan_for_frame`, seule l'arme de mêlée reste au modèle). Mesuré 10:25-11:25 : pas d'équipement de la boucle de ~233/h à moins de 5/h, achats réglés de ces 3 pièces de ~80/h à 4/h ; commandes rune retirées de 25,7/h à 16/h (15 sur 16 posées avant le redémarrage). (3) Un seul budget d'équipement (`one_budget`, 11:35) : mesuré dans la même heure, le plafond d'une pièce du plan était sa part du budget entier et celui des commandes la part du budget moins le seul prix ATTENDU des pièces du plan ; une cape bleue à 19 pièces montait au budget entier et les commandes encore au budget entier (hill_eric 2 215 170 + 2 215 150), soit tout l'argent libre : 136 M bloqués (capes 31 M, commandes 105 M), 17 bots bloqués faute d'argent en 1 h 12 (jane_95 : 4,7 M en offres d'équipement, 996 pièces pour ses barres d'acier). Chaque pièce (plan et commandes de tous les styles) a maintenant sa part de la même moitié de l'argent libre au prorata de son prix attendu, jamais sous ce prix ; une offre au-dessus est baissée au passage suivant. Mesuré 11:35-12:35 : capes de 31 M à 18 000 (max 1 769), total de 136 M à 100 M, bots bloqués faute d'argent de 17 à 4. (4) Commandes des autres styles lues dans le carnet d'offres (12:41) : gardées seulement dans la mémoire du démon, elles tombaient 30 min après chaque redémarrage pour les bots en objectif d'un autre style (18 commandes rune de bots en magie, tom_king 749 093-958 839). Mesuré 12:41-13:41 : commandes rune retirées 4/h (16 et 18 après les deux redémarrages précédents), 182 commandes ouvertes par 65 bots (169 par 61 avant) ; 11 bots bloqués faute d'argent mais avec 25 à 230 000 pièces en équipement contre des besoins de 0,6 à 5,7 M (montées de forge qui achètent des barres) : vrai manque d'argent, plus l'équipement. Santé : erreurs 105 (dont le redémarrage), rapports 1 557, échanges 1 254, ticks travaillés 2,97 M/h (2,6-3,35 M les 8 h précédentes ; les rapports avaient baissé à 1 410-1 427 parce que les tâches courtes de la boucle ont disparu, le travail, lui, était au plus haut). Reste connu : la cape bleue est jugée obtenable (teinture sans niveau requis) alors que personne ne la teint ; ses offres ne tiennent plus que ~1 800 pièces. Preuves : `orch-brain/brain_gear_orders` (8 tests), `planner/gear_plan_tests` (`a_mage_in_its_amulet_of_magic_wants_no_other_amulet`, `a_fighter_wearing_the_flat_best_amulet_wants_no_other`).
- 2026-12-07 — Teindre les capes et mélanger les teintures (utilisateur « les bots doivent pouvoir teindre les capes s'ils en ont envie ou si ça rapporte de la thune » ; gamedata, planner, scripts, orch-brain, orch-stats ; démon redéployé à 07:39, 07:45 et 08:18 UTC, ouvriers des 74 bots redéployés un par un à 07:52-08:00). Constat : 54 bots tenaient une offre sur la cape bleue depuis dix jours, aucune n'avait jamais été faite ni échangée (0 échange de cape ou de teinture en 7 jours). Cinq trous sur la chaîne : (1) les 9 recettes objet-sur-objet du dump (6 capes teintes, 3 teintures mélangées, voies `WayKind::Mix`) n'avaient aucune méthode : nouvelle méthode `mix:<produit>` et script `mix` (cape teinte depuis une cape rouge seulement, jamais une cape d'une autre couleur que le bot garde ; 2,5 XP d'artisanat par cape) ; (2) la guède ne s'achetait nulle part : Wyson ajouté aux ventes en dialogue (2 feuilles pour 20 pièces, champ `per_talk`) ; (3) le script `dye` n'avait jamais fait une teinture (12 échecs « dyeing consumed nothing », 12 blocages, rien depuis le 2026-11-19) : Aggie parle avant de prendre les ingrédients, l'attente continue maintenant la page ; (4) le coût des producteurs ne chiffrait ni un achat en magasin, ni un achat en dialogue, ni un service PNJ sans niveau (`bid_npc`) : une cape bleue se chiffre 27 pièces + 18 ticks (cape rouge à 2 pièces, teinture d'Aggie 5 pièces + 2 guèdes à 10) ; (5) l'XP dérivée d'une course lisait les objets par leur nom affiché (« Cape » pour toutes les couleurs) sans la méthode : `rates_names::units_in_method` partout. Mesure live `admin` : Wyson 2 guèdes / 20 pièces, Aggie 1 teinture bleue, fripier 1 cape rouge / 2 pièces, « You dye the red cape blue. ». Flotte (08:18-09:03) : kate_ellis a tiré un jalon « produire 58 capes bleues » (demande de la flotte), fait 58 teintures bleues chez Aggie, teint 7 capes (jalon 7/58, crédité par id), puis acheté les 5 capes rouges du stock du fripier ; will_field a choisi `mix:blue_cape` aussi. Remarque : toutes les couleurs de cape ont exactement les mêmes bonus ; la préférence de la flotte pour le bleu vient de l'ordre alphabétique du plan d'équipement à gain égal (laissée telle quelle : c'est l'« envie » actuelle des bots). Preuves : `planner/obtain_legs` (`a_dyed_cape_is_a_mix_leg_and_a_red_cape_is_no_loop`), `planner/bid_npc_tests` (3), `planner/dialogue_site` (`wyson_sells_woad_leaves_two_a_talk`), `planner/unit_xp_tests`, `scripts/activities/mix` (4), `orch-stats/rates_names` (`a_dyed_cape_is_read_in_its_method`), `guide_money` (`a_dyed_cape_line_is_priced_from_shops_and_a_service`).
