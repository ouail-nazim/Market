# 06. Achats et fournisseurs

**À quoi ça sert** : tenir la liste de vos fournisseurs, leur passer des commandes, enregistrer chaque livraison avec sa facture, et savoir à tout moment combien vous leur devez. Le même menu sert aussi à noter les charges du magasin (loyer, électricité, salaires…).

Le menu « Fournisseurs » a cinq onglets : « Fournisseurs », « Commandes », « Dettes et paiements », « Charges » et « Registre des achats ». La réception des livraisons se fait dans **Stock › « Réceptions »** (voir aussi [Stock](04-stock.md)).

## Qui peut faire quoi

| Droit (tel qu'il apparaît dans Administration › Rôles) | Admin | Gérant | Caissier | Magasinier |
|---|---|---|---|---|
| « Voir les fournisseurs et les dettes » | Oui | Oui | Non | Oui |
| « Gérer les fournisseurs et les commandes » | Oui | Oui | Non | Oui |
| « Payer les fournisseurs » | Oui | Oui | Non | Non |
| « Valider une facture différente du papier » | Oui | Oui | Non | Avec le code du gérant |
| « Réceptionner une marchandise » | Oui | Oui | Oui | Oui |
| « Modifier les prix et listes de prix » | Oui | Oui | Non | Non |
| « Entrée ou sortie d'espèces » (pour payer avec l'argent d'une caisse) | Oui | Oui | Avec le code du gérant | Non |
| Charges : voir / saisir | Oui | Oui | Non | Non |

Ces valeurs sont celles par défaut ; l'administrateur peut les changer (voir [Rôles et droits](01-roles-et-droits.md)). Sans le droit « Voir les fournisseurs et les dettes », le menu « Fournisseurs » affiche « Vous n'avez pas le droit de faire cette action. ».

> À vérifier : les deux droits des charges n'ont pas encore de libellé français dans l'écran des rôles (ils s'affichent sous leur nom technique).

## 1. Les fournisseurs

**Où** : Fournisseurs › « Fournisseurs ».

En haut, quatre chiffres :
- « Total dû aux fournisseurs », avec « {n} fournisseur(s) à payer » ;
- « Dont en retard » ;
- « Achats du mois » (réceptions validées depuis le 1er du mois), avec « Payé ce mois » ;
- « Commandes en cours » (brouillon, envoyée ou reçue en partie).

Puis la liste : « Fournisseur », « Téléphone », « Wilaya », « Paiement » (« Comptant » ou « À {n} jours »), « Articles », « Dernière livraison », « Solde dû ». Un badge « En retard » apparaît quand une partie de la dette a dépassé le délai de paiement. Un solde négatif s'affiche avec le badge « Avance » : c'est vous qui avez trop payé.

- La recherche « Chercher un fournisseur (nom, téléphone, NIF)… » trouve aussi la personne à contacter et la wilaya. Pour le NIF et le RC, tapez le numéro complet.
- « Afficher les inactifs » montre aussi les fournisseurs désactivés.
- « Nouveau fournisseur » ouvre une fiche vide (droit « Gérer les fournisseurs et les commandes »).

### La fiche fournisseur

En haut : le nom, le délai de paiement, le « Solde dû » (et « dont {x} en retard »), puis les boutons « Nouveau paiement » et « Nouvel avoir » (droit « Payer les fournisseurs ») et « Nouvelle commande » (droit « Gérer les fournisseurs et les commandes », fournisseur actif seulement).

Sept onglets : « Informations », « Articles », « Achats », « Paiements », « Avoirs », « Factures scannées », « Relevé ».

#### Onglet « Informations »

| Champ | À quoi il sert | Règle |
|---|---|---|
| « Nom » | Nom du fournisseur | Obligatoire. Deux fournisseurs ne peuvent pas avoir le même nom, même avec des majuscules différentes (« Un fournisseur porte déjà ce nom »). |
| « Personne à contacter » | Le commercial ou le livreur | — |
| « Téléphone », « Autre téléphone » | — | — |
| « Adresse », « Wilaya » | La wilaya se choisit dans la liste des 58 wilayas (ou se tape) | — |
| « NIF » | Numéro d'identification fiscale | 15 ou 20 chiffres (« NIF incorrect : 15 ou 20 chiffres »). Les espaces sont retirés. |
| « RC (registre du commerce) » | — | Texte libre |
| « NIS » | Numéro d'identification statistique | 15 chiffres (« NIS incorrect : 15 chiffres ») |
| « Article d'imposition (AI) » | — | 11 chiffres (« Article d'imposition incorrect : 11 chiffres ») |
| « Délai de paiement (jours, 0 = comptant) » | Le délai accordé par le fournisseur | De 0 à 365 (« Délai de paiement invalide (0 à 365 jours) ») |
| « Dette de départ (DA) » | « Ce que vous deviez déjà à ce fournisseur avant d'utiliser le logiciel. » | Changer ce montant demande le droit « Payer les fournisseurs », même à la création |
| « Notes » | Remarques libres | — |
| « Actif » | Décoché : le fournisseur n'apparaît plus dans les choix des commandes et des réceptions | Son historique et sa dette restent |

Le NIF, le RC, le NIS et l'AI sont imprimés sur le relevé du fournisseur. Quand vous renommez un fournisseur, ses anciennes réceptions prennent le nouveau nom.

#### Onglet « Articles » (le catalogue du fournisseur)

Ce sont les articles que ce fournisseur vous livre. **Ils s'ajoutent tout seuls** à chaque réception validée. Vous pouvez aussi en ajouter avec « Ajouter un article à ce fournisseur… ».

| Colonne | Signification |
|---|---|
| « Préféré » (étoile) | « Fournisseur habituel de cet article ». Un seul préféré par article : en choisir un enlève l'étoile des autres. Le premier fournisseur d'un article devient préféré tout seul. |
| « Réf. fournisseur » | La référence de l'article chez lui (imprimée sur le bon de commande) |
| « Colis » | Nombre d'unités dans un carton. Le logiciel l'apprend tout seul quand vous scannez le code-barres d'un carton à la réception. |
| « Dernier prix » | Le coût réel de la dernière livraison (mis à jour à chaque réception validée) |
| « Dernier achat » | Date de la dernière livraison |
| « Prix de vente » et « Coût moyen » | Rappel des prix de l'article |
| « Stock » | Quantité en stock |

Modifiez une ligne puis cliquez « Enregistrer » ; « × » retire l'article de ce fournisseur (si c'était le préféré, un autre fournisseur de l'article devient préféré).

#### Onglets « Achats », « Paiements », « Avoirs », « Factures scannées », « Relevé »

- « Achats » : les réceptions (date, magasin, n° de facture, n° de bon de livraison, total TTC, montant déjà retourné, état) puis les commandes. Le badge « Hors compte » marque une « Réception d'avant le suivi des dettes : elle ne compte pas dans le solde. »
- « Paiements » : voir la partie 5.
- « Avoirs » : voir la partie 6.
- « Factures scannées » : toutes les photos et PDF des factures de ce fournisseur (partie 8).
- « Relevé » : toutes les opérations, de la plus ancienne à la plus récente, avec le solde après chaque ligne. Choisissez « Du » et « Au » pour une période : la ligne « Solde au début » reprend tout ce qui précède. Colonnes « Achats (dû) » et « Payé, retourné ou avoir ». « Imprimer le relevé » donne une page A4 « Relevé de compte fournisseur » avec vos coordonnées et celles du fournisseur.

**Comment le solde est calculé** : dette de départ + réceptions validées − retours − avoirs − paiements. Les paiements et avoirs annulés ne comptent pas.

## 2. Les commandes fournisseur

**Où** : Fournisseurs › « Commandes », ou le bouton « Nouvelle commande » d'une fiche fournisseur.

La liste se filtre par « En cours » / « Toutes » et par fournisseur (« Tous les fournisseurs »). Colonnes : « Créée le », « Fournisseur », « Livraison prévue le », lignes, « Total TTC », état, utilisateur.

### Les états d'une commande

| État | Ce qui se passe |
|---|---|
| « Brouillon » | Modifiable librement |
| « Envoyée » | Lignes figées. On attend la livraison. |
| « Reçue en partie » | Une partie des quantités a été reçue (réception validée) |
| « Reçue » | Tout a été reçu |
| « Annulée » | Ce qui n'était pas encore reçu n'est plus attendu ; ce qui a été reçu reste |

Les états « Reçue en partie » et « Reçue » se mettent **tout seuls** quand une réception liée à la commande est validée.

### Préparer une commande

1. « Nouvelle commande », puis choisissez le fournisseur (« Choisir un fournisseur… », actifs seulement), la date « Livraison prévue le » et une note si besoin.
2. Ajoutez les articles : scannez, cherchez, ou utilisez :
   - « Charger les produits du fournisseur » : tous les articles de son catalogue, quantité vide, à remplir ;
   - « Suggérer une commande » : les articles de ce fournisseur qui sont **à leur stock minimum ou en dessous** dans votre magasin, avec la quantité qui ramène au stock maximum, **arrondie au colis complet**. Un article qui a un fournisseur préféré n'est proposé qu'à ce fournisseur. Le minimum et le maximum se règlent dans le stock (voir [Stock](04-stock.md)).
3. Pour chaque ligne : « Commandé », « Prix HT » (proposé d'après le dernier prix), « TVA » (0, 9 ou 19 %). Les totaux HT, TVA et TTC se calculent en bas.
4. « Enregistrer ». Les lignes sans quantité ne sont pas enregistrées (« Lignes sans quantité : elles ne seront pas enregistrées. »).

### Envoyer et imprimer

- « Imprimer le bon de commande » : page A4 « Bon de commande n° … » avec date, délai de paiement, « Commandé par », référence fournisseur, code-barres, colis, quantité, prix HT, TVA, totaux et une case « Signature et cachet ». Un brouillon est enregistré avant d'être imprimé.
- « Marquer comme envoyée » : le logiciel n'envoie rien lui-même (pas d'e-mail). Vous remettez le bon imprimé au fournisseur ou vous le lui dictez, puis vous marquez la commande envoyée. Elle ne peut plus être modifiée.

Droit : « Gérer les fournisseurs et les commandes » pour créer, envoyer, annuler (« Annuler la commande »).

### Recevoir une commande

« Réceptionner la livraison » (droit « Réceptionner une marchandise ») ouvre une réception déjà remplie avec **ce qui reste à recevoir**. Si une réception de cette commande est déjà en brouillon, c'est elle qui s'ouvre. Une commande encore en brouillon passe « Envoyée » à ce moment. Si tout est déjà reçu : « Tout a déjà été reçu ». Une commande reçue ou annulée : « Cette commande est déjà reçue ou annulée ».

## 3. Les réceptions et les factures fournisseur

**Où** : Stock › « Réceptions » › « Nouvelle réception », ou « Réceptionner la livraison » depuis une commande. Droit : « Réceptionner une marchandise » (tous les rôles par défaut, y compris le caissier).

La liste montre la date, le fournisseur, le n° de facture, le n° de bon de livraison, le nombre de lignes, le « Total TTC », l'état (« Brouillon », « Validé », « Annulé »), l'utilisateur, et les badges « Commande n° … » et « {n} fichier(s) » (factures scannées).

### L'en-tête

« Fournisseur » (« Choisir un fournisseur… »), « N° facture fournisseur », « Date de la facture », « N° bon de livraison ». Sans fournisseur, la réception est possible mais elle « ne comptera dans aucune dette ».

### Les lignes : tapez la facture comme elle est imprimée

Ajoutez les articles en scannant (un code-barres de carton ajoute le carton entier), en cherchant, ou avec « Charger les produits du fournisseur ».

| Colonne | Signification |
|---|---|
| « Qté » | Quantité payée. Vous pouvez la taper en unités (« u ») ou en colis (« colis ×{n} ») : « = {n} u » rappelle le nombre d'unités. |
| « UG » | « Unités gratuites : reçues sans payer ». Elles entrent en stock avec les autres. |
| « Prix HT » | Prix unitaire hors taxe imprimé. Il est proposé d'après le dernier prix de ce fournisseur ; « avant {x} » rappelle l'ancien prix. |
| « Remise % » | Remise de la ligne (0 à 100) |
| « TVA » | 0, 9 ou 19 % (proposée d'après l'article) |
| « Total HT » | Calculé |
| « Coût réel » | « Coût HT d'une unité en stock : remises, UG et frais compris ». Une flèche montre s'il monte ou baisse par rapport au dernier achat. |
| « Lot », « DLC » | Pour les articles suivis par lot : le lot est obligatoire (« Lot obligatoire pour cet article »). |
| « Prix de vente » | Nouveau prix de vente à appliquer à la validation (« Vide = garder le prix actuel »), avec la « Marge ». Il faut le droit « Modifier les prix et listes de prix » ; sinon la colonne est en lecture seule. |

**Articles suivis par numéro de série** (téléphones…) : sur chaque ligne, « N° de série {n} / {qty} » ; scannez un « N° de série / IMEI » par unité. La réception ne se valide pas tant qu'il manque des numéros.

### Le bas de facture

| Champ | Effet |
|---|---|
| « Remise globale » (en % ou en DA) | Réduit le total HT. Elle est répartie sur les lignes pour le calcul de la TVA et du coût réel. On ne peut pas mettre les deux à la fois. |
| « Droit de timbre » | « À saisir si la facture est payée en espèces ». Il s'ajoute au total TTC et à la dette, **mais pas au coût des articles**. Le logiciel ne le calcule pas : tapez le montant de la facture. |
| « Autres frais », « Nature des frais » | Transport, manutention… |
| « Ces frais sont sur la facture » | Coché : « Ils s'ajoutent au total de la facture et au coût des articles. » (avec leur « TVA des frais »). Décoché : « Payés à part : ils comptent seulement dans le coût des articles. » |
| « Montant TTC de la facture papier » | Tapez le total imprimé. Le logiciel le compare à son calcul : « Identique » ou « Écart +/− … ». |

Le pavé des totaux montre : « Total des lignes HT », remise, frais, « Total HT », « TVA {rate} % sur {base} » pour chaque taux, « Droit de timbre », « Total TTC », puis « Facture papier : … » et l'écart.

### Valider la réception

« Valider » ouvre « Valider la réception » : « Le stock sera mis à jour et la réception ne pourra plus être modifiée. » La fenêtre rappelle ce qui va se passer : « {x} s'ajoutent à ce que vous devez à {s}. », le nombre de prix de vente changés, les unités gratuites qui entrent en stock, les lignes sans quantité qui seront retirées.

À la validation :
- le stock augmente (unités payées + unités gratuites) ;
- le **coût moyen** de chaque article est recalculé (voir ci-dessous) ;
- le catalogue du fournisseur apprend le dernier prix et la date ;
- les nouveaux prix de vente s'appliquent (refus si le prix dépasse le prix maximum légal de l'article : « Prix de vente au-dessus du prix maximum légal ») ;
- la commande liée passe « Reçue en partie » ou « Reçue » ;
- le total TTC s'ajoute à la dette du fournisseur.

« Annuler le document » annule une réception encore en brouillon.

### Une facture différente du papier

Si le total calculé et le « Montant TTC de la facture papier » diffèrent de **plus de 1 DA**, la validation est bloquée tant que vous ne cochez pas « J'ai vérifié : valider avec cet écart ». Il faut ensuite le droit « Valider une facture différente du papier » :
- Admin et Gérant : la validation passe ;
- Magasinier : « Un responsable devra taper son code. » La fenêtre « Approbation du gérant » demande le « Code PIN du gérant » ;
- Caissier : refusé par défaut.

L'écart est noté dans le journal (« Facture validée avec un écart ») avec le nom de celui qui a approuvé, et il est imprimé sur le bon de réception (« Écart avec la facture papier »).

### Payer à la livraison

Dans la fenêtre de validation, « Payé à la livraison » (droit « Payer les fournisseurs », réception avec un fournisseur) enregistre en même temps un paiement : montant (le total TTC est proposé), « Mode de paiement », et pour les espèces « L'argent sort de » (voir partie 5). Si le paiement est refusé (caisse fermée, pas assez d'espèces…), rien n'est validé.

### Le bon de réception

« Imprimer le bon de réception » : page A4 « Bon de réception » avec les lignes, UG, remises, coût réel, le bas de facture, la facture papier et les cases « Réceptionné par » et « Livreur (nom et signature) ».

### Règle du coût moyen

À chaque réception validée, le coût de l'article devient la moyenne pondérée :

> (stock avant × ancien coût + quantité reçue × coût réel) ÷ (stock avant + quantité reçue)

Un stock négatif compte comme zéro. La quantité reçue inclut les unités gratuites. Le coût réel inclut la remise de ligne, la remise globale et les autres frais (répartis selon la valeur de chaque ligne), mais pas la TVA ni le droit de timbre.

## 4. Les retours au fournisseur

**Où** : Stock › « Réceptions », ouvrez une réception **validée**. Droit : « Réceptionner une marchandise ».

La colonne « Déjà retourné » montre ce qui est déjà reparti. Tapez la « Qté à retourner » sur les lignes concernées puis « Enregistrer le retour ». Pour un article suivi par numéro de série, choisissez les numéros qui repartent.

- On ne peut pas retourner plus que ce qui a été reçu sur cette réception, unités gratuites comprises (« Impossible de retourner plus que la quantité reçue »).
- Le stock baisse, et la dette baisse de la valeur TTC de ces unités sur la facture (remises comprises). Le retour apparaît dans le relevé (« Retour sur réception n° … ») et dans le registre des achats, en négatif.

## 5. Les dettes et les paiements

**Où** : Fournisseurs › « Dettes et paiements ».

- « Ce que vous devez, par fournisseur » : solde, part « En retard », délai, téléphone, et les boutons « Relevé » et « Payer ».
- « Dettes par ancienneté des factures » : pour chaque fournisseur, ce qui est dû par tranche « 0 à 30 jours », « 31 à 60 jours », « 61 à 90 jours », « Plus de 90 jours », et l'âge de la « Plus ancienne » facture. « Les paiements, avoirs et retours soldent d'abord les factures les plus anciennes. » La dette de départ compte comme la plus ancienne.
- « Derniers paiements » : les derniers paiements, tous fournisseurs.

**Quand une dette est « En retard »** : les réceptions plus récentes que le délai de paiement du fournisseur ne sont pas encore dues ; le reste est en retard. Pour un fournisseur « Comptant », toute la dette est en retard.

### Enregistrer un paiement

« Payer » (ou « Nouveau paiement » sur la fiche). Droit : « Payer les fournisseurs ».

| Champ | Règle |
|---|---|
| « Montant (DA) » | Plus de 0. Le solde est proposé. Vous pouvez payer plus que la dette : le surplus devient une « Avance ». |
| « Date du paiement » | Aujourd'hui par défaut |
| « Mode de paiement » | « Espèces », « Chèque » ou « Virement » |
| « N° du chèque ou du virement » | Obligatoire pour un chèque ou un virement (« Le numéro du chèque ou du virement est obligatoire ») |
| « L'argent sort de » (espèces) | « Coffre ou banque », ou une caisse ouverte du magasin : « {caisse} · {caissier} · {x} en caisse ». S'il n'y a aucune caisse ouverte : « Aucune caisse ouverte dans ce magasin : l'argent sort du coffre. » |
| « Note » | Libre |

La fenêtre affiche « Solde après paiement : … ».

**Payer avec l'argent d'une caisse** : « Une sortie de caisse est enregistrée maintenant sur cette caisse : elle apparaîtra dans son rapport Z. » Il faut en plus le droit « Entrée ou sortie d'espèces ». La date est forcément aujourd'hui (« Un paiement pris dans la caisse est daté d'aujourd'hui »), le montant ne peut pas dépasser les espèces du tiroir (« Pas assez d'espèces dans cette caisse »), et la caisse doit être encore ouverte (« Cette caisse n'est plus ouverte : choisissez une autre source »). Dans la liste, le paiement porte « Pris dans {caisse} ».

> Le logiciel ne distingue pas le coffre de la banque pour les paiements fournisseur : « Coffre ou banque » veut dire « pas une caisse ». Pour un chèque ou un virement, aucune source n'est demandée.

### Annuler un paiement

« Annuler » sur la ligne : « Annuler ce paiement ? Il reste dans la liste, barré, et la dette remonte. » Un paiement n'est jamais effacé.
- Pris dans une caisse encore ouverte : « l'argent est remis dans la caisse (entrée de caisse enregistrée) ».
- Pris dans une caisse déjà clôturée : « remettez l'argent par une entrée de caisse » (voir [Caisse](03-caisse.md)).

## 6. Les avoirs fournisseur

Un avoir est une réduction **sans retour de marchandise** : remise de fin d'année, erreur de prix, ristourne…

**Où** : fiche fournisseur › « Nouvel avoir ». Droit : « Payer les fournisseurs ».

| Champ | Règle |
|---|---|
| « Date » | — |
| « N° de l'avoir » | Le numéro imprimé par le fournisseur |
| « Motif » | « Remise de fin d'année », « Erreur de prix », « Ristourne », « Marchandise abîmée (sans retour) », « Autre motif ». Pour « Autre motif », la note est obligatoire (« Précisez le motif »). |
| « Montant HT (DA) » | Plus de 0 |
| « TVA » | 0, 9 ou 19 % |

La fenêtre calcule la TVA, le « Total TTC » et le « Solde après l'avoir ». « Enregistrer l'avoir » : la dette baisse du TTC. L'avoir apparaît dans l'onglet « Avoirs », le relevé et le registre des achats (en négatif). Annuler un avoir : « Il reste dans la liste, barré, et la dette remonte. »

## 7. Les charges du magasin

**Où** : Fournisseurs › « Charges ». L'onglet n'apparaît qu'aux rôles qui ont les droits des charges (Admin et Gérant par défaut).

Choisissez le mois. En haut : « Charges du mois », « Charges à payer » (« Saisies mais pas encore payées : comptées comme dettes dans la zakat. ») et le total par catégorie. Puis la liste du mois, le tableau « Par catégorie » et « Total par mois (12 derniers mois) ».

### Nouvelle charge

| Champ | Règle |
|---|---|
| « Catégorie » | « Loyer », « Électricité et gaz », « Eau », « Salaires », « Transport », « Téléphone et internet », « Entretien et réparations », « Impôts et taxes », « Autres charges » |
| « Montant (DA) » | Plus de 0 |
| « Libellé » | Ex. « facture Sonelgaz, salaire de Karim… » |
| « Date » | Le jour auquel la charge appartient |
| « Payée par » | « Espèces » (puis « Coffre ou banque » ou une caisse ouverte), « Banque » (avec le n° de chèque ou de virement, facultatif), ou « À payer » |

- Une charge payée avec l'argent d'une caisse fait une sortie de caisse aujourd'hui, demande le droit « Entrée ou sortie d'espèces », et ne peut pas dépasser le tiroir.
- Une charge « À payer » garde le badge « À payer » et un bouton « Payer » (« Payer la charge » : « Espèces » ou « Banque »). La ligne montre ensuite « payée le … ».
- « Annuler » : la charge reste barrée (« Annulée »). Si son argent venait d'une caisse encore ouverte, il y revient.
- Dans la colonne « Payée par », « Espèces › Coffre ou banque » s'affiche « Coffre ».

Il n'y a **pas de charge répétée automatiquement** : le loyer ou les salaires se saisissent chaque mois. Les charges sont déduites du résultat dans les [Rapports](08-rapports.md).

## 8. Les factures scannées

Dans chaque réception, le bloc « Facture papier (photos, scans) » garde les photos ou PDF de la facture.

- « Ajouter une photo ou un PDF » : « JPG, PNG ou PDF, 3 Mo au plus. Les photos sont réduites avant l'envoi. » Depuis un téléphone, le choix du fichier propose en général aussi l'appareil photo. Droit : « Réceptionner une marchandise ».
- Cliquer sur un fichier l'ouvre (« Ouvrir ») ; « Télécharger » l'enregistre.
- Un fichier ne peut être retiré que tant que la réception est en brouillon ; après validation, il reste comme preuve.
- Tous les fichiers d'un fournisseur sont dans l'onglet « Factures scannées » de sa fiche, avec un bouton « Voir » vers la réception.

## 9. Le registre des achats

**Où** : Fournisseurs › « Registre des achats ». Droit : « Voir les fournisseurs et les dettes ».

C'est la liste, pour votre comptable, de toutes les **factures d'achat** (réceptions validées), des **retours** et des **avoirs** d'une période, avec la TVA déductible. Choisissez « Par mois » ou « Période libre » (« Du », « Au »).

- Chaque document est daté par la date de la facture (ou, à défaut, par la date de validation).
- Colonnes : date, fournisseur (avec son NIF), document, « Total HT », « TVA 9 % », « TVA 19 % », « Droit de timbre », « Total TTC ». Retours et avoirs sont en négatif.
- En haut : « Total HT » et « {n} document(s) », « TVA déductible », « Droit de timbre », « Total TTC ».
- Les réceptions faites avant la saisie de la TVA sont marquées « sans TVA saisie » et signalées : « {x} d'achats datent d'avant la saisie de la TVA : leur TVA n'est pas comptée. »
- « Exporter (CSV) » donne un fichier pour Excel (bases HT à 0, 9 et 19 %, TVA, timbre, TTC, NIF, RC) ; « Imprimer » donne le registre en A4.

## Questions fréquentes

**La magasinière ne peut pas valider une réception : « Approbation du gérant » s'ouvre.**
Le total de la facture papier diffère du calcul de plus de 1 DA. Vérifiez les lignes (quantités, UG, remises, TVA, timbre). Si l'écart est réel, cochez « J'ai vérifié : valider avec cet écart » et faites taper le code PIN du gérant.

**Le coût de mon article a changé alors que le prix fournisseur est le même.**
Le coût est une moyenne pondérée avec le stock déjà présent, et il tient compte des unités gratuites, des remises et des autres frais de la réception.

**J'ai payé un fournisseur avec la caisse, mais je me suis trompé de montant.**
Annulez le paiement : si la caisse est encore ouverte, l'argent y revient tout seul. Sinon, faites une entrée de caisse à la main. Puis refaites le bon paiement.

**Pourquoi le fournisseur affiche « Avance » ?**
Vous avez payé plus que ce que vous deviez (ou enregistré un avoir plus grand que la dette). La prochaine réception viendra en déduction.

**La magasinière crée un fournisseur avec une dette de départ et reçoit « Vous n'avez pas le droit de faire cette action. »**
La dette de départ est une affaire de paiement : il faut le droit « Payer les fournisseurs ». Enregistrez le fournisseur sans dette de départ ; le gérant la complétera.

**Une ancienne réception porte « Hors compte ».**
Elle date d'avant le suivi des dettes : elle reste dans l'historique et le stock, mais ne compte pas dans le solde du fournisseur.
