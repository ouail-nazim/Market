# 05. Les inventaires

**À quoi ça sert** : compter ce qu'il y a vraiment dans le magasin, voir les écarts avec le stock du logiciel, et corriger le stock en une fois. On peut compter tout le magasin, un rayon, une marque ou quelques articles chaque semaine, à plusieurs, sur PC ou sur téléphone, **sans fermer le magasin** : les ventes faites pendant le comptage ne créent pas d'écart.

Deux écrans servent aux inventaires :
- **Stock › « Inventaires »** : créer, suivre, revoir les écarts, imprimer, valider (plutôt sur PC, pour le gérant).
- **Menu « Comptage »** : l'écran du compteur, fait pour un téléphone dans le rayon (gros boutons, caméra), qui marche aussi avec une douchette.

## Les droits

| Droit (libellé dans Administration) | Admin | Gérant | Caissier | Magasinier |
|---|---|---|---|---|
| « Consulter le stock » (voir la liste des inventaires) | oui | oui | oui | oui |
| « Créer ou annuler un inventaire » | oui | oui | non | oui |
| « Compter (saisir les quantités d'un inventaire) » — donne aussi le menu « Comptage » | oui | oui | non | oui |
| « Valider un inventaire » | oui | oui | non | avec approbation |

« Avec approbation » : la magasinière peut cliquer « Valider », puis un gérant tape son PIN dans la fenêtre « Approbation du gérant ». Seuls ceux qui ont « Valider un inventaire » **sans** approbation (par défaut Admin et Gérant) :
- voient les quantités attendues et les écarts d'un inventaire à l'aveugle ;
- peuvent taper un total à la main dans la colonne « Compté » ;
- peuvent demander un recomptage.

Toutes les actions se font dans le magasin de la session. Chaque saisie, annulation, recomptage et validation est écrite dans le journal d'audit.

## 1. Créer un inventaire

**Stock › « Inventaires » › « Nouvel inventaire »** (droit « Créer ou annuler un inventaire »).

| Champ | Rôle |
|---|---|
| « Nom (facultatif) » | sans nom, il s'appelle « Inventaire » suivi de la date du jour |
| « Portée » | ce qu'on compte (tableau ci-dessous) |
| « Comptage à l'aveugle » | coché par défaut : « Les compteurs ne voient pas la quantité attendue. Le gérant la voit. » |

Puis « Créer l'inventaire ». L'inventaire s'ouvre, état « Brouillon ».

**Les portées** :

| Portée | Ce qui est compté |
|---|---|
| « Tout le magasin » | tous les articles actifs |
| « Catégories » | les catégories cochées, **avec leurs sous-catégories** |
| « Marques » | les marques cochées |
| « Rayons » | les rayons ou étagères cochés (voir l'onglet « Emplacements » dans [Le stock](04-stock.md)) ; cocher « R3 » prend toutes ses étagères R3-E1, R3-E2… |
| « Liste d'articles » | les articles ajoutés un par un avec « Ajouter un article à la liste… » (clic sur un article choisi pour le retirer) |
| « Tournant » | « Nombre d'articles » (1 à 2 000, 30 par défaut) choisis automatiquement selon « Choisir d'abord » |

Pour l'inventaire **tournant** (« Chaque semaine, quelques articles : on finit par tout compter sans fermer le magasin. »), « Choisir d'abord » propose :
- « Les moins récemment comptés » : d'abord ceux jamais comptés, puis les plus anciens ; à égalité, les plus grosses valeurs ;
- « Les plus grosses valeurs en stock » ;
- « Les stocks passés en négatif (30 jours) » : les articles dont le stock est passé sous zéro dans les 30 derniers jours, complétés par les moins récemment comptés.

Le bouton « Aperçu » montre la liste qui sera comptée, avec la date du « Dernier comptage » (ou « Jamais compté »).

Règles :
- Les services et les articles archivés ne sont jamais dans un inventaire.
- Il faut cocher au moins un élément (« Cochez au moins un élément ») et la portée doit contenir au moins un article (« Aucun article dans cette portée »).
- Un article suivi par lots a **une ligne par lot en stock** (plus une ligne « Sans lot » si besoin).
- La quantité attendue est photographiée à la création, puis mise à jour toute seule (voir « Quantité attendue » plus bas).
- Plusieurs inventaires peuvent être en cours en même temps (par exemple un par rayon).

## 2. La liste des inventaires

**Stock › « Inventaires »** : « # », « Nom » (badge « À l'aveugle »), « Portée », « Date », « Compté » (« {n} / {total} comptés », et un badge « À recompter » s'il en reste), « Écart net » (une fois validé, et seulement pour qui a le droit de le voir), « État » (« Brouillon », « Validé », « Annulé »), « Par ». Un clic ouvre l'inventaire.

## 3. Compter sur téléphone (menu « Comptage »)

### Préparer le téléphone (une fois)

Le téléphone se connecte au PC serveur par le Wi-Fi du magasin. Pour que la **caméra** puisse lire les codes-barres, le navigateur exige une adresse sécurisée : ouvrez l'adresse **https** du serveur (port 3443 par défaut), et faites accepter le certificat du magasin au téléphone une fois. La marche à suivre est dans le guide de déploiement (fichier « deploiement » du dossier docs) et dans [Paramètres](10-parametres.md).

- Le bouton « Caméra » n'apparaît que si le navigateur sait lire les codes-barres : **Chrome sur Android**. Sur iPhone (Safari) ou Firefox, il n'y a pas de bouton caméra : tapez le code ou utilisez une douchette Bluetooth/USB.
- Codes lus par la caméra : EAN-13, EAN-8, UPC-A, UPC-E, Code 128, Code 39. Le téléphone vibre quand il lit un code.
- Si la caméra est refusée : « Caméra indisponible : tapez le code ou utilisez la douchette. »
- Chaque téléphone reçoit un petit nom (par exemple « Android 3F2A ») qui suit chaque saisie : on sait plus tard quel appareil a compté.

### L'écran de comptage

Connectez-vous avec votre PIN, ouvrez **« Comptage »**. S'il n'y a aucun inventaire en brouillon : « Aucun inventaire en cours. Créez-en un dans Stock › Inventaires. »

En haut :
- le nom de l'inventaire (ou une liste « Inventaire » s'il y en a plusieurs en cours) ;
- la barre de progression « {n} / {total} comptés » ;
- « Mon rayon » (si les articles ont des emplacements) : choisissez le rayon où vous êtes ; chaque saisie retient ce rayon. La liste montre pour chaque rayon « comptés / lignes ». Le choix reste sur le téléphone.
- en aveugle : « Comptage à l'aveugle : la quantité attendue est cachée. Comptez ce que vous voyez. »

**Trouver l'article** :
- « Scanner ou taper un code-barres… » puis Entrée (une douchette envoie Entrée toute seule) ;
- ou le bouton « Caméra » ;
- ou taper des lettres : « ou chercher un article par son nom » (2 lettres au moins ; la liste ne montre jamais la quantité en stock).

**« Un scan = +1 directement »** (coché par défaut, retenu sur le téléphone) : un article simple est compté tout de suite, +1 par scan. Un code-barres de **carton** ajoute la quantité du carton. Une **étiquette de balance** ajoute le poids imprimé.

Sinon (case décochée, article au poids sans étiquette, article suivi par lots, ou article choisi par son nom), une fiche s'ouvre :
- « Déjà compté : x » si l'article a déjà des saisies ;
- « Lot » (articles suivis par lots) : les lots connus avec leur DLC, « Sans lot », ou « Nouveau lot » avec « N° de lot » et « DLC » ;
- « Quantité trouvée » (ou « Poids (kg) »), avec les boutons − et + (pas de 1, ou de 0,1 kg) ;
- « Ajouter » ou « Annuler ».

Après chaque saisie, un message « +{qté} {article} · total compté : {total} » avec le bouton « Annuler le dernier ».

**Règles du serveur** :
- Une saisie **s'ajoute** aux saisies précédentes (de tout le monde) sur la même ligne.
- Saisir **0** veut dire « j'ai regardé, il n'y en a pas » : la ligne compte comme comptée.
- Une quantité négative ou au-delà de 10 millions est refusée.
- **Article hors de l'inventaire** : il est accepté et ajouté, avec l'avertissement « Article hors de cet inventaire (emplacement : {rayon}), ajouté : comptez aussi ses autres emplacements. » Important : à la validation, tout le stock de cet article dans le magasin prendra la quantité comptée ; s'il est aussi rangé ailleurs, il faut compter ses autres emplacements.
- **Article à numéro de série** : on ne tape pas de quantité (« Article suivi par numéro de série : ne tapez pas de quantité, scannez les numéros de série un par un »). Chaque IMEI scanné compte 1 (« Numéro compté : … ») ; un numéro déjà compté, ou qui n'est pas en stock dans ce magasin, est refusé.
- Code inconnu : « Code-barres inconnu ».

**Annuler** : « Annuler le dernier » annule **votre** dernière saisie dans cet inventaire (pas celle d'un collègue) ; « Rien à annuler » s'il n'y en a plus. Une saisie annulée reste visible, barrée, dans le détail.

**En bas de l'écran** :
- « À recompter » : les lignes que le gérant a demandé de recompter, avec leur rayon ;
- « Mes derniers comptages » : vos 15 dernières saisies, avec l'heure.

### Plusieurs compteurs

Autant de personnes que l'on veut comptent en même temps, chacune sur son téléphone ou son PC : toutes les saisies d'un article s'additionnent. Sur la fiche de l'inventaire, la ligne « Compteurs » montre chaque personne, son nombre de saisies (« {n} saisie(s) ») et ses appareils. La colonne « Par » de chaque ligne dit qui l'a comptée.

## 4. Compter depuis le PC

Dans **Stock › « Inventaires »**, sur un inventaire en brouillon :
- la zone « Scanner un article à compter… » (droit « Compter ») ajoute comme sur le téléphone (+1, ou la quantité du carton) ; choisir un article dans la liste ajoute 1 ;
- le gérant (« Valider un inventaire » sans approbation) peut **taper le total** dans la colonne « Compté » d'une ligne, puis Entrée : ce total **remplace** les saisies précédentes de la ligne (pratique pour reporter une feuille papier). Pas pour les articles à numéro de série.

## 5. Le comptage à l'aveugle

Quand l'inventaire est « À l'aveugle », ceux qui ne peuvent pas le valider seuls (par défaut le Caissier et la Magasinière) :
- ne voient pas les colonnes « Attendu », « Écart », ni les totaux de l'inventaire ;
- ne voient plus la quantité des articles de cet inventaire **partout** dans le logiciel, jusqu'à la validation : « Niveaux de stock » (« À l'aveugle »), solde de l'« Historique », quantité des « Lots et DLC », liste « À commander », liste et fiche des articles.

Le gérant voit tout. Tout réapparaît dès que l'inventaire est validé ou annulé.

## 6. Revoir les écarts

Ouvrez l'inventaire dans **Stock › « Inventaires »**.

**En haut** : « Lignes comptées » (avec la barre, l'heure de début et de fin), puis pour qui a le droit de voir : « Pertes », « Surplus » et « Écart net » au prix d'achat moyen, chacun avec sa valeur « Au prix de vente : … ».

**La quantité attendue** : « Attendu = stock au début + ventes, réceptions et transferts faits avant que l'article soit compté. On peut vendre pendant le comptage : cela ne crée pas d'écart. » Concrètement, le logiciel retient le moment de la **première saisie** de chaque ligne ; ce qui est vendu ou reçu après ce moment n'est pas pris dans l'écart. Sous l'attendu, « {qté} pendant le comptage » montre ce qui a bougé depuis le début.

**Les colonnes** : case de recomptage (gérant), « Article » (code-barres, lot, DLC, badge « Comptage n° 2 » après un recomptage), « Rayon », « Attendu », « Compté », « Écart » (+ en vert, − en rouge), « Écart (achat) », « Écart (vente) », « Par », et le bouton « Détail » qui déroule toutes les saisies de la ligne (heure, quantité, « total saisi » pour un total tapé, personne, appareil, rayon, n° de comptage, « Annulé »).

**Filtres et tri** :
- « Filtrer… » (nom, nom arabe ou code-barres exact) ;
- « Tous », « Écarts », « Non comptés (n) », « À recompter (n) » ;
- un rayon (« Tous les rayons », « Sans emplacement ») ;
- « Trier par rayon », « Trier par nom », « Trier par valeur d'écart ».

## 7. Faire recompter

Réservé au gérant (« Valider un inventaire » sans approbation), sur un inventaire en brouillon :
- cochez des lignes déjà comptées puis « Faire recompter ({n}) » ;
- ou « Faire recompter les gros écarts » : le logiciel demande « Faire recompter les lignes dont l'écart dépasse (DA) : » (1 000 par défaut) et sélectionne les lignes dont l'écart au prix d'achat atteint ce montant.

Message : « {n} ligne(s) à recompter. Le nouveau comptage remplacera l'ancien. » Les lignes repassent « non comptées », avec le badge « Comptage n° 2 » ; elles apparaissent dans la liste « À recompter » des téléphones. Les anciennes saisies restent dans le « Détail », mais seul le nouveau comptage compte.

## 8. Valider

Bouton **« Valider »** (droit « Valider un inventaire » ; la magasinière doit faire approuver par un gérant avec son PIN). La fenêtre « Valider l'inventaire » montre « Pertes », « Surplus », « Écart net », puis, s'il reste des lignes non comptées, « {n} article(s) non compté(s). Que faire ? » :
- « Garder leur stock actuel » — « Rien ne change pour ces articles. » (choix par défaut) ;
- « Les mettre à 0 » — « Ils n'ont pas été trouvés : leur stock passe à 0. » (avec la valeur perdue entre parenthèses).

« Les écarts seront corrigés au prix d'achat moyen (motif « Inventaire »). » Cliquez « Valider et corriger le stock ».

Ce que fait le serveur :
- il recalcule l'attendu de chaque ligne au moment exact de la validation (une vente qui arrive pendant la validation attend la fin) ;
- pour chaque ligne comptée, il crée un mouvement « Inventaire » égal à l'écart (lot par lot pour les articles suivis par lots) ;
- pour un article à numéro de série compté, les numéros en stock que personne n'a scannés passent « Perdu » ;
- il enregistre la date de « Dernier comptage » de chaque article compté (utile pour l'inventaire tournant) ;
- l'inventaire passe « Validé », avec la personne qui a validé ; il n'est plus modifiable.

Refus possibles : « Aucun article compté » (choix « Garder » et rien de compté), « Ce document n'est plus en brouillon ».

**Annuler un inventaire** : « Annuler le document » (droit « Créer ou annuler un inventaire »), seulement en brouillon. Le stock ne bouge pas.

## 9. Imprimer et exporter

En bas de la fiche de l'inventaire :
- **« Feuilles de comptage »** : choisissez « Tous les rayons » ou un rayon. Une page A4 par emplacement, avec le rayon en gros, les colonnes « Article », « Code-barres », « Lot », « Unité » et une colonne « Compté » vide à remplir au stylo, et des cases « Compté par » et « Heure ». Les feuilles ne montrent jamais la quantité attendue.
- **« Rapport d'inventaire »** (seulement pour qui voit les écarts) : magasin, dates (« Début », « Fin »), « Créé par », « Validé par », « Lignes comptées », « Compteurs », le tableau des « Articles avec écart » (attendu, compté, écart, écart en achat et en vente), les totaux, et deux cases de signature « Responsable du comptage » et « Le gérant ». Avant la validation, il porte la mention « Provisoire : pas encore validé ».
- **« Exporter CSV »** : toutes les lignes pour Excel ; les colonnes d'attendu et d'écart n'y sont que pour qui a le droit de les voir.

## Questions fréquentes

**Faut-il fermer le magasin pour compter ?** Non. L'attendu de chaque article tient compte des ventes et réceptions faites avant sa première saisie ; ce qui est vendu après n'est pas compté comme écart.

**Deux personnes ont compté le même rayon : le stock va doubler ?** Les saisies s'additionnent : si deux personnes comptent la même étagère, le total sera double. Répartissez les rayons avec « Mon rayon », et vérifiez avec « Détail » et la ligne « Compteurs ». Le gérant peut taper le bon total ou faire recompter la ligne.

**Pourquoi le bouton « Caméra » n'apparaît pas sur mon téléphone ?** Il faut Chrome sur Android et l'adresse https du serveur. Sur iPhone, utilisez la saisie du code ou une douchette.

**J'ai scanné un article d'un autre rayon : est-ce un problème ?** Il est ajouté avec un avertissement. À la validation, son stock total prendra ce que vous avez compté : comptez aussi ses autres emplacements, ou annulez la saisie avec « Annuler le dernier ».

**La magasinière ne peut pas valider.** C'est normal par défaut : la validation lui demande le PIN d'un gérant. L'administrateur peut changer ce droit dans Administration (voir [Rôles et droits](01-roles-et-droits.md)).

**Que deviennent les articles non comptés ?** C'est vous qui choisissez à la validation : garder leur stock actuel, ou les mettre à 0.
