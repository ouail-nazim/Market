# 03. Caisse

**À quoi ça sert** : la caisse sert à vendre au comptoir. Le caissier ouvre sa caisse en comptant le fond, scanne les articles, encaisse (espèces, carte, crédit, points…), puis clôture en fin de journée avec un comptage « à l'aveugle » et un rapport Z. Les actions sensibles (supprimer une ligne, changer un prix, rembourser…) demandent le code PIN d'un responsable quand le rôle du caissier l'exige.

On y arrive par le menu « Caisse ». Le menu s'affiche pour les rôles qui ont le droit « Vendre » (Admin, Gérant, Caissier par défaut ; jamais le Magasinier).

Toutes les règles de droits citées ici viennent du tableau des droits (voir [Rôles et droits](01-roles-et-droits.md)). « Oui » = permis, « Non » = interdit, « Approbation » = permis avec le code PIN d'un responsable.

---

## 1. Ouvrir la caisse (fond de caisse)

**Écran** : menu « Caisse ». Si vous n'avez pas encore de caisse ouverte, l'écran « Ouverture de caisse » s'affiche : « Choisissez votre caisse et comptez le fond de caisse. »

| Élément | Ce qu'il fait |
|---|---|
| Tuiles des caisses (« Caisse 1 », « Caisse 2 »…) | Les caisses actives du magasin. Une caisse déjà ouverte par quelqu'un affiche « Ouverte par {nom} ». S'il n'y a qu'une caisse libre, elle est choisie d'office. |
| « Fond de caisse » | Comptage du tiroir, coupure par coupure : 2 000, 1 000 et 500 DA (« Billet »), 200 DA (« Billet + pièce », les deux comptés ensemble), 100, 50, 20, 10 et 5 DA (« Pièce »). Le montant de chaque ligne et le « Total compté » se calculent tout seuls. |
| « Ouvrir la caisse » | Ouvre votre session sur la caisse choisie avec ce fond. |

Astuce clavier : tapez un nombre puis **Entrée** pour passer à la coupure suivante ; Entrée sur la dernière coupure valide l'ouverture.

Règles vérifiées par le serveur :
- Une personne n'a qu'une caisse ouverte à la fois dans un magasin (« Vous avez déjà une caisse ouverte »).
- Une caisse n'a qu'une session ouverte (« Cette caisse est déjà ouverte par quelqu'un d'autre »). Pour une caisse restée ouverte, voir [§ 15 Reprendre la caisse d'un autre](#15-reprendre-la-caisse-dun-autre).
- Le fond peut être 0 (aucune coupure comptée).
- Aucune vente n'est possible sans caisse ouverte (« Aucune caisse ouverte : ouvrez d'abord votre caisse »).
- Sans caisse dans le magasin : « Aucune caisse dans ce magasin : demandez à l'administrateur d'en créer une. » Les caisses se créent dans Administration › Magasins (voir [Paramètres](10-parametres.md)).

**Droit** : « Ouvrir une session de caisse » — Admin, Gérant, Caissier : Oui. Sans ce droit : « Votre rôle ne permet pas d'ouvrir une caisse. »

---

## 2. L'écran de vente

En haut, la barre rappelle « {caisse} · {caissier} · depuis {heure} » et propose les boutons : « Remboursement », « Entrée / sortie », « Versement client », « Ouvrir le tiroir », « Rapport X », « Réimprimer », la case « Ticket auto », « Facture » et « Clôturer la caisse ». Un bouton n'apparaît que si votre rôle a « Oui » ou « Approbation » pour l'action.

Au centre : le champ « Scanner ou chercher (3*code pour 3 articles)… » et le ticket en cours avec les colonnes « Article », « Prix unit. », « Qté », « Remise », « Total ». Sous le ticket, le rappel des raccourcis clavier.

À droite : le total « À payer · N article(s) (M ligne(s)) », le client (« Client de passage » par défaut) et les boutons « Payer », « Espèces sans rendu », « Quantité », « Remise », « Prix », « Remise ticket », « Mettre en attente », « Tickets en attente », « Annuler le ticket ».

Le compteur d'articles additionne les quantités des articles à la pièce et compte 1 pour chaque ligne pesée.

Après un paiement, l'écran vide montre le « Rendu » en grand, avec le numéro et le total du ticket.

---

## 3. Scanner et chercher un article

- **Scanner** un code-barres : l'article s'ajoute. Scanner le même article à la pièce plusieurs fois augmente la quantité de sa ligne.
- **Code d'un pack** (par exemple un pack de 6) : la quantité du pack est ajoutée d'un coup (la quantité est enregistrée avec le code-barres de l'article, voir [Articles](02-articles.md)).
- **Multiplier** : tapez `3*` devant le code (`3*6131009000419`) pour 3 articles. Pour un article pesé, `0,750*code` donne directement 0,750 kg.
- **Chercher par nom** : tapez au moins 2 lettres (nom en français ou en arabe). Une liste s'affiche avec le prix, le stock (« Stock {n} ») et le badge « Au poids » ou « Service ». Choisissez avec ↑ ↓ puis Entrée, ou cliquez.
- **Code inconnu** : « Code {code} introuvable : ni article, ni carte de fidélité. » Le champ est vidé pour le scan suivant.
- **Carte de fidélité** scannée dans ce même champ : le client est choisi (« Client : {nom} »).

Vous pouvez taper n'importe où sur l'écran : les lettres vont dans le champ de scan.

Limites vérifiées par le serveur :
- 10 000 au plus par ligne : « Quantité trop grande (10 000 au plus par ligne) : un code-barres a-t-il été tapé comme quantité ? »
- Un article vendu à la pièce se vend en quantité entière : « Article vendu à l'unité : quantité entière seulement ».
- Un article inactif est refusé (« Article inconnu ou inactif »).
- Les prix viennent toujours du serveur (prix du magasin, liste de prix du client, promotions du jour), jamais de l'écran.

**Promotions** : la meilleure promotion en cours s'applique toute seule. La ligne affiche le nom de la promotion en badge et le montant déduit ; le total à droite affiche « Promotions : − {montant} ». Les promotions se règlent dans [Articles](02-articles.md).

**Articles à numéro de série (IMEI)** : en scannant l'article, une fenêtre demande quel numéro est vendu (scan ou choix dans la liste des numéros en stock du magasin). Chaque numéro fait sa propre ligne, à quantité 1. On peut aussi scanner directement le numéro de série.

**Services (en cours)** : un article de type service apparaît dans la recherche avec le badge « Service » et sans stock. Il se vend et se rembourse sans mouvement de stock. Cette partie est en cours de développement.

---

## 4. Étiquettes de balance et pesée

### Étiquettes imprimées par la balance

Une balance du magasin imprime une étiquette à code-barres (13 chiffres). Le logiciel la reconnaît à ses 2 premiers chiffres, réglés dans les paramètres des articles :

| Préfixe (par défaut) | Contenu de l'étiquette | À la caisse |
|---|---|---|
| 21 | code balance de l'article (5 chiffres) + **poids en grammes** | quantité = poids, prix = prix au kg × poids |
| 23 | code balance de l'article + **prix** de l'étiquette | le prix de l'étiquette est gardé ; la quantité est recalculée à partir du prix au kg |

Le prix d'une étiquette « prix » est lu en centimes, ou en dinars si la boutique a choisi ce réglage (utile pour la viande et le fromage, au-delà de 999,99 DA). Une ligne venant d'une étiquette ne peut pas changer de quantité ni de prix (boutons « − », « + », « Quantité » et « Prix » grisés). Si l'étiquette n'est pas reconnue au paiement : « Étiquette de balance non reconnue : scannez-la à nouveau ».

### Pesée à la caisse

Un article vendu au poids sans étiquette (scanné ou choisi dans la recherche) ouvre la fenêtre « Pesée » :

| Élément | Rôle |
|---|---|
| « Poids (kg) » | poids tapé au clavier ou au pavé à l'écran (virgule ou point acceptés, 3 décimales au plus). « Posez l'article sur la balance puis tapez le poids, par exemple 0,750 » |
| « Prix au kg » × poids = « Total de la ligne » | calcul en direct |
| « Valider » | ajoute la ligne (une ligne par pesée) |

Le poids doit être supérieur à 0 et inférieur à 1 000 kg. Pour corriger une pesée : cliquez sur le poids de la ligne ou appuyez sur F2.

> À vérifier : le code ne lit pas le poids directement depuis une balance branchée sur le PC ; le poids est tapé par le caissier.

---

## 5. Quantité, suppression, annulation

| Action | Comment | Droit (Admin / Gérant / Caissier) |
|---|---|---|
| Augmenter la quantité | « + » sur la ligne, F2 « Quantité », ou scanner à nouveau | « Vendre » : Oui / Oui / Oui |
| Baisser la quantité | « − » sur la ligne ou F2 avec une quantité plus petite | « Supprimer une ligne du ticket » : Oui / Oui / **Approbation** |
| Supprimer une ligne | ✕ sur la ligne, ou touche **Suppr** (champ de scan vide) | « Supprimer une ligne du ticket » : Oui / Oui / **Approbation** |
| Annuler tout le ticket | « Annuler le ticket » puis « Valider » (« Annuler tout le ticket en cours ? ») | « Annuler une vente » : Oui / Oui / **Approbation** |

Baisser une quantité compte comme retirer des articles déjà scannés : même droit que supprimer une ligne. Pour un caissier, **chaque** suppression et chaque annulation demande le code du responsable (une approbation ne vaut que pour une action). Les lignes supprimées et les tickets annulés sont comptés dans les rapports X et Z.

---

## 6. Remises

| Remise | Comment | Saisie |
|---|---|---|
| Sur une ligne | sélectionner la ligne, F3 « Remise » → « Remise sur la ligne (DA) » | montant en dinars sur le total de la ligne |
| Sur le ticket | F6 « Remise ticket » → « Remise sur le ticket (DA) » | montant en dinars sur tout le ticket |

Limites vérifiées par le serveur (« Remise incorrecte » sinon) :
- la remise d'une ligne ne dépasse pas le total de la ligne après promotion ;
- la remise du ticket ne dépasse pas le sous-total ;
- une remise n'est jamais négative.

Il n'y a pas de plafond en pourcentage : le contrôle se fait par le droit.

**Droit** : « Accorder une remise » — Admin, Gérant, Caissier : Oui par défaut. Si l'administrateur met « Approbation » pour un rôle, le code du responsable est demandé une seule fois pour le ticket (les remises suivantes du même ticket passent).

Sur le ticket imprimé : « Sous-total », « Remise ticket » ; sur la ligne : « − montant ».

---

## 7. Changer le prix (F5)

Sélectionnez la ligne, F5 « Prix » → « Nouveau prix unitaire (DA) ». Le prix normal reste affiché barré à côté du nouveau.

- Un prix tapé remplace toute promotion sur la ligne.
- Il ne peut pas dépasser le prix maximum légal de l'article : « Prix de vente au-dessus du prix maximum légal ».
- Un prix négatif est refusé.
- Impossible sur une ligne venant d'une étiquette de balance.

**Droit** : « Modifier un prix en caisse » — Admin : Oui, Gérant : Oui, Caissier : **Approbation** (une fois par ticket).

---

## 8. Approbation par le code PIN du responsable

Quand votre rôle a « Approbation » pour une action, la fenêtre « Approbation du gérant » s'ouvre :
- « Action demandée : {nom de l'action} » ;
- « Code PIN du gérant » : un responsable tape son PIN sur le pavé (clavier physique accepté, y compris AZERTY et chiffres arabes) ;
- « Annuler » ou **Échap** annule seulement l'approbation (« Action annulée ») ; la fenêtre en dessous reste ouverte.

Règles vérifiées par le serveur :
- Le PIN doit être celui d'un **autre** utilisateur, actif, qui a **« Oui »** pour cette action précise. Sinon : « Code PIN incorrect ou sans droit pour cette action ». Le PIN d'un autre caissier ne marche donc pas.
- L'accord sert une seule fois, pour cette action et ce caissier, et expire au bout de 2 minutes.
- Après 5 codes faux en 5 minutes : « Trop d'essais : réessayez dans 5 minutes ».
- Chaque accord et chaque refus est écrit dans le journal (« Approbation accordée », « Approbation refusée »), avec le nom du responsable.

Actions de la caisse qui peuvent demander le PIN (réglage par défaut du Caissier) :

| Action | Libellé du droit | Caissier par défaut | Accord valable |
|---|---|---|---|
| Supprimer une ligne / baisser une quantité | « Supprimer une ligne du ticket » | Approbation | pour une seule ligne |
| Annuler le ticket | « Annuler une vente » | Approbation | une fois |
| Changer un prix | « Modifier un prix en caisse » | Approbation | pour tout le ticket |
| Remise | « Accorder une remise » | Oui | pour tout le ticket (si réglé sur Approbation) |
| Crédit au-delà du plafond / client sans crédit | « Dépasser le plafond de crédit » | Approbation | pour tout le ticket |
| Remboursement | « Rembourser un ticket » | Approbation | un remboursement |
| Entrée ou sortie d'argent | « Entrée ou sortie d'espèces » | Approbation | un mouvement |
| Ouvrir le tiroir | « Ouvrir le tiroir-caisse » | Approbation | une ouverture |
| Clôturer avec un écart au-delà du seuil | « Clôturer la caisse avec un écart » | Approbation | une clôture |
| Reprendre une caisse en cours d'utilisation | « Reprendre une caisse en cours d'utilisation par un autre » | Approbation | une reprise |

Admin et Gérant ont « Oui » partout dans la caisse par défaut (le Gérant passe sans PIN, y compris pour le dépassement de plafond).

---

## 9. Le client à la caisse

Le bouton client à droite (ou **F4**) ouvre la fenêtre « Client » :
- champ « Nom, téléphone ou carte… » : la liste se met à jour en tapant ; Entrée choisit la carte scannée ou le seul résultat ;
- chaque client affiche son type (« Revendeur », « Entreprise »), le badge « Plafond dépassé » s'il y a lieu, et la ligne « Doit {solde} · plafond {plafond} · {n} points » (« Pas de crédit » ou « sans plafond » selon le client) ;
- « Client de passage » enlève le client du ticket ;
- « + Nouveau client : {nom} » (dès 2 lettres tapées) : crée le client avec un « Téléphone ». « Le client est créé sans crédit. Le gérant peut l'autoriser ensuite dans Clients. » Droit « Créer un client » : Admin, Gérant, Caissier : Oui.

Scanner la carte de fidélité dans le champ de scan choisit aussi le client.

Effets du client sur la vente :
- ses prix : un **revendeur** paie les prix de sa liste de gros dès la première pièce ; une liste de prix propre au client s'applique aussi ;
- ses points de fidélité (§ 10) et son crédit (§ 11) ;
- un client archivé est refusé : « Ce client est archivé ».

La fiche client complète se gère dans [Clients](07-clients.md).

---

## 10. Points de fidélité

Les règles se règlent dans Clients (voir [Clients](07-clients.md)) : nombre de dinars pour gagner 1 point, valeur d'un point en dinars, minimum de points pour payer avec.

- **Gagner** : à chaque vente à un client, il gagne 1 point par tranche complète du montant réglé (le montant des articles après remises, sans le droit de timbre et sans la part payée en points). Une vente à crédit rapporte aussi des points.
- **Payer avec des points** : dans « Paiement », mode « Points » (F8). Le message indique « {n} points disponibles, soit {x} au plus », ou « Il faut au moins {n} points pour payer avec ». Seuls des points entiers sont utilisés, jamais plus que ce que le client a.
- Erreurs possibles : « Choisissez un client pour payer avec des points », « Le client n'a pas assez de points », « Le client n'a pas encore assez de points pour payer avec », « Les points de fidélité sont arrêtés ». Le mode « Points » est caché quand la fidélité est arrêtée.
- Le ticket imprimé affiche « Points gagnés / utilisés » et « Vos points ».
- En cas de retour, les points utilisés reviennent au client et les points gagnés sont retirés, en proportion de ce qui est rendu.

Exemple (réglages de la démo Jannah Market) : 1 point par 100 DA, 1 point = 1 DA, 200 points minimum pour payer.

---

## 11. Vente à crédit et plafond

Dans « Paiement », mode « Crédit » (F6) : le montant va sur le carnet du client (sa dette).

- Un client est obligatoire : « Choisissez un client pour une vente à crédit ».
- Le message rappelle « Doit déjà {solde} · plafond {plafond} ».
- Si le client n'a **pas droit au crédit** (« Ce client n'a pas le droit au crédit : le code du gérant sera demandé. ») ou si la vente **dépasse son plafond** (« plafond dépassé, le code du gérant sera demandé »), il faut le droit « Dépasser le plafond de crédit ». Un plafond à 0 veut dire « sans plafond ».
- Le ticket imprimé affiche « Reste dû au carnet ».

**Droits** : « Vendre à crédit » — Admin, Gérant, Caissier : Oui (le mode « Crédit » est caché pour un rôle à « Non ») ; « Dépasser le plafond de crédit » — Admin : Oui, Gérant : Oui, Caissier : Approbation.

**Versement client** (bouton « Versement client » de la barre) : un client rembourse sa dette à la caisse. Choisir le client, taper le « Montant (DA) », choisir le mode : « Espèces », « Carte CIB », « Edahabia », « BaridiMob », « Virement », « Chèque ». Les espèces entrent dans le tiroir (elles comptent dans l'attendu de la clôture) ; tous les modes apparaissent dans les rapports X et Z sous « Règlements clients par mode ». Droit « Encaisser un règlement client » : Admin, Gérant, Caissier : Oui.

---

## 12. Payer

**F9** ou « Payer » ouvre la fenêtre « Paiement ».

### Les modes de paiement

| Touche | Mode | Remarque |
|---|---|---|
| F2 | « Espèces » | paie le reste, avec le droit de timbre |
| F3 | « Carte CIB » | |
| F4 | « Edahabia » | |
| F5 | « BaridiMob » | |
| F6 | « Crédit » | client obligatoire (§ 11) |
| F7 | « Bon d'achat » | seul le montant est enregistré, pas de numéro de bon |
| F8 | « Points » | client obligatoire (§ 10) |

### Comment ça marche

1. Les paiements autres qu'espèces se saisissent d'abord : choisissez le mode, tapez le montant (« Montant {mode} (DA) », par défaut le reste à payer) puis « Ajouter ». Le montant est limité au reste. Une ligne ajoutée s'enlève avec ✕.
2. Le reste se paie en espèces : la fenêtre affiche « Articles », les paiements déjà saisis, « Reste en espèces », « Droit de timbre » et « À encaisser en espèces ».
3. Tapez le « Reçu du client (DA) » puis Entrée ou « F9 Valider ». Boutons rapides : « Montant exact » et des montants ronds au-dessus (multiples de 100, 500, 1 000, 2 000 DA). Le « Rendu » s'affiche en direct.

Règles vérifiées par le serveur : un seul paiement espèces par ticket ; un montant non espèces doit être positif ; les paiements non espèces ne peuvent pas dépasser le total (« Les paiements dépassent le total ») ; le reçu doit couvrir le reste (« Le montant reçu ne couvre pas le reste à payer »).

**F10 « Espèces sans rendu »** : encaisse tout le ticket en espèces, montant exact (droit de timbre compris), sans ouvrir la fenêtre.

Un ticket a un identifiant unique : si le réseau coupe au moment du paiement, un nouvel essai ne crée pas un deuxième ticket.

Le message « Ticket n° {id} — total {total} » confirme la vente.

### Droit de timbre

Le droit de timbre s'applique **seulement à la part payée en espèces** (la carte, Edahabia, BaridiMob, le crédit, le bon et les points n'en paient pas). Il s'ajoute au total du ticket. Règle (réglages par défaut) :

| Part en espèces | Droit de timbre |
|---|---|
| jusqu'à 300 DA | 0 |
| de 300,01 à 30 000 DA | 1 DA par tranche de 100 DA commencée |
| de 30 000,01 à 100 000 DA | 1,50 DA par tranche de 100 DA commencée |
| au-delà de 100 000 DA | 2 DA par tranche de 100 DA commencée |

Avec un minimum de 5 DA dès que le droit s'applique. Le taux dépend du montant total en espèces et s'applique à toutes les tranches.

Exemples : 360 DA en espèces → 4 tranches × 1 DA = 4 DA, donc le minimum **5 DA** (total 365 DA). 2 366 DA → 24 tranches → **24 DA**. 45 000 DA → 450 tranches × 1,50 → **675 DA**. Un ticket de 500 DA payé par carte : **0 DA**.

Ces seuils, taux et le minimum se changent dans Administration › « Caisse et timbre » (droit « Gérer les magasins et la société ») ; la caisse applique les nouvelles valeurs dès le ticket suivant. Voir [Paramètres](10-parametres.md).

---

## 13. Mettre en attente et reprendre un ticket

- **F7 « Mettre en attente »** : le ticket (lignes, client, remises, prix) est mis de côté et l'écran se vide pour le client suivant. Droit « Mettre un ticket en attente » : Admin, Gérant, Caissier : Oui.
- **F8 « Tickets en attente »** : la liste montre l'heure, le client (ou « Client de passage »), le nombre d'articles et qui l'a mis en attente. Cliquez pour le reprendre. Le ticket en cours doit être vide : « Mettez d'abord le ticket en cours en attente ou terminez-le. »

Les tickets en attente sont rangés par caisse : toute personne qui tient cette caisse les voit. Repris par le même caissier, un ticket garde les accords déjà donnés pour lui (prix, remise).

---

## 14. Remboursement (retour d'articles)

Bouton « Remboursement » dans la barre.

1. Tapez le « N° du ticket » puis « Chercher », ou choisissez dans « Derniers tickets ».
2. Le tableau montre chaque article avec « Remboursable » (ce qui n'a pas encore été rendu) et « À rendre ». Tapez la quantité ou cliquez « Tout ».
3. Pour un article à numéro de série, une case permet de le marquer défectueux : il revient puis sort aussitôt du stock comme casse.
4. Validez : « Rembourser en espèces · {montant} », ou, si le ticket a été payé en partie à crédit, « Rembourser (carnet d'abord) · {montant} » : « Ticket payé en partie à crédit : la part à crédit est d'abord retirée du carnet de {client}, le reste est rendu en espèces. »
5. Cas particulier : le client a déjà remboursé une partie de ce crédit, et la part à crédit rendue dépasse sa dette actuelle. Le message « {client} a déjà payé une partie de ce crédit : {montant} sont au-delà de sa dette. Un responsable doit valider. » propose « Rendre {montant} en espèces » ou « Garder {montant} en avance sur le carnet ». Droit « Rendre un crédit déjà payé (espèces ou avance) » — Admin, Gérant : Oui ; Caissier : Approbation. Cette approbation couvre aussi le remboursement lui-même. (en cours : ce cas vient d'être ajouté, à revérifier à l'écran)

Règles vérifiées par le serveur :
- On ne rend pas plus que ce qui reste : « Quantité supérieure à ce qui reste à rembourser ».
- Un remboursement ne se rembourse pas : « Ce ticket ne peut pas être remboursé ».
- Le crédit est rendu en premier (retiré du carnet), puis les espèces.
- Article à la pièce : quantité entière.
- Le montant rendu tient compte de la remise du ticket, en proportion. Le droit de timbre n'est pas rendu.
- La part payée en points revient en points (« La part payée en points est rendue en points au client. »).
- Les articles rendus reviennent en stock (sauf services et articles défectueux).
- Il faut une caisse ouverte : l'argent sort de votre tiroir.

Message : « Retour n° {id} enregistré : {x} en espèces · {x} retirés du carnet · {x} rendus en points ».

**Droit** : « Rembourser un ticket » — Admin : Oui, Gérant : Oui, Caissier : Approbation.

---

## 14 bis. Échange (vêtements, chaussures, sacs, accessoires)

Bouton « Échange » dans la barre (même droit que le remboursement, plus le droit de vendre).

1. Scannez le code-barres imprimé en bas du ticket, ou tapez son « N° du ticket », ou choisissez dans « Derniers tickets ».
2. Cochez les articles rendus comme pour un remboursement (quantité ou « Tout » ; un article à numéro de série rend son numéro, case « Défectueux » possible). Cliquez « Continuer : scanner les nouveaux articles ».
3. Un cadre « Échange · ticket n° {id} » reste au-dessus du ticket avec les articles rendus et la « Valeur rendue ». Boutons « Modifier le retour » et « Annuler l'échange ».
4. Scannez les nouveaux articles comme une vente (promotions recalculées, remises, prix, F2…). Le panneau de droite affiche « Le client paie », « À rendre au client », « Retiré du carnet du client » ou « Échange sans différence », avec la valeur rendue et la valeur des nouveaux articles.
5. F9 (ou « Payer ») :
   - le client paie la différence : la fenêtre « Paiement » habituelle, sur la différence seulement (espèces avec droit de timbre sur la part espèces, carte, Edahabia, BaridiMob, crédit…) ; F10 = différence en espèces sans rendu ;
   - le client récupère de l'argent : « Rendre {x} en espèces » (Entrée), ou « Garder {x} en avance sur le carnet de {client} » si un client est choisi (sinon : « choisissez d'abord le client (F4) ») ;
   - pas de différence : « Valider l'échange ».
6. Un seul ticket « ÉCHANGE n° {id} » est imprimé : ticket d'origine, articles rendus, nouveaux articles, différence, paiement ou somme rendue, TVA nette.

Règles :
- Ticket payé à crédit : le client de l'échange est celui du ticket (F4 bloqué). La part encore due reste sur le carnet pour payer les nouveaux articles ; si les nouveaux articles valent moins, l'écart est d'abord retiré de sa dette, puis rendu. Si le client a payé ce crédit entre-temps, l'argent rendu demande l'accord « Rendre un crédit déjà payé » comme pour un remboursement.
- La part payée en points revient en points ; le droit de timbre du ticket d'origine n'est pas rendu.
- Le caissier a besoin du PIN d'un responsable (droit « Rembourser un ticket »), comme pour un remboursement.
- On ne peut pas mettre un échange en attente ni clôturer la caisse pendant un échange.
- Dans les rapports, un échange compte comme un remboursement + une vente (les deux apparaissent dans les Remboursements et les Tickets ; la valeur reportée apparaît en « Bon d'achat » dans les deux sens, donc 0 au total). Les rapports X et Z montrent le nombre d'« Échanges ».

---

## 15. Reprendre la caisse d'un autre

Si une caisse est restée ouverte (caissier parti, oubli), un autre utilisateur peut la reprendre depuis l'écran « Ouverture de caisse » : il choisit la tuile « Ouverte par {nom} ».

- Message : « Cette caisse est restée ouverte par {nom}. Comptez l'argent du tiroir : ce comptage clôture sa session (rapport Z à son nom) et devient votre fond de caisse. »
- Il compte l'« Argent dans le tiroir » puis clique « Reprendre la caisse ».
- Le Z de l'ancienne session s'affiche (au nom du premier caissier), puis la nouvelle session commence avec ce même comptage comme fond. Le tiroir n'est compté qu'une fois.

Caisse oubliée ou caisse en cours d'utilisation :
- Une caisse est **en cours d'utilisation** si elle a été ouverte aujourd'hui et a servi dans les 30 dernières minutes (vente, mouvement d'argent, action de caisse, ou simple connexion de son caissier). Message : « {nom} a utilisé cette caisse il y a moins de 30 minutes : l'accord d'un responsable est demandé pour la reprendre. » Le Z porte « Caisse en cours d'utilisation, reprise par {nom} avec l'accord d'un responsable ».
- Sinon elle est **oubliée** : reprise sans accord. Le Z porte « Caisse oubliée, clôturée par {nom} ».
- Le contrôle d'écart de la clôture (§ 18) s'applique aussi. Si le responsable qui a approuvé la reprise a « Oui » pour « Clôturer la caisse avec un écart », son accord couvre aussi l'écart : un seul PIN.

**Droits** : « Ouvrir une session de caisse » ; « Reprendre une caisse laissée ouverte par un autre » — Admin, Gérant, Caissier : Oui ; « Reprendre une caisse en cours d'utilisation par un autre » — Admin : Oui, Gérant : Oui, Caissier : Approbation.

---

## 16. Argent du tiroir : entrées, sorties, ouverture

### Entrée / sortie

Bouton « Entrée / sortie » : choisir « Entrée » ou « Sortie », taper le « Montant (DA) » et le « Motif », puis « Valider ». Exemples : sortie pour un achat de sacs, entrée de monnaie.
- Montant positif obligatoire (« Le montant doit être positif »), motif obligatoire (« Le motif est obligatoire »).
- Le mouvement compte dans l'attendu de la clôture et apparaît dans les rapports X et Z.

**Droit** : « Entrée ou sortie d'espèces » — Admin : Oui, Gérant : Oui, Caissier : Approbation.

### Ouvrir le tiroir

Bouton « Ouvrir le tiroir » : ouverture sans vente, notée dans le journal et comptée dans le X et le Z (« Ouvertures du tiroir sans vente »). Message « Tiroir ouvert ».

**Droit** : « Ouvrir le tiroir-caisse » — Admin : Oui, Gérant : Oui, Caissier : Approbation.

> À vérifier : le code actuel enregistre l'ouverture mais n'envoie aucun ordre à un tiroir-caisse branché.

---

## 17. Rapport X (caisse ouverte)

Bouton « Rapport X » : un état de la caisse à tout moment, sans la fermer. Bouton « Imprimer ».

Contenu : en-tête de la société (NIF, RC, NIS, AI), magasin, caisse, caissier ; « Ouverture » ; « Tickets », « Ventes », « Remboursements » (nombre et montant), « Total net », « Remises », « Économies promotions », « Droit de timbre », « Tickets annulés », « Lignes supprimées », « Ouvertures du tiroir sans vente » ; « Par mode de paiement » ; « Règlements clients par mode » ; « TVA par taux (prix TTC) » ; « Tiroir-caisse » : « Fond de caisse », « Espèces », « Remboursements en espèces », « Entrée », « Sortie », « Versements clients ».

La ligne « Attendu » (argent qui devrait être dans le tiroir) **n'est montrée qu'aux rôles qui voient les rapports de ventes** (Admin, Gérant). Le caissier ne la voit pas : c'est la clôture « à l'aveugle ».

**Droit** : « Voir le rapport X » — Admin, Gérant, Caissier : Oui.

---

## 18. Clôturer la caisse (comptage à l'aveugle)

Bouton « Clôturer la caisse » (grisé tant qu'un ticket est en cours). La fenêtre « Clôture de la caisse » : « Comptez le tiroir billet par billet et pièce par pièce. Le montant attendu s'affiche après la clôture. »

1. Comptez chaque coupure (Entrée passe à la suivante). Le « Total compté » s'affiche.
2. « Clôturer et éditer le Z ».

Calcul fait par le serveur :
- **Attendu** = fond de caisse + espèces des ventes (droit de timbre compris, remboursements en espèces déduits) + entrées + versements clients en espèces − sorties.
- **Écart** = compté − attendu (négatif = il manque de l'argent).
- Si l'écart dépasse **200 DA** en plus ou en moins (seuil par défaut), il faut le droit « Clôturer la caisse avec un écart » : pour un caissier, le PIN d'un responsable. Le Z affiche alors « Écart approuvé par {nom} ».
- Un écart sous le seuil passe sans accord, mais il est quand même noté sur le Z.

**Droit** : « Ouvrir une session de caisse » pour clôturer ; « Clôturer la caisse avec un écart » — Admin : Oui, Gérant : Oui, Caissier : Approbation.

Le seuil (200 DA par défaut) se change dans Administration › « Caisse et timbre », champ « Écart accepté sans accord (DA) ». Voir [Paramètres](10-parametres.md).

---

## 19. Rapport Z

Le Z s'affiche juste après la clôture, avec « Imprimer » et « Nouvelle ouverture de caisse ».

Il reprend tout le contenu du X, plus : « Rapport Z n° {numéro} » (numéros qui se suivent pour toutes les caisses), « Clôture », « Attendu », le détail du comptage (« 4 × 2 000,00 DA »…), « Total compté », « Écart », et selon le cas « Écart approuvé par {nom} », « Caisse oubliée, clôturée par {nom} » ou « Caisse en cours d'utilisation, reprise par {nom} avec l'accord d'un responsable ».

Le Z est figé au moment de la clôture : il ne change plus. On le retrouve dans Rapports › « Rapports Z » (voir [Rapports](08-rapports.md)) : tous les Z avec « Voir les rapports de ventes », ses propres Z avec « Voir ses propres rapports Z (menu Rapports) » (le caissier : menu « Rapports », onglet « Rapports Z » seul).


---

## 20. Impression du ticket

- Le ticket s'imprime sur rouleau 80 mm par la fenêtre d'impression du système.
- **« Ticket auto »** (« Imprimer le ticket automatiquement ») : coché, la fenêtre d'impression s'ouvre seule après chaque paiement. Réglage **par caisse**, coché par défaut. La case n'est visible que pour les rôles qui ont « Oui » à « Changer les options d'une caisse (impression automatique du ticket) » (Admin, Gérant ; Caissier : Non).
- **« Réimprimer »** (ou **Ctrl+P**) : réimprime le dernier ticket.
- **« Facture »** : fait la facture du dernier ticket de vente. Il faut un client avec NIF (entreprise) ; sinon une fenêtre demande pour qui faire la facture. Voir [Clients](07-clients.md).

Le ticket porte : l'en-tête de la société (NIF, RC, NIS, AI), le magasin, la caisse, le caissier, le numéro et la date, le client, chaque ligne (quantité × prix, remise, promotion, IMEI et garantie), « {n} article(s) ({m} ligne(s)) », « Sous-total », « Remise ticket », « Droit de timbre », « Total », les paiements, « Rendu », « Économies promotions », les points, « Reste dû au carnet », le numéro de facture, la TVA par taux (« TVA », « HT », « TVA », « TTC ») et « Merci de votre visite ».

> À vérifier : aucun réglage d'imprimante (nom, largeur, logo) n'existe dans le logiciel ; le choix de l'imprimante se fait dans la fenêtre d'impression du système.

---

## 21. Raccourcis clavier

### Écran de vente (aucune fenêtre ouverte)

| Touche | Action |
|---|---|
| F2 | « Quantité » de la ligne choisie (« Pesée » pour un article au poids) |
| F3 | « Remise » sur la ligne choisie |
| F4 | « Client » |
| F5 | « Prix » de la ligne choisie |
| F6 | « Remise ticket » |
| F7 | « Mettre en attente » |
| F8 | « Tickets en attente » |
| F9 | « Payer » |
| F10 | « Espèces sans rendu » |
| Entrée | Ajouter l'article scanné ou le résultat surligné |
| ↑ ↓ | Parcourir la liste de recherche ; sinon choisir la ligne du ticket |
| Suppr | Supprimer la ligne choisie (champ de scan vide) |
| Échap | Vider la recherche ; dans une fenêtre : la fermer |
| Ctrl+P | Imprimer le dernier ticket |
| toute lettre ou chiffre | va dans le champ de scan |

### Fenêtre « Paiement »

| Touche | Action |
|---|---|
| F2 à F8 | Espèces, Carte CIB, Edahabia, BaridiMob, Crédit, Bon d'achat, Points |
| Entrée | « Ajouter » le paiement (ou valider en espèces) |
| F9 | Valider le paiement |
| Échap | Fermer |

### Autres fenêtres

| Fenêtre | Touche | Action |
|---|---|---|
| Comptage (ouverture, clôture, reprise) | Entrée | coupure suivante ; sur la dernière : valider |
| « Pesée », « Quantité », « Remise », « Prix » | Entrée | « Valider » |
| « Client » | Entrée | choisir la carte scannée ou le seul résultat |
| « Approbation du gérant » | chiffres, Échap | taper le PIN ; Échap annule l'approbation seulement |

---

## 22. Récapitulatif des droits de la caisse

| Droit | Admin | Gérant | Caissier | Magasinier |
|---|---|---|---|---|
| « Ouvrir une session de caisse » | Oui | Oui | Oui | Non |
| « Vendre » | Oui | Oui | Oui | Non |
| « Supprimer une ligne du ticket » | Oui | Oui | Approbation | Non |
| « Annuler une vente » | Oui | Oui | Approbation | Non |
| « Accorder une remise » | Oui | Oui | Oui | Non |
| « Modifier un prix en caisse » | Oui | Oui | Approbation | Non |
| « Rembourser un ticket » | Oui | Oui | Approbation | Non |
| « Vendre à crédit » | Oui | Oui | Oui | Non |
| « Dépasser le plafond de crédit » | Oui | Oui | Approbation | Non |
| « Changer les options d'une caisse (impression automatique du ticket) » | Oui | Oui | Non | Non |
| « Mettre un ticket en attente » | Oui | Oui | Oui | Non |
| « Voir le rapport X » | Oui | Oui | Oui | Non |
| « Encaisser un règlement client » | Oui | Oui | Oui | Non |
| « Entrée ou sortie d'espèces » | Oui | Oui | Approbation | Non |
| « Ouvrir le tiroir-caisse » | Oui | Oui | Approbation | Non |
| « Clôturer la caisse avec un écart » | Oui | Oui | Approbation | Non |
| « Reprendre une caisse laissée ouverte par un autre » | Oui | Oui | Oui | Non |
| « Reprendre une caisse en cours d'utilisation par un autre » | Oui | Oui | Approbation | Non |
| « Créer un client » | Oui | Oui | Oui | Non |

Ce sont les valeurs par défaut ; l'administrateur peut les changer (voir [Rôles et droits](01-roles-et-droits.md)).

---

## Questions fréquentes

**Le caissier ne voit pas le montant attendu avant de clôturer : est-ce normal ?**
Oui. C'est la clôture à l'aveugle : le caissier compte d'abord, l'attendu et l'écart s'affichent seulement sur le Z. Le gérant et l'admin voient l'attendu dans le rapport X.

**Le PIN d'un autre caissier est refusé pour approuver.**
Normal : le PIN doit être celui d'un utilisateur qui a « Oui » pour cette action (gérant ou admin par défaut). Le message est « Code PIN incorrect ou sans droit pour cette action ».

**Pourquoi le total a 5 DA de plus que les articles ?**
C'est le droit de timbre minimum sur un paiement en espèces de plus de 300 DA. Payé par carte, Edahabia ou BaridiMob, il n'y a pas de droit de timbre.

**« Quantité trop grande (10 000 au plus par ligne) » s'affiche.**
Un code-barres a sans doute été tapé ou scanné dans la quantité (par exemple `6131009000419*code`). Corrigez la quantité.

**Je ne peux pas reprendre un ticket en attente.**
Le ticket en cours doit être vide : mettez-le en attente (F7) ou terminez-le, puis F8.

**Un collègue est parti sans clôturer sa caisse.**
Choisissez sa caisse « Ouverte par {nom} » sur l'écran d'ouverture, comptez le tiroir et cliquez « Reprendre la caisse ». Si elle a servi dans les 30 dernières minutes, un responsable doit donner son PIN.
