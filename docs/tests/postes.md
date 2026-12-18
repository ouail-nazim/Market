# Scénarios de test — Postes et caisses

Base : copie de `sacs.db` (« Sacs & Accessoires Dalia », magasin déjà en service : contrôle des postes
désactivé au départ ; une caisse « Caisse 1 » ouverte par Melissa depuis le 14/12). Serveur HTTP de test
127.0.0.1:3161, navigateur Chromium (Playwright), 3 contextes = 3 postes (A : bureau de l'admin, B, C), puis un
4ᵉ (D) en arabe. 1366×768, FR puis AR (RTL), 18/12/2026.
Comptes : Mourad Haddad (admin, PIN 1234), Dalia Hamidi (gérante, 2222), Melissa Ait Ouali (caissière, 1111),
Sonia Ferhat (caissière, 4444).

Légende : **OK** = conforme · **Corrigé** = défaut trouvé et corrigé pendant le test.

## A. Magasin existant, activation du contrôle

| N° | Poste | Étapes | Résultat attendu | Résultat obtenu |
|---|---|---|---|---|
| 1 | A | Ouvrir l'adresse du serveur | Contrôle désactivé : écran de connexion directement, le poste est enregistré « Accepté » | OK |
| 2 | A | Mourad (1234) › Administration › Postes | La liste montre A « Ce poste », « Accepté », « En ligne », IP 127.0.0.1, version | OK |
| 3 | A | Cocher « Contrôle des postes » | Enregistré ; ligne « Réglages des postes » au journal | OK |

## B. Appairage d'une 3ᵉ caisse

| N° | Poste | Étapes | Résultat attendu | Résultat obtenu |
|---|---|---|---|---|
| 4 | B, C | Ouvrir l'adresse du serveur | « Poste non enregistré », code à 6 chiffres (« 033 904 ») | OK |
| 5 | C | « Nom du poste » : « Caisse 3 – PC entrée », « Enregistrer le nom » | « Nom enregistré. » ; le nom apparaît dans la liste de A | OK |
| 6 | A | Postes (sans recharger, ≤ 5 s) | B et C en haut, fond orange, « En attente », code, « En ligne » | OK |
| 7 | A | B › « Accepter » › Caisse « Nouvelle caisse… » (« Caisse 2 ») › « Accepter » | B accepté, lié à la nouvelle « Caisse 2 » ; journal « Poste accepté » et « Caisse créée » | OK |
| 8 | A | C › « Accepter » › « Nouvelle caisse… » « Caisse 3 » | C accepté, lié à « Caisse 3 » | OK |
| 9 | C | (rien) | En 3 s, C passe seul à l'écran de connexion | OK |
| 10 | C | Sonia (4444) › Caisse | Ouverture : une seule tuile « Caisse 3 », message « Poste : Caisse 3 – PC entrée · Caisse de ce poste : Caisse 3 » | OK |
| 11 | C | « Ouvrir la caisse » | En-tête « Caisse 3 · Sonia Ferhat · depuis 23:37 · Poste : Caisse 3 – PC entrée » | OK |

## C. Une caisse sur un seul poste

| N° | Poste | Étapes | Résultat attendu | Résultat obtenu |
|---|---|---|---|---|
| 12 | A | B › « Modifier » › Caisse « Sans caisse » | B peut choisir sa caisse | OK |
| 13 | B | Dalia (2222) › Caisse | Tuile « Caisse 3 · Ouverte par Sonia Ferhat · sur le poste Caisse 3 – PC entrée » | OK |
| 14 | B | Clic sur « Caisse 3 » | « Cette caisse est déjà ouverte sur le poste « Caisse 3 – PC entrée ». » + règles de reprise (comptage, accord d'un responsable car active < 30 min) | OK |
| 15 | B | API `session_open` sur Caisse 3 | Refus `register_busy_on:Caisse 3 – PC entrée` | OK |
| 16 | B | Sonia (4444) sur B | « Votre caisse est ouverte sur un autre poste » ; bouton « Clôture de la caisse » | OK |
| 17 | D | Poste lié à « صندوق 4 », Melissa (1111) qui a encore « Caisse 1 » ouverte d'avant les postes | « Une autre caisse est ouverte à votre nom » : clôturer Caisse 1 ici, puis ouvrir la caisse du poste | **Corrigé** : le poste s'appropriait la session de Caisse 1 et y vendait, alors qu'il est lié à une autre caisse |

## D. Révocation

| N° | Poste | Étapes | Résultat attendu | Résultat obtenu |
|---|---|---|---|---|
| 18 | A | C › « Révoquer » › confirmer | C « Révoqué » (grisé), bouton « Accepter de nouveau » ; journal « Poste révoqué » | OK |
| 19 | C | Clic sur n'importe quel bouton (ou battement 30 s) | « Poste révoqué » ; session fermée | OK |
| 20 | A | Ligne de A | Ni « Révoquer » ni « Oublier » sur « Ce poste » | OK |

## E. Arabe (RTL)

| N° | Poste | Étapes | Résultat attendu | Résultat obtenu |
|---|---|---|---|---|
| 21 | A | Langue العربية › الإدارة › الأجهزة | Tableau en RTL, code et IP en chiffres latins de gauche à droite | OK |
| 22 | D | Nouveau poste en arabe | « جهاز غير مسجل », code lisible « 214 591 » | OK |
| 23 | C | Écran révoqué en arabe | « جهاز ملغى » | OK |

## F. Sans réseau (tests unitaires et revue)

| N° | Cas | Résultat attendu | Résultat obtenu |
|---|---|---|---|
| 24 | Nouvelle installation sur un seul PC (« Poste unique ou serveur ») | Accepté « Serveur », lié à « Caisse 1 », contrôle activé, aucun appairage | OK (`a_new_post_is_paired_then_approved_with_its_register`) |
| 25 | PC serveur réinstallé (nouvel identifiant), contrôle activé | Accepté tout seul au démarrage (appel local, sans adresse IP) ; un « serveur » venu du réseau reste « En attente » | **Corrigé** (`the_server_pc_sells_without_network_or_pairing`) : il restait bloqué sur l'écran d'appairage |
| 26 | Réseau sans routeur (adresses 169.254.x.x de Windows) | Le serveur affiche ces adresses (en dernier) | **Corrigé** : elles étaient écartées, l'écran disait « Aucune adresse réseau » |
| 27 | Magasin existant | Contrôle désactivé, anciens écrans sans identifiant acceptés, poste révoqué refusé | OK (`an_existing_shop_keeps_working_with_the_control_off`) |
| 28 | « Accepter automatiquement » | Nouveau poste accepté à l'arrivée, sans caisse | OK (`auto_accept_lets_new_posts_in_at_once`) |
