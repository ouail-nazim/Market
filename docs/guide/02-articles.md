# 02. Articles

**À quoi ça sert** : le menu « Articles » contient tout ce que le magasin vend : les articles avec leurs prix, leurs codes-barres, leurs variantes (taille, parfum, contenance…), les articles vendus au poids, les packs, les catégories et les marques. C'est aussi là qu'on imprime les étiquettes de rayon et qu'on importe un catalogue depuis Excel.

Le menu « Articles » est visible pour toute personne qui a le droit « Consulter le stock » (par défaut : tous les rôles). Il contient les onglets suivants :

| Onglet | Ce qu'on y fait | Qui voit l'onglet |
|---|---|---|
| « Articles » | Liste, fiche et formulaire des articles | Tous (lecture seule sans « Créer ou modifier un article ») |
| « Catégories et marques » | Arbre des catégories, liste des marques | Tous (lecture seule sans « Créer ou modifier un article ») |
| « Attributs » | Contenance, Parfum, Taille… et leurs valeurs | Tous (lecture seule sans « Créer ou modifier un article ») |
| « Listes de prix » | Prix magasin, prix de gros, prix client, prix promotion | Tous (lecture seule sans « Modifier les prix et listes de prix ») |
| « Étiquettes » | Étiquettes de rayon, file « À réimprimer », codes internes | « Imprimer les étiquettes de rayon » |
| « Import » | Import d'un fichier Excel ou CSV | « Importer des articles (Excel) » |
| « Balance » | Réglages des étiquettes de la balance | « Créer ou modifier un article » (lecture) ; modification réservée à « Gérer les magasins et la société » |

## Les droits utiles (rappel)

| Droit (libellé dans Administration › Rôles) | Admin | Gérant | Caissier | Magasinier |
|---|---|---|---|---|
| « Consulter le stock » | oui | oui | oui | oui |
| « Créer ou modifier un article » | oui | oui | non | oui |
| « Modifier les prix et listes de prix » | oui | oui | non | **non** |
| « Importer des articles (Excel) » | oui | oui | non | oui |
| « Imprimer les étiquettes de rayon » | oui | oui | non | oui |
| « Gérer les magasins et la société » | oui | non | non | non |

Ce que cela veut dire au quotidien :

- Le magasinier **crée** des articles et leur donne un prix de départ. Il ne peut pas **changer le prix** d'un article déjà enregistré : le champ prix est grisé, et le serveur refuse le changement même s'il est envoyé autrement.
- Le caissier consulte les articles mais ne modifie rien.
- Les réglages de la balance ne se changent qu'avec le compte administrateur.

Voir aussi [Rôles et droits](01-roles-et-droits.md).

---

## 1. La liste des articles

**Accès** : « Articles » › « Articles ».

En haut de l'écran :

| Élément | Rôle |
|---|---|
| « Nouvel article » | Ouvre le formulaire vide. Visible avec « Créer ou modifier un article ». |
| Zone de recherche | Cherche dans le nom (français ou arabe), la marque, le nom d'une variante, un code-barres exact ou un code balance exact. |
| « Toutes les catégories » | Filtre sur une catégorie **et toutes ses sous-catégories**. |
| « Toutes les marques » | Filtre sur une marque. |
| « Toutes les collections » | Filtre sur une collection, ou « Sans collection » (§ 16). Visible dès qu'une collection existe. |
| « Voir les articles archivés » | Affiche seulement les articles archivés (pour les restaurer). |
| « Vue liste » / « Vue kanban » | Tableau ou vignettes. Le choix est retenu sur ce poste. |
| « Ajouter des articles de démonstration » | Seulement sur un catalogue vide, pour l'administrateur. Refusé si le catalogue contient déjà des articles. |

Colonnes du tableau : « Nom », « Catégorie », « Marque », « Code-barres », « Prix », « TVA % », « Stock ». La liste affiche au plus 300 articles : affinez la recherche si besoin.

Petites étiquettes à côté du nom :

| Badge | Signification |
|---|---|
| « N variantes » | L'article a plusieurs variantes. Le prix affiché va du moins cher au plus cher. |
| « Au poids » | Article vendu au poids (balance). |
| « Service » | Article sans stock (voir § 10). |
| « Plafonné » | Un prix maximum légal existe (sur l'article ou une de ses variantes). |
| « Sous le coût » | Au moins une variante se vend moins cher que son coût d'achat (comparaison **hors TVA**). |

En arabe, la liste montre le nom arabe en premier (le nom français dessous) et se trie sur le nom affiché.

Pendant un inventaire « à l'aveugle », les quantités des articles comptés sont remplacées par « À l'aveugle » pour les personnes qui ne peuvent pas valider l'inventaire (voir [Inventaires](05-inventaires.md)).

**Cliquer sur une ligne** ouvre la fiche de l'article (§ 13). Le bouton « Modifier » de la fiche ouvre le formulaire.

### Archiver / restaurer

Bouton « Archiver » en bout de ligne (droit « Créer ou modifier un article »). Message : « Archiver « … » ? Il ne sera plus vendu ni scanné, son historique reste. »

- Un article archivé n'est plus trouvé au scan, ni en caisse, ni ailleurs.
- On ne supprime jamais un article : ses ventes et mouvements restent.
- Pour le remettre en vente : cocher « Voir les articles archivés », puis « Restaurer ».

---

## 2. Créer un article simple

**Accès** : « Articles » › « Articles » › « Nouvel article ». Droit : « Créer ou modifier un article ».

Le formulaire s'ouvre sur la partie « Général », la plus courte. Le curseur est déjà dans le code-barres : il suffit de **scanner le produit**, puis de taper le nom.

Raccourcis (rappelés en haut : « Entrée : champ suivant · Ctrl+S : enregistrer ») :
- « Entrée » passe au champ suivant (un lecteur de code-barres envoie aussi Entrée). Sur le dernier champ, il enregistre.
- « Ctrl+S » enregistre depuis n'importe où.

### Champs de la partie « Général »

| Champ | Ce qu'il faut savoir |
|---|---|
| « Code-barres » | Code de l'unité (quantité 1). Un code de 13 chiffres doit avoir une clé EAN-13 juste, sinon « Clé EAN-13 fausse ». Tout autre code (moins ou plus de chiffres, lettres) est gardé tel quel comme **code interne**. |
| « Nom » | Obligatoire. |
| « Type » | « Article (stocké) » (cas normal) ou « Service (pas de stock) » (§ 10). |
| « Catégorie » | Choix dans l'arbre des catégories (§ 11). |
| « Prix de vente (DA) » | Prix **TTC** payé par le client. Obligatoire, supérieur à 0. Pour un article au poids, le libellé devient « Prix au kg (DA) ». |
| « Prix d'achat (DA) » | Coût **hors TVA**. Saisi seulement à la création ; ensuite c'est le coût moyen, calculé par les réceptions (champ grisé). |
| « Marge » | Calcul automatique : prix de vente hors TVA moins prix d'achat, en DA et en %. Mention « hors TVA, sur le prix d'achat ». Tant qu'un des deux prix manque : « Saisissez les deux prix ». |
| « TVA % » | 19 %, 9 % ou « 0 % (exonéré) ». Le serveur refuse toute autre valeur. |
| « Unité de stock » | « Unité », « kg » ou « Litre ». Bloquée sur kg pour un article vendu au poids. |
| « Emplacement (rayon) » | Seulement pour un article déjà enregistré, sans variantes : le rayon dans le magasin de la session (ex. R3-E2), avec la date du « Dernier comptage ». |
| « Stock d'ouverture » | Seulement à la création, et seulement si vous êtes connecté sur un magasin. Quantité déjà en rayon ; elle entre dans le magasin de la session, au prix d'achat saisi. Pour un article à l'unité : nombre entier (« Nombre entier pour un article vendu à l'unité »). |

### Contrôles pendant la saisie

- **Code déjà utilisé** : « Code déjà utilisé par « … » », avec le bouton « Ouvrir l'article existant ». Un code-barres n'existe qu'**une fois** dans tout le catalogue ; le serveur refuse l'enregistrement (« Code-barres déjà utilisé »).
- **Nom déjà pris** : « Un article porte déjà ce nom : « … » » (ou « … existe déjà (archivé) »), avec « Ouvrir l'article existant ». Le serveur compare les noms sans tenir compte des majuscules, des accents et des espaces en trop (« Café » = « cafe »), et en arabe sans les voyelles courtes. Deux articles peuvent porter le même nom **seulement si leurs variantes sont différentes** ; sinon : « Un article de ce nom existe déjà : … Ajoutez-lui une variante ou changez le nom. »
- **Prix d'achat au-dessus du prix de vente hors TVA** : « Le prix d'achat dépasse le prix de vente hors TVA ». C'est une alerte : l'article s'enregistre quand même, avec l'avertissement « Prix de vente sous le coût ».

### Boutons en bas

| Bouton | Effet |
|---|---|
| « Enregistrer » (Ctrl+S) | Enregistre et reste sur l'article : « Article enregistré ». |
| « Enregistrer et nouveau » | Seulement à la création. Enregistre puis vide le formulaire en gardant la catégorie, la TVA et le type : « Article enregistré. Vous pouvez en saisir un autre. » Pratique pour saisir une livraison complète. |
| « Annuler » / « Retour » | Revient à la liste sans enregistrer. |

Tout nouvel article actif est mis automatiquement dans la liste « À réimprimer » de chaque magasin, avec la mention « Nouveau » (§ 12).

---

## 3. « Plus d'options »

Le bouton « Plus d'options » (en haut à droite de « Général ») ouvre le reste : « Nom arabe, marque, variantes, vente au poids, lots et DLC, prix maximum, photo, codes et packs ». Il s'ouvre tout seul quand l'article utilise déjà une de ces options.

| Champ | Ce qu'il faut savoir |
|---|---|
| « Nom en arabe » | Affiché sur les écrans en arabe, le ticket et l'étiquette de rayon. |
| « Marque » | Choix dans la liste des marques (§ 11). |
| « Prix maximum légal (DA) » | Produit plafonné (§ 7). |
| « Photo » | « Choisir une photo » (PNG, JPEG ou WEBP, réduite automatiquement) ; « Retirer la photo ». Une photo trop lourde est refusée (« Photo trop lourde »). |
| « Vendu au poids (balance) » | § 5. |
| « Code balance » | § 5 (article au poids sans variantes). |
| « Contenu net » | § 8 (article non vendu au poids, sans variantes). |
| « Suivi des lots et des DLC » | § 6. |
| « Suivi par numéro de série (IMEI) » | § 9. |
| « Garantie (mois) » | § 9. |
| « Codes et packs » | § 4. |
| « Variantes (taille, parfum, contenance…) » | § 3 bis ci-dessous. |

### 3 bis. Les variantes

Une **variante** est une version d'un même article : « Huile Elio 1 L », « Huile Elio 2 L », « Huile Elio 5 L ». Chaque variante a son prix, ses codes-barres, son stock et son prix maximum ; l'article garde le nom, la catégorie, la marque, la TVA et l'unité.

Avant de créer des variantes, il faut des **attributs** (onglet « Attributs », § 11) : par exemple « Contenance » avec les valeurs 1 L, 2 L, 5 L.

Dans la section « Variantes (taille, parfum, contenance…) » :

1. Cocher les valeurs qui existent pour cet article (« Cochez les valeurs qui existent pour cet article, puis générez les combinaisons et retirez celles qui ne sont pas vendues. »).
2. Cliquer « Générer toutes les combinaisons » : une ligne par combinaison (ex. 2 contenances × 3 parfums = 6 lignes). Le prix de départ est recopié.
3. « Retirer » les combinaisons qui ne sont pas vendues. « Ajouter une variante » ajoute une ligne à remplir à la main.

Dès qu'il y a plusieurs variantes, le prix, les codes et le stock ne se saisissent plus dans « Général » mais dans le **tableau des variantes** (« Cet article a plusieurs variantes : prix, codes et stock se saisissent dans le tableau des variantes. »). Colonnes : une par attribut, « Prix de vente (DA) », « Prix d'achat (DA) », « Prix max légal », « Contenu net » (ou « Code balance » pour un article au poids), « Stock », « Code-barres » (bouton « Codes (n) » qui ouvre la liste des codes de la variante), « Actif », « Retirer ».

Règles vérifiées par le serveur :
- Chaque variante a une valeur par attribut (« Chaque variante doit avoir ses valeurs d'attributs »), jamais deux valeurs du même attribut.
- Deux variantes ne peuvent pas avoir les mêmes valeurs (« Deux variantes ont les mêmes valeurs »).
- Une variante active a un prix supérieur à 0.
- Le nom d'une variante = nom de l'article + ses valeurs (« Huile Elio 5 L »), en français et en arabe. Si l'on renomme l'article ou une valeur d'attribut, les noms des variantes suivent.
- Une variante retirée du tableau est **supprimée** si elle n'a jamais servi, sinon elle est **désactivée** (une variante vendue n'est jamais effacée).
- Décocher « Actif » met la variante hors vente sans la retirer.

---

## 4. Codes-barres et packs

Section « Codes et packs » (article sans variantes) ou bouton « Codes (n) » d'une variante : « Un code par conditionnement : la bouteille (1), le pack (6), le fardeau (24). »

Chaque ligne de code a :

| Champ | Rôle |
|---|---|
| « Code-barres » | Le code imprimé sur l'emballage. |
| « Quantité » | Nombre d'unités contenues : 1 pour l'unité, 6 pour un pack de 6, 24 pour un fardeau. |
| « Libellé (pack, fardeau…) » | Texte libre, ex. « Pack de 6 ». |

- « Ajouter un code » ajoute une ligne (quantité proposée : 6 après le premier code).
- Un code qui n'a pas 13 chiffres porte le badge « Code interne ».
- **En caisse**, scanner le code du pack ajoute directement la quantité du pack (6 bouteilles) au prix de l'unité ; le stock baisse de 6.
- Pour un article vendu à l'unité, la quantité d'un pack est un nombre entier (« Un article vendu à l'unité se compte en nombres entiers (stock et packs) »).
- Un code est unique dans tout le catalogue, y compris les codes de packs.

### Code interne (article sans code-barres)

Pour un article sans code d'usine (pain, produit artisanal), le bouton « Code interne » (« Créer un code-barres interne pour un article sans code ») crée un code EAN-13 que personne n'utilise. Ces codes commencent par un préfixe réservé aux magasins (de 20 à 29), différent des deux préfixes de la balance : à Jannah Market, la balance utilise 21 et 23, donc les codes internes commencent par 20. Le bouton n'apparaît que tant qu'il n'y a pas de code pour l'unité.

On peut aussi créer les codes internes de plusieurs articles d'un coup depuis l'onglet « Étiquettes » (§ 12).

---

## 5. Articles vendus au poids et étiquettes de balance

### Créer un article au poids

Dans « Plus d'options », cocher « Vendu au poids (balance) ». L'unité passe à « kg » et ne peut plus changer (le serveur refuse un article au poids qui ne serait pas en kg : « Un article vendu au poids se stocke en kg »). Les libellés deviennent « Prix au kg (DA) », « Prix d'achat au kg (DA) », « Stock d'ouverture (kg) ».

« Code balance » : **5 chiffres**, unique dans le catalogue (« Le code balance a 5 chiffres », « Code balance déjà utilisé »). C'est le numéro d'article programmé dans la balance (PLU). Exemple à Jannah Market : « Bananes » = 00301, « Fromage rouge Edam à la coupe » = 00101.

Un article au poids ne peut pas être suivi par numéro de série.

### En caisse

- La balance imprime une étiquette code-barres : la caisse la lit et prend le poids ou le prix écrit dessus, sans redemander le poids.
- Si l'article au poids est scanné ou choisi **sans** étiquette de balance, la caisse ouvre la fenêtre « Pesée » pour taper le poids (voir [Caisse](03-caisse.md)).

### Réglages de la balance

**Accès** : « Articles » › « Balance ». Lecture pour « Créer ou modifier un article » ; modification réservée au droit « Gérer les magasins et la société » (par défaut : l'administrateur seul).

Texte d'aide : « Code EAN-13 imprimé par la balance : préfixe (2 chiffres) + code balance de l'article (5 chiffres) + poids en grammes ou prix (5 chiffres) + clé. Les codes algériens (613…) ne sont pas concernés. »

| Champ | Rôle |
|---|---|
| « Préfixe poids » | Les étiquettes qui commencent par ce préfixe portent un **poids en grammes**. |
| « Préfixe prix » | Les étiquettes qui commencent par ce préfixe portent un **prix**. La caisse encaisse ce prix et calcule le poids à partir du prix au kg. |
| « Prix imprimé en » | « centimes (999,99 DA au plus) » ou « dinars (99 999 DA au plus) ». Avec 5 chiffres, les centimes s'arrêtent à 999,99 DA : trop peu pour la viande ou le fromage, d'où le choix « dinars ». |

Règles du serveur : chaque préfixe a 2 chiffres, de 20 à 29 (« Un préfixe a 2 chiffres, de 20 à 29 ») ; les deux préfixes sont différents (« Les deux préfixes doivent être différents »).

Réglages de Jannah Market : préfixe poids 21, préfixe prix 23, prix en dinars.

**« Tester un code »** : tapez ou scannez une étiquette, puis « Tester ». Résultat : « {article} : quantité {qty} », et pour une étiquette prix « montant de l'étiquette {total} » ; sinon « Aucun article pour ce code ».

Exemples (Jannah Market) :
- `2100301012509` → préfixe 21 (poids), code 00301 (Bananes), 01250 g → Bananes, quantité 1,25 kg.
- `2300101004500` → préfixe 23 (prix), code 00101 (Edam), 450 DA → quantité 0,25 kg (prix au kg 1 800 DA), montant 450 DA.

---

## 6. Lots et dates limites (DLC)

Dans « Plus d'options », cocher « Suivi des lots et des DLC ». Le numéro de lot et la date limite se saisissent ensuite à chaque **réception** ; le stock par lot et les dates proches se suivent dans « Stock » › « Lots et DLC » (voir [Stock](04-stock.md) et [Achats et fournisseurs](06-achats-fournisseurs.md)).

Un article ne peut pas être suivi à la fois par lots et par numéro de série (« Choisissez le suivi par lots ou par numéro de série, pas les deux »). Un service n'a pas de lots.

---

## 7. Prix maximum légal (prix plafonné)

Pour les produits à prix réglementé (huile, sucre, lait en sachet, pain, semoule…).

- **Sur l'article** : « Plus d'options » › « Prix maximum légal (DA) » (« Produit plafonné : un prix au-dessus est refusé »).
- **Sur une variante** : colonne « Prix max légal » du tableau des variantes (« Prix maximum légal de cette variante ; vide = celui de l'article »). La colonne s'affiche quand les options sont ouvertes ou qu'une variante a déjà le sien. Une variante sans prix max garde celui de l'article (affiché en grisé). Utile quand la grande taille a un plafond plus haut.

Ce que le logiciel fait avec ce plafond :

| Endroit | Règle |
|---|---|
| Formulaire article | Prix au-dessus : « Au-dessus du prix maximum légal » sous le prix, et l'enregistrement est refusé (« Prix au-dessus du prix maximum légal {variante} »). |
| Listes de prix | Un prix de liste au-dessus du plafond est refusé. |
| Calcul du prix en caisse | Le prix calculé (prix de base, liste de prix) ne dépasse jamais le plafond. |
| Prix tapé par le caissier en caisse | Refusé s'il dépasse le plafond (« Prix de vente au-dessus du prix maximum légal »). |
| Nouveau prix de vente saisi à la validation d'une réception | Refusé s'il dépasse le plafond. |
| Import | Ligne en erreur si le prix dépasse le prix max de la ligne. |

Le badge « Plafonné » signale ces articles dans la liste ; la fiche article affiche « plafond … » sous le prix.

**Droit** : changer le prix maximum d'un article existant (celui de l'article ou celui d'une variante, y compris le vider) demande « Modifier les prix et listes de prix », comme le prix de vente. Sans ce droit (Magasinier par défaut), les deux champs sont grisés et le serveur refuse l'enregistrement (« Vous n'avez pas le droit de faire cette action. »). À la création d'un article, « Créer ou modifier un article » suffit.

---

## 8. Contenu net (prix au kg ou au litre sur l'étiquette)

Champ « Contenu net » (« Pour le prix au kg ou au litre sur l'étiquette ») : la quantité contenue dans une unité et son unité (g, kg, ml, L). Exemple : bouteille d'huile 1 L, paquet de pâtes 500 g.

- L'unité est proposée d'après le nom : « 1 L », « 500 g », « 33 cl » (→ ml) ; sinon d'après l'unité de stock.
- L'étiquette de rayon affiche alors, sous le prix, le prix au kg ou au litre (ex. huile 1 L à 125 DA → « 125,00 DA / l »).
- Les deux (quantité et unité) sont enregistrés ensemble, ou aucun.
- Pour un article au poids, l'étiquette affiche directement « / kg » : pas de contenu net.

---

## 9. Numéros de série (IMEI) et garantie

Pour les téléphones, l'électroménager, tout article suivi à l'unité. Dans « Plus d'options » :

| Champ | Ce qu'il faut savoir |
|---|---|
| « Suivi par numéro de série (IMEI) » | « Chaque unité a son numéro : saisi à la réception, scanné à la vente. » |
| « Garantie (mois) » | De 0 à 120 mois (« Garantie invalide (0 à 120 mois) »). Chaque numéro garde la garantie de l'article au moment de sa réception ; la date de fin (« Garantie jusqu'au … ») est calculée à la vente. |

Règles du serveur :
- Réservé aux articles vendus à la pièce (unité « Unité », pas au poids) : « Le suivi par numéro de série est réservé aux articles vendus à la pièce ».
- Pas en même temps que les lots.
- Pas de stock d'ouverture : « Pas de stock d'ouverture : les numéros entrent par une réception ».
- **Article qui a déjà du stock** : cocher la case ouvre la fenêtre « Activer le suivi par numéro de série » : « Scannez le numéro de série de chaque unité en stock, magasin par magasin : les quantités ne changent pas. » Une zone par variante et par magasin, avec le compte « n / quantité ». Le bouton « Enregistrer {n} numéro(s) et activer le suivi » ne s'active que quand tous les numéros sont scannés. Cette opération demande « Créer ou modifier un article » **et** « Corriger le stock ».

Les numéros d'un article se consultent dans l'onglet « Numéros de série » de sa fiche (§ 13). Le détail (vente, retour, défectueux, transfert) est dans [Stock](04-stock.md) et [SAV](09-sav.md).

---

## 10. Services (en cours)

> Cette partie est en cours de développement : la description ci-dessous correspond à ce qui existe aujourd'hui.

Champ « Type » › « Service (pas de stock) » : une prestation (réparation, pose de protection d'écran, emballage cadeau…). Aide : « Vendu en caisse et compté dans les ventes, la TVA et les marges, mais jamais en stock : ni réception, ni inventaire, ni réapprovisionnement. »

- Le prix d'achat devient « Coût du service (DA) » (« Coût de revient pour la marge (0 si aucun) ») et reste modifiable.
- Pas de stock d'ouverture, pas de lots, pas de numéro de série, pas de vente au poids (« Un service ne se suit ni par lots, ni par numéro de série, ni au poids »).
- Un article qui a du stock ne peut devenir un service qu'une fois son stock remis à zéro (« Cet article a du stock : mettez-le à zéro avant d'en faire un service »).
- Toute réception, transfert, inventaire ou ajustement d'un service est refusé.
- Pas d'étiquette de rayon : un service ne va jamais dans la liste « À réimprimer ».
- Badge « Service » dans la liste ; pas de colonne stock ni d'onglet « Mouvements » dans la fiche.

---

## 11. Catégories, marques et attributs

### Catégories

**Accès** : « Articles » › « Catégories et marques ». Modification : « Créer ou modifier un article ».

« Nouvelle catégorie » ou « Modifier » sur une ligne :

| Champ | Rôle |
|---|---|
| « Nom » | Obligatoire. |
| « Nom en arabe » | Affiché en arabe. |
| « Catégorie parente » | Pour faire un arbre : « Épicerie / Huiles ». « — » = catégorie de premier niveau. |
| « Actif » | Une catégorie inactive porte le badge « Inactive ». |

Le tableau montre aussi le nombre d'« Articles » par catégorie. Règles : deux catégories de même nom (majuscules comprises) ne peuvent pas être côte à côte sous la même parente (« Ce nom existe déjà ») ; le même nom reste permis sous une autre parente. Une catégorie ne peut pas être rangée sous elle-même (« Une catégorie ne peut pas être sous elle-même »).

Filtrer la liste des articles sur une catégorie montre aussi les articles de ses sous-catégories. Les catégories servent aussi aux rapports et aux promotions.

### Marques

Même écran, partie « Marques » : saisir « Nouvelle marque » et « Nom en arabe », puis « Enregistrer ». « Modifier » ouvre la fenêtre « Modifier la marque » (« Nom », « Nom en arabe »). « Cevital » et « CEVITAL » sont la même marque : un doublon est refusé.

### Attributs

**Accès** : « Articles » › « Attributs ». Modification : « Créer ou modifier un article ». Exemples : « Contenance (1 L, 2 L, 5 L), Parfum, Taille. »

- « Nouvel attribut » : « Nom », « Nom en arabe », puis les « Valeurs » (chacune avec son nom et son nom arabe). « Ajouter une valeur », « Retirer », « Enregistrer ».
- Chaque valeur affiche le nombre de variantes qui l'utilisent. Une valeur utilisée ne peut pas être supprimée (« Valeur utilisée par des variantes : … »).
- Renommer une valeur renomme toutes les variantes qui l'utilisent.

Attributs de Jannah Market : Contenance, Parfum, Poids, Forme, Type, Taille.

---

## 12. Étiquettes de rayon

**Accès** : « Articles » › « Étiquettes ». Droit : « Imprimer les étiquettes de rayon » (Admin, Gérant, Magasinier). Les étiquettes sont celles du **magasin de la session**.

### Format

« Format des étiquettes », sur feuille A4 (le choix est retenu sur ce poste) :

| Format | Taille | Par feuille A4 | Usage |
|---|---|---|---|
| « Petite » | 38 × 21 mm | 65 | « Bord de rayon » |
| « Moyenne » | 70 × 37 mm | 24 | « Rayon, usage courant » |
| « Grande » | 105 × 74 mm | 8 | « Promotion, présentoir » |

### Ce qu'il y a sur l'étiquette

- le nom français et le nom arabe ;
- le **prix du magasin** : prix de base, ou prix d'une liste de prix « Magasin », ou prix d'une liste « Gros / Client / Promotion » en cours valable sans minimum de quantité pour tous les clients ; quand ce prix est plus bas que le prix de base, l'ancien prix est barré ;
- « / kg » pour un article au poids (ou stocké en kg / litre), sinon le prix au kg ou au litre calculé avec le contenu net ;
- le code-barres dessiné (EAN-13, ou un autre format pour un code interne qui n'a pas 13 chiffres), ou « Balance : 00301 » pour un article au poids sans code-barres ;
- la marque et l'emplacement (rayon).

Les promotions de l'onglet « Promotions » des Clients (3 pour 2, remise en %, etc.) ne sont **pas** imprimées sur l'étiquette : elles s'appliquent en caisse.

### La liste « À réimprimer »

« Prix changé ou nouvel article depuis la dernière étiquette, dans ce magasin. »

Un article entre dans cette liste :
- quand il est créé (mention « Nouveau ») ;
- quand son prix de vente change, depuis le formulaire article ou depuis la validation d'une réception (affichage « ancien prix barré → nouveau prix »).

Bon à savoir :
- Si le prix change deux fois avant l'impression, la liste garde le prix encore affiché en rayon.
- Si le prix revient au prix de l'étiquette en rayon, l'article sort tout seul de la liste.
- Une modification de **liste de prix** ne met pas l'article dans cette liste.
- Les articles archivés et les services n'y figurent pas.

Utilisation : tout est coché par défaut (« Tout sélectionner »), triée par rayon. « Imprimer la sélection (n) » ouvre l'impression ; ensuite la question « Les étiquettes sont-elles posées ? (n) — OK les retire de la liste « À réimprimer ». » Répondre OK retire ces articles : « n étiquette(s) retirée(s) de la liste. » Si l'on répond Annuler, ils restent dans la liste. Quand tout est à jour : « Toutes les étiquettes sont à jour. »

### « Choisir des articles » (impression à la demande)

« Cherchez par nom, code-barres, catégorie ou rayon, puis ajoutez les articles à la liste d'impression. »

- Recherche « Nom ou code-barres… », catégorie, « Rayon (ex. R3) » (R3 trouve aussi R3-E1, R3-E2…).
- « Ajouter » (puis « +1 copie »), ou « Tout ajouter (n) ».
- « Liste d'impression (n étiquettes) » : nombre de « Copies » par article, « Retirer », « Vider », puis « Imprimer la liste ».
- Cette impression ne touche pas la liste « À réimprimer ».

### « Articles sans code-barres (n) »

Visible avec « Créer ou modifier un article ». « Ces articles ne peuvent pas être scannés. Un code interne leur donne un code-barres à imprimer sur l'étiquette. » Liste des articles actifs sans code-barres ni code balance. Cocher puis « Créer les codes internes (n) » : « n code(s) créé(s). Les articles sont dans la liste « À réimprimer ». »

---

## 13. La fiche article

**Accès** : « Articles » › « Articles », cliquer sur un article.

En haut : « Retour », le nom, les badges (« Archivé », « Au poids », « Service », « Étiquette à réimprimer »), le choix « Variante » (« Toutes les variantes » ou une seule), le choix « Ce magasin » / « Tous les magasins », et « Modifier » (droit « Créer ou modifier un article »).

| Onglet | Contenu | Qui le voit |
|---|---|---|
| « Aperçu » | Cartes « Prix de vente » (avec prix au kg/L et plafond), « Coût moyen HT » et marge actuelle, « Stock » avec « ≈ n jours de vente », « Ventes 30 jours », « Marge 30 jours », « Dernière vente », « Dernier achat » ; graphique « Ventes par mois (TTC) » ; tableau « Stock par magasin » (« Rayon », « Dernier comptage », « Minimum ») ; « Variantes et codes » (« Sans code » si aucun) ; « Promotions en cours ». | Tous ; les cartes de ventes, coût et marge seulement avec les droits ventes ci-dessous |
| « Ventes » | Par mois sur 12 mois : quantité, « CA TTC », « CA HT », « Coût », « Marge ». | « Voir les rapports de ventes » ou « Modifier les prix et listes de prix » |
| « Achats » | « Fournisseurs » (référence, dernier prix, colis, préféré), « Évolution du coût d'achat », « Achats reçus » (facture, gratuits, prix facture HT, remise, coût réel HT). | « Voir les fournisseurs et les dettes » ou « Modifier les prix et listes de prix » |
| « Prix » | « Changements de prix » : date, ancien et nouveau prix, écart, « Origine » (« Fiche article » ou « Facture fournisseur »), utilisateur. | Tous |
| « Mouvements » | « Mouvements de stock » d'une variante (choisir la variante en haut). Absent pour un service. | Tous |
| « Numéros de série » | Les IMEI de la variante choisie. Seulement pour un article suivi par numéro de série. | « Consulter le stock » |

Par défaut, un magasinier voit donc « Aperçu » (sans ventes ni marges), « Achats », « Prix » et « Mouvements » ; un caissier voit « Aperçu », « Prix » et « Mouvements ».

Les montants des ventes sont nets de la part des remises de ticket, comme dans les rapports. Pendant un inventaire à l'aveugle, le stock affiche « À l'aveugle » pour les personnes qui ne peuvent pas le valider.

---

## 14. Listes de prix

**Accès** : « Articles » › « Listes de prix ». Lecture pour tous ; création et modification : « Modifier les prix et listes de prix » (Admin, Gérant).

Aide à l'écran : « Magasin : remplace le prix de base. Gros, client et promotion : appliqués seulement s'ils sont plus bas, à partir de la quantité minimum. Le prix maximum légal plafonne toujours. »

| Champ | Rôle |
|---|---|
| « Nom » | Obligatoire. |
| « Type » | « Magasin », « Gros », « Client », « Promotion ». |
| « Magasin » | « Tous les magasins » ou un seul. |
| « Client » | Seulement pour le type « Client » ; obligatoire (« Choisissez le client de la liste »). |
| « Du » / « Au » | Période ; vide = sans limite. « Au » avant « Du » est refusé (« Dates invalides »). La liste indique « En cours » ou « Hors période ». |
| « Actif » | Désactive la liste sans la supprimer. |
| Lignes | « Ajouter un article (nom ou code-barres)… », puis « Prix de la liste (DA) » et « Qté minimum » (10 proposé pour une liste de gros). « Prix de base » et « Prix d'achat » sont rappelés. |

Comment la caisse choisit le prix d'une ligne :
1. Une liste « Magasin » en cours **remplace** le prix de base, même si elle est plus chère. La liste propre au magasin passe avant celle de tous les magasins.
2. Les listes « Gros », « Client » et « Promotion » en cours ne s'appliquent que si leur prix est **plus bas**, et seulement à partir de leur quantité minimum. Une liste « Client » ne vaut que pour ce client.
3. Le prix maximum légal plafonne toujours le résultat.

Contrôles à l'enregistrement : prix au-dessus du plafond refusé ; un même article (même quantité minimum) deux fois dans la liste refusé (« Article en double dans la liste : … ») ; prix sous le coût = simple alerte « Prix de vente sous le coût : … ».

Exemple à Jannah Market : la liste « Prix de gros revendeurs » (type Gros).

Les **promotions** (remise en %, remise en DA, x achetés = y offerts, prix pour un lot de n articles) sont autre chose : elles se gèrent dans « Clients » › « Promotions », avec le droit « Modifier les prix et listes de prix ». Voir [Clients](07-clients.md). La fiche article montre les promotions en cours qui le concernent (sur l'article, la variante, la catégorie ou la marque).

---

## 15. Import depuis Excel ou CSV

**Accès** : « Articles » › « Import ». Droit : « Importer des articles (Excel) » (Admin, Gérant, Magasinier).

Aide à l'écran : « Une ligne par variante : les lignes de même nom forment un article. Attributs : « Contenance=1 L|Parfum=Citron ». Packs : « code=6|code=24 ». Montants en dinars. Le stock d'ouverture entre dans le magasin de la session. Le fichier est importé en entier ou pas du tout. »

Étapes :
1. « Télécharger le modèle (CSV) » : fichier d'exemple (huile en 2 contenances, eau avec packs de 6 et 24, tomates au poids).
2. Remplir le fichier dans Excel. Fichiers acceptés : CSV (séparateur point-virgule, virgule ou tabulation, détecté seul ; accents Windows acceptés) ou Excel (.xlsx, .xls, .xlsm, .ods — première feuille).
3. Choisir le fichier, puis « Vérifier le fichier » : tableau « Ligne », « Nom », « Variante », « Code-barres », « Prix de vente (DA) », « Stock d'ouverture », « Erreurs et alertes », et le résumé « {ok} lignes correctes, {bad} avec erreurs ». Rien n'est encore enregistré.
4. S'il n'y a aucune erreur : « Importer {n} lignes ». Résultat : « Import terminé : {t} articles, {v} variantes ».

### Colonnes

La première ligne porte les noms de colonnes (en minuscules, comme dans le modèle). Seules « name » et « sale_price » sont obligatoires (« Colonne manquante : … »).

| Colonne | Contenu | Règle |
|---|---|---|
| name | Nom de l'article | Obligatoire. Les lignes de même nom (majuscules et accents ignorés) = les variantes d'un même article. |
| name_ar | Nom en arabe | |
| category | Chemin de catégorie, ex. « Épicerie / Huiles » (« / » ou « > ») | Créée si elle n'existe pas. |
| brand | Marque | Créée si elle n'existe pas. |
| tva | 19, 9 ou 0 (le « % » est accepté) | Vide = 19. Autre valeur : « TVA invalide (19, 9 ou 0) ». |
| uom | unit / kg / l (aussi « unité », « pièce », « kilo », « litre ») | Vide = unité. |
| by_weight | Vendu au poids : oui/non | Oui/non accepté sous la forme 1/0, oui/non, x, vrai/faux, yes/no, نعم/لا. Au poids ⇒ uom = kg. |
| track_lots | Suivi des lots et DLC : oui/non | |
| max_price | Prix maximum légal en DA | Même valeur sur toutes les lignes d'un article ⇒ prix max de l'article ; valeurs différentes ⇒ prix max de chaque variante. |
| attributes | « Contenance=1 L\|Parfum=Citron » | Attributs et valeurs créés s'ils n'existent pas. Obligatoire quand plusieurs lignes ont le même nom. |
| barcode | Code de l'unité | Clé EAN-13 vérifiée pour 13 chiffres. |
| packs | « code=6\|code=24 » | Codes de packs avec leur quantité. |
| sale_price | Prix de vente TTC en DA (« 1 150 », « 1150,50 », « 250 DA ») | Obligatoire, > 0. |
| cost_price | Prix d'achat HT en DA | Sous le coût = alerte, pas une erreur. |
| scale_code | Code balance (5 chiffres) | |
| opening_qty | Stock d'ouverture | Nombre entier pour un article à l'unité. Demande d'être connecté sur un magasin (« Stock d'ouverture sans magasin de session »). |

Erreurs qui bloquent tout l'import (exemples) : nom vide, prix manquant ou nul, « Clé de contrôle EAN-13 fausse », « Code-barres déjà utilisé », « Code-barres en double dans le fichier », « Un article de ce nom existe déjà », variante sans attributs ou en double, « Valeur oui/non invalide », « Montant invalide », « Attributs mal écrits (Attribut=Valeur|…) », « Packs mal écrits (code=quantité|…) ». Un import avec une seule erreur n'enregistre **rien** (« Corrigez les erreurs avant d'importer »).

Ce que l'import ne fait pas :
- Il **crée** des articles mais ne **met pas à jour** un article existant (même nom = erreur). Pour changer des prix, passez par le formulaire ou les listes de prix.
- Il ne remplit pas : contenu net, numéro de série et garantie, type service, photo, libellé des packs, noms arabes des catégories et des valeurs d'attributs. À compléter ensuite dans le formulaire.

---

## 16. Vêtements, chaussures, sacs : grille tailles × couleurs et collections

Ces outils servent à tout article à deux attributs (taille et couleur, pointure et coloris, contenance et parfum…) et à tout commerce qui vend par saison.

### Grille tailles × couleurs

Dès qu'un article a **exactement deux attributs** :

- **Fiche article** (§ 13), onglet « Aperçu » : carte « Grille Taille × Couleur ». Une ligne par taille, une colonne par couleur, le stock de chaque case, les totaux par ligne, par colonne et le total. Le choix « Ce magasin » / « Tous les magasins » s'applique à la grille. Cliquer une case affiche la fiche de cette variante (case surlignée) ; recliquer revient à toutes les variantes. « · » = combinaison non créée ; une case barrée = variante archivée. « Inverser lignes et colonnes » met les couleurs en lignes. La taille (attribut « Taille », « Pointure », « مقاس ») est en lignes par défaut.
- **Formulaire** (« Modifier »), après avoir coché les valeurs dans « Variantes (taille, parfum, contenance…) » : les variantes s'affichent en **Grille** (ou en **Liste**, le tableau du § 3 bis).
  - « + » dans une case crée la variante ; « Créer les cases vides (n) » crée toutes celles qui manquent.
  - Prix : un prix tapé sous le nom d'une ligne (« Prix de la ligne ») ou d'une colonne s'applique à toutes ses cases quand on quitte le champ ; « Prix de toutes les cases » pour tout l'article ; chaque case garde son champ prix. Sans le droit « Modifier les prix et listes de prix », seules les nouvelles cases prennent le prix.
  - « Coût des nouvelles cases » donne le coût d'achat des variantes pas encore enregistrées ; « Qté » dans une nouvelle case = stock d'ouverture.
  - « Archiver » sous une case met la variante hors vente (« Réactiver » la remet) ; « Retirer » enlève une case pas encore enregistrée.
  - Les variantes qui n'ont qu'une valeur ou un autre attribut ne sont pas dans la grille : un message invite à passer en « Liste ».

### Collections (saisons)

Une **collection** regroupe les articles d'une saison : « Printemps-Été 2026 », « Automne-Hiver 2026 », « Aïd 2026 »…

**Accès** : « Articles » › « Articles » › sous-onglet « Collections ».

| Élément | Rôle |
|---|---|
| « Nouvelle collection » | Nom et nom en arabe. Droit « Créer ou modifier un article ». « Renommer » sur une ligne. |
| Tableau | Par collection : « Articles », « Reçus » (réceptions et stock d'ouverture, moins les retours fournisseur), « Vendus » (moins les retours clients), « Écoulé » (vendus ÷ reçus), « Stock restant », « Stock au coût ». Tous magasins confondus. La ligne « Sans collection » regroupe les autres articles. |
| Nom de la collection | Ouvre la liste des articles filtrée sur cette collection. |
| « Archiver la collection » | Archive la collection **et tous ses articles** en une fois (confirmation). « Voir les collections archivées » puis « Restaurer la collection » les remet en vente (toutes leurs variantes). |
| « Ranger d'après les noms » | Proposé quand des articles sans collection finissent par une saison et une année (« Manteau en laine – Hiver 2025 ») : crée les collections manquantes (avec le nom arabe pris de la même façon) et y range ces articles. |
| « Ventes par saison » | Avec « Voir les rapports de ventes » : ventes nettes TTC, part, marge et taux de marge par collection sur la période choisie, avec les mêmes chiffres que Rapports › Articles. |

Sur un article : liste « Collection » dans « Général » (visible dès qu'une collection existe ; les collections archivées n'y sont pas proposées). « Enregistrer et nouveau » garde la collection. Dans la liste des articles, le filtre « Toutes les collections » (avec « Sans collection ») et le nom de la collection sous la catégorie.

Pendant un inventaire à l'aveugle, le stock d'une collection qui contient un article compté n'est pas affiché pour les personnes qui ne peuvent pas valider l'inventaire.

---

## Questions fréquentes

**Le magasinier ne peut pas changer le prix d'un article. Est-ce normal ?**
Oui. Le magasinier a « Créer ou modifier un article » mais pas « Modifier les prix et listes de prix ». Il donne le prix d'un article qu'il crée ; ensuite seuls l'administrateur et le gérant changent le prix (ou un rôle à qui l'administrateur donne ce droit).

**J'ai un message « Code-barres déjà utilisé ». Que faire ?**
Ce code appartient déjà à un autre article (ou à un pack d'un autre article). Cliquez « Ouvrir l'article existant » : c'est souvent le même produit, saisi une deuxième fois. Si c'est une autre taille du même produit, ajoutez une variante à l'article existant.

**Pourquoi mon article est-il refusé avec « Un article de ce nom existe déjà » ?**
Le logiciel compare les noms sans majuscules, accents ni espaces en trop. Deux articles ne peuvent avoir le même nom que s'ils ont des variantes différentes. Ajoutez une variante à l'article existant, ou précisez le nom (ex. « 1 L », « 500 g »).

**J'ai changé un prix, mais l'étiquette en rayon est toujours l'ancienne.**
Le changement met l'article dans « Étiquettes » › « À réimprimer ». Imprimez la sélection, posez les étiquettes, puis répondez OK à « Les étiquettes sont-elles posées ? ». Attention : un prix changé par une liste de prix n'y entre pas ; imprimez-le avec « Choisir des articles ».

**La caisse lit mal les étiquettes de la balance.**
Vérifiez dans « Articles » › « Balance » que les préfixes poids et prix sont ceux de la balance, que l'unité du prix (centimes ou dinars) est la bonne, et que l'article a le même « Code balance » que dans la balance. Utilisez « Tester un code » avec une vraie étiquette.

**Mon import refuse tout le fichier pour une seule ligne.**
C'est voulu : le fichier est importé en entier ou pas du tout, pour ne jamais laisser un catalogue à moitié importé. Corrigez les lignes signalées dans « Erreurs et alertes », puis relancez « Vérifier le fichier ».
