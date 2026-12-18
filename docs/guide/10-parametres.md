# 10. Paramètres et administration

**À quoi ça sert** : régler le logiciel pour votre magasin : la société et ses identifiants légaux, les
magasins et leurs caisses, les comptes du personnel, les droits, l'apparence (nom, couleur, logo, langue), les
sauvegardes, et consulter le journal de tout ce qui se passe.

**Écran** : menu « Administration ». Ses onglets : « Utilisateurs », « Rôles et droits », « Magasins et
caisses », « Postes », « Société », « Activité », « Boutique et apparence », « Caisse et timbre », « Sauvegarde », « Journal d'audit ». Chacun ne s'affiche
qu'avec son droit :

| Onglet | Droit | Par défaut |
|---|---|---|
| « Utilisateurs » | « Gérer les utilisateurs » | Admin |
| « Rôles et droits » | « Gérer les rôles et droits » | Admin |
| « Magasins et caisses », « Société », « Activité », « Boutique et apparence », « Caisse et timbre », « Sauvegarde » | « Gérer les magasins et la société » | Admin |
| « Postes » | « Accepter et gérer les postes » | Admin, Gérant (les deux réglages du haut : Admin) |
| « Journal d'audit » | « Consulter le journal d'audit » | Admin, Gérant |

Toute modification enregistrée affiche « Enregistré. » et laisse une ligne dans le « Journal d'audit ».

---

## 1. Société

Onglet « Société ». « Ces informations figurent sur les factures (décret exécutif 05-468). »

| Champ | Règle |
|---|---|
| « Nom » | obligatoire ; c'est le nom légal imprimé sur les tickets et les factures |
| « Forme juridique » | ex. SARL, EURL, personne physique |
| « Capital social » | texte libre |
| « Adresse », « Téléphone », « E-mail » | facultatifs |
| « N° RC (registre du commerce) » | texte libre (ex. 16/00-0012345 B 21) |
| « NIF (15 chiffres) » | vide ou **exactement 15 chiffres** : « Le NIF doit contenir exactement 15 chiffres. » |
| « NIS » | vide ou **exactement 15 chiffres** : « Le NIS doit contenir exactement 15 chiffres. » |
| « Article d'imposition (AI) » | vide ou **exactement 11 chiffres** : « L'article d'imposition (AI) doit contenir exactement 11 chiffres. » |

Bouton « Enregistrer ». Ces mentions servent aux factures clients (voir [Clients](07-clients.md)).

## 2. Magasins et caisses

Onglet « Magasins et caisses ».

**Magasins** : bouton « Nouveau », puis « Nom » (obligatoire), « Adresse », « Téléphone », case « Actif »,
« Enregistrer » ou « Annuler ». Le tableau montre « Nom », « Adresse », « Téléphone », « Statut » (« Actif » /
« Inactif ») et « Modifier ».
- Un nouveau magasin reçoit tout de suite une caisse « Caisse 1 », et tous les administrateurs y ont accès.
- On ne supprime pas un magasin, on le désactive. Le dernier magasin actif ne peut pas être désactivé : « Impossible
  de désactiver le dernier magasin actif. »
- Le stock, les caisses, les inventaires et les rapports sont par magasin. Les transferts font passer la
  marchandise d'un magasin à l'autre (voir [Stock](04-stock.md)).

**Caisses** : sous chaque magasin, la ligne « Caisses » liste ses caisses (« Aucune caisse » sinon).
- « Ajouter une caisse » : fenêtre « Nom de la caisse » (ex. « Caisse 2 »).
- « Renommer » : fenêtre « Renommer la caisse ».
- « Désactiver » / « Activer » : une caisse désactivée n'est plus proposée à l'ouverture de caisse.
- Deux caisses du même magasin ne peuvent pas avoir le même nom : « Ce nom est déjà utilisé. »

Une caisse ici = un poste de vente (un tiroir). Le réglage « Ticket auto » de chaque caisse se fait depuis
l'écran de caisse (voir [Caisse § Impression](03-caisse.md#20-impression-du-ticket)).

## 2 bis. Postes

Onglet « Postes ». Chaque PC, navigateur ou téléphone qui utilise le logiciel est un **poste**. La liste montre
son nom, son statut (« En attente », « Accepté », « Révoqué » ; « En ligne » / « Hors ligne »), son type
(Caisse, Bureau, Téléphone, Serveur), son magasin et sa caisse, son dernier contact (date, adresse IP,
version). Boutons : « Accepter », « Modifier », « Révoquer », « Oublier ».

- **« Contrôle des postes »** : seuls les postes acceptés ici se connectent. Activé sur une nouvelle installation,
  désactivé sur un magasin déjà en service avant cette version.
- **« Accepter automatiquement les nouveaux postes »** : désactivé par défaut ; pratique pendant l'installation.
- Un nouveau PC affiche « Poste non enregistré » et un code à 6 chiffres : vérifiez le code, « Accepter »,
  choisissez sa caisse (ou « Nouvelle caisse… »). Le PC passe tout seul à la connexion.
- Un poste lié à une caisse ouvre toujours celle-là, et une caisse n'est ouverte que sur un poste à la fois.
  Un poste de bureau ou un téléphone n'a pas de caisse.
- Un magasin à un seul PC n'a rien à faire : ce PC est « Serveur » et « Caisse 1 » dès l'installation, sans
  réseau ni Internet.

Pas à pas, et le fonctionnement sans Internet ni Wi-Fi : [Postes et caisses](../postes.md).

## 3. Rôles et droits

Voir [Rôles et droits](01-roles-et-droits.md#5-changer-les-droits-créer-un-rôle).

## 4. Utilisateurs

Onglet « Utilisateurs ». Le tableau : « Nom », « Identifiant », « Rôle », « Magasins », « Accès » (badges
« Mot de passe » et/ou « PIN », ou « Aucun »), « Statut » (« Actif », « Inactif » ou « Bloqué »), et les
boutons « Modifier », « Réinitialiser », « Débloquer » (si bloqué).

**Créer ou modifier** (bouton « Nouveau » ou « Modifier ») :

| Champ | Règle |
|---|---|
| « Nom » | obligatoire ; c'est le nom affiché sur la tuile de connexion et sur les tickets |
| « Identifiant » | obligatoire seulement si la personne a un mot de passe ; unique (« Cet identifiant est déjà utilisé. ») |
| « Mot de passe » | 6 caractères au moins ; en modification, « Laisser vide pour ne pas changer » |
| « Code PIN » | « 4 à 6 chiffres » ; en modification, laisser vide pour ne pas changer |
| « Badge » | un code de badge, unique (« Ce badge est déjà attribué à un autre utilisateur. ») |
| « Rôle » | Admin, Gérant, Caissier, Magasinier ou un rôle créé |
| « Magasins » | cases à cocher : les magasins où la personne travaille |
| « Actif » | décoché : la personne ne peut plus se connecter et ses sessions ouvertes sont fermées |

Un nouvel utilisateur doit avoir au moins un mot de passe ou un code PIN : « Saisissez un mot de passe ou un code
PIN. » En pratique : un **PIN** pour le personnel de caisse et de rayon (connexion rapide par tuile), un **mot
de passe** en plus pour l'administrateur (il le faut pour restaurer une sauvegarde).

> À vérifier : le « Badge » est enregistré, mais aucune connexion par badge n'existe encore dans le logiciel.

On ne peut pas retirer le dernier administrateur actif (changement de rôle ou désactivation) : « Il doit rester
au moins un administrateur actif. »

**« Réinitialiser »** (personne qui a oublié son code) : fenêtre « Nouvel accès pour {nom} » : « Nouveau mot de
passe (6 caractères minimum) » et/ou « Nouveau code PIN (4 à 6 chiffres) ». « Remplissez ce qui change. Le compte
est débloqué et ses sessions ouvertes sont fermées. » Pour donner un mot de passe à quelqu'un sans identifiant :
« Ajoutez d'abord un identifiant à cet utilisateur (Modifier) pour lui donner un mot de passe. »

**« Débloquer »** : après 5 essais faux, un compte est « Bloqué » 5 minutes ; ce bouton le débloque tout de suite.

**Mon compte** (pour chacun, menu en haut à droite) : « Changer mon mot de passe » et « Changer mon code PIN ». Il
faut taper le code actuel (« Pas encore de code PIN ? Tapez votre mot de passe. » et inversement). Après le
changement, les autres sessions de la personne sont fermées.

## 5. Boutique et apparence

Onglet « Boutique et apparence ».

| Réglage | Effet |
|---|---|
| « Nom du logiciel » | « Affiché dans le menu, la barre du haut, l'écran de connexion et l'onglet. Le nom légal de la société reste sur les tickets. » 40 caractères au plus. |
| « Langue par défaut » | « Français » ou « العربية » : « Langue de l'écran de connexion sur un poste qui n'a pas encore choisi la sienne. » Chaque poste peut ensuite changer de langue avec le bouton du menu. |
| « Couleur principale » | une couleur proposée (« Vert », « Turquoise », « Bleu », « Indigo », « Violet », « Rouge », « Orange », « Marron ») ou « Autre couleur ». Toutes les couleurs du logiciel, en mode clair et sombre, en découlent. |
| « Logo » | « Facultatif. Une image PNG ou JPG, réduite automatiquement. » Boutons « Choisir une image » et « Retirer le logo ». |
| « Aperçu » | « Mode clair » et « Mode sombre » avec des exemples (« Payer », « Stock bas », « À payer »…). « L'aperçu s'applique à tout l'écran jusqu'à ce que vous enregistriez ou annuliez. » |

Boutons « Enregistrer » et « Annuler les modifications ». Le mode clair/sombre, lui, se choisit par poste (bouton
en bas du menu).

## 5 bis. Caisse et timbre

Onglet « Caisse et timbre ». « Ces réglages valent pour toutes les caisses, dès le ticket ou la clôture suivante. »
Les montants se tapent en DA (virgule acceptée).

**« Droit de timbre (part payée en espèces) »** (voir [Caisse § Droit de timbre](03-caisse.md)) :

| Champ | Par défaut | Effet |
|---|---|---|
| « Sans droit jusqu'à (DA) » | 300 | une part en espèces jusqu'à ce montant ne paie rien |
| « Par tranche commencée de (DA) » | 100 | le droit se compte par tranche commencée de ce montant (au moins 0,01 DA) |
| « Minimum dès que le droit s'applique (DA) » | 5 | |
| « 1er palier : jusqu'à (DA) » / « 1er palier : droit par tranche (DA) » | 30 000 / 1 | |
| « 2e palier : jusqu'à (DA) » / « 2e palier : droit par tranche (DA) » | 100 000 / 1,5 | |
| « Au-delà : droit par tranche (DA) » | 2 | |

Sous les champs, « Exemples : » montre le droit calculé pour 360, 2 366 et 45 000 DA avec les valeurs tapées, avant
d'enregistrer.

**« Clôture de caisse »** : « Écart accepté sans accord (DA) » (200 par défaut). « Au-delà de cet écart, en plus ou en
moins, la clôture demande le droit « Clôturer la caisse avec un écart ». » (voir [Caisse § Clôture](03-caisse.md)).

Contrôles du serveur : aucun montant négatif, une tranche d'au moins 0,01 DA (« Réglages incorrects »), et des
paliers qui se suivent (« Les paliers doivent se suivre : « Sans droit jusqu'à » < 1er palier < 2e palier »).
L'enregistrement laisse la ligne « Réglages de caisse modifiés » dans le journal d'audit, avec les nouvelles valeurs.

## 5 ter. Activité (type de magasin)

Un seul logiciel sert plusieurs types de magasins. L'activité choisit **les fonctions affichées**, des **catégories
de départ** et quelques **valeurs par défaut**. Une fonction éteinte est seulement **masquée** : aucune donnée
n'est supprimée, et la rallumer fait tout réapparaître.

**Au premier lancement** (écran de création de la société, sur le PC serveur), le champ « Activité du magasin »
est obligatoire : « Sacs & maroquinerie », « Cosmétiques », « Téléphonie & accessoires », « Supérette /
alimentation », « Parfumerie », « Vêtements », « Boucherie » ou « Autre (général) ». La case « Remplir avec des
données d'exemple de ce métier » remplit le logiciel avec le magasin d'exemple de cette activité (catalogue,
fournisseurs, clients et un mois de ventes fictives, environ 10 à 30 secondes) ; le nom de la société et du
magasin tapés à l'écran sont gardés.

**Ensuite** : Administration › onglet « Activité » (droit « Gérer les magasins et la société », Admin par
défaut).
- « Activité du magasin » : choisir une autre activité affiche les réglages proposés pour elle (« Réglages proposés
  pour … : vérifiez puis enregistrez. »). Rien ne change avant « Enregistrer ».
- « Fonctions affichées » : une case par fonction, avec ce qu'elle montre. Si une fonction déjà utilisée est
  décochée, l'écran prévient : « Déjà utilisée : les données restent, seul l'affichage sera masqué. »
- « Valeurs par défaut » : TVA et unité d'un nouvel article, format d'étiquette proposé (tant que le poste n'en a
  pas choisi un), pied du ticket en français et en arabe (imprimé au-dessus de « Merci de votre visite »),
  garantie proposée, suivi des lots d'un nouvel article, catégories où le numéro de série (IMEI) est coché
  d'office sur un nouvel article.
- L'enregistrement laisse une ligne « business.update » dans le journal d'audit (ancienne et nouvelle activité,
  fonctions changées).

| Fonction | Ce qui est masqué quand elle est éteinte |
|---|---|
| Numéros de série / IMEI | case « Suivi par numéro de série (IMEI) » et garantie de l'article, onglet Stock › Numéros de série |
| Atelier SAV | menu « SAV / Réparations » |
| Services | type « Service (pas de stock) » de l'article |
| Tailles, couleurs et variantes | onglet Articles › Attributs, partie « Variantes » de l'article |
| Saisons et collections | champ « Collection » de l'article, filtre et onglet Articles › Collections |
| Réservations avec acompte | menu « Réservations » |
| Dates d'expiration et démarque | case « Suivi des lots et des DLC », onglets Stock › « Lots et DLC » et « Démarques DLC » |
| Articles pesés et étiquettes balance | case « Vendu au poids (balance) », onglet Articles › Balance |
| Contenu net et prix au kg / au litre | champ « Contenu net » de l'article et de ses variantes (prix au kg ou au litre sur l'étiquette) |
| Découpe et transformation | onglet Stock › « Découpe / transformation » |
| Fidélité (points) | paiement par points ; éteinte, les tickets ne donnent plus de points |
| Crédit client (carnet) | paiement « Crédit » et bouton « Versement client » à la caisse, onglet Clients › « Carnet de crédit » |

Un article qui utilise déjà une fonction éteinte garde son champ visible sur sa fiche (on ne perd jamais une
information). Les droits restent ceux des rôles : une fonction allumée ne s'affiche qu'avec son droit.

**Ce que propose chaque activité** (tout reste modifiable) :

| Activité | Fonctions allumées (en plus de fidélité et crédit) | Catégories de départ | Autres réglages |
|---|---|---|---|
| Sacs & maroquinerie | variantes (couleur), saisons, réservations, services | Sacs à main, Pochettes, Sacs à dos, Portefeuilles, Valises, Accessoires | attribut Couleur ; étiquette moyenne ; échange sous 7 jours sur le ticket |
| Cosmétiques | variantes (teinte), réservations, dates d'expiration, contenu net | Soins visage, Maquillage, Cheveux, Corps, Parfums, Accessoires beauté | nouvel article suivi par lots ; démarque 30 jours avant l'expiration ; petite étiquette |
| Téléphonie & accessoires | IMEI, SAV, services, variantes (couleur, stockage), réservations | Smartphones, Téléphones basiques, Tablettes, Accessoires, Pièces détachées, Services | IMEI coché d'office sur Smartphones, Téléphones basiques, Tablettes ; garantie 12 mois |
| Supérette / alimentation | variantes, dates d'expiration, articles pesés, contenu net | Épicerie, Boissons, Produits laitiers, Boulangerie, Fruits et légumes, Hygiène et entretien, Confiserie | étiquette moyenne |
| Parfumerie | variantes (contenance), services, réservations, dates d'expiration, contenu net | Parfums femme, Parfums homme, Parfums orientaux, Coffrets, Soins, Accessoires | petite étiquette |
| Vêtements | variantes (taille × couleur), saisons, services, réservations | Femme, Homme, Enfant, Robes et abayas, Chaussures, Accessoires | attributs Taille et Couleur ; petite étiquette |
| Boucherie | variantes, réservations, dates d'expiration, articles pesés, contenu net, découpe | Agneau, Bœuf, Volaille, Viande hachée, Abats, Merguez et préparations | unité kg ; TVA 9 % (à vérifier avec le comptable) ; grande étiquette |
| Général (toutes les fonctions) | toutes | aucune | — |

Les catégories, marques (en français et en arabe) et attributs de départ ne sont ajoutés que si le catalogue
**n'a encore aucune catégorie**.

**Base existante** (mise à jour du logiciel) : l'activité est déduite du magasin d'exemple quand la base en est un
(ex. « Phone Store » → Téléphonie), sinon « Autre (général) ». Dans les deux cas **toutes les fonctions restent
allumées** : rien ne change à l'écran tant que l'administrateur ne modifie pas l'onglet « Activité ».

## 6. Sauvegarde et restauration

Onglet « Sauvegarde ». « Une sauvegarde est une copie complète de la base (articles, ventes, clients,
comptes…). Faites-en une chaque soir après la clôture, et gardez-en une copie hors du magasin (clé USB). Les
caisses peuvent continuer à vendre pendant la copie. »

- La ligne « Base de données » montre où se trouve la base sur le PC serveur.
- **« Sauvegarder maintenant »** : copie dans le dossier habituel (un dossier `backups` à côté de la base). Message
  « Sauvegarde créée : {fichier} ({taille}) ». Le fichier porte la date et l'heure.
- **« Ou dans un autre dossier de l'ordinateur serveur »** (ex. « E:\ (clé USB) ») puis « Sauvegarder dans ce
  dossier ». Le dossier doit exister sur le **PC serveur** (pas sur le poste où vous êtes) : sinon « Ce dossier
  n'existe pas sur l'ordinateur serveur (clé USB branchée ?) ».
- **« Sauvegardes du dossier habituel »** : la liste « Date », « Fichier », « Taille », avec un bouton
  « Restaurer » par ligne.

**Restaurer** revient en arrière : fenêtre « Restaurer une sauvegarde » : « Revenir aux données de la sauvegarde
du {date}. » Avertissement : « Tout ce qui a été saisi depuis (ventes, réceptions, clients…) disparaît de la
base. Une copie des données d'aujourd'hui est faite avant, dans le dossier des sauvegardes. Les caisses doivent
être à l'arrêt ; tout le monde devra se reconnecter. »
1. Tapez « Votre mot de passe administrateur » (votre compte doit avoir un mot de passe, pas seulement un PIN :
   sinon « Mot de passe incorrect »).
2. « Restaurer ». Le logiciel vérifie le fichier : « Ce fichier n'est pas une sauvegarde lisible de ce
   logiciel » ; une sauvegarde d'une version **plus récente** est refusée (« … mettez-le à jour d'abord ») ; une
   sauvegarde plus ancienne est mise à niveau toute seule.
3. Message « La sauvegarde du {date} est restaurée. » et « Copie des données remplacées : {fichier} » (on peut donc
   annuler la restauration en restaurant cette copie).
4. « Recharger et se reconnecter » : toutes les sessions sont fermées, sur tous les postes.

Seules les sauvegardes du dossier habituel se restaurent depuis l'écran. Pour une sauvegarde sur clé USB,
recopiez d'abord le fichier dans ce dossier sur le PC serveur.

> À savoir : il n'y a pas de sauvegarde automatique ni de suppression des vieilles sauvegardes : pensez à la
> sauvegarde du soir et à vider le dossier de temps en temps. Sauvegardez aussi, une fois, les fichiers du
> certificat HTTPS (`ca.pem`, `ca-key.pem`) à côté de la base : sans eux, il faudrait refaire l'installation sur
> chaque téléphone.

## 7. Journal d'audit

Onglet « Journal d'audit ». Il garde la trace de chaque action importante : connexions, ventes, annulations,
remboursements, approbations, corrections de stock, inventaires, réceptions, prix, utilisateurs, sauvegardes…
On ne peut ni le modifier ni le vider : la base de données elle-même refuse d'effacer ses lignes.

Colonnes : « Date », « Utilisateur », « Magasin », « Action », « Objet », « Détails » (en clair : « montant :
1 200,00 DA · motif : … »), « Approuvé par ».

Filtres :
- type d'action : « Tout », « Connexions », « Utilisateurs », « Rôles », « Ventes », « Caisse (annulations,
  attentes…) », « Tiroir et clôtures », « Stock », « Articles », « Achats et fournisseurs », « Clients »,
  « Approbations », « Zakat », « Société », « Magasins », « Caisses (postes) », « Apparence du magasin »,
  « Sauvegardes » ;
- « Tous les utilisateurs » ou un seul ;
- une période (du … au …).

Les lignes arrivent par pages : « Afficher plus ».

## 8. Autres réglages, rangés dans leur menu

| Réglage | Où | Droit | Détail |
|---|---|---|---|
| Étiquettes de balance (préfixes, longueur des codes) | « Articles » › « Balance » | modification : « Gérer les magasins et la société » ; lecture : « Créer ou modifier un article » | [Articles § Balance](02-articles.md#5-articles-vendus-au-poids-et-étiquettes-de-balance) |
| Points de fidélité : « Les clients gagnent des points », « Montant pour gagner 1 point (DA) », « Valeur d'un point au paiement (DA) », « Points minimum pour payer avec » ; crédit : « Relancer après (jours) » | « Clients » › « Fidélité et réglages » | « Gérer les magasins et la société » | [Clients](07-clients.md) |
| « Ticket auto » (impression automatique) | écran « Caisse », par caisse | « Changer les options d'une caisse (impression automatique du ticket) » | [Caisse](03-caisse.md) |
| « Ajouter des articles de démonstration » | « Articles », catalogue vide seulement | « Gérer les magasins et la société » | à ne pas utiliser pour un vrai magasin |

## 9. Réseau, HTTPS et appareil photo des téléphones

Il n'y a pas d'écran de réglage pour le réseau : c'est l'installateur qui démarre le serveur et choisit ses
adresses (voir [Présentation § Les postes](00-presentation.md#1-les-postes-du-magasin) et le document de
déploiement). Retenez :
- Caisses et bureau : `http://<adresse du serveur>:3000`.
- Téléphones (appareil photo pour scanner en inventaire) : `https://<adresse du serveur>:3443`, après avoir
  installé une fois l'autorité du magasin, téléchargée sur `http://<adresse du serveur>:3000/certificat.crt`.
- Le scan par appareil photo marche dans Chrome sur Android, pas dans Safari sur iPhone ni dans Firefox.

(en cours : le HTTPS du serveur est encore en développement ; ces adresses et ports peuvent changer.)

## Questions fréquentes

**J'ai perdu le mot de passe du seul administrateur.** Aucun bouton ne le remet à zéro sans un autre compte
administrateur. Créez donc dès le départ **deux** comptes Admin (ou notez le mot de passe en lieu sûr).

**Je veux ajouter une troisième caisse.** Installez le logiciel sur le nouveau PC (« Poste caisse ou bureau »),
puis « Postes » › « Accepter » sur sa ligne et « Nouvelle caisse… » : voir
[Ajouter un nouveau PC de caisse](../postes.md#ajouter-un-nouveau-pc-de-caisse).

**Un employé quitte le magasin.** « Utilisateurs » › « Modifier » › décochez « Actif ». Son historique reste dans
les rapports et le journal.

**La restauration est refusée : « Mot de passe incorrect ».** Il faut le mot de passe de **votre** compte (pas
le PIN). Si votre compte n'a qu'un PIN, ajoutez-vous un mot de passe dans « Mon compte » › « Changer mon mot de passe » (votre compte doit avoir un « Identifiant »).

**Le NIF est refusé.** Il faut exactement 15 chiffres, sans espace ni lettre.
