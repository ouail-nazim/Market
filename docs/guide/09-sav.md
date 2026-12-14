# 09. SAV / Réparations

**À quoi ça sert.** Le module « SAV / Réparations » suit chaque appareil qu'un client vous laisse : réception avec reçu, diagnostic, devis, réparation, pièces prises dans le stock, acompte, puis restitution avec le paiement du reste. Pour un téléphone vendu par la boutique, l'IMEI suffit à retrouver la date d'achat et la garantie.

Ce chapitre explique aussi comment un magasin de téléphones utilise les numéros IMEI : réception, vente, ticket et garantie.

---

## Qui peut faire quoi

| Droit (libellé dans Administration › Rôles, groupe « SAV / Réparations ») | Ce qu'il permet | Admin | Gérant | Caissier | Magasinier |
|---|---|---|---|---|---|
| « Voir les réparations » | Ouvrir le menu, la liste et les fiches | Oui | Oui | Oui | Oui |
| « Enregistrer et suivre les réparations » | Créer et modifier une réparation, changer son état, ajouter des pièces, encaisser, rendre l'appareil, envoyer au fournisseur | Oui | Oui | Oui | Non |
| « Voir le code de déverrouillage » | Afficher le code laissé par le client | Oui | Oui | Non | Non |

Ces valeurs sont celles par défaut (voir [Rôles et droits](01-roles-et-droits.md)). Le serveur vérifie chaque action. Un magasinier voit les réparations mais n'a aucun bouton de création ni de modification.

Les réparations appartiennent à un magasin : chaque utilisateur voit celles du magasin où il est connecté.

---

## La liste des réparations

**Accès** : menu « SAV / Réparations ».

### Les indicateurs du haut

| Carte | Contenu | Clic |
|---|---|---|
| « En cours » | Réparations ni rendues ni annulées (« Irréparable » et « Prêt » compris). | Affiche les réparations en cours. |
| « En retard » | Réparations encore en travail (« Reçu », « Diagnostic », « Devis envoyé », « En réparation ») dont la date promise est passée. Rouge s'il y en a. | Affiche seulement celles-là. |
| « Prêts, non récupérés » | Appareils prêts que le client n'est pas encore venu chercher. Orange s'il y en a. | Affiche les réparations « Prêt ». |
| « Encaissé ce mois » | Acomptes + soldes − remboursements depuis le 1er du mois, tous modes de paiement. | — |

### Recherche et filtres

| Élément | Ce qu'il fait |
|---|---|
| Recherche « N° de ticket, client, téléphone, appareil, IMEI… » | Cherche dans le numéro (SAV-00012 ou simplement 12), le nom et le téléphone du client, l'appareil et l'IMEI (une partie suffit, les espaces sont ignorés). |
| État | « En cours » (par défaut), « Tous », ou un état précis. |
| Technicien | « Tous les techniciens » ou un utilisateur. |
| « En retard seulement » | Seulement les réparations en retard. |
| « Nouvelle réparation » | Ouvre le formulaire de réception (droit « Enregistrer et suivre les réparations »). |

### Colonnes

« N° » (et date de dépôt), « Client » (et téléphone), « Appareil » (avec le badge « Garantie » et la panne), « État » (avec le badge « En retard »), « Technicien », « Promis pour », « Reste à payer » (vide pour une réparation annulée). Les 500 dernières réparations au plus. Un clic ouvre la fiche. Sur téléphone, l'état et l'appareil passent sous le numéro et le client.

---

## Enregistrer un appareil (réception)

**Accès** : « SAV / Réparations › Nouvelle réparation ».

Le bouton d'enregistrement reste grisé tant qu'il manque le client, l'appareil ou la panne.

### Bloc « Client »

Deux choix :

| Choix | Ce qu'il faut faire |
|---|---|
| « Client existant » | Taper au moins deux lettres ou chiffres dans « Nom ou téléphone du client… », puis choisir dans la liste. Le nom et le téléphone s'affichent avec le bouton « Changer ». |
| « Nouveau (nom et téléphone) » | Saisir « Nom » et « Téléphone ». Les deux sont obligatoires. Ce client n'est pas ajouté à la liste des clients : il reste seulement sur la réparation. |

Message du serveur si rien n'est rempli : « Choisissez un client ou saisissez son nom et son téléphone. »

### Bloc « Appareil »

| Champ | Contenu et règles |
|---|---|
| « IMEI / N° de série » | Facultatif. Les espaces sont retirés et les lettres mises en majuscules (64 caractères au plus). En quittant le champ, en appuyant sur Entrée ou avec « Chercher », le logiciel vérifie si l'IMEI a été vendu par la boutique (voir plus bas). |
| « Marque et modèle » | Par exemple « Samsung Galaxy A15 ». Rempli tout seul si l'IMEI est connu et que le champ est vide. Il faut au moins l'IMEI ou la marque et le modèle : sinon « Saisissez l'appareil (marque et modèle) ou son IMEI. » |
| « Réparation sous garantie (rien à payer pour le client) » | Cochée toute seule si l'IMEI est sous garantie. Vous pouvez la cocher ou la décocher à la main. |
| « Panne décrite par le client » | Obligatoire (« Décrivez la panne. »). |
| « Accessoires laissés » | Boutons à cocher : « Chargeur », « Câble », « Coque », « Carte SIM », « Carte mémoire », « Boîte », « Écouteurs », et une case « Autre accessoire » (plusieurs, séparés par des virgules). |
| « État de l'appareil (rayures, écran, coque…) » | Texte libre, imprimé sur le reçu. |
| « Code de déverrouillage » | Facultatif. Les caractères sont masqués à la saisie. Voir « Le code de déverrouillage ». |

### Bloc « Travail et prix »

| Champ | Contenu et règles |
|---|---|
| « Prix estimé (DA) » | Le prix annoncé au client. Imprimé sur le reçu. Il sert d'information : le prix réellement payé vient de la main-d'œuvre et des pièces. |
| « Date promise » | À la création, pas avant aujourd'hui. Une fois passée, la réparation est « En retard » tant qu'elle n'est pas prête. |
| « Technicien » | Un utilisateur actif, ou « Non attribué ». |
| « Remarque interne » | Pour l'équipe, pas imprimée. |
| « Acompte versé maintenant (DA) » | Seulement à la création. Si un montant est saisi, choisissez le « Mode de paiement » et, pour des espèces, la caisse qui les reçoit (voir « Acompte et paiements »). |

« Main-d'œuvre (DA) » et « Diagnostic du technicien » n'apparaissent qu'en modification, une fois la réparation créée.

### Enregistrer

« Enregistrer et imprimer le reçu » crée la réparation, numérotée **SAV-00001**, SAV-00002…, à l'état « Reçu ». L'acompte éventuel est encaissé, le « Reçu de dépôt » s'imprime (ticket 80 mm) et la fiche s'ouvre. La création est notée dans l'historique de la fiche et dans le journal d'audit (« Réparation enregistrée »).

---

## Vérifier la garantie par l'IMEI

Quand l'IMEI saisi est celui d'un téléphone vendu par la boutique, un cadre s'affiche sous le champ :

| Information | Exemple |
|---|---|
| L'article vendu | « Samsung Galaxy A06 64 Go Noir » |
| Badge | « Sous garantie » (vert) ou « Hors garantie » (orange) |
| Date de vente | « Acheté ici le 10/01/2026 » |
| Fin de garantie | « Garantie jusqu'au 10/01/2027 » |
| Réparations précédentes | « 2 réparation(s) déjà enregistrée(s) pour cet appareil » |
| Acheteur | Bouton « Reprendre l'acheteur : … » : met le client qui a acheté le téléphone sur la réparation. |

Règle du serveur : un appareil est **sous garantie** s'il est à l'état « Vendu » et si sa date de fin de garantie est aujourd'hui ou plus tard. Un téléphone remboursé, revenu en stock ou sans garantie est « Hors garantie ».

Si l'IMEI est inconnu : « IMEI inconnu de la boutique : appareil acheté ailleurs. » La réparation s'enregistre quand même, hors garantie.

Si vous ne cochez ni ne décochez rien, le serveur décide lui-même de la garantie à l'enregistrement, avec la même règle.

---

## Le code de déverrouillage

- Le code se saisit à la réception, dans « Code de déverrouillage ». Il est gardé secret : « seuls les utilisateurs autorisés peuvent le voir ».
- Il n'est **jamais imprimé** : le reçu porte seulement « Code de déverrouillage : fourni (non imprimé) ».
- Sur la fiche, il s'affiche « •••••• ». Le bouton « Afficher » n'apparaît que pour ceux qui ont le droit « Voir le code de déverrouillage » (Admin et Gérant par défaut) ; « Masquer » le cache de nouveau. Le serveur refuse le code à tout autre utilisateur, même s'il essaie autrement.
- Chaque affichage est noté dans le journal d'audit : « Réparation : code de déverrouillage consulté », avec l'utilisateur et l'heure.
- En modification, le champ est vide et affiche « Nouveau code (vide = garder l'actuel) », avec « Code enregistré » si un code existe. Laisser vide garde l'ancien code ; taper un code le remplace.

> À vérifier : l'écran ne permet pas d'effacer un code déjà enregistré (laisser le champ vide le garde).

---

## La fiche d'une réparation

Un clic dans la liste ouvre la fiche.

### En-tête

Le numéro (SAV-…), le badge d'état, les badges « En retard » et « Garantie », et les boutons :

| Bouton | Quand | Ce qu'il fait |
|---|---|---|
| « Liste » | Toujours | Retour à la liste. |
| « Modifier » | Réparation ni rendue ni annulée | Rouvre le formulaire (avec « Main-d'œuvre (DA) » et « Diagnostic du technicien » en plus). Chaque modification est notée « Fiche modifiée ». |
| « Acompte » | Réparation ni rendue ni annulée | Encaisse un acompte de plus. |
| « Rendre l'appareil » | État « Prêt » ou « Irréparable » | Ouvre la restitution. |

Sous l'en-tête, les boutons de changement d'état (voir « Les états »), puis l'impression : « Papier » (« Ticket 80 mm » ou « A5 », choix gardé sur ce poste), « Reçu de dépôt » et, pour une réparation prête, rendue ou irréparable, « Bon de restitution ».

### Les cartes

| Carte | Contenu |
|---|---|
| « Client · Appareil » | Client et téléphone, appareil, IMEI, garantie (date d'achat et fin de garantie si l'IMEI a été vendu ici), panne, accessoires, état de l'appareil, code de déverrouillage masqué. |
| « Travail et prix » | « Déposé le » (date, heure et qui a reçu l'appareil), technicien, date promise, date de restitution ou d'annulation avec l'utilisateur, prix estimé, diagnostic, remarque. |
| « Pièces utilisées » | Les pièces, avec « + Ajouter une pièce » et ✕ pour retirer. |
| « Montants » | « Main-d'œuvre », « Pièces », « À payer par le client », chaque paiement (« Acompte », « Solde », « Remboursement », avec le mode, la caisse et la date), et « Reste à payer ». |
| « Envoi au fournisseur (garantie) » | Seulement pour une réparation sous garantie. |
| « Historique » | Chaque étape, la plus récente en haut, avec la date, l'heure et l'utilisateur. |

---

## Les états

| État | Sens |
|---|---|
| « Reçu » | L'appareil est déposé. |
| « Diagnostic » | Le technicien cherche la panne. |
| « Devis envoyé » | Le prix a été annoncé ; on attend l'accord du client. |
| « En réparation » | Le travail est en cours. |
| « Prêt » | Réparé, le client peut venir le chercher. |
| « Irréparable » | Impossible à réparer. L'appareil peut être rendu ou repris en travail. |
| « Rendu » | Le client a récupéré l'appareil. Fiche fermée. |
| « Annulé » | Réparation annulée, acompte rendu. Fiche fermée. |

### Changements permis

Le serveur n'accepte que ces changements ; les boutons affichés sur la fiche sont exactement ceux-là.

| Depuis | Boutons proposés |
|---|---|
| « Reçu » | « Passer en diagnostic », « Devis envoyé », « Commencer la réparation », « Irréparable », « Annuler la réparation » |
| « Diagnostic » | « Devis envoyé », « Commencer la réparation », « Irréparable », « Remettre en « Reçu » », « Annuler la réparation » |
| « Devis envoyé » | « Commencer la réparation », « Passer en diagnostic », « Irréparable », « Annuler la réparation » |
| « En réparation » | « Réparation terminée : prêt », « Devis envoyé », « Irréparable » |
| « Prêt » | « Commencer la réparation » (retour en travail), ou « Rendre l'appareil » |
| « Irréparable » | « Commencer la réparation », « Passer en diagnostic », ou « Rendre l'appareil » |
| « Rendu », « Annulé » | Aucun |

Chaque changement ouvre une petite fenêtre avec « Remarque (facultatif) » (par exemple « Écran à remplacer ») et « Confirmer ». La remarque apparaît dans l'historique.

On ne peut pas annuler une réparation déjà « En réparation » ou « Prêt » : il faut d'abord la remettre à « Devis envoyé ».

Toute action interdite renvoie « Changement d'état impossible (…) ». Une fois rendue ou annulée, la réparation ne se modifie plus : « Cette réparation est terminée : elle ne peut plus être modifiée. »

---

## Les pièces

« + Ajouter une pièce » ouvre une recherche dans les articles actifs (nom en français ou en arabe, ou code-barres exact). Chaque article montre son prix et « Stock : … » dans ce magasin.

| Champ | Règle |
|---|---|
| « Quantité » | Plus grande que zéro. |
| « Prix unitaire (DA) » | Proposé au prix de vente de l'article, modifiable. Pas négatif. |

- La pièce **sort du stock tout de suite**, avec le motif « Réparation (SAV) » et le numéro de la réparation dans l'historique de l'article (voir [Stock](04-stock.md)). Pour un article suivi par lots, les lots qui périment en premier sortent en premier.
- Le logiciel ne bloque pas si le stock est insuffisant, comme la caisse : le stock peut devenir négatif, et l'article apparaît dans le filtre « Stock négatif » du Stock (signe d'une réception oubliée ou d'une erreur de comptage). Un article suivi par IMEI, lui, n'est pas accepté comme pièce.
- Un article suivi par IMEI (un téléphone) ne peut pas servir de pièce : il est grisé, et le serveur refuse (« … est suivi par IMEI : il ne peut pas servir de pièce. »).
- ✕ « Retirer (retour en stock) » remet la pièce en stock (motif « Retour pièce SAV ») et la retire du prix.
- Ajout et retrait sont notés dans l'historique (« Pièce ajoutée : 1 × … », « Pièce retirée : … ») et dans le journal d'audit.

---

## Prix, acompte et paiements

### Ce que le client paie

- **Hors garantie** : « À payer par le client » = main-d'œuvre + somme des pièces (quantité × prix unitaire).
- **Sous garantie** : 0, quelles que soient la main-d'œuvre et les pièces (« Sous garantie : rien à payer »). Les pièces sortent quand même du stock.
- « Reste à payer » = à payer − ce qui a déjà été payé (acomptes et soldes moins remboursements).

Le « Prix estimé » ne compte pas dans ce calcul : saisissez la « Main-d'œuvre » et les pièces pour fixer le prix réel.

### Encaisser un acompte

À la réception (« Acompte versé maintenant (DA) ») ou plus tard avec le bouton « Acompte » de la fiche. Le montant doit être plus grand que zéro.

| Champ | Choix |
|---|---|
| « Mode de paiement » | « Espèces », « Carte CIB », « Edahabia », « BaridiMob ». |
| « Espèces dans le tiroir de » | Pour les espèces seulement : une des caisses ouvertes du magasin (« Caisse 1 — Riad Mekki · 12 500,00 DA » par exemple), ou « Coffre (hors caisse) ». Votre propre caisse ouverte est choisie d'avance (ou la seule caisse ouverte). Sans caisse ouverte : « Aucune caisse ouverte : les espèces vont au coffre. » |

Ce qui se passe :

- Espèces dans une caisse : une **entrée d'espèces** est ajoutée à cette caisse, avec le motif « Acompte réparation SAV-00012 (R-…) ». Elle compte dans les espèces attendues à la clôture et apparaît dans le rapport Z (voir [Caisse](03-caisse.md)).
- Espèces au coffre, carte, Edahabia, BaridiMob : le paiement est enregistré sur la réparation, sans toucher aucun tiroir.
- Le serveur refuse une caisse fermée ou d'un autre magasin, et une caisse choisie avec un mode autre qu'espèces.

Les paiements de réparation ne sont pas des tickets de vente : ils ne sont pas dans les ventes ni la TVA (G50). Une fois la réparation livrée, sa main-d'œuvre, ses pièces facturées et le coût des pièces figurent dans l'« État des recettes », bloc « Réparations SAV livrées », et comptent dans le résultat (voir [Rapports](08-rapports.md)).

---

## Envoi au fournisseur (garantie)

Pour une réparation sous garantie, la carte « Envoi au fournisseur (garantie) » suit l'appareil envoyé au fournisseur ou au centre agréé :

| Champ | Règle |
|---|---|
| « Fournisseur » | Texte libre. |
| « Envoyé le » | Date d'envoi. |
| « Revenu le » | Pas avant la date d'envoi (« La date de retour est avant la date d'envoi. »), et seulement si la date d'envoi est remplie (« Indiquez d'abord la date d'envoi. »). |

« Enregistrer l'envoi » garde les dates ; l'historique note « Envoyé au fournisseur … » et « Revenu du fournisseur … ». Sur une réparation hors garantie, le serveur refuse : « L'envoi au fournisseur est réservé aux réparations sous garantie. »

---

## Rendre l'appareil au client

Bouton « Rendre l'appareil » (état « Prêt » ou « Irréparable »). La fenêtre montre « À payer par le client », « Déjà payé » et :

| Cas | Message | Ce qui se passe |
|---|---|---|
| Il reste à payer | « Le client paie {montant} » | Choisissez le mode et la caisse ; le paiement « Solde » est enregistré (entrée d'espèces « Réparation SAV-… » si espèces en caisse). |
| Le client a trop versé (par exemple acompte sur une réparation finalement sous garantie) | « Rendre {montant} au client (trop versé) » | Un « Remboursement » est enregistré ; en espèces depuis une caisse, une sortie d'espèces est faite. Le serveur vérifie que le tiroir contient assez d'espèces. |
| Tout est réglé | « Rien à payer. » | — |

« Appareil rendu » confirme : la réparation passe à « Rendu », avec la date et l'utilisateur, et le « Bon de restitution » s'imprime sur le papier choisi.

Un appareil « Irréparable » se rend de la même façon : le client paie ce qui a été saisi (par exemple une main-d'œuvre de diagnostic), ou rien.

## Annuler une réparation

« Annuler la réparation » (depuis « Reçu », « Diagnostic » ou « Devis envoyé ») rend l'appareil tel quel. S'il y a eu des paiements, la fenêtre prévient « L'acompte de {montant} sera rendu au client. » et demande le mode et la caisse : tout ce qui a été payé est remboursé. La réparation passe à « Annulé ».

---

## Impressions

Le papier se choisit sur la fiche : « Ticket 80 mm » (imprimante de caisse) ou « A5 ». Le choix est gardé sur le poste. Les documents s'impriment en noir sur blanc, dans la langue de l'écran (de droite à gauche en arabe).

| Document | Quand | Contenu |
|---|---|---|
| « Reçu de dépôt » | Automatiquement à la création (en 80 mm), puis à tout moment depuis la fiche | Nom, adresse et téléphone du magasin ; numéro en grand ; « Déposé le » ; « Promis pour » ; client et téléphone ; appareil et IMEI ; garantie et date de fin ; panne ; accessoires ; état de l'appareil ; « Code de déverrouillage : fourni (non imprimé) » s'il y en a un ; prix estimé ; « Acompte versé » ; conditions (présenter le reçu, devis avant toute réparation payante, appareil non récupéré 90 jours après l'avis « prêt » réputé abandonné, sauvegarde des données à la charge du client) ; signatures du client et de la boutique. |
| « Bon de restitution » | Automatiquement à la restitution, ou depuis la fiche (prêt, rendu, irréparable) | Magasin ; numéro ; date de dépôt et de restitution ; client et appareil ; « Travaux effectués » (le diagnostic) ; pièces et main-d'œuvre (sans prix sous garantie) ; « À payer par le client » ; chaque paiement ; « Reste à payer » ; pour une réparation payante rendue : « Garantie de la réparation : 3 mois sur la pièce remplacée. » ; « Appareil reçu en bon état de fonctionnement par le client » et cachet de la boutique. |

Il n'y a pas d'étiquette à coller sur l'appareil : notez le numéro SAV à la main ou gardez une copie du reçu avec l'appareil.

## Prévenir le client

Le logiciel fonctionne sans internet : il n'envoie ni SMS ni message. Quand l'appareil est « Prêt », appelez le client au numéro enregistré. La carte « Prêts, non récupérés » rappelle les appareils qui attendent.

## Historique et journal

- L'« Historique » de la fiche garde tout : « Appareil reçu », « Fiche modifiée », « État : … » (avec la remarque), « Paiement … », « Remboursement … », « Pièce ajoutée : … », « Pièce retirée : … », « Envoyé au fournisseur … », « Revenu du fournisseur … », chacun avec la date, l'heure et l'utilisateur.
- Le journal d'audit (Administration) garde aussi : « Réparation enregistrée », « Réparation : changement d'état », « Réparation : appareil rendu », « Réparation : acompte », « Réparation : pièce ajoutée », « Réparation : pièce retirée », « Réparation : envoi fournisseur », « Réparation : code de déverrouillage consulté ».

---

## Les téléphones suivis par IMEI

Dans un magasin de téléphones, chaque téléphone a son numéro (IMEI). Le logiciel suit chaque unité de la réception à la vente, et c'est ce suivi qui permet la vérification de garantie au SAV.

| Étape | Ce qui se passe | Où |
|---|---|---|
| Fiche article | Case « Suivi par numéro de série (IMEI) » et « Garantie (mois) » (0 à 120). Seulement pour les articles vendus à la pièce. | [Articles](02-articles.md) |
| Réception fournisseur | Un IMEI scanné par unité reçue. Un IMEI déjà connu, ou égal au code-barres d'un article, est refusé. La durée de garantie de l'article est gardée sur chaque IMEI à son arrivée. | [Achats et fournisseurs](06-achats-fournisseurs.md) |
| Vente en caisse | Scanner l'IMEI ajoute directement ce téléphone (une ligne par téléphone). Scanner le code-barres du modèle, ou le choisir dans la recherche, ouvre « Quel numéro de série ? » : scannez l'IMEI ou cliquez-le dans la liste des numéros en stock dans ce magasin. Un même IMEI ne peut pas être deux fois sur le ticket (« Ce numéro est déjà sur le ticket »), et la quantité d'une ligne IMEI ne se tape pas. | [Caisse](03-caisse.md) |
| Ticket | Sous la ligne : « IMEI : … » et « Garantie jusqu'au … ». La garantie court à partir du jour de la vente, pour le nombre de mois de l'article ; à 0 mois, pas de garantie. Le client choisi sur le ticket devient l'acheteur du téléphone (une facture faite plus tard pour ce ticket le renseigne aussi). | [Caisse](03-caisse.md) |
| Remboursement | Le téléphone revient en stock, ou est mis de côté comme « Défectueux » si le caissier le coche. Sa garantie et son acheteur sont effacés. | [Caisse](03-caisse.md) |
| Consultation | « Stock › Numéros de série » : recherche par IMEI ou article, état (« En stock », « En transfert », « Vendu », « Retourné au fournisseur », « Défectueux », « Perdu »), réception, vente, client, garantie, historique. | [Stock](04-stock.md) |
| Transfert entre magasins | Stock › « Transferts » : on scanne ou clique les IMEI envoyés ; ils passent « En transfert », puis « En stock » dans le magasin destinataire quand il réceptionne. | [Stock](04-stock.md) |
| SAV | L'IMEI saisi à la réception retrouve l'achat et la garantie. | Ce chapitre |

---

## Questions fréquentes

**Le vendeur ne voit pas le code de déverrouillage.**
C'est voulu : seuls l'administrateur et le gérant ont, par défaut, le droit « Voir le code de déverrouillage ». Le vendeur saisit le code mais ne peut pas le relire. Chaque consultation est notée dans le journal.

**Le client a payé un acompte, mais la réparation est finalement sous garantie.**
À la restitution, le logiciel affiche « Rendre … au client (trop versé) » et enregistre le remboursement.

**Pourquoi ne puis-je pas passer directement de « Reçu » à « Prêt » ?**
L'appareil doit passer par « Commencer la réparation » (« En réparation ») avant « Réparation terminée : prêt ». Le serveur refuse les autres chemins.

**L'IMEI affiche « IMEI inconnu de la boutique ».**
Le téléphone n'a pas été vendu ici (ou l'IMEI est mal saisi). La réparation est possible, mais hors garantie de la boutique.

**Je ne trouve pas l'acompte de réparation dans les ventes du jour.**
Les réparations ne sont pas des tickets de vente. Un acompte ou un solde en espèces mis dans une caisse apparaît comme « Entrée » dans le tiroir (rapport X et Z) ; les réparations livrées ont leur bloc dans l'« État des recettes » (main-d'œuvre, pièces, coût des pièces, marge SAV) ; le total encaissé du mois est dans la carte « Encaissé ce mois » du SAV.

**Puis-je utiliser un téléphone du stock comme pièce ?**
Non : un article suivi par IMEI ne peut pas servir de pièce. Utilisez des articles vendus à la pièce sans IMEI (écran, batterie, verre trempé…).
