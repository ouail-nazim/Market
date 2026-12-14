# Scénarios de test — Caisse

Base : « Jannah Market » (copie de jannah-v2.db, 14/12/2026). Postes : Caisse 1, Caisse 2.
Comptes : Mourad Haddad (admin, PIN 1234), Samira Boudiaf (gérante, 2222), Karim Mansouri (caissier, 1111),
Amina Cherif (caissière, 4444), Nadia Belkacem (magasinière, 3333).
Écrans testés en FR et AR (RTL), thème clair et sombre, 1366×768, 1280×720 et téléphone 390×844.

Légende du résultat : **OK** = conforme · **Corrigé** = défaut trouvé et corrigé pendant la campagne · **Manquant** = à décider / à faire.

## A. Connexion et ouverture

| N° | Rôle | Poste | Étapes | Résultat attendu | Résultat obtenu |
|---|---|---|---|---|---|
| 1 | Caissière (Amina) | Caisse 2 | Écran de connexion, clic sur « Amina Cherif », taper 4444 sur le **clavier physique** (AZERTY, rangée du haut sans Maj) puis Entrée | Les 4 points se remplissent, connexion | **Corrigé** : avec un clavier AZERTY (et pavé numérique sans Verr. Num, ou chiffres arabes ٠-٩) les touches ne donnaient pas de chiffre, le code ne s'écrivait pas. La touche est lue par sa position (`Digit1`, `Numpad1`). |
| 2 | Caissière | — | Taper le PIN très vite puis Entrée aussitôt | Aucun chiffre perdu, le PIN envoyé est complet | **Corrigé** (le PIN était lu sur l'état affiché, pas sur la dernière frappe) |
| 3 | Caissière | — | Sur le pavé PIN, appuyer sur Échap | Retour à la liste des utilisateurs | **Corrigé** (ajouté) |
| 4 | Caissier | — | PIN faux | Message « code incorrect », PIN effacé | OK |
| 5 | Caissière | Caisse 2 | Ouverture : Caisse 2 présélectionnée (seule libre), comptage 2×1000 + 4×500 + 10×100 | Total compté 5 000,00 DA, « Ouvrir la caisse » | OK |
| 6 | Caissière | Caisse 2 | Comptage au clavier : taper un nombre, Entrée passe à la coupure suivante, Entrée sur la dernière valide | Ouverture / clôture sans souris | **Corrigé** (Entrée ne faisait rien) |
| 7 | Gérante (Samira) | Caisse 1 | Caisse 1 « Ouverte par Karim » (oubliée depuis 08:00) → clic, compter 12×1000, « Reprendre la caisse » | Z de la session de Karim (à son nom, « clôturée par Samira »), écart affiché, nouvelle session de Samira avec ce fond | OK (Z : attendu 17 097,56 / compté 12 000 / écart −5 097,56) |
| 8 | Caissier (Karim) | Caisse 1 | Tenter de reprendre la Caisse 1 ouverte par Samira (active) | Le comptage avec écart demande le PIN du gérant ; une caisse en cours d'utilisation (activité < 30 min) demande en plus l'accord d'un responsable pour la reprise | OK (D1 traité : scénarios 60–63) |
| 9 | Caissier (Karim) | Caisse 2 | Ouvrir la Caisse 2 pendant que Samira tient la Caisse 1 | Les deux caissiers vendent en parallèle, chacun sur sa caisse | OK |
| 10 | Magasinière (Nadia) | — | Connexion | Pas de menu Caisse | OK |

## B. Vente

| N° | Rôle | Poste | Étapes | Résultat attendu | Résultat obtenu |
|---|---|---|---|---|---|
| 11 | Caissière | Caisse 2 | Scanner 6131009000419 (café 250 g) deux fois | 1 ligne ×2, promo « -10 % sur le café » −80 DA, 720 DA | OK |
| 12 | Caissière | Caisse 2 | Scanner le code pack 6131013500646 | Lait Candia ×6, 960 DA | OK |
| 13 | Caissière | Caisse 2 | Scanner l'étiquette balance 2100201004505 | Olives vertes 0,450 kg, 270 DA, poids non modifiable | OK |
| 14 | Caissière | Caisse 2 | Scanner l'étiquette prix 2300501005404 | Dattes 540 DA (0,600 kg à 900 DA/kg) | OK |
| 15 | Caissière | Caisse 2 | Scanner 3 fois le yaourt Soummam Fraise | Promo « 3 pour 2 » : 50 DA | OK |
| 16 | Caissière | Caisse 2 | 3 yaourts de parfums différents | La promo « 3 pour 2 » s'applique sur l'ensemble des yaourts | **Manquant** : la promo est calculée par ligne, les parfums ne se cumulent pas (moteur des promotions, hors périmètre caisse) |
| 17 | Caissière | Caisse 2 | Scans enchaînés sans pause (douchette rapide, réseau lent) | Chaque code donne sa ligne, aucun code mélangé | **Corrigé** : le champ était vidé à la réponse du serveur, effaçant le début du code suivant ; il est vidé dès Entrée |
| 18 | Caissière | Caisse 2 | Code inconnu 9999999999999 | Message « Code … introuvable », champ vidé pour le scan suivant | **Corrigé** (le code restait dans le champ et se collait au scan suivant) |
| 19 | Caissière | Caisse 2 | `3*6131009000426` | Café 500 g ×3, promo −234 DA | OK |
| 20 | Caissière | Caisse 2 | `99999*6131009000419`, ou code-barres tapé dans la fenêtre Quantité (F2) | Refus : « Quantité trop grande (10 000 au plus) » | **Corrigé** : le serveur acceptait 6 131 009 000 419 cafés (ticket de 3·10¹⁴ DA, droit de timbre absurde) |
| 21 | Caissière | Caisse 2 | Taper « tomat » : liste de 3 résultats, ↑/↓ puis Entrée | Le résultat surligné est ajouté (tomates → fenêtre de pesée) | **Corrigé** (↑↓ ne parcouraient pas la liste ; ajouté) |
| 22 | Caissière | Caisse 2 | Pesée : taper 1,25 (ou 1.25) puis Entrée | 1,250 kg × 120 = 150 DA | OK |
| 23 | Caissière | Caisse 2 | Ticket long (10 lignes) | La ligne ajoutée reste visible (défilement) | **Corrigé** |
| 24 | Caissière | Caisse 2 | Stock affiché dans la recherche | « Stock 67,216 » | **Corrigé** (« 67.21599999999998 ») |
| 25 | Caissière | Caisse 2 | F3 remise ligne 50 DA | Remise appliquée sans gérant (droit « oui » du caissier dans cette base) | OK |
| 26 | Caissière | Caisse 2 | F5 prix 150 DA → PIN 1111 (caissier) puis 2222 (gérante) | Premier refusé, second accepté, prix barré affiché | OK |
| 27 | Caissière | Caisse 2 | Suppr sur une ligne → PIN gérante ; puis Suppr sur une 2ᵉ ligne | Chaque suppression demande le gérant | **Corrigé** : après une approbation, toutes les suppressions et l'annulation du ticket passaient sans gérant (risque de fraude) |
| 28 | Caissière | Caisse 2 | Fenêtre d'approbation : Échap | Seule l'approbation est annulée (« Action annulée »), la fenêtre de paiement dessous reste | **Corrigé** (Échap n'avait pas d'effet / fermait aussi la fenêtre dessous) |
| 29 | Caissière | Caisse 2 | F6 remise ticket 20,5 | Sous-total 100, remise −20,50, à payer 79,50 | OK |
| 30 | Caissière | Caisse 2 | « Annuler le ticket » → Entrée → PIN gérante | Ticket vidé, comptée dans « Tickets annulés » du Z | OK |
| 31 | Caissière | Caisse 2 | Le message d'erreur précédent reste affiché après une action réussie | Le message disparaît | **Corrigé** |

## C. Clients, fidélité, crédit

| N° | Rôle | Poste | Étapes | Résultat attendu | Résultat obtenu |
|---|---|---|---|---|---|
| 32 | Caissière | Caisse 2 | Scanner la carte 2990000000224 | Cliente Naima Guerroudj, solde, plafond, points | OK |
| 33 | Caissière | Caisse 2 | Café 500 g (702 DA), F9, F8 Points, Entrée, F9 | Payé en points : 702 points retirés, aucun point gagné | OK (2 807 → 2 105) |
| 34 | Caissière | Caisse 2 | F4, « Amel Ben », Entrée (cliente au-delà du plafond), café 1 kg, F6 Crédit, Entrée, F9 | Bandeau « plafond dépassé », PIN demandé ; gérante 2222 acceptée (son rôle = « Oui » depuis D5), admin 1234 accepté | OK (D5 traité : scénarios 68–69) |
| 35 | Caissière | Caisse 2 | « Versement client » → Naima → 5 000 DA espèces | Dette réduite, versement dans le tiroir du X | OK |
| 36 | Caissier | Caisse 2 | F4 → « + Nouveau client » | Client créé avec nom et téléphone puis choisi | OK |

## D. Paiement

| N° | Rôle | Poste | Étapes | Résultat attendu | Résultat obtenu |
|---|---|---|---|---|---|
| 37 | Caissier | Caisse 2 | F9 puis taper aussitôt 2000 et F9 | Le montant va dans « Reçu du client », rendu affiché | **Corrigé (grave)** : le champ n'avait pas le focus ; le montant tapé partait dans le champ de scan derrière la fenêtre (et Entrée y lançait une recherche). Vente enregistrée sans rendu calculé |
| 38 | Caissier | Caisse 2 | Espèces : reçu < dû | Refus « montant reçu insuffisant » | OK |
| 39 | Caissier | Caisse 2 | Montant exact / boutons 400, 500, 1000, 2000 | Rendu juste | OK |
| 40 | Caissier | Caisse 2 | Mixte : F3 carte 1000 + espèces | Carte plafonnée au reste, droit de timbre sur la seule part espèces | OK |
| 41 | Caissier | Caisse 2 | F10 (espèces sans rendu) café 360 DA | Ticket 365 DA (timbre 5 DA minimum) | OK |
| 42 | Caissier | Caisse 2 | Coupure réseau au moment de F9 puis retour | « Le serveur ne répond pas », le panier reste ; nouvel essai = un seul ticket (même uid) | OK |
| 43 | Caissier | Caisse 2 | Placeholder du montant | « 2 366,00 » (virgule) | **Corrigé** (« 2366.00 ») |

## E. Tickets en attente, retours, tiroir

| N° | Rôle | Poste | Étapes | Résultat attendu | Résultat obtenu |
|---|---|---|---|---|---|
| 44 | Caissière | Caisse 2 | F7 mettre en attente, nouveau ticket, F8 → reprendre | Refus tant que le panier n'est pas vide ; reprise ensuite avec remises/prix | OK |
| 45 | Caissière | Caisse 2 | Remboursement → n° 73854 (vente à crédit) → « Tout » → valider → PIN gérante | Défaut « Sur le carnet », 1 422 DA retirés du carnet | OK |
| 46 | Caissier | Caisse 2 | Remboursement au-delà de la quantité vendue | Refus | OK |
| 47 | Caissière | Caisse 2 | Entrée/sortie : sortie 1 500 « Achat sacs » → PIN gérante | Enregistré ; montant vide ou « abc » → « Le montant doit être positif » | OK |
| 48 | Caissière | Caisse 2 | Ouvrir le tiroir | PIN gérante, compté dans le Z | OK |

## F. Rapports et impression

| N° | Rôle | Poste | Étapes | Résultat attendu | Résultat obtenu |
|---|---|---|---|---|---|
| 49 | Caissière | Caisse 2 | Rapport X | Sans « Attendu » (clôture à l'aveugle) ; chiffres = SQL (4 tickets, 2 568,50 ventes, −1 422 retours, remises 70,50, timbre 5) | OK |
| 50 | Caissière | Caisse 2 | Clôturer (désactivé tant que le panier n'est pas vide), comptage 4×2000 au clavier | Écart −865 > seuil 200 DA : PIN gérante ; Z n° 577 avec « Écart approuvé par Samira » | OK |
| 51 | Caissière | Caisse 2 | Z : détail du comptage | Lignes « 4 × 2 000,00 DA » sur le Z | **Corrigé** (ajouté ; seul le total compté était imprimé) |
| 52 | Caissier | Caisse 2 | Ticket 80 mm (FR) : vente avec promos, pesée, client fidélité | En-tête NIF/RC/NIS/AI, promos, droit de timbre, rendu, points, reste dû, TVA par taux | OK ; **Corrigé** : poids « 0.600 » → « 0,600 », montants coupés sur 2 lignes (« − 25,00 / DA ») |
| 53 | Caissier | Caisse 2 | Ticket 80 mm (AR) | RC, dates, points lisibles dans l'ordre | **Corrigé** : en arabe le RC, la date et « +9 / −0 » étaient inversés (isolement bidi) |
| 54 | Caissier | Caisse 2 | Réimprimer | Boîte d'impression ouverte avec le dernier ticket | OK |
| 55 | Caissier | — | Promo affichée en arabe | Nom de promo (saisi en français) lisible | **Corrigé** (« sur le café % 10- ») |

## G. Affichage

| N° | Rôle | Poste | Étapes | Résultat attendu | Résultat obtenu |
|---|---|---|---|---|---|
| 56 | Caissier | — | 1366×768 / 1280×720, FR/AR, clair/sombre | Pas de débordement horizontal, fenêtre de paiement entière | OK (la barre du haut passe sur 2 lignes à 1366 et 1280) |
| 57 | Caissier | — | Téléphone 390×844 | Quantité et total de chaque ligne visibles | **Corrigé** (le tableau débordait, total et « + » hors écran) |
| 58 | Caissier | — | Article à numéro de série (IMEI) | La fenêtre de série ne s'ouvre pas pour un article normal | OK (pas d'article suivi par série dans cette base) |
| 59 | Tous | — | Console navigateur | Aucune erreur JS (seuls les 400 attendus : approbation demandée) | OK |

## Points à décider / manquants

- **D1** Reprise de caisse : avec `cash.close_other = oui`, un caissier pouvait « reprendre » une caisse **activement utilisée**. **Traité** : une caisse utilisée dans les 30 dernières minutes demande le droit « Reprendre une caisse en cours d'utilisation par un autre » (caissier : Approbation) — scénarios 60–63.
- **D2** Le ticket ne s'imprime pas automatiquement après paiement (bouton « Réimprimer » = première impression). Option « impression automatique » par caisse ?
- **D3** Promotions « N pour M » par article et non par famille (scénario 16) : à traiter dans le moteur des promotions (catalogue).
- **D4** Versement client par carte/Edahabia à la caisse : non visible dans le X/Z (seules les espèces y figurent).
- **D5** Gérante : `pos.credit_over_limit` était à « approbation » ⇒ seul l'admin validait un dépassement de plafond. **Traité** : le gérant est à « Oui » (bases existantes mises à jour une fois) et approuve le dépassement d'un caissier — scénarios 68–69.
- **D6** Le compteur « N article(s) » compte les lignes, pas les unités.

## H. Reprise, impression, versements, plafond, prix maximum (lot du 14/12/2026)

Décisions D1, D2, D4, D5, D6 ci-dessus traitées par ce lot.

| N° | Rôle | Poste | Étapes | Résultat attendu | Résultat obtenu |
|---|---|---|---|---|---|
| 60 | Caissière (Amina) | Caisse 1 | Karim vient de se connecter (activité < 30 min). Choisir Caisse 1 « Ouverte par Karim » | Second message : « Karim … a utilisé cette caisse il y a moins de 30 minutes : l'accord d'un responsable est demandé » | OK |
| 61 | Caissière | Caisse 1 | Tiroir compté à 0, « Reprendre la caisse » → PIN de Samira (2222) | Une seule demande de PIN (reprise + écart). Z de Karim : « Écart approuvé par Samira », « Caisse en cours d'utilisation, reprise par Amina… » ; audit `cash.session_takeover` avec `in_use: true`, approuvé par Samira | OK |
| 62 | Caissière | Caisse 1 | Même reprise, PIN d'une autre caissière (1111) | Refus « code incorrect » | OK (test unitaire) |
| 63 | Caissière | Caisse 1 | Caisse oubliée : aucune activité depuis 30 min, ou ouverte la veille | Reprise sans PIN, comme avant | OK (test unitaire, horloge simulée) |
| 64 | Caissière | Caisse 1 | Vente `3*6131009000419` + étiquette 2100201004505 + pack 6131013500646, F10 | Panneau « À payer · 10 article(s) (3 ligne(s)) » (pesée = 1) ; la boîte d'impression s'ouvre seule ; ticket : « 10 article(s) (3 ligne(s)) » | OK |
| 65 | Caissière | — | Barre de la caisse | Pas de case « Ticket auto » (réservée au gérant/admin, droit `pos.register_settings`) | OK |
| 66 | Gérante (Samira) | Caisse 2 | AR, sombre. Décocher « طباعة تلقائية », vendre, puis « إعادة الطبع » | Pas d'impression après paiement ; « Réimprimer » imprime ; réglage gardé par caisse (`setting` `till_auto_print_2 = 0`) | OK |
| 67 | Caissière | Caisse 1 | « Versement client » 150 DA par Carte CIB, puis Rapport X | Bloc « Règlements clients par mode » : Carte CIB 150,00 DA, Total 150,00 ; « Versements clients » (espèces du tiroir) inchangé ; idem dans le Z | OK |
| 68 | Caissier (Karim) | Caisse 1 | Vente à crédit au-delà du plafond → PIN de Samira | Vente enregistrée ; audit `approval.granted` et `sale.create` (`credit_over_limit: true`) approuvés par Samira | OK |
| 69 | Gérante | Caisse 2 | Vente à crédit au-delà du plafond | Passe sans PIN (gérante = oui ; bases existantes mises à jour une fois au démarrage, un choix de l'admin fait ensuite est gardé) | OK |
| 70 | Admin (bureau, sans caisse) | — | Versement client espèces 500 DA vers « Caisse 1 · Karim » | Entrée sur la session de Karim : son X (versements clients), son tiroir attendu et le carnet augmentent de 500 DA | OK par l'API (`customer_payment` avec `session_id`) — écran client à brancher, voir note |
| 71 | Admin | — | Même versement par carte vers une caisse ; ou vers une caisse fermée | Refus `bad_payment` / `till_closed` ; sans caisse choisie : coffre/banque, aucune entrée de caisse | OK |
| 72 | Gérante | Caisse 2 | F5 Prix sur un article à prix maximum légal, prix au-dessus | Refus « Prix de vente au-dessus du prix maximum légal » ; au maximum : accepté | OK (test unitaire) |
| 73 | Admin | Caisse 2 | Vendre « Pose verre trempé » (service) + une coque, Espèces sans rendu ; puis rembourser le ticket | Ticket 1 111 DA ; badge « Service » dans la recherche ; la coque sort du stock (12 → 11), le service n'a aucun mouvement de stock, ni à la vente ni au remboursement | OK (FR et AR) |
| 74 | Admin | Caisse 2 | Client sans dette : 3 coques (3 609 DA) dont 2 700 DA à crédit, reste en espèces ; versement client 2 000 DA (dette 700 DA). Remboursement de 2 coques | Plus de choix « En espèces » : « la part à crédit est d'abord retirée du carnet ». 1 700 DA dépassent la dette → « Rendre 1 700 DA en espèces » ou « Garder 1 700 DA en avance sur le carnet » ; avance : 2 400 DA retirés du carnet, solde −1 700 DA | OK |
| 75 | Admin | Caisse 2 | AR. Même ticket, la dernière coque | Reste 300 DA de crédit, client en avance → « إعادة 300,00 DA نقدًا » : 1 200 DA rendus en espèces, carnet inchangé | OK |
| 76 | Caissier | Caisse 1 | Remboursement avec crédit au-delà de la dette | PIN d'un responsable pour `pos.refund_credit_excess` (cet accord vaut aussi pour le remboursement) ; dans la dette : seulement le PIN de `pos.refund` comme avant | OK (test unitaire) |

## I. Réglages de caisse et rapports du caissier (lot du 14/12/2026, soir)

| N° | Rôle | Poste | Étapes | Résultat attendu | Résultat obtenu |
|---|---|---|---|---|---|
| 77 | Admin | Bureau | Administration › « Caisse et timbre » (FR, puis AR) | Valeurs par défaut : sans droit jusqu'à 300 DA, tranche 100 DA, minimum 5 DA, paliers 30 000 / 1 DA et 100 000 / 1,5 DA, au-delà 2 DA ; écart accepté 200 DA ; exemples 360 → 5 DA, 2 366 → 24 DA, 45 000 → 675 DA | OK |
| 78 | Admin | Bureau | 1er palier à 100 DA, Enregistrer | « Les paliers doivent se suivre… », rien n'est enregistré | OK |
| 79 | Admin | Bureau | « Sans droit jusqu'à » 500 DA, Enregistrer ; à la caisse, 2 chocolats (360 DA) en espèces | « Enregistré. » ; droit de timbre 0 (5 DA avec 300 DA) ; audit « Réglages de caisse modifiés » | OK (devis de caisse, puis retour à 300 DA : 5 DA) |
| 80 | Admin | Bureau | Écart accepté 300 DA ; caissier clôture avec un écart de 300 DA | Clôture sans PIN | OK (test unitaire) |
| 81 | Caissier (Karim) | Caisse 1 | Menu « Rapports » (FR, AR) | Un seul onglet « Rapports Z » ; seulement ses Z (Z575, Z573…), sans bouton « Rapport journalier » ni filtres ; un Z s'ouvre et se réimprime | OK |
| 82 | Caissier | — | Appel direct d'un Z d'une autre personne ou du tableau de bord | « introuvable » / « forbidden » | OK (test unitaire) |
| 83 | Caissier | Caisse 1 | Réparation SAV : acompte 500 DA espèces dans Caisse 1, puis livraison (reste 1 180 DA) ; Rapport X | « Entrée » 1 680,00 DA ; l'attendu du tiroir les compte | OK |

## J. Échange à la caisse (lot du 14/12/2026, nuit) — base copie de « vetements »

| N° | Rôle | Poste | Étapes | Résultat attendu | Résultat obtenu |
|---|---|---|---|---|---|
| 84 | Caissière (Sabrina) | Caisse 1 | FR. Vente Hijab jersey Noir (F10). « Échange » → n° du ticket, Entrée, « Tout », « Continuer » ; scanner Hijab jersey Beige ; F9 ; Entrée ; PIN 2222 | Panneau « Échange sans différence 0,00 DA » ; message « Échange n° … enregistré : sans différence » ; ticket « ÉCHANGE n° … », « Ticket d'origine n° … », articles rendus −900, nouveaux 900, Différence 0, code-barres | OK |
| 85 | Caissière | Caisse 1 | FR. Hijab Noir (900) échangé contre Hijab mousseline (1 200) ; F9, F9 (espèces), PIN | « Le client paie 300,00 DA » ; Paiement sur la différence ; « 300,00 DA payés » ; pas de timbre (≤ 300 DA) | OK |
| 86 | Caissière | Caisse 1 | FR. Mousseline vendue à crédit à Amina Benyoucef, échangée contre un Hijab jersey ; F4 pendant l'échange | Client repris du ticket ; F4 : « Le client d'un échange est celui du ticket d'origine. » ; « Retiré du carnet du client 300,00 DA » ; « 300 DA retirés du carnet », pas d'espèces | OK |
| 87 | Caissière | Caisse 1 | AR, clavier seul (Tab jusqu'à « استبدال », Entrée, n°, Entrée, Tab « الكل », Tab « متابعة »…). Mousseline (1 200) → Hijab (900), F9, Entrée, PIN | « يُعاد للزبون 300,00 DA » ; « إعادة 300,00 DA نقدًا » ; écran « الباقي 300,00 DA » ; ticket « استبدال رقم … » | OK |
| 88 | Caissière | Caisse 1 | AR, clavier seul. Hijab → Mousseline, F9, 500 Entrée, PIN | « يدفع الزبون 300,00 DA » ; rendu 200,00 DA | OK |
| 89 | Caissière | Caisse 1 | Rapport X après ces échanges | Ligne « Échanges (n) » ; Bon d'achat net 0 ; les échanges comptent dans Tickets et Remboursements | OK (API x_report) |
| 90 | Admin | — | Échange avec somme à rendre gardée en avance, sans client | Refus « Pour garder la somme en avance, choisissez un client. » ; avec client : carnet −290 DA | OK (test unitaire) |
| 91 | Admin | — | Article à numéro de série rendu défectueux, échangé contre un autre numéro | Ancien IMEI « défectueux » (sorti du stock), nouveau « vendu » ; ticket : IMEI rendu et IMEI vendu ; vendre l'IMEI rendu refusé | OK (test unitaire) |
| 92 | Admin | — | Ticket à crédit : échange contre plus cher, différence à crédit ; puis client qui a tout payé, échange avec argent rendu | Nouveau crédit (droit `pos.credit_sale`, plafond) ; argent rendu sur un crédit payé : PIN `pos.refund_credit_excess` | OK (test unitaire) |
| 93 | Caissière | Caisse 1 | FR puis AR. Article réservé (Hijab mousseline Mauve, 4 en stock, 4 réservés) scanné | Message orange non bloquant « Article réservé pour un client : … (4 réservé(s), 0 libre(s) en stock). » ; la ligne est ajoutée. Recherche par nom : champ `reserved` | OK |
| 94 | Gérante | — | Rapport X/Z avec un retrait de réservation payé en partie par l'acompte | Ligne « Acompte déduit » au lieu de « Bon d'achat » pour l'acompte (`reservation_deposits`) | Code fait, non rejoué à l'écran (pas de retrait de réservation dans la base de test) |

