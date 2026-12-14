# Scénarios de test — Rapports et administration

Base : « Jannah Market » (copie de jannah-v2.db, 14/12/2026 : 73 731 tickets, 576 rapports Z, mars à décembre 2026). Postes : Caisse 1, Caisse 2, PC bureau, serveur.
Comptes : Mourad Haddad (admin, PIN 1234), Samira Boudiaf (gérante, 2222), Karim Mansouri (caissier, 1111),
Amina Cherif (caissière, 4444), Nadia Belkacem (magasinière, 3333).
Écrans parcourus automatiquement (Playwright) en FR et AR (RTL), thème clair et sombre, 1366×768, 1280×720 et téléphone 390×844 :
chaque onglet, période et filtre, sans erreur console, sans requête en échec, sans débordement horizontal.
Chiffres recoupés en SQL directement sur la base.

Légende du résultat : **OK** = conforme · **Corrigé** = défaut trouvé et corrigé pendant la campagne · **Manquant** = à décider / à faire.

## A. Tableau de bord

| N° | Rôle | Poste | Étapes | Résultat attendu | Résultat obtenu |
|---|---|---|---|---|---|
| 1 | Admin | PC bureau | Rapports › Tableau de bord, période « Cette année » | Indicateurs affichés en moins d'1 s | **Corrigé** : 1,8 s (3,2 s en debug). Une seule lecture des lignes alimente heures, jours et produits : 0,54 s |
| 2 | Admin | PC bureau | Comparer CA net, tickets, marge, retours avec le SQL | Égalité au centime | OK (63 648 254,72 DA, 73 731 tickets, marge 8 594 645,70 DA) |
| 3 | Gérante | PC bureau | Même écran en AR, thème sombre, 1366 | Lecture RTL correcte, montants lisibles | OK |
| 4 | Admin | Téléphone | Tableau de bord 390×844 en AR | Cartes sur 2 colonnes, pas de débordement | OK |
| 5 | Admin | PC bureau | Carte « Espèces attendues » | Espèces des caisses ouvertes | OK (17 097,56 DA, 1 caisse ouverte) |

## B. Ventes

| N° | Rôle | Poste | Étapes | Résultat attendu | Résultat obtenu |
|---|---|---|---|---|---|
| 6 | Admin | PC bureau | Ventes › Par jour / Par mois, toutes les périodes prédéfinies | Lignes + total cohérent | OK ; journal annuel 0,99 s → **0,36 s** (Corrigé) |
| 7 | Admin | PC bureau | Ventes › Par heure | Ventes par tranche horaire | **Corrigé** (ajouté) |
| 8 | Gérante | PC bureau | Ventes › Par caisse, puis Par caissier | Une ligne par caisse / caissier, total = somme | **Corrigé** (ajouté) ; recoupé en SQL : OK |
| 9 | Gérante | PC bureau | Clic sur la ligne « Karim Mansouri » | Filtre caissier appliqué, retour par jour | **Corrigé** (ajouté) |
| 10 | Admin | PC bureau | Périodes « Cette année », « L'an dernier » | Disponibles dans tous les rapports | **Corrigé** (ajoutées) |
| 11 | Admin | PC bureau | Exporter (Excel) | CSV avec libellés et ligne de total | **Corrigé** (pas de ligne de total, pas de libellé caisse/caissier) |
| 12 | Admin | Téléphone | Ventes en AR 390×844, choix « حسب أمين الصندوق » | Boutons de regroupement sur une ligne, défilables | **Corrigé** (boutons coupés sur 3 lignes) |

## C. Rapports Z et rapport journalier

| N° | Rôle | Poste | Étapes | Résultat attendu | Résultat obtenu |
|---|---|---|---|---|---|
| 13 | Admin | PC bureau | Liste des Z, « Ce mois-ci » | N°, date, caisse, caissier, total, espèces comptées, écart | OK ; colonne renommée « Espèces comptées » (**Corrigé**, « Total compté » ambigu) |
| 14 | Admin | Serveur | Recouper les 576 Z avec les ventes (net, TVA par taux, tickets, timbre) | 0 écart | OK |
| 15 | Admin | PC bureau | Z n° 576 › Imprimer A4 | Une page A4, en-tête société (NIF, RC, NIS, AI), TVA par taux, signatures | OK ; promotions affichées quand il y en a (**Corrigé**) |
| 16 | Admin | PC bureau | Z › Imprimer 80 mm | Ticket Z | OK |
| 17 | Gérante | PC bureau | Rapport journalier du 13/12/2026 en AR, imprimer | Colonnes par caisse + total, TVA, marge | **Corrigé** : les promotions manquaient (ventes brutes − remises ≠ net) ; table TVA trop large en AR (montants sans « DA », en-têtes « (DA) ») |

## D. État des recettes

| N° | Rôle | Poste | Étapes | Résultat attendu | Résultat obtenu |
|---|---|---|---|---|---|
| 18 | Admin | PC bureau | État des recettes, « Cette année », par mois | CA, TVA par taux, paiements, marge, détail mensuel | OK ; 0,97 s → **0,36 s** (Corrigé) |
| 19 | Admin | Serveur | Recouper chaque mois et la période en SQL | 0 écart | OK |
| 20 | Admin | PC bureau | Ligne « Promotions » | Ventes brutes − promotions − remises − retours = net | **Corrigé** : les promotions (294 856,14 DA) n'apparaissaient nulle part, les ventes brutes étaient déjà nettes de promo. Ajouté (écran, impression, CSV) |
| 21 | Admin | PC bureau | Imprimer A4 | Une page, signatures | OK |

## E. TVA (G50)

| N° | Rôle | Poste | Étapes | Résultat attendu | Résultat obtenu |
|---|---|---|---|---|---|
| 22 | Admin | PC bureau | Rapports › TVA (G50), « Cette année » | Par mois : CA HT 19/9/0 %, TVA collectée, timbre ; TVA déductible (réceptions validées, date facture), avoirs fournisseurs, crédit reporté, TVA à payer | **Corrigé** (rapport ajouté, 0,36 s) |
| 23 | Admin | Serveur | Recouper en SQL | Égalité | OK (collectée 7 364 532,24 DA ; déductible 6 357 393,02 DA ; à payer 1 009 419,22 DA) |
| 24 | Admin | PC bureau | Mois avec crédit (février : aucune vente) | Crédit reporté sur mars | OK (123 235,65 DA reportés) |
| 25 | Admin | PC bureau | Imprimer en FR et AR, CSV | Une page A4 lisible | **Corrigé** (tableau plus large que la page ; en-têtes AR qui se chevauchaient) |
| 26 | Gérante | PC bureau | Ouvrir TVA | Autorisé | OK |

## F. Produits

| N° | Rôle | Poste | Étapes | Résultat attendu | Résultat obtenu |
|---|---|---|---|---|---|
| 27 | Admin | PC bureau | Produits, « Cette année », tri, CSV | Meilleures ventes, marges | OK ; 0,32 s → 0,20 s |
| 28 | Admin | PC bureau | Produits dormants | Liste en moins d'1 s | **Corrigé** : 1,4 s → **0,03 s** (résultat identique) |

## G. Zakat

| N° | Rôle | Poste | Étapes | Résultat attendu | Résultat obtenu |
|---|---|---|---|---|---|
| 29 | Admin | PC bureau | Zakat : valeurs pré-remplies | Stock au coût, caisse, créances clients, dettes fournisseurs | OK, recoupé en SQL (stock 883 036,81 ; créances 136 023,88 ; dettes 4 876 865,87 DA) |
| 30 | Admin | PC bureau | Montant « Caisse » | Espèces réellement dans les tiroirs | **Corrigé** : ne prenait que le dernier comptage ; prend maintenant l'attendu des caisses ouvertes, sinon le dernier comptage de chaque caisse (96 992,56 DA) |
| 31 | Admin | PC bureau | Stock au prix de vente | Indication « au prix de vente HT » + bouton « Utiliser ce montant » (avis majoritaire : valeur marchande) | **Corrigé** (ajouté : 1 042 661,06 DA) |
| 32 | Admin | PC bureau | Date du calcul | Date hégirienne affichée, prochaine zakat un an hégirien plus tard (≈ 354 jours) | **Corrigé** (ajouté ; explications du hawl réécrites) |
| 33 | Admin | PC bureau | Nissab = 85 g × cours de l'or (23 500 DA/g) | 1 997 500 DA ; net < nissab → « pas de zakat » | OK |
| 34 | Admin | PC bureau | Enregistrer, historique, imprimer (FR / AR) | Historique avec date hégirienne, impression A4 | OK |
| 35 | Gérante | PC bureau | Ouvrir Zakat | Refusé (admin seulement) | OK (onglet absent, API refusée) |

## H. Administration

| N° | Rôle | Poste | Étapes | Résultat attendu | Résultat obtenu |
|---|---|---|---|---|---|
| 36 | Admin | PC bureau | Utilisateurs : créer, PIN, mot de passe, badge, magasins, désactiver | Enregistré, journalisé | OK |
| 37 | Admin | PC bureau | Rôles et droits : matrice oui / non / approbation, libellés FR et AR | Tous les droits libellés | OK ; renommer un rôle utilise `window.prompt` (**Manquant**, peut ne pas marcher dans Tauri) |
| 38 | Admin | PC bureau | Magasins et caisses : ajouter un magasin, une caisse | Créés | OK ; la caisse d'un nouveau magasin s'appelle « Caisse 1 » même en AR (**Manquant**) |
| 39 | Admin | PC bureau | Société : NIF / NIS / AI faux | Refus avec message clair | **Corrigé** : seul le NIF était contrôlé ; NIS (15 chiffres) et AI (11 chiffres) ajoutés, saisie limitée en longueur |
| 40 | Admin | PC bureau | Boutique et apparence : logo, couleur, thème | Appliqué partout | OK |
| 41 | Admin | PC bureau | Sauvegarde › « Sauvegarder maintenant » | Copie cohérente de la base dans `backups/`, liste, journalisée | **Corrigé** (ajouté ; 84,6 Mo, caisses non bloquées) |
| 42 | Admin | PC bureau | Sauvegarde dans un dossier (clé USB), dossier absent | Message « dossier introuvable » | **Corrigé** (ajouté) |
| 43 | Admin | PC bureau | Restaurer une sauvegarde | Depuis l'écran | **Manquant** : seule la marche à suivre est affichée |
| 44 | Admin | PC bureau | Journal d'audit : filtres action, utilisateur, dates | Filtrage rapide | **Corrigé** : ajout des filtres utilisateur / dates et des familles caisse, achats, zakat, sauvegarde… ; 0,21 s → 0,02 s |
| 45 | Admin | PC bureau | Détails d'une ligne du journal | Texte lisible (libellé : valeur, montants en DA, Oui/Non) | **Corrigé** (JSON brut) |
| 46 | Gérante | PC bureau | Administration | Journal d'audit seul ; utilisateurs, rôles, société, apparence, sauvegarde refusés (écran et API) | OK |
| 47 | Caissier / Magasinière | Caisse / PC | Menu | Ni Rapports ni Administration ; API refusée | OK |

## I. Premier lancement et coquille

| N° | Rôle | Poste | Étapes | Résultat attendu | Résultat obtenu |
|---|---|---|---|---|---|
| 48 | — | Serveur | Base vide : assistant, mots de passe différents | Message « Les deux mots de passe sont différents » | OK |
| 49 | — | Serveur | Assistant sans démo (FR) | Société, magasin, admin créés, connexion directe | OK (0,2 s) |
| 50 | — | Serveur | Assistant avec démo (AR) | 3 mois de ventes fictives | OK (28 496 tickets en 31 s, sans erreur) |
| 51 | Gérante | PC bureau | Session expirée côté serveur, puis clic | Retour à l'écran de connexion | OK |
| 52 | Gérante | PC bureau | Menu utilisateur › Déconnexion | Session supprimée côté serveur et navigateur | OK |
| 53 | Admin | PC bureau | Recharger la page (F5) | On reste dans l'application ouverte | **Corrigé** (retour systématique à la Caisse) |
| 54 | Tous | — | Langue FR/AR, thème clair/sombre depuis le menu | Appliqué immédiatement, mémorisé | OK |

## Performance (base de 74 000 tickets, build optimisé)

| Appel | Avant | Après |
|---|---|---|
| Tableau de bord, année / tout | 1,77 / 1,80 s | 0,54 / 0,54 s |
| Ventes (journal), année | 0,99 s | 0,36 s |
| État des recettes, année | 0,97 s | 0,36 s |
| Produits, année | 0,32 s | 0,20 s |
| Produits dormants | 1,36–1,43 s | 0,02–0,04 s |
| Journal d'audit filtré | 0,21 s | 0,01–0,03 s |
| TVA G50, année (nouveau) | — | 0,36 s |

Aucun index nécessaire.

## Points à décider

- D1. Les droits `accounting.view` / `accounting.edit` ne sont utilisés nulle part : retirés de l'écran des rôles ; à retirer de `PERMISSIONS` (auth.rs).
- D5. Données de démo : dettes fournisseurs très supérieures au stock (zakat toujours négative).

## J. Deuxième passe (restauration, charges, rôles, caisses)

| N° | Rôle | Poste | Étapes | Résultat attendu | Résultat obtenu |
|---|---|---|---|---|---|
| J1 | Admin | Bureau | Administration › Sauvegarde › Sauvegarder maintenant, puis changer le nom de la société | Sauvegarde listée | OK |
| J2 | Admin | Bureau | Restaurer cette sauvegarde avec un mauvais mot de passe | « Mot de passe incorrect », rien ne change | OK |
| J3 | Admin | Bureau | Restaurer avec le bon mot de passe | Copie « …-before-restore.db » faite avant ; message de fin ; « Recharger » ramène à la connexion ; nom de la société d'avant ; ancien jeton refusé ; « Restauration d'une sauvegarde » au journal d'audit | OK (base de 85 Mo, quelques secondes) |
| J4 | — | Test unitaire | Fichier qui n'est pas une base, nom hors du dossier (`../shop.db`) | « backup_invalid », « not_found » | OK (`restore_puts_a_backup_back…`) |
| J5 | Admin | Bureau | Rapports › État des recettes du mois avec 3 charges | Section « Charges » par catégorie, total, « Résultat (marge − charges) » ; colonnes Charges et Résultat par jour ; export Excel avec ces colonnes | OK |
| J6 | Admin | Bureau | État des recettes filtré sur une caisse | Pas de charges (elles sont du magasin, pas d'une caisse) | OK |
| J7 | Admin | Bureau | Zakat › Reprendre les chiffres | « Autres dettes à court terme » = charges à payer (30 000 DA) | OK |
| J8 | Admin | Bureau | Rôles › Renommer un rôle personnalisé (arabe) | Fenêtre de l'application (plus de `window.prompt`), nom enregistré | OK |
| J9 | Admin | Bureau | Magasins › Nouveau magasin en arabe | Sa première caisse s'appelle « صندوق 1 » ; « Ajouter une caisse » ouvre la même fenêtre | OK |
| J10 | Admin | Bureau | Rôles : droits `cash.take_over_active` et `pos.register_settings` | Libellés en français et en arabe | OK |
| J11 | Admin | Bureau | Rôles (FR, AR) : groupe « Charges » | « Voir les charges », « Saisir, payer ou annuler une charge » (« المصاريف ») au lieu de `expenses.view` / `expenses.edit` ; « Voir ses propres rapports Z (menu Rapports) » | OK |
| J12 | Admin | Bureau | Une réparation livrée ce jour (main-d'œuvre 1 500 DA, pièce 180 DA, coût 125,87 DA) ; État des recettes « Ce mois-ci » (FR, AR) | Bloc « Réparations SAV livrées (1) » : 1 500,00 / 180,00 / −125,87 / marge SAV 1 554,13 DA ; « Résultat (marges ventes et SAV − charges) » = marge brute + marge SAV − charges (401 490,18 + 1 554,13 − 354 500 = 48 544,31 DA) ; filtré sur une caisse : pas de bloc SAV | OK |
