# Scénarios de test — SAV / Réparations

Base : « Phone Store » (copie de phone-store.db, 14/12/2026). Caisse 1 ouverte par Riad Mekki, Caisse 2 par Mourad Haddad.
Comptes : Mourad Haddad (admin, PIN 1234), Samir Bouzidi (gérant, 2222), Riad Mekki et Lina Saadi (vendeurs, 1111 / 4444),
Hakim Ferhat (magasinier, 3333). IMEI vendu sous garantie : 354129061000039.
Écrans testés en FR et AR (RTL), thème clair et sombre, 1366×800, 1280×860 et téléphone 390 px. Impressions 80 mm et A5 rendues et relues.
Tout fonctionne hors ligne (réseau local seul) : aucune recherche IMEI en ligne, aucun SMS ; le client est prévenu par le reçu imprimé.

Légende : **OK** = conforme · **Corrigé** = défaut trouvé et corrigé · **Ajouté** = fonction ajoutée · **Manquant** = à décider / à faire.

## A. Réception de l'appareil

| N° | Rôle | Poste | Étapes | Résultat attendu | Résultat obtenu |
|---|---|---|---|---|---|
| 1 | Gérant | Bureau | SAV / Réparations › Nouvelle réparation, enregistrer sans rien saisir | Bouton grisé tant que client, appareil et panne manquent | OK |
| 2 | Gérant | Bureau | IMEI 354129061000039 › Chercher | « Samsung Galaxy A06 64 Go Noir », Sous garantie, acheté le 10/01/2026, garantie jusqu'au 10/01/2027 ; marque et modèle préremplis ; case « Réparation sous garantie » cochée | OK |
| 3 | Vendeur | Caisse 1 | IMEI inconnu « 3560 0000 0000 001 » | Message « IMEI inconnu de la boutique », case garantie décochée, IMEI enregistré sans espaces | OK |
| 4 | Gérant | Bureau | Client existant : taper « Amina », choisir Amina Boukhalfa | Nom et téléphone affichés, bouton « Changer » | OK |
| 5 | Vendeur | Caisse 1 | Nouveau client : nom sans téléphone | Enregistrement refusé : « Choisissez un client ou saisissez son nom et son téléphone » | OK |
| 6 | Gérant | Bureau | Accessoires Chargeur + Coque + autre « Stylet », état, code de déverrouillage 1590, prix estimé 8 000, date promise, acompte 1 500 espèces › Enregistrer | Ticket SAV-00001 créé, reçu de dépôt imprimé, fiche ouverte | OK |
| 7 | Gérant | Bureau | Date promise dans le passé à la création | Le navigateur refuse la date | OK |
| 8 | Vendeur | Caisse 1 | Acompte 1 500 espèces à la création | Sa caisse (Caisse 1) présélectionnée ; entrée d'espèces « Acompte réparation SAV-00002 » sur sa session | OK (cash_movement 1 500,00 DA, session de Riad) |

## B. Suivi et historique

| N° | Rôle | Poste | Étapes | Résultat attendu | Résultat obtenu |
|---|---|---|---|---|---|
| 9 | Gérant | Bureau | Fiche SAV-00001 › boutons d'état | Seuls les changements permis : Diagnostic, Devis envoyé, Réparation, Irréparable, Annuler | OK |
| 10 | Gérant | Bureau | Diagnostic › Réparation (remarque « Écran à remplacer ») › Prêt | Badge d'état à jour ; historique : chaque étape avec utilisateur, date et remarque | OK |
| 11 | Admin | API | Passer « Reçu » directement à « Prêt » | Refus « Changement d'état impossible (received>ready) » | OK (test unitaire) |
| 12 | Gérant | Bureau | Modifier : main-d'œuvre, diagnostic du technicien, technicien | Montants recalculés, « Fiche modifiée » dans l'historique | OK |
| 13 | Gérant | Bureau | Liste : filtres En cours / Tous / un état, technicien, « En retard seulement », recherche par n°, téléphone, IMEI | Résultats corrects | OK |
| 14 | Gérant | Bureau | Ticket dont la date promise est dépassée | Badge « En retard » dans la liste et la fiche, indicateur « En retard » = 1 | OK |
| 15 | Gérant | Bureau | Indicateurs : En cours, En retard, Prêts non récupérés, Encaissé ce mois (clic = filtre) | Valeurs = SQL ; encaissé = acomptes + soldes − remboursements du mois | OK (4 700,00 DA) |

## C. Pièces et stock

| N° | Rôle | Poste | Étapes | Résultat attendu | Résultat obtenu |
|---|---|---|---|---|---|
| 16 | Vendeur | Caisse 1 | + Ajouter une pièce › « Coque silicone Galaxy A16 », qté 1, prix proposé = prix de vente | Pièce ajoutée ; mouvement de stock « repair » −1, réf. sav:2 ; stock du magasin −1 | OK |
| 17 | Gérant | Bureau | Retirer la pièce (✕) | Mouvement « repair_return » +1, stock revenu | OK (test unitaire) |
| 18 | Gérant | Bureau | Choisir un téléphone suivi par IMEI comme pièce | Ligne grisée ; refus côté serveur « … est suivi par IMEI » | OK |
| 19 | Magasinier | Bureau | Stock › historique d'un article utilisé | Motifs « Réparation (SAV) » / « Retour pièce SAV » | OK (libellés ajoutés) |

## D. Garantie et fournisseur

| N° | Rôle | Poste | Étapes | Résultat attendu | Résultat obtenu |
|---|---|---|---|---|---|
| 20 | Gérant | Bureau | Ticket sous garantie avec pièce 500 DA | « Sous garantie : rien à payer », à payer 0,00 DA | OK |
| 21 | Gérant | Bureau | Envoi au fournisseur : fournisseur, envoyé le, revenu le | Enregistré, « Envoyé au fournisseur » / « Revenu du fournisseur » dans l'historique | OK |
| 22 | Gérant | Bureau | Date de retour avant la date d'envoi | « La date de retour est avant la date d'envoi » | OK |
| 23 | Admin | API | Envoi fournisseur sur un ticket hors garantie | « L'envoi au fournisseur est réservé aux réparations sous garantie » | OK (test unitaire) |

## E. Restitution et paiements

| N° | Rôle | Poste | Étapes | Résultat attendu | Résultat obtenu |
|---|---|---|---|---|---|
| 24 | Vendeur | Caisse 1 | SAV-00002 prêt (3 500 + 1 200, acompte 1 500) › Rendre l'appareil, espèces Caisse 1 | « Le client paie 3 200,00 DA » ; paiement « Solde » ; entrée d'espèces « Réparation SAV-00002 » ; état Rendu ; bon de restitution imprimé | OK (tiroir +3 200,00 DA) |
| 25 | Gérant | Bureau | SAV-00001 sous garantie, acompte 1 500 › Rendre | « Rendre 1 500,00 DA au client (trop versé) » ; remboursement enregistré | OK |
| 26 | Gérant | Bureau | Paiement par carte / Edahabia / BaridiMob | Aucune entrée dans le tiroir | OK (test unitaire) |
| 27 | Gérant | Bureau | Espèces vers « Coffre (hors caisse) » | Paiement enregistré, tiroir inchangé | OK |
| 28 | Gérant | Bureau | Annuler une réparation avec acompte | « L'acompte de X sera rendu » ; remboursement et sortie d'espèces de la caisse choisie | OK (test unitaire) |
| 29 | Gérant | Bureau | Ticket rendu ou annulé : modifier, acompte, pièce | Boutons absents ; serveur : « Cette réparation est terminée » | OK |

## F. Impressions

| N° | Rôle | Poste | Étapes | Résultat attendu | Résultat obtenu |
|---|---|---|---|---|---|
| 30 | Gérant | Bureau | Reçu de dépôt 80 mm puis A5 (choix gardé sur le poste) | Magasin, n° de ticket en grand, date, date promise, client, appareil, IMEI, panne, accessoires, prix estimé, acompte, conditions, deux lignes de signature ; code de déverrouillage jamais imprimé | OK |
| 31 | Vendeur | Caisse 1 | Bon de restitution en arabe (80 mm) | Texte de droite à gauche, montants et IMEI lisibles, travaux, pièces, paiements, reste 0,00 DA | OK |

## G. Droits et journal

| N° | Rôle | Poste | Étapes | Résultat attendu | Résultat obtenu |
|---|---|---|---|---|---|
| 32 | Gérant | Bureau | Code de déverrouillage › Afficher | Code visible ; « code de déverrouillage consulté » dans le journal | OK |
| 33 | Vendeur | Caisse 1 | Fiche avec code | « •••••• » sans bouton Afficher ; l'API refuse (forbidden) | OK |
| 34 | Magasinier | Téléphone | Ouvrir SAV / Réparations | Liste et fiches visibles, aucun bouton de création ni de modification ; l'API refuse l'enregistrement | OK |
| 35 | Admin | Bureau | Administration › Rôles | Groupe « SAV / Réparations » : voir (tous), modifier (admin, gérant, vendeur), code (admin, gérant) | OK |
| 36 | Admin | Bureau | Administration › Journal | Réparation enregistrée, changement d'état, appareil rendu, acompte, pièce, avec l'utilisateur | OK |

## H. Affichage

| N° | Rôle | Poste | Étapes | Résultat attendu | Résultat obtenu |
|---|---|---|---|---|---|
| 37 | Magasinier | Téléphone 390 px | Liste | Colonnes n° (avec état), client (avec appareil), reste à payer ; pas de défilement horizontal | **Corrigé** : le tableau dépassait l'écran |
| 38 | Gérant | Bureau | Dialogue de paiement avec deux caisses ouvertes | Caisses listées l'une sous l'autre, lisibles | **Corrigé** : boutons coupés sur plusieurs lignes |
| 39 | Gérant | Bureau | Toutes les pages en thème sombre, FR et AR | Pas d'erreur console, contrastes corrects | OK |
