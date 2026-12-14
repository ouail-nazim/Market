# Scénarios de test — Réservations / commandes clients

Bases : copies de « Sacs & Accessoires Dalia » (sacs.db) et de la boucherie (boucherie.db), 14/12/2026, serveur de test 127.0.0.1:3142.
Comptes : admin (PIN 1234), gérant (2222), caissiers (1111 / 4444). Caisse 1 ouverte par la caissière (sacs) et par Moussa Kherfi (boucherie).
Écrans testés en FR et AR (RTL), 1366×860 et téléphone 390 px (Playwright). Bon de réservation 80 mm / A5 en FR et AR.
Hors ligne : aucun SMS, aucun service externe ; le client garde son bon imprimé.

Légende : **OK** = conforme · **Corrigé** = défaut trouvé et corrigé · **Manquant** = à décider / à faire.

## A. Prise de réservation

| N° | Rôle | Étapes | Résultat attendu | Résultat obtenu |
|---|---|---|---|---|
| 1 | Caissier | Réservations › Nouvelle réservation, rien saisi | Bouton « Enregistrer la réservation » grisé | OK |
| 2 | Caissier | « Autre client » Amel Test 0555 12 34 56 ; « + Article du magasin » Cabas David Jones Noir (6 500 DA) ; « + Article à commander » « Cabas taille XL rouge » 7 000 DA ; acompte 3 000 espèces | RES créée, bon imprimé, entrée d'espèces « Acompte réservation RES-0000x » sur la Caisse 1, fiche ouverte, garde = aujourd'hui + 7 j | OK |
| 3 | API | Article à commander sans prix | « Saisissez le prix convenu de chaque article à commander. » | OK (test unitaire) |
| 4 | API | Quantité 1,5 d'un article à la pièce | « Article vendu à l'unité : quantité entière seulement » | OK (test unitaire) |
| 5 | API | Prix convenu au-dessus du prix maximum légal | « Prix de vente au-dessus du prix maximum légal » | OK (test unitaire) |
| 6 | Caissier | Relier la ligne à commander à « Cabas … Bordeaux » (6 500 DA) en gardant 7 000 DA | Demande du PIN gérant « Modifier un prix en caisse » ; 2222 › enregistré | OK |
| 7 | Boucherie, caissier | « Mouton de l'Aïd (40-45 kg) » 75 000 DA + 2 kg « Collier d'agneau », acompte 20 000 espèces | RES-00001, total 79 000 DA, acompte 20 000, garde jusqu'au 27/12 (retrait 20/12 + 7) | OK |

## B. Suivi

| N° | Rôle | Étapes | Résultat attendu | Résultat obtenu |
|---|---|---|---|---|
| 8 | Caissier | « Marquer prête » | État « Prête », historique « État : Prête » | OK |
| 9 | Caissier | « Retrait du client » avec une ligne non reliée | Message « « Cabas taille XL rouge » n'est pas encore relié à un article… » | OK |
| 10 | Caissier | « Ajouter un acompte » carte | Pas d'entrée d'espèces ; « carte » refusée avec une caisse choisie | OK (test unitaire) |
| 11 | Tous | Indicateurs : « En attente », « À retirer aujourd'hui », « Expirées, acompte à décider », « Acomptes détenus » | Chiffres cohérents avec la liste ; clic = filtre | OK |
| 12 | Système | Garde passée sans acompte | Annulée seule, historique « Expirée sans acompte » ; avec acompte : reste « Expirée », compte dans « Expirées » | OK (test unitaire) |
| 13 | Tous | Recherche « XL » | Trouve la réservation par le texte de l'article à commander | OK |

## C. Retrait

| N° | Rôle | Étapes | Résultat attendu | Résultat obtenu |
|---|---|---|---|---|
| 14 | Caissier | Retrait RES (13 500 DA convenus, acompte 3 000), espèces, somme donnée 10 000 | « Le montant reçu ne couvre pas le reste à payer » | OK |
| 15 | Caissier | Même retrait, somme donnée 11 000 | Prix du jour plus bas sur le Bordeaux (6 500) appliqué ; total 13 000, acompte déduit 3 000, timbre 100, à encaisser 10 100, monnaie 900 ; état « Retirée » ; vente 13 100 DA | OK |
| 16 | Caissier | Rapport X après le retrait | Une vente de plus ; paiements « Bon d'achat » 3 000 (l'acompte) + espèces ; entrées d'espèces = l'acompte une seule fois | OK |
| 17 | API | Retrait par carte d'une réservation de 5 000 DA, acompte 1 500 espèces | 1 vente ; paiements voucher 1 500 + carte 3 500 ; X : sales_total 5 000, cash_in 1 500, espèces des ventes 0 ; compte de résultat : CA TTC 5 000, TVA 798,32 une fois ; stock −2 au retrait seulement | OK (test unitaire) |
| 18 | API | Retrait d'un mouton payé 60 000 d'avance, prix baissé à 55 000 | Vente 55 000 payée par l'acompte, 5 000 rendus de la caisse choisie, pas de timbre | OK (test unitaire) |
| 19 | API | Retrait rejoué | « Cette réservation est terminée » ; toujours une seule vente | OK (test unitaire) |

## D. Annulation

| N° | Rôle | Étapes | Résultat attendu | Résultat obtenu |
|---|---|---|---|---|
| 20 | Caissier | Annuler, « Garder l'acompte (3 000) » | Note « demande l'accord d'un gérant », PIN 2222, « Réservation annulée », acompte « Gardé par le magasin », pas de vente | OK |
| 21 | Caissier | Annuler, « Rendre l'acompte », Caisse 1 | Sortie d'espèces « Remboursement acompte réservation », acompte « Rendu au client » | OK |
| 22 | API | Rendre en espèces plus que le tiroir ne contient | « Pas assez d'espèces dans cette caisse », réservation toujours en attente | OK (test unitaire) |
| 23 | Boucherie | Caissier garde l'acompte du mouton sans PIN ; puis gérant | approval_required:reservation.cancel_keep_deposit ; gérant : acompte gardé, « Acomptes détenus » retombe à 0 | OK |

## E. Quantités réservées

| N° | Étapes | Résultat attendu | Résultat obtenu |
|---|---|---|---|
| 24 | 2 + 1 Basket 42 réservées (stock 3) | reserved_qty = 3, stock toujours 3, autre magasin 0 | OK (test unitaire) |
| 25 | Une annulée, une expirée | Réservé retombe à 2 puis 0 | OK (test unitaire) |
| 26 | Commande `reservation_reserved` (caisse / stock) | {product_id: quantité réservée} | OK |

## F. Affichage

| N° | Étapes | Résultat | Résultat obtenu |
|---|---|---|---|
| 27 | Liste, fiche, formulaire, retrait en arabe (desktop et 390 px) | Textes traduits, RTL, montants « 10 500,00 DA » lisibles, signe « − » de l'acompte bien placé | Corrigé (signe isolé en LTR) |
| 28 | Liste sur téléphone 390 px | Pas de défilement horizontal | Corrigé (colonne client limitée, en-têtes sur 2 lignes) |
| 29 | Console du navigateur | Pas d'erreur JS (seules les réponses 400 attendues : accord gérant, ligne non reliée) | OK |

## Manquant / à décider

- Intégration caisse et stock (affichage « réservé », alerte dernière unité non réservée) : à brancher par les modules caisse et stock (`crate::reservation::reserved_qty`).
- Acomptes détenus dans la zakat (autres dettes) et acomptes gardés dans le compte de résultat (autres produits) : à brancher dans reports.rs.
- Le mode « Bon d'achat » sert pour la part de la vente payée par l'acompte ; un mode « Acompte » dédié à la caisse serait plus clair dans le rapport Z.
