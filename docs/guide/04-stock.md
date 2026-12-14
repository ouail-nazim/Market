# 04. Le stock

**À quoi ça sert** : savoir à tout moment combien il reste de chaque article dans chaque magasin, d'où vient chaque entrée ou sortie, et ce que vaut la marchandise. Le logiciel ne modifie jamais une quantité « à la main » : chaque changement est un **mouvement** daté, signé et gardé dans l'historique (vente, réception, casse, inventaire…).

Le menu **« Stock »** s'ouvre avec le droit « Consulter le stock » (tous les rôles par défaut). Il contient les onglets suivants, de gauche à droite :

| Onglet | Ce qu'on y fait | Voir |
|---|---|---|
| « Niveaux de stock » | quantités, valeur, min/max, ajustement rapide | ci-dessous |
| « Réceptions » | entrées de marchandise fournisseur | [Achats et fournisseurs](06-achats-fournisseurs.md) |
| « Transferts » | envoyer de la marchandise à un autre magasin | ci-dessous |
| « Ajustements » | casse, périmé, vol, usage interne, correction | ci-dessous |
| « Inventaires » | comptages et corrections du stock | [Inventaires](05-inventaires.md) |
| « Emplacements » | rayon et étagère de chaque article | ci-dessous |
| « Numéros de série » | téléphones et articles suivis par IMEI | ci-dessous |
| « Lots et DLC » | dates limites, lots périmés | ci-dessous |
| « À commander » | articles sous le minimum, quantité à commander | ci-dessous |
| « Valorisation » | valeur du stock par magasin | ci-dessous (droit « Voir les rapports de stock ») |
| « Historique » | tous les mouvements d'un article | ci-dessous |

Un onglet n'apparaît que si votre rôle a le droit de le voir. Les droits se règlent dans Administration (voir [Rôles et droits](01-roles-et-droits.md)).

## Les droits du stock

| Droit (libellé dans Administration) | Admin | Gérant | Caissier | Magasinier |
|---|---|---|---|---|
| « Consulter le stock » | oui | oui | oui | oui |
| « Réceptionner une marchandise » | oui | oui | oui | oui |
| « Corriger le stock » | oui | oui | non | oui |
| « Transférer entre magasins » | oui | oui | non | oui |
| « Voir les rapports de stock » | oui | oui | non | oui |
| « Créer ou modifier un article » | oui | oui | non | oui |

Quand un droit est réglé sur « avec approbation », l'action demande le « Code PIN du gérant » dans la fenêtre « Approbation du gérant » : seule une personne qui a ce droit sans approbation peut approuver.

## Le magasin de la session

Toutes les actions (ajuster, transférer, compter…) se font **dans le magasin de la session**, c'est-à-dire celui choisi à la connexion. Sans magasin, le logiciel répond « Aucun magasin pour cette session ».

## Niveaux de stock

**Stock › « Niveaux de stock »**. Un tableau de tous les articles actifs du magasin (les services, qui n'ont pas de stock, n'y sont pas).

| Colonne | Contenu |
|---|---|
| « Article » | nom (en arabe si l'interface est en arabe et que le nom arabe existe) |
| « Code-barres » | le premier code-barres de l'article (masqué sur téléphone) |
| « Qté » | quantité en stock dans ce magasin ; en rouge si négative |
| « Coût moyen » | prix d'achat moyen pondéré (voir Valorisation ; masqué sur téléphone) |
| « Valeur » | quantité × coût moyen ; un stock négatif compte pour zéro |
| « Min / max » | la règle de réapprovisionnement, si elle existe |
| « État » | badges « Stock négatif », « Sous le minimum », « Bientôt périmé » |

En bas, la ligne « Total » additionne la colonne « Valeur ».

**Outils en haut** :
- « Rechercher… » : par nom français, nom arabe ou code-barres exact.
- Le filtre « État » : « Tous », « Stock négatif », « Sous le minimum » (quantité inférieure ou égale au min, quand un min est fixé), « Bientôt périmé » (un lot en stock dont la DLC tombe dans les 7 jours, ou déjà passée).
- Le choix du magasin (seulement s'il y a plusieurs magasins) : on peut consulter un autre magasin, mais un bandeau rappelle « Consultation d'un autre magasin : les actions se font dans le magasin de la session. » Les boutons d'action disparaissent alors.

**Boutons de chaque ligne** :
- « Historique » : ouvre l'onglet Historique sur cet article.
- « Ajuster » (droit « Corriger le stock ») : retire ou corrige une quantité, voir [Ajustements](#ajustements).
- « Min / max » (droit « Corriger le stock ») : fixe le minimum et le maximum de l'article dans ce magasin, voir [À commander](#à-commander).

**Inventaire à l'aveugle en cours** : pour les articles d'un inventaire à l'aveugle pas encore validé, les personnes qui ne peuvent pas valider l'inventaire voient « À l'aveugle » au lieu de la quantité et de la valeur, avec le bandeau « Comptage à l'aveugle en cours : la quantité des articles comptés est cachée jusqu'à la validation. » Ces articles sortent aussi des filtres « Stock négatif » et « Sous le minimum » (sinon le filtre trahirait la quantité). Voir [Inventaires](05-inventaires.md).

> La liste affiche au plus 1 000 articles : utilisez la recherche ou un filtre pour un grand catalogue.

## Historique des mouvements

**Stock › « Historique »** (ou bouton « Historique » d'une ligne des niveaux). Sans article choisi : « Choisissez un article pour voir ses mouvements. » Cherchez l'article par nom ou code-barres. S'il y a plusieurs magasins, choisissez « Tous les magasins » ou un magasin.

Les 500 derniers mouvements, du plus récent au plus ancien :

| Colonne | Contenu |
|---|---|
| « Date » | date et heure du mouvement |
| « Emplacement » | le magasin |
| « Motif » | le type de mouvement (tableau ci-dessous) |
| « Référence (BL, facture) » | le document d'origine (réception, transfert, inventaire, vente…) |
| « Lot » | le lot touché, pour un article suivi par lots |
| « Qté » | en vert une entrée, en rouge une sortie |
| « Prix d'achat unitaire (DA) » | le coût retenu pour ce mouvement |
| « Solde » | le stock juste après ce mouvement |
| « Par » | l'utilisateur |

Les marchandises en route entre deux magasins (« En transit ») ne sont pas dans l'historique d'un magasin : elles réapparaissent à la réception du transfert. Pendant un inventaire à l'aveugle, la colonne « Solde » est vide pour les articles comptés (même règle que les niveaux).

**Tous les motifs de mouvement** :

| Motif affiché | D'où il vient | Sens |
|---|---|---|
| « Vente » | un ticket de caisse ([Caisse](03-caisse.md)) | sortie |
| « Retour client » | un remboursement en caisse | entrée |
| « Réception » | la validation d'une réception fournisseur | entrée |
| « Retour fournisseur » | un retour de marchandise au fournisseur | sortie |
| « Transfert » | l'envoi puis la réception d'un transfert | sortie puis entrée |
| « Casse », « Périmé », « Vol », « Usage interne » | un ajustement | sortie |
| « Correction » | un ajustement | entrée ou sortie |
| « Inventaire » | la validation d'un inventaire | entrée ou sortie (l'écart) |
| « Stock d'ouverture » | la quantité saisie à la création d'un article | entrée |
| « Stock initial » | stock repris d'une ancienne version du logiciel | entrée |
| « Ajustement » | ancien écran de correction | entrée ou sortie |
| « Réparation (SAV) », « Retour pièce SAV » | une pièce utilisée ou rendue dans une réparation ([SAV](09-sav.md)) | sortie / entrée |

## Ajustements

**Stock › « Ajustements »** : la liste des 300 derniers ajustements et corrections d'inventaire du magasin (« Date », « Article », « Motif », « Lot », « Qté », « Valeur » = quantité × coût au moment du mouvement, « Par »).

**Faire un ajustement** (droit « Corriger le stock » : Admin, Gérant, Magasinier) : cherchez l'article dans « Chercher un article… », puis remplissez :

| Champ | Rôle |
|---|---|
| « Motif » | obligatoire : « Périmé », « Casse », « Déchet / parure (boucherie) », « Vol / démarque inconnue », « Usage interne », « Testeur », « Correction » |
| « Quantité retirée » | pour tous les motifs sauf Correction |
| « Quantité (négative pour retirer) » | pour Correction |

Puis « Enregistrer ». Le même formulaire s'ouvre depuis le bouton « Ajuster » des niveaux de stock.

Règles appliquées par le serveur :
- « Seule la correction peut ajouter du stock ; les autres motifs retirent toujours. » Taper 3 ou −3 avec « Casse » retire 3.
- Sans motif valable : « Le motif est obligatoire ». Une quantité 0 est refusée.
- La valeur du mouvement est le coût moyen de l'article à ce moment.
- **Article suivi par lots** : une sortie prend d'abord le lot qui périme le plus tôt (voir [FEFO](#lots-et-dlc)). Une correction positive entre « sans lot ». Pour retirer un lot précis, passez par l'onglet « Lots et DLC ».
- **Article suivi par numéro de série** : au lieu d'une quantité, on saisit « Numéros de série (un par ligne) » ; la quantité est leur nombre (« Quantité : n (le nombre de numéros) »). Les numéros en stock sont proposés sous « En stock ici (cliquer pour ajouter) ». Casse et Périmé rendent le numéro « Défectueux » ; Vol, Usage interne, Déchet, Testeur et une correction négative le rendent « Perdu ». Une correction positive remet en stock un numéro défectueux, perdu ou retourné, ou crée un numéro inconnu (« ces numéros entrent en stock (retrouvés, réparés ou sans réception) »).

Chaque ajustement est aussi écrit dans le journal d'audit (Administration), avec le nom de l'approbateur s'il y a eu un PIN.

## Transferts entre magasins

**Stock › « Transferts »**. S'il n'y a qu'un seul magasin, le bouton n'apparaît pas et le message dit : « Les transferts déplacent la marchandise d'un magasin à un autre. Ajoutez un deuxième magasin (Administration) pour les utiliser. »

La liste montre les transferts où le magasin de la session est l'expéditeur ou le destinataire : « # », « Date », « De », « Vers », « Lignes », « État », « Note ». Cliquez une ligne pour l'ouvrir.

**Les trois étapes** (droit « Transférer entre magasins » : Admin, Gérant, Magasinier) :

| État | Ce qui se passe | Stock |
|---|---|---|
| « Brouillon » | « Nouveau transfert » : choisir « Vers » (le magasin destinataire), une « Note » facultative, ajouter les articles par la recherche et taper les quantités ; « Enregistrer » | rien ne bouge |
| « Envoyé » | bouton « Envoyer » (« Envoyer ? Le stock quitte ce magasin et passe en transit. ») | sort du magasin expéditeur, passe « En transit » |
| « Reçu » | bouton « Réceptionner » (« Réceptionner ? Le stock entre dans le magasin de destination. ») | entre dans le magasin destinataire |

Un brouillon peut être abandonné avec « Annuler le document » (état « Annulé ») ; un transfert envoyé ne s'annule plus.

Règles du serveur :
- Le destinataire doit être un autre magasin, actif (« Choisissez un autre magasin que celui d'origine », « Magasin inconnu ou inactif »).
- Il faut au moins une ligne pour envoyer (« Ajoutez au moins une ligne ») et des quantités positives.
- Seul le magasin expéditeur modifie, envoie ou annule son brouillon. On ne réceptionne qu'un transfert « Envoyé » (« Ce transfert n'a pas été envoyé »).
- **Réception au magasin destinataire** : « Réceptionner » n'apparaît que pour une personne connectée au magasin destinataire (choix du magasin en haut de l'écran), ou pour l'Admin. Côté expéditeur, le transfert envoyé affiche « À réceptionner par le magasin destinataire à l'arrivée. » ; le serveur refuse aussi : « Seul le magasin destinataire (ou l'admin) peut réceptionner ce transfert : passez sur ce magasin ».
- **Lots** : à l'envoi, chaque ligne d'un article suivi par lots est découpée par lot, en prenant d'abord le lot qui périme le plus tôt ; le magasin destinataire reçoit exactement ces lots avec leurs DLC (colonnes « Lot » et « DLC »).
- **Numéros de série** : pour un article suivi par IMEI, on ne tape pas de quantité, on scanne ou clique les « Numéros envoyés » (« Scannez ou cliquez les numéros à envoyer : la quantité est leur nombre. »). À l'envoi, chaque numéro doit être encore en stock dans le magasin expéditeur (il a pu être vendu depuis le brouillon) ; il passe « En transfert », puis « En stock » dans le magasin destinataire à la réception.
- Pendant le transit, la marchandise est comptée dans la Valorisation sur la ligne « En transit ».

## Lots et DLC

Un article coché « Suivi des lots et des DLC » dans sa fiche ([Articles](02-articles.md)) reçoit un numéro de lot et une DLC à chaque réception. **Stock › « Lots et DLC »** montre tous les lots encore en stock dans le magasin, du plus proche de sa date au plus lointain (lots sans date à la fin).

| Colonne | Contenu |
|---|---|
| « Article », « Lot », « DLC », « Qté » | le lot et sa quantité en stock |
| « État » | « Périmé » (DLC passée), « J-3 » (3 jours ou moins), « J-7 » (7 jours ou moins), et le nombre de jours restants (« 5 j ») |

**Alertes** : en haut, « {n} lot(s) périmé(s), {n} lot(s) à écouler dans les 7 jours » (en rouge s'il y a des périmés). Le filtre « Bientôt périmé » des niveaux de stock donne la même information par article.

**Retirer les périmés** (droit « Corriger le stock ») :
- « Retirer » sur un lot périmé : sort toute la quantité de ce lot, motif « Périmé ».
- « Retirer tous les lots périmés » : la même chose pour tous les lots périmés du magasin, après confirmation ; message « {n} lot(s) retiré(s) ».

**FEFO (premier périmé, premier sorti)** : quand on vend en caisse, qu'on retire du stock sans préciser le lot, qu'on utilise une pièce en SAV ou qu'on envoie un transfert, le logiciel prend d'abord le lot dont la DLC est la plus proche ; les lots sans date passent en dernier. Si les lots ne suffisent pas, le reste sort « sans lot ».

Pendant un inventaire à l'aveugle, la quantité d'un lot compté affiche « À l'aveugle » et le bouton « Retirer » de ce lot disparaît.

## À commander

**Règle min/max** : dans « Niveaux de stock », bouton « Min / max » d'un article, champs « Min » et « Max », puis « Enregistrer » (droit « Corriger le stock »). La règle vaut pour le magasin de la session.
- Le max doit être supérieur ou égal au min (« Le max doit être supérieur ou égal au min »), sauf un max à 0 qui veut dire « pas de max ».
- Min et max à 0 : la règle est supprimée.

**Stock › « À commander »** liste les articles dont le stock est **inférieur ou égal au min**. La quantité proposée est : **max − stock actuel** (ou **min − stock** si aucun max n'est fixé). Exemple : min 5, max 39, stock 0 → 39 à commander ; stock −2 → 41.

Colonnes : « Article », « Code-barres », « Stock », « Min / max », « À commander », « Total estimé » (quantité × coût moyen), et le total en bas. Boutons « Imprimer » et « Exporter CSV ».

**Rien n'est commandé automatiquement** : c'est une liste de suggestions. Pour préparer une commande fournisseur, la même règle min/max sert à proposer les quantités du fournisseur, arrondies au colis (voir [Achats et fournisseurs](06-achats-fournisseurs.md)).

Pendant un inventaire à l'aveugle, les articles comptés sortent de cette liste pour les compteurs (être sur la liste dirait que le stock est bas).

## Valorisation

**Stock › « Valorisation »** (droit « Voir les rapports de stock » : Admin, Gérant, Magasinier ; pas le Caissier). Pour chaque magasin actif : « Articles » (nombre d'articles en stock) et « Valeur » ; puis la ligne « En transit » s'il y a des transferts en route ; puis le « Total ».

**Méthode : coût moyen pondéré (CMP).**
- Valeur d'un article = quantité en stock × coût moyen. Un stock négatif compte pour zéro.
- Le coût moyen change à chaque réception validée : (stock avant × ancien coût + quantité reçue × prix unitaire de la réception) ÷ (stock avant + quantité reçue). Un stock négatif avant la réception compte pour zéro dans ce calcul. Les unités gratuites (UG) entrent avec les autres, au coût réel de la ligne.
- Les ventes, ajustements, transferts et inventaires ne changent pas le coût moyen : ils sortent ou entrent au coût moyen du moment.

## Emplacements (rayons)

**Stock › « Emplacements »** : où se trouve chaque article dans le magasin. Format conseillé : « Exemple : R3-E2 (rayon 3, étagère 2). » Le texte est mis en majuscules, 20 caractères au plus.

- Filtres : recherche, « Catégorie », et rayon (« Tous les rayons », « Sans emplacement », un rayon entier comme R3, ou une étagère comme R3-E2, avec le nombre d'articles).
- Colonnes : « Article » (et son code-barres), « Catégorie », « Emplacement (rayon) », « Dernier comptage » (ou « Jamais compté »).
- **Un article** : tapez l'emplacement dans sa case, puis Entrée ou cliquez ailleurs.
- **Plusieurs articles** : cochez-les (ou la case du haut pour tous), tapez l'emplacement, puis « Appliquer aux articles cochés ({n}) ». Message « Emplacement enregistré pour {n} article(s) ».
- Vider la case retire l'emplacement.

Droit : « Créer ou modifier un article » ou « Corriger le stock » (sans approbation). L'emplacement est propre à chaque magasin.

Les emplacements servent ensuite aux inventaires par rayon, au tri des lignes et aux feuilles de comptage (une page par emplacement) : voir [Inventaires](05-inventaires.md). Un rayon « R3 » comprend toutes ses étagères (R3-E1, R3-E2…).

## Numéros de série (vue stock)

Pour les articles cochés « Suivi par numéro de série (IMEI) » (téléphones…), chaque unité a son numéro, saisi à la réception et scanné à la vente. **Stock › « Numéros de série »** les liste (500 derniers), tous magasins confondus.

- « Rechercher un IMEI ou un article… » : un IMEI scanné qui correspond exactement s'ouvre directement avec Entrée.
- Filtre d'état : « Tous les états », « En stock », « Vendu », « Retourné au fournisseur », « Défectueux », « Perdu », « En transfert ».
- Colonnes : « N° de série / IMEI », « Article », « État », « Magasin », « Réception » (date et fournisseur), « Vente » (date et client), « Garantie » (date de fin, « Sous garantie » / « Garantie terminée » / « Sans garantie »).

**La fiche d'un numéro** (clic sur la ligne) : article, magasin, réception et « Coût d'achat », vente (« Ticket n° … », prix, client), garantie, et l'« Historique » de tous ses changements d'état. Avec le droit « Corriger le stock » :
- « Marquer défectueux » (un numéro « En stock » : sortie motif Casse) ;
- « Marquer perdu » (un numéro « En stock » : sortie motif Vol) ;
- « Remettre en stock » (un numéro défectueux, perdu ou retourné : correction +1) ;
- « Remarques » : un texte libre, « Enregistrer ».

Chaque changement demande « Confirmer ce changement pour {code} ? » et passe par un ajustement : le stock suit et l'action est dans le journal d'audit. Règle fixe : le stock d'un article à numéro de série dans un magasin est toujours le nombre de ses numéros « En stock » dans ce magasin. On ne peut donc jamais bouger ce stock sans dire quels numéros (« Il manque des numéros de série : … »).

La saisie des numéros à la réception et le retour fournisseur sont décrits dans [Achats et fournisseurs](06-achats-fournisseurs.md) ; la vente dans [Caisse](03-caisse.md) ; les réparations dans [SAV](09-sav.md).

## Démarques DLC

**Stock › « Démarques DLC »** (droit « Consulter le stock ») : les lots en stock dont la DLC approche, le plus proche en premier : article et rayon, lot, DLC avec « J-n » et le délai appliqué, quantité, « Prix actuel » (prix du magasin), « Prix démarqué ». Filtres « Tous », « À démarquer », « Démarqués ». Les lots déjà périmés n'y sont pas : ils se retirent dans « Lots et DLC ».

**Délai** : « Délais par catégorie » (droit « Modifier les prix ») règle le délai par défaut (30 jours) et, au besoin, un délai par catégorie ; une sous-catégorie sans délai prend celui de sa catégorie parente. À l'installation, les catégories laitières (« lait », « yaourt », « fromage », « crèmerie », « produits frais ») reçoivent 7 jours.

**« Démarquer »** (droit « Modifier les prix ») : « Remise en % » (1 à 99) ou « Nouveau prix » (au-dessus de 0 et sous le prix actuel). Le nouveau prix s'affiche avant d'enregistrer, avec un avertissement « sous le coût » s'il est sous le prix d'achat. « Modifier » change la démarque, « Retirer » (dans le même formulaire) la supprime. Une démarque finit seule quand le lot est épuisé. Chaque démarque est dans le journal d'audit (stock.markdown_set / stock.markdown_clear).

**À la caisse** : le caissier scanne l'article comme d'habitude. Les unités sortent du lot qui expire le premier (FEFO) ; si ce lot est démarqué, ses unités prennent le prix démarqué (un ticket de 5 pots dont 3 du lot démarqué : 3 au prix démarqué, 2 au prix normal). Un prix client plus bas reste appliqué.

**Étiquettes** : cochez les lots démarqués puis « Imprimer les étiquettes » (tous les lots démarqués si aucun n'est coché), ou « Étiquette » sur une ligne. Étiquette moyenne (70 × 37 mm, A4) : prix démarqué, prix normal barré, « -30 % · DLC 25/09/2027 · lot … ».

## Découpe / transformation

**Stock › « Découpe / transformation »** : pour la boucherie (carcasse → morceaux), la boulangerie (farine → pains) ou la préparation des fruits. Droit « Corriger le stock » pour créer ; « Consulter le stock » pour l'historique.

**« Nouvelle découpe »** :
1. « Modèle » (facultatif) : remplit les entrées et les sorties avec leur rendement. « Poids des entrées (kg) pour appliquer le rendement du modèle » + « Appliquer » calcule le poids prévu de chaque morceau (rendement × poids réel) ; corrigez ensuite avec les poids pesés.
2. « Entrées » : un ou plusieurs articles (ex. 1 « Carcasse d'agneau », poids 18 kg). Un article vendu au kg pèse sa quantité ; un article à l'unité demande son poids.
3. « Sorties » : les morceaux (gigot, côtelettes, épaule, viande hachée…) avec leur poids ; « Coef. de valeur » vide = prix de vente au kg. « DLC du lot » pour un article suivi par lots (le lot créé s'appelle T + n° de la découpe).
4. Le calcul se met à jour : poids des entrées et des sorties, « Rendement » (sorties ÷ entrées), « Déchet / parure » (entrées − sorties, jamais négatif) et sa valeur, coût des entrées ; pour chaque sortie : coût réparti, coût unitaire, % du poids.
5. « Valider la découpe » (confirmation, non annulable).

**Coût** : le coût des entrées (quantité × coût moyen) est réparti sur les sorties selon poids × coefficient ; les centimes d'arrondi vont à la sortie qui vaut le plus. Chaque sortie entre en stock à ce coût (coût moyen pondéré, comme une réception). Le déchet sort de l'entrée au motif « Déchet / parure » : il apparaît dans le rapport Pertes, et son coût reste compris dans celui des morceaux (le prix de revient du gigot tient compte de la perte). Si les sorties pèsent plus que les entrées (pâte, pain), il n'y a pas de déchet et le rendement dépasse 100 %.

**Modèles** : « Enregistrer comme modèle… » garde les entrées et, pour chaque sortie, son rendement (% du poids d'entrée) et son coefficient tapé ; « Enregistrer le modèle » met à jour le modèle choisi. Onglet « Modèles » : « Utiliser », « Retirer ». Exemples : « Agneau entier », « Quartier de bœuf ».

**Historique** : n°, date, entrées, modèle, poids, rendement, déchet, coût, auteur ; un clic ouvre le détail. Mouvements de stock au motif « Découpe / transformation » (référence transform:n°), journal d'audit stock.transform.

## Niveaux : collection et réservations

- Liste « Toutes les collections / Sans collection / <collection> » dans les niveaux de stock, affichée quand des collections existent.
- Sous la quantité : « Réservé 2 · dispo 3 » quand des réservations en cours (en attente ou prêtes, non échues) tiennent des unités de l'article dans ce magasin.
- Réceptions : en choisissant un article à deux attributs (taille × couleur) dans la recherche, la « Saisie en grille » s'ouvre : une quantité par case, « Ajouter à la réception » crée ou complète une ligne par variante ; « Seulement la variante choisie » ajoute la ligne comme avant.

## Rapport des pertes

**Rapports › « Pertes »** (droit « Rapports des ventes ») : les sorties pour perte au coût d'achat du mouvement — Périmé, Casse, Déchet / parure, Vol / démarque inconnue, Usage interne, Testeur, et les écarts d'inventaire (un écart positif diminue la perte). Les corrections n'y sont pas. Période et magasin ; vues « Par motif » (valeur, part, mouvements), « Par rayon », « Par article », « Par mois » (valeur, part, ventes nettes TTC, % des ventes). Cartes : pertes au coût, % des ventes (pertes ÷ ventes nettes TTC). « Exporter (Excel) » (CSV ; séparateur « ; ») et « Imprimer / PDF » (A4 avec en-tête de la société).

## Questions fréquentes

**J'ai tapé 5 en « Casse » mais aussi −5 : quelle différence ?** Aucune : tous les motifs sauf Correction retirent toujours. Seule « Correction » ajoute (nombre positif) ou retire (nombre négatif).

**Pourquoi la quantité d'un article est remplacée par « À l'aveugle » ?** Un inventaire à l'aveugle est en cours sur cet article. La quantité revient dès que l'inventaire est validé ou annulé. Le gérant, lui, la voit toujours.

**Le stock est négatif, est-ce grave ?** La caisse ne bloque pas une vente sans stock : le stock devient négatif, signe qu'une réception n'a pas été saisie ou qu'il y a une erreur de comptage. Utilisez le filtre « Stock négatif », puis une réception, une correction ou un inventaire. Dans la valeur du stock, un négatif compte pour zéro.

**Le logiciel passe-t-il les commandes tout seul ?** Non. « À commander » propose des quantités ; c'est vous qui créez la commande fournisseur.

**Je ne vois pas le bouton « Nouveau transfert ».** Soit il n'y a qu'un seul magasin, soit votre rôle n'a pas le droit « Transférer entre magasins » (le Caissier ne l'a pas par défaut).

**Pourquoi « Ajuster » n'apparaît pas ?** Il faut le droit « Corriger le stock », et regarder le magasin de votre session (pas un autre magasin choisi dans la liste).
