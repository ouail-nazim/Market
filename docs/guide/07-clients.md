# 07. Clients, crédit, fidélité et promotions

**À quoi ça sert** : garder la liste de vos clients, tenir leur carnet de crédit (ce qu'ils doivent et ce qu'ils versent), leur donner des points de fidélité, faire des factures aux entreprises et préparer les promotions que la caisse applique toute seule.

On y arrive par le menu **« Clients »**. Ce menu est visible pour ceux qui ont le droit « Vendre », « Créer un client » ou « Modifier un client » : l'Admin, le Gérant et le Caissier. Le Magasinier ne le voit pas.

La page a cinq onglets. Chacun n'apparaît que si vous avez le droit qui va avec :

| Onglet | Ce qu'on y fait | Qui le voit (par défaut) |
|---|---|---|
| « Clients » | La liste et la fiche de chaque client | Admin, Gérant, Caissier |
| « Carnet de crédit » | Les dettes à encaisser et les clients à relancer | Admin, Gérant, Caissier |
| « Factures » | Les factures et factures d'avoir des clients | Admin, Gérant, Caissier |
| « Promotions » | La liste des promotions et leur création | Tous ceux qui ouvrent le menu ; seuls l'Admin et le Gérant peuvent les modifier |
| « Fidélité et réglages » | Les règles des points et du rappel des dettes | Admin seulement |

Les montants s'affichent en dinars (DA). Les droits sont expliqués dans [Rôles et droits](01-roles-et-droits.md).

---

## 1. La liste des clients

**Accès** : « Clients » › onglet « Clients ».

En haut, quatre chiffres (si vous avez le droit de voir le crédit, voir plus bas) :

| Chiffre | Ce qu'il montre |
|---|---|
| « Total à encaisser » | La somme de ce que tous les clients doivent |
| « Clients qui doivent » | Le nombre de clients qui ont une dette |
| « Dettes de plus de 60 jours » | La part des dettes qui a plus de 60 jours |
| « Avances des clients » | L'argent que des clients ont versé en trop (le magasin le leur doit) |

**Recherche** : la case « Nom, téléphone, carte ou NIF… » cherche dans le nom et le téléphone (une partie suffit). Pour la carte de fidélité et le NIF, il faut taper le numéro complet. La liste montre au plus 500 clients : affinez la recherche si besoin.

**Filtres** :

| Filtre | Clients montrés |
|---|---|
| « Tous » | Les clients actifs |
| « Qui doivent » | Les clients actifs qui ont une dette |
| « Plafond dépassé » | Les clients actifs qui doivent plus que leur plafond, ou qui doivent alors que le crédit ne leur est pas permis |
| « Avances » | Les clients qui ont payé d'avance |
| « Archivés » | Les clients archivés |

**Colonnes** : nom (avec un badge « Revendeur » ou « Entreprise », « Archivé », « Plafond dépassé »), téléphone, carte de fidélité, « Points », « Plafond » (« Sans plafond » ou « Pas de crédit »), « Doit ». Une dette s'affiche en rouge ; une avance en vert avec « d'avance ».

**Boutons** :
- « Nouveau client » : ouvre une fiche vide. Droit « Créer un client » (Admin, Gérant, Caissier).
- « Encaisser un versement » sur la ligne d'un client qui doit : voir [section 4](#4-encaisser-un-versement). Droit « Encaisser un règlement client » (Admin, Gérant, Caissier).
- Cliquer sur une ligne ouvre la fiche du client.

---

## 2. La fiche client

**Accès** : cliquer sur un client dans la liste, ou « Nouveau client ».

En haut : le nom, les badges, « Retour », et les boutons « Encaisser un versement » et « Corriger le carnet » (selon vos droits).

Puis des cases de chiffres :

| Case | Ce qu'elle montre |
|---|---|
| « Doit » ou « Avance du client » | Ce que le client doit (ou a payé d'avance) |
| « Plafond » | Le plafond de crédit, « Sans plafond » ou « Pas de crédit » |
| « Points » | Ses points, avec leur valeur en DA |
| « Achats » | Le total de ses achats et le nombre de tickets |
| « Ancienneté de la dette » | La dette coupée en « 0 à 30 jours », « 31 à 60 jours », « Plus de 60 jours » |

Quatre onglets : « Relevé », « Achats », « Points », « Fiche ». Un nouveau client s'ouvre directement sur « Fiche ».

### 2.1 Onglet « Fiche » : les informations du client

**Type de client** (trois boutons) :

| Type | Pour qui | Ce que ça change |
|---|---|---|
| « Particulier » | Un voisin, un client de tous les jours | Rien de spécial |
| « Revendeur » | Une épicerie ou un commerçant qui achète pour revendre | Il peut avoir une « Liste de prix de gros » : il paie ces prix dès la première pièce |
| « Entreprise » | Une société qui demande des factures | Le NIF est obligatoire |

**Identité** :

| Champ | Explication |
|---|---|
| « Nom » (ou « Raison sociale » pour une entreprise) | Obligatoire |
| « Téléphone » | Sert aussi à la recherche |
| « Adresse » | Imprimée sur les factures |
| « Carte de fidélité » | Le code de la carte. Une carte ne peut appartenir qu'à un seul client |

**Identifiants fiscaux** (seulement pour « Revendeur » et « Entreprise ») :

| Champ | Règle vérifiée |
|---|---|
| « NIF » | 15 chiffres, ou 20 chiffres pour les nouvelles cartes. Obligatoire pour une entreprise |
| « RC » | Texte libre (lettres, chiffres, barres) |
| « NIS » | 15 chiffres |
| « AI » (article d'imposition) | 11 chiffres |

Vous pouvez taper les numéros avec des espaces : ils sont enlevés à l'enregistrement. Un numéro de la mauvaise longueur est refusé (« NIF incorrect : 15 ou 20 chiffres », « NIS incorrect : 15 chiffres », « Article d'imposition incorrect : 11 chiffres »).

**« Liste de prix de gros »** (seulement pour « Revendeur ») : on choisit une liste de prix de type gros, ou « Aucune (prix normaux) ». Le revendeur paie le prix de sa liste dès la première pièce, tant que la liste est active et dans ses dates. Si le prix normal du jour est plus bas, c'est le plus bas qui compte. Les listes de prix se préparent dans [Articles](02-articles.md).

**« Crédit (carnet) »** :

| Champ | Explication |
|---|---|
| « Peut acheter à crédit » | Coché : le client peut acheter « à crédit » en caisse |
| « Plafond de crédit (DA, 0 = sans plafond) » | Le maximum que le client peut devoir. 0 = pas de limite |

Au-delà du plafond, ou si le crédit n'est pas permis, la caisse demande le code du gérant (voir [section 3.2](#32-la-vente-à-crédit-en-caisse)).

**Autres** : « Notes » (texte libre) et, pour un client déjà créé, « Client actif (décocher pour l'archiver) ». On ne supprime jamais un client : on l'archive. Un client archivé ne peut plus être choisi en caisse (« Ce client est archivé »), mais son historique reste.

**Droits** :
- Créer un client : « Créer un client » (Admin, Gérant, Caissier).
- Modifier un client existant : « Modifier un client » (Admin, Gérant).
- Le crédit, le plafond et la liste de prix ne sont fixés que par quelqu'un qui a « Modifier un client ». Quand un caissier crée un client, le serveur le crée toujours **sans crédit**, avec un plafond à 0 et sans liste de prix, même si on essaie autre chose. Le gérant peut ensuite permettre le crédit.

**Créer un client depuis la caisse** : dans la caisse, bouton « Client » (touche F4), tapez le nom puis « Nouveau client : … ». Le client est créé comme « Particulier », sans crédit.

### 2.2 Onglet « Relevé » : le carnet du client

Le relevé montre chaque opération du carnet, de la plus ancienne à la plus récente, avec le solde après chaque ligne.

| Élément | Explication |
|---|---|
| « Du » / « au » | Choisir une période |
| « Ce mois » | Du 1er du mois à aujourd'hui |
| « Tout l'historique » | Enlève la période |
| « Imprimer le relevé » | Imprime le relevé sur A4, avec « Signature du client » et « Le magasin » |

Colonnes : « Date », « Opération », « Par » (l'utilisateur), « Doit (+) », « Payé (−) », « Solde ». La première ligne est le « Solde au début » de la période ; la dernière donne les « Totaux et solde à la fin ».

Types d'opération :

| Opération | D'où elle vient |
|---|---|
| « Achat à crédit » | Une vente payée en partie ou en totalité « Crédit » en caisse |
| « Versement » | Un versement du client (avec son mode de paiement) |
| « Retour d'articles » | Un retour d'un ticket payé à crédit (la part à crédit est retirée du carnet en premier) |
| « Dette reprise » | Une dette recopiée du cahier papier |
| « Correction » | Une correction faite par le gérant |

**Règle importante** : une ligne du carnet ne peut jamais être modifiée ni supprimée. Pour corriger une erreur, on ajoute une ligne de correction. Le solde du client est toujours la somme de son carnet.

### 2.3 Onglet « Achats »

La liste des tickets du client (les 200 derniers) : « Ticket », « Date », « Magasin », « Total », « Dont crédit », « Facture ». Un retour porte le badge « Retour ».

Pour un revendeur ou une entreprise, chaque ticket de vente a le bouton « Faire la facture » (ou « Imprimer la facture » s'il est déjà facturé). Voir [section 7](#7-les-factures-clients).

### 2.4 Onglet « Points »

En haut, la règle du moment, par exemple « 1 point pour 100,00 DA d'achat · 1 point = 1,00 DA », ou « Les points de fidélité sont arrêtés. »

La liste montre chaque mouvement de points :

| Mouvement | Quand |
|---|---|
| « Gagnés » | À chaque achat |
| « Utilisés au paiement » | Quand le client paie avec ses points |
| « Rendus (retour) » | Retour d'un ticket payé avec des points |
| « Repris (retour) » | Retour d'un ticket qui avait fait gagner des points |
| « Correction » | Ajout ou retrait à la main |
| « Points repris » | Points venus de l'ancienne version du logiciel |

**« Corriger les points »** : « Ajouter » ou « Retirer » un nombre de points, avec un « Motif » obligatoire. Un client ne peut pas finir avec moins de 0 point (« Le client n'a pas assez de points »). Droit « Modifier un client » (Admin, Gérant).

---

## 3. Le carnet de crédit

### 3.1 Comment se forme la dette

Le solde d'un client (« Doit ») bouge seulement par des lignes du carnet :
- **plus** : achat à crédit, dette reprise du cahier, correction « Ajouter à la dette » ;
- **moins** : versement, retour remboursé sur le carnet, correction « Retirer de la dette ».

Si un client verse plus que sa dette, le reste devient une **avance** (solde négatif, affiché en vert). L'avance n'est pas comptée dans le « Total à encaisser ».

### 3.2 La vente à crédit en caisse

1. En caisse, choisir le client (bouton « Client », touche F4, ou scanner sa carte de fidélité).
2. « Payer », puis le mode « Crédit » (touche F6). L'écran rappelle « Doit déjà … · plafond … ».
3. Valider.

Règles vérifiées par le serveur :
- Pas de crédit sans client : « Choisissez un client pour une vente à crédit ».
- Il faut le droit « Vendre à crédit » (Admin, Gérant, Caissier).
- Si le client n'a pas droit au crédit, ou si **sa dette + le crédit de ce ticket** dépasse son plafond (plafond différent de 0), il faut le droit « Dépasser le plafond de crédit ». L'Admin et le Gérant l'ont. Le Caissier ne l'a qu'**avec l'accord du gérant** : la fenêtre « Approbation du gérant » s'ouvre et le gérant tape son « Code PIN du gérant ». Ce dépassement est noté dans le journal.
- Un client archivé ne peut pas acheter.

Le ticket imprimé montre « Reste dû au carnet » quand le client doit encore de l'argent.

### 3.3 Onglet « Carnet de crédit »

**Accès** : « Clients » › « Carnet de crédit ». Droit : « Modifier un client », « Encaisser un règlement client » ou « Voir les rapports de ventes » (Admin, Gérant, Caissier).

En haut : « Total à encaisser », « 0 à 30 jours », « 31 à 60 jours », « Plus de 60 jours ».

Deux vues :

**« À relancer »** : les clients à appeler. Un client y entre quand :
- il a dépassé son plafond (ou doit sans avoir droit au crédit), ou
- la plus ancienne partie de sa dette qui n'est pas payée a plus de jours que le réglage « Relancer après (jours) » (30 jours par défaut).

Colonnes : « Client », « Téléphone » (cliquable pour appeler depuis un téléphone), « Raison » (« Plafond dépassé », « Dette de N jours »), « Dernier versement », « Relancé », « Doit ». Le bouton « Relancé » note que vous avez appelé le client aujourd'hui (il disparaît jusqu'au lendemain). Le bouton « Encaisser un versement » est aussi là.

**« Dettes par ancienneté »** : chaque client qui doit, avec sa dette coupée en « 0 à 30 jours », « 31 à 60 jours », « Plus de 60 jours », et son « Dernier versement ». Ligne de total en bas. « Imprimer la liste » l'imprime sur A4.

Comment l'âge est calculé : les versements paient toujours **d'abord les plus vieilles dettes**. Ce qui reste dû est donc fait des achats à crédit les plus récents. Une dette sans historique (venue de l'ancienne version) compte comme ayant plus de 60 jours.

### 3.4 « Corriger le carnet »

**Accès** : fiche du client › « Corriger le carnet ». Droit « Modifier un client » (Admin, Gérant).

Trois choix :

| Choix | Usage |
|---|---|
| « Dette du cahier » | Recopier une dette écrite dans le cahier papier, avec sa « Date de la dette » (pas dans le futur). Elle compte dans l'ancienneté à cette date. Motif proposé : « Repris du cahier » |
| « Ajouter à la dette » | Corriger une erreur en plus |
| « Retirer de la dette » | Corriger une erreur en moins |

Le « Montant (DA) » doit être différent de 0 et le « Motif » est obligatoire. La correction reste dans l'historique et dans le journal.

---

## 4. Encaisser un versement

**Accès** : bouton « Encaisser un versement » (liste des clients, fiche, carnet de crédit) ou, en caisse, bouton « Versement client ». Droit « Encaisser un règlement client » (Admin, Gérant, Caissier).

| Champ | Explication |
|---|---|
| « Montant (DA) » | Proposé : toute la dette. Doit être plus grand que 0 |
| « Mode de paiement » | « Espèces », « Carte CIB », « Edahabia », « BaridiMob », « Virement », « Chèque » |
| « L'argent va dans » (espèces seulement, hors caisse) | « Coffre / banque », ou une caisse ouverte du magasin |
| « Remarque » | Facultatif |

L'écran montre le solde « Après ce versement ». Si le montant dépasse la dette : « Le montant dépasse la dette : le reste sera gardé comme avance. »

**Où va l'argent** :
- Si vous avez une caisse ouverte, le versement en espèces va dans le tiroir de **votre** caisse.
- Depuis le bureau (sans caisse ouverte), vous choisissez : « Coffre / banque », ou une caisse ouverte de ce magasin. Dans ce cas, une entrée d'argent est enregistrée sur cette caisse et apparaît dans son rapport Z. Si cette caisse a été fermée entre-temps : « Cette caisse n'est plus ouverte : choisissez une autre source ».
- Seules les espèces peuvent aller dans une caisse choisie ; les autres modes sont seulement notés au carnet.

Le versement crée une ligne « Versement » dans le relevé et est noté dans le journal.

---

## 5. La fidélité (points)

### 5.1 Comment le client gagne des points

À chaque vente à un client choisi, si la fidélité est en marche :

**points gagnés = (montant du ticket après promotions et remises − part payée avec des points) ÷ « Montant pour gagner 1 point »**, arrondi vers le bas.

Le droit de timbre ne compte pas. Un achat à crédit fait aussi gagner des points. Exemple avec les réglages par défaut (1 point pour 100 DA) : un ticket de 2 150 DA donne 21 points.

### 5.2 Payer avec des points

En caisse, choisir le client, « Payer », mode « Points » (touche F8). L'écran affiche « N points disponibles, soit X au plus ».

Règles vérifiées par le serveur :
- Un client est obligatoire : « Choisissez un client pour payer avec des points ».
- La fidélité doit être en marche : « Les points de fidélité sont arrêtés ».
- Le client doit avoir au moins le minimum réglé : « Le client n'a pas encore assez de points pour payer avec ».
- Il ne peut pas utiliser plus de points qu'il n'en a : « Le client n'a pas assez de points ».

La caisse ne propose que des points entiers. Le ticket imprimé montre « Points gagnés / utilisés » et « Vos points ».

### 5.3 Retour d'articles

Lors d'un retour, selon la part retournée du ticket :
- les points **utilisés** pour payer sont rendus au client (« Rendus (retour) ») ;
- les points **gagnés** avec ce ticket sont repris (« Repris (retour) »), sans descendre sous 0.

Si le ticket d'origine avait été payé en partie à crédit, la part à crédit est retirée du carnet **en premier** (la dette baisse), le reste est rendu en espèces (bouton « Rembourser (carnet d'abord) »). Si le client a entre-temps déjà payé une partie de ce crédit, ce qui dépasse sa dette est rendu en espèces ou gardé « en avance sur le carnet », avec l'accord d'un responsable (droit « Rendre un crédit déjà payé (espèces ou avance) ») — (en cours : ajouté pendant la rédaction de ce guide). Voir [Caisse](03-caisse.md).

---

## 6. Les promotions

**Accès** : « Clients » › « Promotions ».

La caisse applique **toute seule** la meilleure promotion sur chaque ligne et l'imprime sur le ticket. Le caissier n'a rien à faire.

**Droits** :
- Voir la liste : « Consulter le stock », « Créer ou modifier un article », « Modifier les prix et listes de prix », « Vendre » ou « Modifier un client ».
- Créer ou modifier : « Modifier les prix et listes de prix » (Admin, Gérant). Les autres voient la fiche sans pouvoir la changer.

### 6.1 La liste

Colonnes : « Nom », « Offre » (par exemple « − 10 % », « 2 + 1 offert(s) », « 6 pour 220,00 DA », « − 20,00 DA / unité »), « Articles concernés », « Quand » (« Toujours » si aucune limite), « Magasin » (« Tous » si aucun), « État », « Remise donnée » (le total déjà offert et le nombre de lignes de tickets).

| État | Sens |
|---|---|
| « En cours » | Elle s'applique en ce moment |
| « Hors jour / heure » | Dans ses dates, mais pas ce jour ou pas à cette heure |
| « À venir » | Sa date de début n'est pas encore arrivée |
| « Terminée » | Sa date de fin est passée |
| « Arrêtée » | La case « Promotion active » est décochée |

Bouton « Nouvelle promotion ». Cliquer sur une ligne ouvre la promotion. Il n'y a pas de bouton pour supprimer : pour arrêter une promotion, décochez « Promotion active ».

### 6.2 Les quatre sortes d'offre

| Offre | Champs | Ce que fait la caisse |
|---|---|---|
| « Pourcentage » | « Remise (%) » : de 0,01 à 100 | Retire ce % du montant de la ligne |
| « Montant par unité » | « Remise par unité (DA) » : plus de 0 | Retire ce montant de chaque pièce (ou de chaque kg). Jamais plus que le prix de la pièce |
| « N achetés = M offerts » | « Achetés (payés) » et « Offerts » : de 1 à 1 000 chacun | Par exemple 2 + 1 (« 3 pour 2 ») : sur chaque groupe de 3 pièces, la moins chère est gratuite |
| « Prix du lot » | « Pièces dans le lot » (2 à 1 000) et « Prix du lot (DA) » (plus de 0) | Par exemple 3 pièces pour 500 DA. Les pièces en plus restent au prix normal. Si le lot coûte plus cher que les pièces seules, pas de remise |

Une offre avec des valeurs hors limites est refusée : « Offre incorrecte : vérifiez les montants et les quantités ».

Les offres « offert » et « lot » ne comptent que des **pièces entières** : elles ne marchent pas sur un article vendu au poids avec une quantité à virgule.

### 6.3 Les articles concernés

Choisir le type puis l'élément, autant de fois que nécessaire :

| Type | Ce qui est concerné |
|---|---|
| « Article » | Une seule variante précise |
| « Article et ses variantes » | Toutes les variantes d'un article (tailles, parfums…) |
| « Catégorie » | Tous les articles de la catégorie **et de ses sous-catégories** |
| « Marque » | Tous les articles de la marque |

Il faut au moins un élément : « Ajoutez au moins un article, une catégorie ou une marque ».

### 6.4 Quand et où

| Champ | Explication |
|---|---|
| « Du » / « au » | Dates de début et de fin (facultatives). Le début doit être avant la fin (« Dates incorrectes ») |
| « Jours » | Les jours de la semaine (« Lun » … « Dim »). Tous allumés = tous les jours |
| « À partir de (heure) » / « Jusqu'à (heure) » | Une plage d'heures. Il faut les deux ou aucune, et deux heures différentes (« Heures incorrectes : donnez le début et la fin »). Une plage comme 22:00 – 02:00 passe minuit |
| « Magasins » | Seulement si vous avez plusieurs magasins. « Aucun magasin coché = tous les magasins. » |
| « Promotion active » | Décocher pour l'arrêter |

### 6.5 Comment la caisse choisit la promotion

Règles du serveur, appliquées sur chaque ticket :

1. **Le prix de départ** est le prix du jour de l'article : prix normal, ou prix d'une liste de prix (magasin, gros, client, revendeur), toujours limité par le prix plafonné légal. La promotion se calcule sur ce prix.
2. **Une seule promotion par ligne.** Les promotions ne s'additionnent pas entre elles : si plusieurs promotions visent la même ligne, la caisse garde celle qui donne **la plus grosse remise**.
3. **Les lignes sont regroupées** pour « N achetés = M offerts » et « Prix du lot » quand la promotion vise un « Article et ses variantes », une catégorie, une marque ou plusieurs articles. Exemple : « 3 pour 2 » sur une marque de yaourts, avec 2 yaourts fraise et 1 yaourt vanille sur trois lignes : les pièces sont réunies, de la plus chère à la moins chère, et dans chaque groupe la moins chère est gratuite.
4. La caisse prend d'abord la promotion qui donne le plus sur le ticket entier, puis cherche la meilleure pour les lignes restantes.
5. **Un prix tapé à la main** par le caissier remplace la promotion sur cette ligne.
6. **Les remises du caissier** (sur une ligne ou sur le ticket, droit « Accorder une remise ») s'ajoutent après la promotion. Une remise de ligne ne peut pas dépasser ce qui reste de la ligne.
7. Une promotion ne fait jamais passer une ligne sous 0.

**À l'écran de caisse** : sous la ligne, un badge avec le nom de la promotion et « − montant » ; en bas « Promotions : − … ». **Sur le ticket** : « Promo » + nom de la promotion sous la ligne, et « Économies promotions » en bas. Le rapport de caisse donne aussi le total des promotions.

---

## 7. Les factures clients

### 7.1 Les règles

- Une facture se fait **à partir d'un ticket de vente**, pour un client qui a un **NIF** (en pratique une entreprise ou un revendeur). Sans NIF : « Le NIF du client est obligatoire ».
- Un ticket ne donne qu'**une** facture. La refaire redonne la même facture, avec le même numéro.
- **Numérotation par année** : 2026/00001, 2026/00002… Le 1er janvier, la numérotation repart à 00001. Les numéros se suivent sans trou.
- Un ticket qui a déjà été retourné (même en partie) ne peut plus être facturé : « Ce ticket ne peut pas être facturé : il a été remboursé, ou c'est le retour d'un ticket sans facture ».
- Si le ticket a été fait sans client, on choisit l'entreprise à facturer. Si le ticket a déjà un client, on ne peut pas facturer un autre client.

### 7.2 Faire une facture

Trois chemins :

1. **« Clients » › « Factures »** : taper le « N° du ticket » puis « Faire la facture ». Si le ticket n'a pas de client, une fenêtre « Facture du ticket n° … » demande l'entreprise (seuls les clients avec un NIF apparaissent).
2. **Fiche du client › « Achats »** : bouton « Faire la facture » sur le ticket.
3. **En caisse** : bouton « Facture » sur le dernier ticket.

La facture s'imprime aussitôt sur A4. Le message « Facture n° … faite » s'affiche.

**Droit** : « Vendre », « Modifier un client » ou « Voir les rapports de ventes » (Admin, Gérant, Caissier).

### 7.3 Ce qu'il y a sur la facture

- Les coordonnées et identifiants fiscaux (NIF, RC, NIS, AI) du magasin et du client.
- « Facture n° 2026/00002 », « Date : … », « Ticket n° … du … ».
- Le détail des lignes : « Désignation », « P.U. HT », « Remise HT », « TVA », « Montant HT ».
- La remise sur le ticket, la TVA par taux, « Total HT », « Total TVA », « Total TTC », « Droit de timbre » s'il y en a, « Net à payer ».
- La somme en lettres (« Arrêtée la présente facture à la somme de : … »), en français ou en arabe selon la langue de l'écran.
- « Payée par » avec les modes de paiement, puis « Signature du client » et « Cachet et signature ».

### 7.4 La facture d'avoir

Quand un ticket **facturé** est retourné en caisse, le ticket de retour peut recevoir une **facture d'avoir** : tapez le numéro du ticket de retour dans « Factures » › « Faire la facture ».

- Elle porte le titre « Facture d'avoir n° … » et « Avoir sur la facture n° … du … ».
- Elle va au client de la facture d'origine.
- Elle prend le numéro suivant de la même suite que les factures, dans l'année où elle est faite.
- Les montants sont négatifs et la fin dit « Net à rembourser » et « Remboursé par ».
- Dans la liste, elle porte le badge « Avoir ».

Le retour d'un ticket **non facturé** ne peut pas avoir de facture d'avoir.

### 7.5 L'onglet « Factures »

La liste montre : « Facture » (numéro, badge « Avoir »), « Date », « Client » (cliquer pour ouvrir sa fiche), « Ticket », « Total », et le bouton « Imprimer la facture » pour la réimprimer.

---

## 8. « Fidélité et réglages »

**Accès** : « Clients » › « Fidélité et réglages ». Droit « Gérer les magasins et la société » (Admin seulement).

| Réglage | Par défaut | Explication |
|---|---|---|
| « Les clients gagnent des points » | Coché | Décoché : plus aucun point gagné, et on ne peut plus payer avec des points. Les points déjà gagnés restent |
| « Montant pour gagner 1 point (DA) » | 100 DA | Le client gagne 1 point pour chaque tranche de ce montant |
| « Valeur d'un point au paiement (DA) » | 1 DA | Ce que vaut un point quand le client paie avec |
| « Points minimum pour payer avec » | 0 | Le client doit avoir au moins ce nombre de points pour les utiliser |
| « Relancer après (jours) » | 30 | Âge de dette à partir duquel un client entre dans « À relancer ». De 1 à 3 650 jours |

Sous les champs, un exemple se calcule tout seul : « Exemple : un panier de 1 000 DA donne 10 points, soit 10,00 DA à dépenser (1 % rendu au client). »

Les deux montants doivent être plus grands que 0, sinon : « Réglages incorrects ». Les changements sont notés dans le journal.

---

## 9. Résumé des droits

| Action | Droit | Admin | Gérant | Caissier | Magasinier |
|---|---|---|---|---|---|
| Voir les clients, relevés, factures | « Vendre », « Créer un client », « Modifier un client », « Encaisser un règlement client » ou « Voir les rapports de ventes » | Oui | Oui | Oui | Non |
| Créer un client (sans crédit pour un caissier) | « Créer un client » | Oui | Oui | Oui | Non |
| Modifier un client, fixer crédit et plafond, corriger carnet et points | « Modifier un client » | Oui | Oui | Non | Non |
| Encaisser un versement | « Encaisser un règlement client » | Oui | Oui | Oui | Non |
| Vendre à crédit | « Vendre à crédit » | Oui | Oui | Oui | Non |
| Dépasser le plafond de crédit | « Dépasser le plafond de crédit » | Oui | Oui | Avec accord du gérant | Non |
| Créer ou modifier une promotion | « Modifier les prix et listes de prix » | Oui | Oui | Non | Non |
| Faire une facture | « Vendre », « Modifier un client » ou « Voir les rapports de ventes » | Oui | Oui | Oui | Non |
| Régler fidélité et relances | « Gérer les magasins et la société » | Oui | Non | Non | Non |

Ces valeurs sont celles par défaut ; l'Admin peut les changer (voir [Rôles et droits](01-roles-et-droits.md)).

---

## Questions fréquentes

**La caisse demande le code du gérant pour une vente à crédit. Pourquoi ?**
Le client n'a pas le droit au crédit, ou sa dette plus ce ticket dépasse son plafond. Le caissier ne peut dépasser qu'avec le « Code PIN du gérant ». Le gérant peut aussi relever le plafond dans la fiche du client.

**Je me suis trompé dans un versement. Comment l'effacer ?**
On ne peut pas effacer une ligne du carnet. Le gérant utilise « Corriger le carnet » › « Ajouter à la dette » avec un motif. Les deux lignes restent visibles dans le relevé.

**Un client me dit qu'il a payé plus que sa dette.**
C'est normal : le reste devient une avance (solde en vert « d'avance »). Ses prochains achats payés « Crédit » viennent en déduction de cette avance. Le filtre « Avances » montre ces clients.

**Deux promotions visent le même article. Laquelle s'applique ?**
Une seule : celle qui donne la plus grosse remise sur la ligne (ou sur le groupe de lignes pour « 3 pour 2 » et les lots). Les promotions ne s'additionnent pas.

**Je ne trouve pas le bouton pour supprimer une promotion.**
Il n'existe pas. Décochez « Promotion active » : elle passe à l'état « Arrêtée » et la caisse ne l'applique plus. Son historique (« Remise donnée ») est gardé.

**Pourquoi je ne peux pas faire la facture de ce ticket ?**
Le client n'a pas de NIF, ou le ticket a déjà été retourné. Pour un retour, la facture d'avoir n'est possible que si le ticket d'origine avait une facture.
