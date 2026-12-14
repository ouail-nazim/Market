# 01. Rôles et droits

**À quoi ça sert** : chaque personne du magasin se connecte avec son propre compte. Son **rôle** décide ce
qu'elle voit dans le menu et ce qu'elle peut faire. Certaines actions sensibles demandent en plus le code PIN
d'un responsable, sur place. Tout est noté dans le « Journal d'audit ».

Le logiciel fournit quatre rôles : **Admin**, **Gérant**, **Caissier**, **Magasinier**. L'administrateur peut
changer leurs droits (sauf ceux de l'Admin) et créer d'autres rôles.

---

## 1. Les quatre rôles

### Admin
Le patron ou la personne de confiance qui installe et règle le logiciel. **L'Admin a tous les droits**, et ses
droits ne peuvent pas être réduits (« Les droits du rôle Admin ne peuvent pas être modifiés. »). Il est le seul,
par défaut, à :
- gérer les utilisateurs, les rôles, les magasins, les caisses, la société, l'apparence et les sauvegardes ;
- régler la balance (onglet « Balance » des Articles) et la fidélité (onglet « Fidélité et réglages » des Clients) ;
- calculer la zakat.

Il voit tous les magasins (il est ajouté d'office à chaque nouveau magasin). Il doit toujours rester au moins un
administrateur actif (« Il doit rester au moins un administrateur actif. »).

**Sa journée type** : il ouvre les « Rapports » (tableau de bord, ventes de la veille, écarts de caisse), vérifie
le « Journal d'audit » (annulations, remboursements, approbations), fait la « Sauvegarde » du soir après les
clôtures et l'emporte sur une clé USB. En fin de mois, il regarde l'« État des recettes » et la « TVA (G50) ».
Une fois par an, la « Zakat ».

### Gérant
Le responsable du magasin. Il peut presque tout faire au quotidien : caisse, articles et **prix**, stock,
inventaires, achats et **paiements des fournisseurs**, charges, clients, rapports de ventes, SAV. Il approuve
avec son code PIN les actions des caissiers et magasiniers. Il voit le « Journal d'audit » (c'est son seul onglet
dans « Administration »).

Il ne peut pas, par défaut : gérer les utilisateurs, les rôles, les magasins et la société, ni calculer la zakat.

**Sa journée type** : il arrive, vérifie la liste « À commander » et les « Lots et DLC » qui approchent ; il
passe les commandes fournisseurs ; dans la journée, il tape son code PIN quand un caissier le demande
(remboursement, ligne supprimée, sortie d'espèces) ; il change les prix et fait imprimer les étiquettes ; il paie
les fournisseurs et saisit les charges ; le soir, il contrôle les clôtures et les rapports Z.

### Caissier
Il vend. Il ouvre sa caisse, vend, encaisse les versements des clients, met des tickets en attente, crée un
client, fait le rapport X et clôture sa caisse. Les actions qui font sortir de l'argent ou changent un ticket
déjà commencé demandent le code d'un responsable (« Approbation »).

Il voit aussi « Articles » et « Stock » en consultation (il peut enregistrer une réception de marchandise), les
« Clients » et le « SAV / Réparations » (il peut enregistrer une réparation). Dans « Rapports », il ne voit que
ses propres « Rapports Z ». Il ne voit pas les « Fournisseurs », ni les prix d'achat en modification.

**Sa journée type** : connexion par PIN sur la caisse ; « Ouvrir la caisse » en comptant le fond de caisse ;
ventes (scan, balance, remises, carte de fidélité, crédit) ; un retour client → « Remboursement » avec le code
du gérant ; en fin de service, « Rapport X » si besoin, puis « Clôturer la caisse » en comptant le tiroir sans
voir le montant attendu ; le rapport Z s'imprime. Voir [Caisse](03-caisse.md).

### Magasinier
Il s'occupe de la marchandise : articles (création, modification, import, étiquettes), réceptions, corrections
de stock, transferts entre magasins, inventaires et comptage (aussi au téléphone), fournisseurs et commandes. Il
ne vend pas et ne touche pas aux prix de vente existants (« Modifier les prix et listes de prix » : Non). Il
peut valider un inventaire ou une facture fournisseur différente du papier seulement avec le code d'un
responsable.

**Sa journée type** : il reçoit le camion du fournisseur (« Réceptions » : il scanne, saisit le total de la
facture papier), range les articles, imprime les étiquettes « À réimprimer », retire les périmés (« Lots et
DLC »), compte un rayon sur son téléphone (menu « Comptage »), prépare la commande suivante.

---

## 2. Ce que chacun voit dans le menu

Un menu s'affiche si le rôle a le droit indiqué (« Oui » ou « Approbation »).

| Menu | Droit qui l'affiche | Admin | Gérant | Caissier | Magasinier |
|---|---|---|---|---|---|
| « Caisse » | « Vendre » | ✔ | ✔ | ✔ | — |
| « Articles » | « Consulter le stock » | ✔ | ✔ | ✔ | ✔ |
| « Stock » | « Consulter le stock » | ✔ | ✔ | ✔ | ✔ |
| « Comptage » | « Compter (saisir les quantités d'un inventaire) » | ✔ | ✔ | — | ✔ |
| « Clients » | « Vendre », « Créer un client » ou « Modifier un client » | ✔ | ✔ | ✔ | — |
| « Fournisseurs » | « Voir les fournisseurs et les dettes » | ✔ | ✔ | — | ✔ |
| « SAV / Réparations » | « Voir les réparations » ou « Enregistrer et suivre les réparations » | ✔ | ✔ | ✔ | ✔ |
| « Rapports » | « Voir les rapports de ventes » (tous les onglets) ou « Voir ses propres rapports Z (menu Rapports) » (onglet « Rapports Z » seul, ses clôtures) | ✔ | ✔ | ✔ (ses Z) | — |
| « Administration » | un des droits du groupe « Administration » | ✔ (tous les onglets) | ✔ (« Journal d'audit » seul) | — | — |

À l'intérieur d'un menu, certains onglets ont leur propre droit, par exemple : « Valorisation » du Stock
(« Voir les rapports de stock »), « Étiquettes » (« Imprimer les étiquettes de rayon »), « Import » (« Importer
des articles (Excel) »), « Charges » des Fournisseurs (« Voir les charges »), « Zakat »
des Rapports (« Calculer la zakat »), « Fidélité et réglages » des Clients (« Gérer les magasins et la société »).

Un utilisateur ne travaille que dans les **magasins** cochés sur sa fiche. S'il en a plusieurs, il choisit le
magasin dans la barre du haut.

---

## 3. L'approbation par code PIN

Quand le droit d'un rôle vaut « Approbation » pour une action, l'action n'est pas refusée : une fenêtre
« Approbation du gérant » s'ouvre sur le poste, avec « Action demandée : … ». Un responsable présent tape son
« Code PIN du gérant » et clique « Approuver ». L'action se fait aussitôt.

Règles (vérifiées par le serveur) :
- Le code accepté est celui de **n'importe quel utilisateur actif dont le rôle a « Oui »** pour cette action
  (un Gérant ou un Admin avec les droits par défaut). On ne peut pas s'approuver soi-même.
- L'accord vaut pour **une seule** action et pendant **2 minutes**.
- Un mauvais code : « Code PIN incorrect ou sans droit pour cette action ». Après **5 refus en 5 minutes** :
  « Trop d'essais : réessayez dans 5 minutes ».
- « Annuler » ferme la fenêtre : « Action annulée ».
- Le « Journal d'audit » note l'action avec, dans la colonne « Approuvé par », le nom du responsable. Les
  approbations accordées et refusées y sont aussi (« Approbation accordée », « Approbation refusée »).

Actions soumises à approbation par défaut :
- Caissier : supprimer une ligne, annuler une vente, modifier un prix, rembourser, rendre un crédit déjà payé,
  dépasser le plafond de crédit, entrée ou sortie d'espèces, ouvrir le tiroir, clôturer avec un écart, reprendre
  une caisse en cours d'utilisation.
- Magasinier : valider un inventaire, valider une facture différente du papier.

---

## 4. Le tableau complet des droits (valeurs par défaut)

C'est le tableau de l'écran Administration › « Rôles et droits », dans le même ordre et avec les mêmes libellés.
« Oui » = permis ; « Non » = interdit ; « Approbation » = permis avec le code PIN d'un responsable.

| Droit | Admin | Gérant | Caissier | Magasinier |
|---|---|---|---|---|
| **Caisse** | | | | |
| Ouvrir une session de caisse | Oui | Oui | Oui | Non |
| Vendre | Oui | Oui | Oui | Non |
| Supprimer une ligne du ticket | Oui | Oui | **Approbation** | Non |
| Annuler une vente | Oui | Oui | **Approbation** | Non |
| Accorder une remise | Oui | Oui | Oui | Non |
| Modifier un prix en caisse | Oui | Oui | **Approbation** | Non |
| Rembourser un ticket | Oui | Oui | **Approbation** | Non |
| Rendre un crédit déjà payé (espèces ou avance) | Oui | Oui | **Approbation** | Non |
| Vendre à crédit | Oui | Oui | Oui | Non |
| Dépasser le plafond de crédit | Oui | Oui | **Approbation** | Non |
| Changer les options d'une caisse (impression automatique du ticket) | Oui | Oui | Non | Non |
| Mettre un ticket en attente | Oui | Oui | Oui | Non |
| Voir le rapport X | Oui | Oui | Oui | Non |
| **Tiroir et espèces** | | | | |
| Entrée ou sortie d'espèces | Oui | Oui | **Approbation** | Non |
| Ouvrir le tiroir-caisse | Oui | Oui | **Approbation** | Non |
| Clôturer la caisse avec un écart | Oui | Oui | **Approbation** | Non |
| Reprendre une caisse laissée ouverte par un autre | Oui | Oui | Oui | Non |
| Reprendre une caisse en cours d'utilisation par un autre | Oui | Oui | **Approbation** | Non |
| **Clients** | | | | |
| Encaisser un règlement client | Oui | Oui | Oui | Non |
| Créer un client | Oui | Oui | Oui | Non |
| Modifier un client | Oui | Oui | Non | Non |
| **Stock** | | | | |
| Consulter le stock | Oui | Oui | Oui | Oui |
| Réceptionner une marchandise | Oui | Oui | Oui | Oui |
| Corriger le stock | Oui | Oui | Non | Oui |
| Transférer entre magasins | Oui | Oui | Non | Oui |
| Créer ou annuler un inventaire | Oui | Oui | Non | Oui |
| Compter (saisir les quantités d'un inventaire) | Oui | Oui | Non | Oui |
| Valider un inventaire | Oui | Oui | Non | **Approbation** |
| **Articles** | | | | |
| Créer ou modifier un article | Oui | Oui | Non | Oui |
| Modifier les prix et listes de prix | Oui | Oui | Non | Non |
| Importer des articles (Excel) | Oui | Oui | Non | Oui |
| Imprimer les étiquettes de rayon | Oui | Oui | Non | Oui |
| **Rapports** | | | | |
| Voir les rapports de ventes | Oui | Oui | Non | Non |
| Voir ses propres rapports Z (menu Rapports) | Oui | Oui | Oui | Non |
| Voir les rapports de stock | Oui | Oui | Non | Oui |
| Calculer la zakat | Oui | Non | Non | Non |
| **Administration** | | | | |
| Consulter le journal d'audit | Oui | Oui | Non | Non |
| Gérer les utilisateurs | Oui | Non | Non | Non |
| Gérer les rôles et droits | Oui | Non | Non | Non |
| Gérer les magasins et la société | Oui | Non | Non | Non |
| **Achats et fournisseurs** | | | | |
| Voir les fournisseurs et les dettes | Oui | Oui | Non | Oui |
| Gérer les fournisseurs et les commandes | Oui | Oui | Non | Oui |
| Payer les fournisseurs | Oui | Oui | Non | Non |
| Valider une facture différente du papier | Oui | Oui | Non | **Approbation** |
| **Charges** | | | | |
| Voir les charges | Oui | Oui | Non | Non |
| Saisir, payer ou annuler une charge | Oui | Oui | Non | Non |
| **SAV / Réparations** | | | | |
| Voir les réparations | Oui | Oui | Oui | Oui |
| Enregistrer et suivre les réparations | Oui | Oui | Oui | Non |
| Voir le code de déverrouillage | Oui | Oui | Non | Non |

> Le droit « Rendre un crédit déjà payé (espèces ou avance) » vient d'être ajouté (en cours) : voir
> [Caisse § Remboursement](03-caisse.md#14-remboursement-retour-darticles).

Quelques points utiles :
- « Voir ses propres rapports Z (menu Rapports) » ouvre le menu « Rapports » réduit à l'onglet « Rapports Z », avec
  seulement les clôtures faites par la personne (lecture et réimpression ; ni tableau de bord, ni rapport
  journalier, ni chiffres des autres caisses). Le rapport X reste dans la caisse (« Voir le rapport X »). Retirer ce
  droit au caissier lui cache le menu « Rapports ».
- « Modifier les prix et listes de prix » vaut aussi pour le **prix maximum légal** d'un article existant (sur
  l'article ou sur une variante) : sans ce droit, le champ est grisé et le serveur refuse le changement. Un
  nouvel article reçoit ses prix avec « Créer ou modifier un article ».
- « Transférer entre magasins » ne suffit pas pour réceptionner : il faut aussi être connecté au **magasin
  destinataire** (ou être Admin). Voir [Stock § Transferts](04-stock.md).
- Le Gérant a « Dépasser le plafond de crédit » à « Oui » depuis une mise à jour : sur une base plus ancienne où
  l'administrateur n'avait pas changé ce droit, il est passé tout seul d'« Approbation » à « Oui ».
- Quand une nouvelle version ajoute un droit, les quatre rôles de base reçoivent sa valeur par défaut, et les
  rôles créés par l'administrateur reçoivent « Non ».

---

## 5. Changer les droits, créer un rôle

**Écran** : Administration › « Rôles et droits ». **Droit** : « Gérer les rôles et droits » (Admin seul).

- Le tableau a une colonne par rôle et une ligne par droit, rangées par groupes.
- Chaque case est une liste « Oui » / « Approbation » / « Non ». Une case changée est marquée et le rôle affiche
  « Modifications non enregistrées » ; cliquez « Enregistrer » en haut de sa colonne.
- La colonne Admin est bloquée : « L'Admin a tous les droits. »
- « Nouveau rôle » : tapez le « Nom du rôle » dans le champ puis le bouton. Un nouveau rôle commence avec tout
  à « Non ». Un rôle créé peut être renommé (« Renommer »), pas les quatre rôles de base.
- Le changement vaut tout de suite pour les nouvelles actions des utilisateurs de ce rôle.
- Chaque modification est notée dans le journal (« Rôle créé », « Rôle modifié »).

Le rôle d'une personne se choisit sur sa fiche utilisateur : voir [Paramètres § Utilisateurs](10-parametres.md#4-utilisateurs).

## Questions fréquentes

**Un caissier demande un remboursement, mon code est refusé.** Votre rôle doit avoir « Oui » pour
« Rembourser un ticket », votre compte doit être actif et avoir un code PIN. Vous ne pouvez pas approuver vos
propres actions.

**Comment interdire les remises à un caissier ?** Administration › « Rôles et droits », ligne « Accorder une
remise », colonne Caissier : « Non » ou « Approbation », puis « Enregistrer ».

**Le magasinier peut-il changer un prix de vente ?** Non par défaut : il peut créer un article avec son prix,
mais pas modifier le prix d'un article existant (« Modifier les prix et listes de prix » : Non).

**Le gérant peut-il créer un utilisateur ?** Non par défaut. L'Admin peut lui donner « Gérer les utilisateurs »,
mais seul l'Admin garde tous les droits quoi qu'il arrive.

**Où voir qui a approuvé quoi ?** Administration › « Journal d'audit », filtre « Approbations », colonne
« Approuvé par ».
