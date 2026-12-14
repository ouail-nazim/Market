# Scénarios de test — Achats (fournisseurs) et Clients

Base : « Jannah Market » (copie de jannah-v2.db, 14/12/2026). Postes : PC bureau (admin, gérante), Caisse 1 (session de Karim ouverte depuis 08:00).
Comptes : Mourad Haddad (admin, demo1234 / PIN 1234), Samira Boudiaf (gérante, 2222), Karim Mansouri (caissier, 1111),
Amina Cherif (caissière, 4444), Nadia Belkacem (magasinière, 3333).
Écrans testés en FR et AR (RTL), thème clair et sombre, 1366×768 et 1280×720. Impressions A4 rendues en PDF et relues.
Chaque solde a été recalculé en SQL sur la copie de la base.

Légende : **OK** = conforme · **Corrigé** = défaut trouvé et corrigé · **Ajouté** = fonction ajoutée · **Manquant** = à décider / à faire.

## A. Fournisseurs

| N° | Rôle | Poste | Étapes | Résultat attendu | Résultat obtenu |
|---|---|---|---|---|---|
| 1 | Admin | Bureau | Fournisseurs › liste, 1280×720 menu ouvert | Toutes les colonnes visibles, solde et badge « En retard » lisibles | **Corrigé** : la colonne Solde dû était coupée (tableau plus large que l'écran) ; les noms passent maintenant à la ligne |
| 2 | Admin | Bureau | Comparer le solde de chaque fournisseur avec SQL (départ + réceptions validées − retours − avoirs − paiements) et avec la fin du relevé | Les 3 valeurs égales | OK (9 fournisseurs, total dû 4 876 865,87 DA) |
| 3 | Admin | Bureau | Nouveau fournisseur sans nom | Bouton Enregistrer grisé | OK |
| 4 | Admin | Bureau | Nouveau fournisseur au nom d'un existant (casse différente) | « Un fournisseur porte déjà ce nom » | OK |
| 5 | Admin | Bureau | Délai de paiement 400 jours | « Délai de paiement invalide (0 à 365 jours) » | **Corrigé** : le message affiché était « Jours incorrects » (code d'erreur partagé avec les promotions) |
| 6 | Admin | Bureau | NIF « 1234 », NIS de 13 chiffres, AI de 12 chiffres | Message clair par identifiant | **Ajouté** : NIF 15 ou 20 chiffres, NIS 15, AI 11, espaces retirés à l'enregistrement |
| 7 | Admin | Bureau | Dette de départ « abc » | Message « Montant invalide », rien n'est enregistré | **Corrigé** (devenait 0 DA sans prévenir) |
| 8 | Magasinière | Bureau | Modifier la dette de départ d'un fournisseur | Champ grisé (il faut le droit de payer) | OK |
| 9 | Admin | Bureau | Fiche en arabe : NIF, RC, téléphone | Chiffres et RC dans le bon ordre | **Corrigé** : le RC s'affichait « B 14 16/00-0042924 » ; champs NIF/RC/NIS/AI en gauche-à-droite |
| 10 | Admin | Bureau | Onglets de la fiche : Informations, Articles, Achats, Paiements, Avoirs, Factures scannées, Relevé (FR/AR, clair/sombre) | Aucune erreur console, tableaux lisibles | OK |
| 11 | Admin | Bureau | Relevé › Imprimer (A4, FR puis AR) | En-têtes magasin et fournisseur avec NIF/RC/NIS/AI, solde final = solde de la fiche | OK (Boissons Ifri : 396 350,80 DA) ; **Corrigé** en AR : téléphones et RC imprimés à l'envers (« 60 40 20 023 ») |

## B. Commandes fournisseur

| N° | Rôle | Poste | Étapes | Résultat attendu | Résultat obtenu |
|---|---|---|---|---|---|
| 12 | Admin | Bureau | Commandes › Nouvelle commande › Hygiène Plus › « Suggérer une commande » | Articles sous le minimum proposés, arrondis au colis | OK (1 article, 49 u.) |
| 13 | Admin | Bureau | Imprimer le bon de commande (brouillon) | Bon A4 enregistré puis imprimé : n°, date, délai, réf. fournisseur, code-barres, PU HT, TVA, totaux HT/TVA/TTC, signatures | OK (n° 12, 7 080,00 DA TTC) |
| 14 | Admin | Bureau | « Marquer comme envoyée » | État Envoyée, lignes figées | OK |
| 15 | Admin | Bureau | Réceptionner 20 sur 49, valider | Commande « Reçue en partie » (20/49) | OK |
| 16 | Admin | Bureau | Réceptionner à nouveau | Réception préremplie avec le reste (29), validée → « Reçue » | OK |
| 17 | Admin | Bureau | Réceptionner ou annuler une commande reçue | « Cette commande est déjà reçue ou annulée » | OK |

## C. Paiements, avoirs, dettes

| N° | Rôle | Poste | Étapes | Résultat attendu | Résultat obtenu |
|---|---|---|---|---|---|
| 18 | Admin | Bureau | Dettes et paiements › Payer (Frais Djurdjura) › Espèces | Choix « L'argent sort de : Coffre ou banque / Caisse 1 · Karim Mansouri · 17 097,56 DA en caisse » | **Ajouté** |
| 19 | Admin | Bureau | Source Caisse 1, montant 999 999 DA | « Pas assez d'espèces dans cette caisse », rien n'est enregistré | **Ajouté** |
| 20 | Admin | Bureau | Source Caisse 1, 1 500 DA | Paiement enregistré, date forcée à aujourd'hui, sortie de caisse « Paiement fournisseur : Frais Distribution Djurdjura (P-1010) » sur la session de Karim (rapport X/Z), « Pris dans Caisse 1 » dans la liste | **Ajouté** (vérifié en SQL : cash_movement out 1 500 DA) |
| 21 | Admin | Bureau | Annuler ce paiement, caisse encore ouverte | Entrée de caisse de 1 500 DA « Annulation paiement fournisseur… », message « l'argent est remis dans la caisse » | **Ajouté** |
| 22 | Admin | Bureau | Annuler un paiement pris dans une caisse déjà clôturée | Paiement annulé, message : remettre l'argent par une entrée de caisse | **Ajouté** (test unitaire) |
| 23 | Admin | Bureau | Paiement espèces « Coffre ou banque » | Aucun mouvement de caisse | OK |
| 24 | Gérante | Bureau | Même paiement depuis la caisse | Autorisé (droits purchase.pay + cash.movement) | OK |
| 25 | Magasinière / caissier | — | Appel direct de la liste des caisses ou d'un paiement | « forbidden » ; boutons Payer / Annuler absents | OK |
| 26 | Admin | Bureau | Chèque sans numéro | « Le numéro du chèque ou du virement est obligatoire » | OK |
| 27 | Admin | Bureau | Nouvel avoir 12 000 DA HT, TVA 19 % (Boissons Ifri) | TTC 14 280 DA, dette diminuée, ligne « Avoir » dans le relevé et le registre | OK |
| 28 | Admin | Bureau | Dettes et paiements › « Dettes par ancienneté des factures » | Par fournisseur : 0-30, 31-60, 61-90, plus de 90 jours, plus ancienne facture ; total = total dû | **Ajouté** (total 4 876 865,87 DA = total dû) |
| 29 | Admin | Bureau | Registre des achats › décembre › Imprimer / CSV | HT, TVA 9 %, TVA 19 %, timbre, TTC par facture, avoirs en négatif | OK à l'écran (62 documents, 2 602 268,31 DA TTC ; impression et CSV non relus) ; à 1280 px le registre défile de 58 px (voulu : largeur mini 860 px) |

## D. Clients et carnet de crédit

| N° | Rôle | Poste | Étapes | Résultat attendu | Résultat obtenu |
|---|---|---|---|---|---|
| 30 | Admin | Bureau | Comparer en SQL : solde de chaque client = somme du carnet ; points = somme des mouvements de points ; ventes à crédit = mouvements « vente/retour » | Égalités | OK (0 écart ; 1 903 372,81 DA de ventes à crédit des deux côtés) |
| 31 | Admin | Bureau | Liste des clients à 1280×720 | Colonne « Doit » et bouton « Encaisser un versement » visibles | **Corrigé** (bouton coupé) |
| 32 | Admin | Bureau | Nouveau client Entreprise sans NIF, puis NIF « 1234 » | « Le NIF du client est obligatoire », puis « NIF incorrect : 15 ou 20 chiffres » | OK / **Ajouté** |
| 33 | Admin | Bureau | Carte de fidélité déjà donnée | « Cette carte de fidélité est déjà donnée à un autre client » | OK |
| 34 | Admin | Bureau | Plafond « abc » | Message « Plafond incorrect » | **Corrigé** (devenait « pas de plafond » sans prévenir) |
| 35 | Admin | Bureau | Corriger le carnet : 0 DA, puis date future, puis 5 000 DA « Carnet papier » au 01/09/2026 | Refus, refus, puis ligne de départ datée | OK |
| 36 | Admin | Bureau | Versement 2 000 DA chèque puis 9 000 DA virement | Solde −6 000 DA (avance), client dans le filtre « Avances » | OK |
| 37 | Admin | Bureau | Carnet de crédit › À relancer / Dettes par ancienneté, FR/AR sombre | 4 clients à relancer ; 0-30 : 99 377,20 · 31-60 : 499,73 · +60 : 36 146,95 DA | OK ; **Corrigé** : téléphones à l'envers en arabe |
| 38 | Admin | Bureau | Fiche Amel Bensalem › Imprimer le relevé | Relevé A4, solde final 15 599,44 DA = « Doit » | OK |
| 39 | Admin | Bureau | Dates en arabe (relevé, factures) | jj/mm/aaaa lisible | **Corrigé** (affiché « 2026/12/14 » à l'envers) |

## E. Fidélité et promotions

| N° | Rôle | Poste | Étapes | Résultat attendu | Résultat obtenu |
|---|---|---|---|---|---|
| 40 | Admin | Bureau | Fidélité et réglages : montant pour 1 point vide | « Réglages incorrects » | OK |
| 41 | Admin | Bureau | Retirer 10 points à un client qui en a 0 ; ajuster sans motif | « pas assez de points », « motif obligatoire » | OK |
| 42 | Admin | Bureau | Promotions : -150 %, 0 %, dates inversées, heure de début seule, aucun article, achetez 2 + 0 offert, lot de 1 | Refus avec message | OK |
| 43 | Admin | Bureau | Pourcentage « abc » | « Offre incorrecte » | **Corrigé** (envoyait une valeur vide, message technique) |
| 44 | Admin | Bureau | Créer pourcentage, montant, 3 pour 2, lot de 3 à 500 DA | Enregistrées, visibles dans la liste avec leur état | OK |
| 45 | Admin | Bureau | Ouvrir l'onglet Promotions | Liste affichée | OK, mais 0,85 s de chargement (calcul « remise donnée » sur 74 000 tickets, catalog.rs) |

## F. Factures clients

| N° | Rôle | Poste | Étapes | Résultat attendu | Résultat obtenu |
|---|---|---|---|---|---|
| 46 | Admin | Bureau | Factures › ticket 72748 (SARL Bureau Tarik) › Faire la facture | Facture n° 2026/00002 : NIF/RC/NIS/AI des deux parties, détail HT, remises, TVA par taux, TTC, somme en lettres, mode de paiement | OK (3 804,00 DA, « Trois mille huit cent quatre dinars algériens ») ; **Corrigé** : « Capital social : 1 000 000 DA DA » |
| 47 | Admin | Bureau | Même ticket une 2e fois | Même numéro réimprimé | OK |
| 48 | Admin | Bureau | Facture en arabe | Mise en page RTL, chiffres et identifiants lisibles | **Corrigé** (téléphones, capital, dates à l'envers) ; la somme en lettres reste en français |
| 49 | Caissier + gérante | Caisse 1 | Retour de 2 bouteilles du ticket facturé 72748, puis Factures › ticket du retour 73851 | Facture d'avoir n° 2026/00004 « Avoir sur la facture n° 2026/00002 », montants négatifs, « Net à rembourser », somme en lettres positive, badge « Avoir » dans la liste | **Ajouté** (avant : impossible, la facture restait sans avoir) |
| 50 | Admin | Bureau | Factures › ticket de retour d'un ticket non facturé (72424) | Refus clair | OK |

## Restes et points à décider

- **Fait** : « payer à la livraison » sur une réception propose « L'argent sort de : Coffre ou banque / Caisse … » (écran de réception) ; `receipt_validate` demande alors aussi « Entrée ou sortie d'espèces » et refuse un montant au-delà du tiroir (test `receipt_paid_at_delivery_from_a_till`).
- **Manquant (catalog.rs)** : liste des promotions lente (0,85 s) ; magasin inconnu sur une promotion → erreur SQL brute.
- **À décider** : un retour d'un ticket payé à crédit est remboursé en espèces (vu sur 73851) — logique de la caisse.

## G. Deuxième passe (numérotation annuelle, somme en arabe, charges, versements au bureau)

| N° | Rôle | Poste | Étapes | Résultat attendu | Résultat obtenu |
|---|---|---|---|---|---|
| 51 | Admin | Bureau | Factures › ticket 72748 sur une base où la dernière facture 2026 est la n° 1 | Facture 2026/00002 (l'année continue après son plus grand numéro) | OK |
| 52 | — | Test unitaire | Facture le 31/12/2026, puis une autre et un avoir le 01/01/2027 (horloge `db::set_clock`) | 2026/00009 puis 2027/00001 et avoir 2027/00002 ; la facture 2026 garde son numéro à la réimpression | OK (`invoice_numbers_restart_each_year`) |
| 53 | Admin | Bureau | Facture ou avoir imprimé en arabe | Somme en lettres arabe : « ثلاثة آلاف وثمانمائة وأربعة دنانير جزائرية » | OK ; formes vérifiées par test (0, 1, 2, 11, 100, 1 000 000, 1 234 567,89 DA, centimes) |
| 54 | Admin | Bureau | Fiche client › Ventes : badge de facture | « Facture n° 2026/00002 » (année de la facture) | OK |
| 55 | Gérante | Bureau | Fournisseurs › Charges › Nouvelle charge : électricité 4 500 DA « à payer » | Ligne « À payer », KPI « Charges à payer » 4 500 DA | OK |
| 56 | Gérante | Bureau | Payer cette charge › Espèces › Coffre | Ligne « Coffre », à payer 0 | OK |
| 57 | Gérante | Bureau | Nouvelle charge : transport 800 DA › Espèces › Caisse 1 ouverte | Sortie de caisse « Charge : transport (E-n) » sur la session, tiroir −800 DA ; date forcée à aujourd'hui | OK |
| 58 | Gérante | Bureau | Annuler la charge prise dans la caisse ouverte | L'argent revient (entrée de caisse) ; caisse clôturée → message « remettez l'argent » | OK (test `expenses_from_a_till_or_unpaid…`) |
| 59 | Gérante | Bureau | Charge de 0 DA, catégorie inconnue, plus que le tiroir, date passée depuis une caisse | Refus avec message | OK |
| 60 | Admin | Bureau | Clients › Carnet de crédit › Encaisser un versement › Espèces › Caisse 1 | Le tiroir de Caisse 1 augmente du versement (16 297,56 → 16 397,56 DA pour 100 DA) | OK |
| 61 | Admin | Bureau | Promotions › Nouvelle › cible « Article et ses variantes » › « lait » | Badge « Article et ses variantes · Chocolat au lait 100 g » | OK |
| 62 | Admin | Bureau | Réception validée avec un prix de vente au-dessus du prix maximum de la variante (article sans maximum) | « sale_above_max_price » | OK (test `receipt_fills_the_catalogue…`) |
