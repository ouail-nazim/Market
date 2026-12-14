# 11. Réservations et commandes clients

**À quoi ça sert.** Un client demande de lui garder un article (un sac mis de côté, une taille, un téléphone en stock) ou de lui commander un article que vous n'avez pas (le mouton de l'Aïd, un téléphone pas encore reçu, une pointure à commander). Il laisse un acompte. Le jour du retrait, il paie le reste à la caisse et repart avec la marchandise.

Le module « Réservations » garde la trace de tout cela : articles et prix convenus, acomptes, date de retrait, date limite de garde, bon imprimé pour le client. Tout fonctionne sur le réseau du magasin, sans internet ni SMS : le client garde son bon de réservation imprimé.

---

## Qui peut faire quoi

| Droit (Administration › Rôles, groupe « Réservations ») | Ce qu'il permet | Admin | Gérant | Caissier | Magasinier |
|---|---|---|---|---|---|
| « Voir les réservations » | Ouvrir le menu, la liste et les fiches | Oui | Oui | Oui | Oui |
| « Enregistrer les réservations, acomptes et retraits » | Créer et modifier une réservation, encaisser un acompte, marquer prête, faire le retrait, annuler en rendant l'acompte | Oui | Oui | Oui | Non |
| « Annuler une réservation en gardant l'acompte » | Garder l'acompte quand une réservation est annulée | Oui | Oui | Accord du gérant | Non |

Les réglages (durée de garde, sort de l'acompte d'une réservation expirée) demandent le droit « Gérer les magasins et la société » (Admin).

Un prix convenu différent du prix du jour suit le droit de la caisse « Modifier un prix en caisse » : un caissier doit faire valider par le gérant (code PIN).

Chaque réservation appartient au magasin où elle a été prise.

---

## La liste des réservations

**Accès** : menu « Réservations ».

### Les indicateurs du haut

| Carte | Contenu | Clic |
|---|---|---|
| « En attente » | Réservations en cours (« En attente » ou « Prête ») dont la garde n'est pas finie. | Affiche les réservations en cours. |
| « À retirer aujourd'hui » | Réservations en cours dont le retrait est prévu aujourd'hui. Orange s'il y en a. | Affiche celles-là. |
| « Expirées, acompte à décider » | Réservations dont la date de garde est passée et qui ont un acompte : le gérant décide de le rendre ou de le garder. Rouge s'il y en a. | Affiche celles-là. |
| « Acomptes détenus » | Total des acomptes des réservations en cours : c'est de l'argent dû aux clients, pas une recette. | — |

Une réservation expirée **sans acompte** s'annule toute seule (historique : « Expirée sans acompte : annulée automatiquement »).

### Recherche et filtres

| Élément | Ce qu'il fait |
|---|---|
| Recherche « N°, client, téléphone, article… » | Cherche dans le numéro (RES-00012 ou 12), le nom et le téléphone du client, le nom des articles et le texte des articles à commander. |
| État | « En cours » (par défaut), « À retirer aujourd'hui », « Expirées », « Toutes », ou un état précis. |
| « Réglages » | Voir plus bas (Admin). |
| « Nouvelle réservation » | Ouvre le formulaire. |

Colonnes : « N° », « Client », « Articles », « État » (badge rouge « Expirée » si la garde est passée), « Retrait » (et « gardée jusqu'au »), « Acompte », « Reste à payer ». Sur téléphone, l'état et les articles passent sous le numéro et le client.

### Les états

| État | Sens |
|---|---|
| « En attente » | Réservation prise ; article à mettre de côté ou à recevoir. |
| « Prête » | Les articles sont là et mis de côté ; on attend le client. |
| « Retirée » | Le client est venu : la vente est faite à la caisse. |
| « Annulée » | Le client ne viendra pas, ou la garde est passée. L'acompte a été rendu ou gardé. |

---

## Prendre une réservation

**Accès** : « Réservations › Nouvelle réservation ».

### Client

« Client enregistré » (taper au moins deux lettres du nom ou du téléphone, puis choisir) ou « Autre client » (nom et téléphone obligatoires, le client n'est pas ajouté à la liste des clients).

### Articles

| Bouton | Ce qu'il fait |
|---|---|
| « + Article du magasin » | Cherche un article par son nom ou son code-barres. La liste montre le prix du jour, le stock et ce qui est déjà réservé. |
| « + Article à commander (hors catalogue) » | Une ligne de texte libre : « Mouton de l'Aïd 40-45 kg », « Basket noire pointure 44 ». Le prix convenu est obligatoire. |

Pour chaque ligne : « Quantité » (entière pour un article vendu à la pièce ; décimale pour un article au poids) et « Prix convenu (DA) », prérempli avec le prix du jour.

- Le prix convenu ne peut pas dépasser le prix maximum légal de l'article (affiché sous le prix) : « Prix de vente au-dessus du prix maximum légal ».
- Un prix convenu différent du prix du jour demande le droit « Modifier un prix en caisse » (accord du gérant pour un caissier). Un prix déjà accordé n'est plus redemandé quand on modifie la réservation.
- Quand la quantité réservée dépasse le stock disponible (stock moins ce qui est déjà réservé), la ligne affiche « à commander ».

### Dates

| Champ | Règle |
|---|---|
| « Retrait prévu le » | Facultatif. Sert au filtre « À retirer aujourd'hui ». |
| « Gardée jusqu'au » | Vide : la date de retrait (ou aujourd'hui) plus la durée de garde des réglages (7 jours au départ). Ne peut pas être avant le retrait prévu, ni déjà passée. |

### Acompte

« Acompte reçu (DA) », le mode de paiement (« Espèces », « Carte CIB », « Edahabia », « BaridiMob ») et, pour des espèces, où va l'argent :
- dans une caisse ouverte du magasin (votre caisse est choisie d'avance) : une entrée d'espèces « Acompte réservation RES-00001 » apparaît sur le rapport X / Z de cette caisse ;
- ou « Le coffre (hors caisse) ».

« Enregistrer la réservation » crée la réservation, encaisse l'acompte et imprime le bon de réservation.

---

## La fiche d'une réservation

Boutons du haut : « Modifier », « Ajouter un acompte », « Retrait du client ». En dessous : « Marquer prête (articles mis de côté) » / « Remettre en attente », « Annuler la réservation ».

Choix du papier (« Ticket 80 mm » ou « Feuille A5 ») et « Imprimer le bon ». Le bon (français ou arabe selon la langue de l'écran) contient : numéro, date, client, retrait prévu, date de garde, articles et prix convenus, total, acomptes, reste à payer, conditions (garde, sort de l'acompte, prix garanti) et signatures.

Les cartes montrent le client et les dates, les paiements (acomptes, remboursements, reste à payer, puis le montant de la vente au retrait), les articles (avec un avertissement si une ligne à commander n'est pas encore reliée à un article, ou si le stock actuel est insuffisant) et l'historique (qui a fait quoi, quand).

### Article commandé arrivé

Quand l'article commandé arrive, créez-le dans « Articles » s'il n'existe pas et recevez-le en stock comme d'habitude. Puis « Modifier » la réservation et cliquez « Relier à un article » sur la ligne à commander : la ligne garde son texte et son prix convenu. Le retrait est impossible tant qu'une ligne n'est pas reliée : « « … » n'est pas encore relié à un article du magasin : modifiez la réservation avant le retrait. »

---

## Le retrait par le client

« Retrait du client » ouvre le récapitulatif :

- chaque article au prix convenu, **ou au prix du jour s'il est plus bas** (« Prix du jour plus bas que le prix convenu ») ;
- « Total », « Acompte déduit », « Droit de timbre » (seulement sur la part payée en espèces), et « À encaisser ».
- « Mode de paiement » du reste et, en espèces, « Somme donnée (DA) » qui calcule la monnaie.
- Pour un article suivi par IMEI / numéro de série, saisir les codes remis au client.
- Si l'acompte dépasse le total (prix baissé), le surplus est rendu au client : choisir la caisse ou le coffre.

« Valider le retrait » enregistre **une vente sur votre caisse ouverte** (il faut avoir ouvert sa caisse). Le stock sort à ce moment-là. Le ticket de caisse montre deux paiements : la part payée par l'acompte (mode « Bon d'achat ») et le reste (espèces, carte…). Le chiffre d'affaires et la TVA comptent la vente une seule fois : l'acompte n'est jamais une deuxième recette, et ses espèces ne sont comptées qu'une fois dans la caisse (le jour où il a été versé).

---

## Annuler une réservation

« Annuler la réservation » : motif facultatif, puis, s'il y a un acompte :

| Choix | Effet |
|---|---|
| « Rendre l'acompte au client » | Le montant sort de la caisse choisie (s'il y a assez d'espèces dans le tiroir) ou du coffre, ou est rendu par carte / Edahabia / BaridiMob. |
| « Garder l'acompte » | Le magasin garde l'argent. Un caissier a besoin du code PIN du gérant. Aucune vente n'est créée. |

Pour une réservation expirée, le choix proposé d'avance est celui des réglages ; le gérant le confirme ou le change.

Une réservation retirée ou annulée ne peut plus être modifiée.

---

## Réglages

« Réservations › Réglages » (Admin) :

| Réglage | Effet |
|---|---|
| « Durée de garde par défaut » | Nombre de jours (1 à 365) ajoutés à la date de retrait pour calculer « Gardée jusqu'au ». 7 au départ. |
| « Acompte d'une réservation expirée » | « Rendu au client » (par défaut) ou « Gardé par le magasin » : choix proposé à l'annulation, et phrase des conditions imprimée sur le bon. |

---

## Les quantités réservées dans le stock et à la caisse

Une quantité réservée **reste dans le stock** jusqu'au retrait : elle n'est pas sortie, elle est seulement marquée « réservée ». Elle cesse d'être réservée dès que la réservation est retirée, annulée ou que sa garde est passée. Les écrans de stock et la caisse peuvent l'afficher et avertir quand on vend la dernière unité non réservée.
