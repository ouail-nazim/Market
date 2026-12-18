# 08. Rapports

**À quoi ça sert.** Le menu « Rapports » rassemble les chiffres du magasin : ventes du jour et de la période, rapports Z des caisses, état des recettes pour le comptable, récapitulatif de TVA pour la déclaration G50, ventes et marges par article, et calcul de la zakat. Tous les chiffres sont calculés à partir des tickets enregistrés en caisse : rien n'est saisi à la main, sauf dans le calcul de la zakat.

Le menu « Rapports » a sept onglets : « Tableau de bord », « Ventes », « Rapports Z », « État des recettes », « TVA (G50) », « Produits » et « Zakat ». Le dernier onglet choisi est gardé sur le poste : vous y revenez directement la fois suivante.

---

## Qui peut voir les rapports

| Droit (libellé dans Administration › Rôles) | Ce qu'il permet | Admin | Gérant | Caissier | Magasinier |
|---|---|---|---|---|---|
| « Voir les rapports de ventes » | Le menu « Rapports » et tous ses onglets, sauf « Zakat » | Oui | Oui | Non | Non |
| « Calculer la zakat » | L'onglet « Zakat » | Oui | Non | Non | Non |
| « Voir ses propres rapports Z (menu Rapports) » | Sans « Voir les rapports de ventes » : le menu « Rapports » réduit à l'onglet « Rapports Z », avec seulement les Z de ses propres clôtures (ouvrir, réimprimer ; pas de rapport journalier) | Oui | Oui | Oui | Non |
| « Voir les rapports de stock » | La valorisation du stock, dans Stock (voir [Stock](04-stock.md)) | Oui | Oui | Non | Oui |

Ces valeurs sont celles par défaut ; l'administrateur peut les changer (voir [Rôles et droits](01-roles-et-droits.md)). Le serveur vérifie ces droits à chaque demande : un caissier qui n'a pas le droit ne voit pas le menu, et le serveur refuse aussi s'il essaie autrement.

Les charges (loyer, électricité, salaires…) se saisissent dans « Fournisseurs › Charges » (voir [Achats et fournisseurs](06-achats-fournisseurs.md)) ; elles apparaissent ensuite dans l'état des recettes et dans la zakat.Droits : « Voir les charges » et « Saisir, payer ou annuler une charge » (Admin et Gérant par défaut).

---

## Les filtres communs

La plupart des onglets ont la même barre en haut :

| Élément | Ce qu'il fait |
|---|---|
| Liste de période | « Aujourd'hui », « Hier », « 7 derniers jours », « Ce mois-ci », « Mois dernier », « Cette année », « Année dernière », « Période libre ». |
| « Du » / « Au » | Apparaissent avec « Période libre » : vous choisissez le premier et le dernier jour (inclus). |
| Magasin | « Tous les magasins » ou un magasin. N'apparaît que s'il y a plus d'un magasin. |
| Caisse | « Toutes les caisses » ou une caisse. N'apparaît que s'il y a plus d'une caisse. |
| Caissier | « Tous les caissiers » ou un caissier. La liste contient les utilisateurs qui ont déjà ouvert une caisse. N'apparaît que s'il y en a plus d'un. |

Règles vérifiées par le serveur : la date de fin ne peut pas être avant la date de début (message « Période invalide : la date de fin est avant la date de début »), et une période ne peut pas dépasser une dizaine d'années.

Les dates s'affichent jour/mois/année, avec des chiffres latins, en français comme en arabe.

---

## Comment les chiffres sont calculés

Ces mots reviennent dans tous les rapports. Tous les montants sont en dinars, au centime près.

| Terme | Calcul |
|---|---|
| Tickets | Nombre de ventes. Les retours sont comptés à part (« Retours », « Remb. »). |
| « Ventes brutes TTC » | Prix de vente normal des articles vendus, avant promotions et remises. |
| « Promotions » | Ce que les prix promotionnels ont fait baisser. La ligne n'apparaît que s'il y en a eu. |
| « Remises » | Remises sur les lignes et remises sur le ticket entier. |
| « Retours » | Montant remboursé aux clients (retours de marchandise). |
| « Ventes nettes TTC » | Ventes après remises, moins les retours. Le droit de timbre n'est pas dedans. |
| TVA par taux | Pour chaque taux (19 %, 9 %, 0 %…), le logiciel additionne les montants TTC des lignes, puis calcule la TVA contenue : TTC × taux ÷ (100 + taux), arrondi au centime. Exemple : 119 DA à 19 % contiennent 19 DA de TVA et 100 DA hors taxes. |
| « dont hors taxes (HT) » | Ventes nettes TTC moins la TVA. |
| Remise sur le ticket | Elle est répartie sur les lignes du ticket au prorata de leur montant (la dernière ligne prend le reste), comme le fait la caisse : la TVA par taux des rapports est donc la même que celle des rapports Z, au centime près. |
| « Droit de timbre » | Le timbre payé sur les ventes en espèces (voir [Caisse](03-caisse.md)). |
| « Total encaissé » | Ventes nettes TTC + droit de timbre : ce que les clients ont réellement payé. |
| « Coût d'achat des marchandises vendues » | Quantité vendue × prix d'achat moyen de l'article au moment de la vente (gardé sur le ticket). Les articles rendus le diminuent. |
| « Marge brute » | Ventes nettes HT − coût d'achat. |
| « Taux de marge » | Marge brute ÷ coût d'achat des articles vendus (hors TVA), en %, comme la marge de la fiche article. |

---

## Tableau de bord

**Accès** : « Rapports › Tableau de bord ». Période par défaut : « Aujourd'hui ». Filtres : période, magasin et caisse (pas de filtre caissier). Le bouton « Actualiser » recharge les chiffres.

### Les cartes du haut

| Carte | Ce qu'elle montre | Comparaison |
|---|---|---|
| « Ventes nettes TTC » | Ventes nettes TTC de la période, et le nombre de tickets. | Pourcentage par rapport à la période précédente ; pour une seule journée, aussi par rapport au même jour de la semaine dernière. |
| « Tickets » | Nombre de ventes. | Idem. |
| « Panier moyen » | Ventes après remises (avant retours) ÷ nombre de tickets. | Période précédente. |
| « Marge brute » | Marge brute, avec le « Taux de marge » en dessous. | Période précédente. |
| « Retours » | Montant remboursé et nombre de retours. Carte en orange s'il y en a. | Période précédente ; ici une baisse est affichée en vert. |
| « Espèces attendues » | Espèces qui doivent être dans les tiroirs des caisses ouvertes maintenant : fond de caisse + ventes en espèces (moins les remboursements en espèces) + entrées − sorties d'espèces + versements clients. En dessous : « {n} caisse(s) ouverte(s) » ou « Aucune caisse ouverte ». | — |
| « Ruptures de stock » | Nombre d'articles actifs dont le stock d'un magasin est à zéro ou en dessous (« en rupture »), et nombre d'articles dont le stock est au-dessus de zéro mais sous le stock minimum (« sous le stock minimum »). Rouge s'il y a une rupture, orange s'il y a seulement des articles sous le minimum, vert sinon. | — |
| « Crédits clients » | Total de ce que les clients doivent au magasin, et nombre de clients qui doivent de l'argent. | — |

La « période précédente » a la même longueur et finit juste avant le premier jour choisi. Pour une journée, le libellé est « vs hier » (si c'est aujourd'hui) ou « vs veille ». La comparaison n'apparaît pas quand la période précédente est à zéro.

« Espèces attendues », « Ruptures de stock » et « Crédits clients » montrent toujours la situation de maintenant, quelle que soit la période choisie. Les crédits clients sont ceux de tous les magasins.

### Les graphiques

| Bloc | Contenu |
|---|---|
| « Ventes des 30 derniers jours » (ou « Ventes par jour » si la période fait 30 jours ou plus) | Une colonne par jour : ventes nettes TTC. En passant la souris : le jour, le nombre de tickets et la marge. Pour une période courte, le graphique montre quand même les 30 jours qui finissent au dernier jour choisi. |
| « Ventes par heure de la journée » / « Ventes par heure » | Ventes nettes TTC par heure. Par défaut de 7 h à 21 h, élargi s'il y a eu des ventes plus tôt ou plus tard. |
| « Par mode de paiement » | Montants encaissés sur les ventes par mode (espèces, carte CIB, Edahabia, BaridiMob, crédit, bon d'achat, points). |
| « Par catégorie » | Les 10 premières catégories, regroupées par catégorie principale (le rayon), avec la marge et le taux de marge. |
| « Top 10 des articles » | Les 10 articles qui ont fait le plus de ventes nettes, avec la quantité, la marge et le taux de marge. |
| « Caisses ouvertes » | Tableau des caisses ouvertes : « Caisse », « Caissier », « Ouverte le », « Tickets », « Espèces attendues ». N'apparaît que s'il y a une caisse ouverte. |

---

## Ventes (journal des ventes)

**Accès** : « Rapports › Ventes ». Période par défaut : « Ce mois-ci ». Filtres : période, magasin, caisse, caissier.

### Regroupement

Les boutons du haut choisissent une ligne par : « Par jour », « Par mois », « Par heure », « Par caisse », « Par caissier ». Les jours et les mois les plus récents sont en haut ; les heures dans l'ordre de la journée ; les caisses et les caissiers du plus gros montant au plus petit.

### Colonnes

| Colonne | Contenu |
|---|---|
| « Période » (ou « Caisse », « Caissier ») | Le jour (avec le jour de la semaine), le mois, la tranche horaire, la caisse ou le caissier. |
| « Tickets » | Nombre de ventes. |
| « Remb. » | Nombre de retours. |
| « Espèces » | Payé en espèces sur les ventes. |
| « Électronique » | Carte CIB + Edahabia + BaridiMob. Le détail s'affiche en passant la souris. |
| « Crédit », « Bon d'achat », « Points » | Seulement si ces modes ont servi dans la période. |
| « Retours » | Montant remboursé (en négatif, en rouge). |
| « Droit de timbre » | Timbre encaissé. |
| « Total » | Total encaissé. |

Les colonnes de paiement montrent les ventes seules ; les retours ont leur propre colonne. Ainsi la ligne s'additionne : paiements − retours = total. La dernière ligne, « Total », est le total de la période.

### Aller dans le détail

- Une ligne « Par jour » ouvre les tickets de ce jour (« Cliquez sur un jour pour voir ses tickets. »).
- Une ligne « Par mois » ouvre les jours de ce mois.
- Une ligne « Par caisse » ou « Par caissier » applique ce filtre et revient au regroupement par jour (« Cliquez sur une ligne pour voir ses jours. »).
- Les lignes « Par heure » ne s'ouvrent pas.

### Les tickets d'un jour

L'écran « Tickets du … » liste les tickets du jour (3 000 au plus), du plus récent au plus ancien : « Ticket » (numéro, badge « Retour » pour un remboursement), « Heure », « Caisse », « Caissier », « Client » (« Client de passage » sans client), « Lignes », « Paiement », « Total ». Les boutons « Tous », « Ventes », « Retours » filtrent la liste. Un clic sur un ticket l'affiche tel qu'il a été imprimé, avec le bouton « Ticket 80 mm » pour le réimprimer. « Retour » revient au journal.

### Export

« Exporter (Excel) » enregistre le tableau affiché avec sa ligne de total (voir plus bas « Exports Excel »).

---

## Rapports Z et rapport journalier

**Accès** : « Rapports › Rapports Z ». Deux boutons : « Rapports Z » et « Rapport journalier ». Un caissier qui n'a que « Voir ses propres rapports Z » voit seulement cet onglet, sans le bouton « Rapport journalier », et seulement ses propres clôtures (les filtres de magasin, caisse et caissier ne s'affichent pas).

### Liste des rapports Z

Un rapport Z est créé à chaque clôture de caisse (voir [Caisse](03-caisse.md)). Il garde les chiffres de la session tels qu'ils étaient à la clôture.

Filtres : période (date de clôture), magasin, caisse, caissier. Les 1 000 derniers rapports au plus.

| Colonne | Contenu |
|---|---|
| « N° » | Numéro du Z (Z1, Z2…). |
| « Clôturé le » | Date et heure de la clôture. |
| « Magasin », « Caisse », « Caissier » | Où et par qui la session a été tenue. |
| « Tickets » | Nombre de ventes de la session. |
| « Total » | Total net de la session. |
| « Espèces comptées » | Espèces comptées à la clôture. |
| « Écart » | Compté − attendu. Badge vert à zéro, orange si positif (trop d'espèces), rouge si négatif (il manque des espèces). |

### Revoir et réimprimer un Z

Un clic sur une ligne ouvre « Rapport Z n° … » avec le ticket tel qu'il est sorti à la clôture, et deux boutons :

- « Imprimer A4 / PDF » : une page A4 avec l'en-tête de la société (nom, forme, capital, adresse, téléphone, NIF, RC, NIS, AI), la session (ouverture, clôture, tickets, ventes, remboursements, total net, promotions, remises, droit de timbre, tickets annulés, lignes supprimées, ouvertures du tiroir sans vente), les paiements par mode, le tiroir-caisse (fond de caisse, espèces, remboursements en espèces, entrées, sorties, versements clients, attendu, compté, écart, et « Écart approuvé par … » si un responsable l'a validé), la TVA par taux, et deux cases de signature (« Caissier », « Le gérant (nom, date et signature) »). Pour un PDF, choisissez l'imprimante « Enregistrer en PDF ».
- « Ticket 80 mm » : réimprime le ticket Z sur l'imprimante de caisse.

### Rapport journalier

Toutes les caisses d'une journée sur une seule page. Choisissez le jour (pas après aujourd'hui) et, s'il y en a plusieurs, le magasin. Les ventes sont comptées par date de vente, que la caisse soit clôturée ou non.

| Partie | Contenu |
|---|---|
| « Ventes par caisse » | Une colonne par caisse, plus une colonne « Total » s'il y a plusieurs caisses. Lignes : « Tickets », « Ventes brutes TTC », « Promotions », « Remises », « Retours », « Ventes nettes TTC », « Droit de timbre », « Total encaissé », puis « Par mode de paiement » et « Tiroir-caisse » (« Entrée », « Sortie », « Versements clients »). |
| « TVA par taux (prix TTC) » | Taux, HT, TVA, TTC, total. |
| « Marge » | Ventes nettes HT, coût d'achat, marge brute. |
| « Clôtures (rapports Z) du jour » | Les Z clôturés ce jour-là : n°, caisse, caissier, ouverture, clôture, attendu, espèces comptées, écart. Sinon « Aucune caisse clôturée ce jour-là. » Pour aujourd'hui, une note donne les caisses encore ouvertes. |

« Imprimer / PDF » imprime la page en A4 avec une case de signature du gérant.

---

## État des recettes

**Accès** : « Rapports › État des recettes ». Période par défaut : « Ce mois-ci ». Filtres : période, magasin, caisse, caissier, et « Par jour » / « Par mois » pour le détail. C'est un document A4 prêt à donner au comptable (« Imprimer / PDF »).

### Bloc « Chiffre d'affaires »

| Ligne | Calcul |
|---|---|
| « Tickets » | Nombre de ventes. |
| « Ventes brutes TTC » | Prix normal des articles vendus. |
| « Promotions » | Baisse due aux prix promotionnels (seulement s'il y en a). |
| « Remises » | Remises de ligne et de ticket. |
| « Retours (n) » | Montant remboursé, et le nombre de retours. |
| « Ventes nettes TTC » | Brutes − promotions − remises − retours. |
| « dont hors taxes (HT) » | Ventes nettes − TVA. |
| « dont TVA collectée » | Somme de la TVA de chaque taux. |
| « Droit de timbre » | Timbre encaissé. |
| « Total encaissé » | Ventes nettes TTC + droit de timbre. |

### Bloc « Marge »

| Ligne | Calcul |
|---|---|
| « Ventes nettes HT » | Comme ci-dessus. |
| « Coût d'achat des marchandises vendues » | Quantité × prix d'achat moyen au moment de la vente, retours déduits. |
| « Marge brute » | Ventes nettes HT − coût d'achat. |
| « Taux de marge » | Marge brute ÷ coût d'achat des articles vendus (hors TVA). |

### Bloc « Charges »

Il apparaît seulement quand aucun filtre de caisse ni de caissier n'est choisi : les charges sont celles du magasin, pas d'une caisse.

| Ligne | Calcul |
|---|---|
| Une ligne par catégorie (« Loyer », « Électricité et gaz », « Eau », « Salaires », « Transport », « Téléphone et internet », « Entretien et réparations », « Impôts et taxes », « Autres charges ») | Total des charges de cette catégorie dont la date tombe dans la période, payées ou encore « À payer ». Les charges annulées ne comptent pas. Filtre magasin appliqué. |
| « Total des charges » | Somme des catégories. |
| « Résultat (marge − charges) » | Marge brute − total des charges. Avec des réparations livrées dans la période, le libellé devient « Résultat (marges ventes et SAV − charges) » : marge brute + marge SAV − total des charges. |

### Bloc « Réparations SAV livrées »

Il apparaît quand au moins une réparation a été rendue au client (état « Livré ») dans la période, et seulement sans filtre de caisse ni de caissier (comme les charges). La date retenue est celle de la livraison ; filtre magasin appliqué. Les montants sont ceux facturés au client : la TVA n'y est pas séparée.

| Ligne | Calcul |
|---|---|
| « Réparations SAV livrées (n) » | Nombre de réparations livrées. |
| « Main-d'œuvre facturée » | Main-d'œuvre des réparations livrées ; 0 pour une réparation sous garantie. |
| « Pièces facturées » | Quantité × prix des pièces ; 0 sous garantie. |
| « Coût des pièces » | Quantité × coût d'achat des pièces, garantie comprise (la pièce sort du stock dans tous les cas). |
| « Marge SAV » | Main-d'œuvre + pièces facturées − coût des pièces. |

### Bloc « Mouvements de caisse »

| Ligne | Contenu |
|---|---|
| « Entrée » | Entrées d'espèces dans les tiroirs (y compris les acomptes et soldes de réparations payés en espèces dans une caisse, voir [SAV](09-sav.md)). |
| « Sortie » | Sorties d'espèces (y compris les charges payées depuis une caisse et les paiements fournisseurs pris dans une caisse). |
| « Versements clients » | Remboursements de crédit faits par les clients à la caisse. |

### Autres blocs

- « TVA par taux (prix TTC) » : taux, HT, TVA, TTC, et total.
- « Par mode de paiement » : paiements par mode, **nets des retours** (les retours sont rendus en espèces), et « Total » = total encaissé. La note rappelle que le crédit sera encaissé plus tard.
- « Détail par jour » ou « Détail par mois » (s'il y a plus d'une ligne) : tickets, ventes nettes, HT, TVA, timbre, total encaissé, coût d'achat, marge brute, et, si le bloc des charges est là, « Marge SAV » (s'il y a des réparations livrées), « Charges » et « Résultat » de chaque jour ou mois. L'export Excel ajoute « Chiffre SAV » et « Marge SAV ».
- En bas : la note sur le calcul du coût d'achat, et deux cases (« Le gérant (nom, date et signature) », « Cachet de l'entreprise »).

---

## TVA (G50)

**Accès** : « Rapports › TVA (G50) ». Période par défaut : « Cette année ». Périodes proposées : « Ce mois-ci », « Mois dernier », « Cette année », « Année dernière », « Période libre ». Filtre : magasin seulement (la TVA se déclare pour le magasin entier, pas par caisse).

Le rapport donne, mois par mois, les chiffres à reporter sur la déclaration G50. Le texte d'introduction le rappelle : ces chiffres sont à vérifier par votre comptable.

### Tableau « Ventes : chiffre d'affaires hors taxe et TVA collectée »

| Colonne | Calcul |
|---|---|
| « HT 19 % », « HT 9 % », « HT 0 % » | Ventes nettes hors taxe de chaque taux (TTC du taux − TVA du taux). |
| « TVA 9 % », « TVA 19 % » | TVA contenue dans les ventes de chaque taux (même calcul que les rapports Z). |
| « TVA collectée » | Total de la TVA du mois. |
| « Droit de timbre » | Timbre du mois, à déclarer à part. |

Un mois sans aucune vente n'a pas de ligne dans ce tableau.

### Tableau « TVA à payer »

| Colonne | Calcul |
|---|---|
| « TVA collectée » | Comme ci-dessus. |
| « TVA déductible (achats) » | TVA des réceptions fournisseurs validées, au mois de la date de la facture fournisseur (ou de la date de la réception si la date de facture est vide), magasin choisi. Les réceptions annulées ne comptent pas. |
| « dont avoirs fournisseurs » | TVA des avoirs fournisseurs non annulés du mois (à leur date). Elle est retirée de la TVA déductible. |
| « Crédit du mois précédent » | Crédit de TVA reporté du mois affiché juste avant. |
| « TVA à payer » | TVA collectée − (TVA déductible − avoirs) − crédit précédent, si le résultat est positif ; sinon 0. |
| « Crédit à reporter » | Si le résultat est négatif : ce montant passe au mois suivant. |

Règles à connaître :

- Le report de crédit part de zéro au **premier mois affiché**. Pour retrouver un crédit plus ancien, commencez la période plus tôt.
- Les retours de marchandise aux fournisseurs sans avoir ne diminuent pas la TVA déductible.
- La ligne « Total » additionne les colonnes ; dans la colonne « Crédit à reporter », elle donne le crédit du dernier mois.

> À vérifier : seules les colonnes de TVA à 9 % et 19 % sont affichées. Une vente à un autre taux serait comptée dans « TVA collectée » mais sans colonne propre.

Boutons : « Exporter (Excel) », « Imprimer / PDF ».

---

## Produits

**Accès** : « Rapports › Produits ». Trois boutons : « Par article », « Par catégorie », « Sans vente ».

### Par article et par catégorie

Période par défaut : « Ce mois-ci ». Filtres : période, magasin, caisse, caissier. « Par article » a aussi une case de recherche (nom en français ou en arabe, ou catégorie).

| Colonne | Calcul |
|---|---|
| « Article » (ou « Catégorie ») | Nom de l'article. En vue par catégorie : la catégorie principale (le rayon), « Sans catégorie » pour les articles sans catégorie. |
| « Catégorie » | (vue par article) La catégorie principale de l'article. |
| « Qté » | Quantité vendue, retours déduits. |
| « Ventes nettes TTC » | Ventes de l'article, après sa part des remises, retours déduits. |
| « Ventes HT » | Ventes nettes − TVA de l'article. |
| « Coût d'achat » | Quantité × prix d'achat moyen au moment de la vente. |
| « Marge » | Ventes HT − coût d'achat (rouge si négative). |
| « Taux de marge » | Marge ÷ coût d'achat (hors TVA), comme la fiche article. Badge rouge si négatif, orange sous 10 %, vert à partir de 10 %. |

Chaque en-tête de colonne trie le tableau (un deuxième clic inverse l'ordre). La ligne « Total » additionne les lignes affichées. Le HT est arrondi ligne par ligne : le total des marges peut différer de quelques centimes de l'état des recettes.

Boutons : « Exporter (Excel) » et « Imprimer / PDF » (« Ventes par article » ou « Ventes par catégorie » en A4).

### Sans vente (articles dormants)

Les articles actifs qui ont du stock mais ne se sont pas vendus depuis un certain temps : de l'argent immobilisé.

| Élément | Contenu |
|---|---|
| « Pas vendu depuis » | 7, 15, 30, 60, 90, 180 ou 365 jours. |
| Magasin | Filtre magasin (s'il y en a plusieurs). |
| Résumé | « {n} articles immobilisent {valeur} ». |
| « Article » | Nom. |
| « Stock » | Quantité en stock (stock du magasin, pas les articles en transfert). |
| « Valeur au coût » | Stock × prix d'achat moyen. |
| « Dernière vente » | Date de la dernière vente avec le nombre de jours, ou « Jamais vendu ». |

Par défaut, les articles jamais vendus viennent en premier, puis les plus anciens. 2 000 articles au plus. « Exporter (Excel) » ajoute une colonne « Jours sans vente ».

---

## Exports Excel et impressions

| Onglet | « Exporter (Excel) » | « Imprimer / PDF » |
|---|---|---|
| Tableau de bord | Non | Non |
| Ventes | Oui : une ligne par période, caisse ou caissier, avec total | Non (le ticket d'un jour se réimprime en 80 mm) |
| Rapports Z | Non | Oui : un Z en A4 ou en 80 mm ; le rapport journalier en A4 |
| État des recettes | Oui : une ligne par jour ou par mois, plus le total, avec charges et résultat | Oui (A4) |
| TVA (G50) | Oui : une ligne par mois | Oui (A4) |
| Produits | Oui (articles, catégories ou sans vente) | Oui pour articles et catégories (A4) |
| Zakat | Non | Oui (A4) |

Le fichier exporté s'ouvre directement dans Excel : accents et arabe lisibles, colonnes séparées par des points-virgules, montants en dinars avec une virgule décimale. Son nom contient le rapport et les dates.

Les documents A4 commencent par l'en-tête de la société (renseigné dans [Paramètres](10-parametres.md)), le titre, la période, le magasin, la caisse ou le caissier filtrés, et « Imprimé le … ». Pour obtenir un PDF, choisissez « Enregistrer en PDF » comme imprimante.

---

## Zakat

**Accès** : « Rapports › Zakat ». Droit « Calculer la zakat » : l'administrateur seulement, par défaut. L'onglet n'apparaît pas pour les autres, et le serveur refuse le calcul.

L'écran commence par une explication de la zakat du commerce (le hawl d'une année lunaire, le nissab de 85 g d'or, le taux de 2,5 %, la valeur du stock, les créances douteuses, et le conseil de demander à un imam ou au fonds de la zakat de la wilaya en cas de doute).

### Les champs

À l'ouverture, le logiciel remplit tout seul les champs qu'il connaît. Le bouton « Reprendre les chiffres du logiciel » les recalcule à tout moment (il garde le prix de l'or déjà saisi, la banque, les autres biens et la remarque).

| Champ | Rempli par le logiciel avec | À faire |
|---|---|---|
| « Date du calcul » | Aujourd'hui. La date hégirienne s'affiche dessous. | Mettre le jour de votre hawl. |
| « Prix d'un gramme d'or (DA) » | Le prix du dernier calcul enregistré (vide au premier calcul). | Saisir le prix du jour de l'or 24 carats. **Obligatoire.** |
| « Marchandise en stock (DA) » | Valeur du stock au prix d'achat moyen : stock de tous les magasins (les quantités négatives comptent pour zéro) plus la marchandise en transfert entre magasins. Dessous : « Au prix de vente du jour, hors TVA : … » avec le bouton « Utiliser ce montant » (stock × prix de vente actuel, TVA retirée). | Choisir la valeur retenue (la plupart des savants retiennent la valeur de vente du jour). |
| « Argent en caisse (DA) » | Pour chaque caisse : ce que le tiroir doit contenir si la caisse est ouverte, sinon ce qui a été compté à sa dernière clôture. | Ajouter l'argent du coffre. |
| « Argent en banque et CCP (DA) » | Rien. | Saisir les soldes des comptes. |
| « Crédits clients à recevoir (DA) » | Total de ce que doivent les clients. | Retirer les dettes qui ne seront sans doute pas payées. |
| « Autres biens de commerce (DA) » | Rien. | Avances aux fournisseurs, chèques à encaisser… (pas les murs ni le matériel). |
| « Dettes fournisseurs (DA) » | Total des dettes envers les fournisseurs (réceptions à crédit, moins avoirs et paiements ; un fournisseur qui vous doit compte pour zéro). | Vérifier. |
| « Autres dettes à court terme (DA) » | Les charges encore « À payer » (non annulées). | Ajouter loyers, salaires, impôts et factures dus maintenant. |
| « Remarque » | Rien. | Texte libre, imprimé sur la feuille. |

Les montants se saisissent en dinars, avec une virgule pour les centimes.

### Le calcul (vérifié dans le logiciel)

| Ligne du bloc « Résultat » | Calcul |
|---|---|
| « Total des biens » | Stock + caisse + banque + crédits clients + autres biens. |
| « Total des dettes » | Dettes fournisseurs + autres dettes. |
| « Montant soumis à la zakat » | Total des biens − total des dettes. |
| « Nissab (85 g d'or) » | Prix du gramme d'or × 85. |
| « Zakat à verser (2,5 %) » | Si le montant soumis est positif **et** atteint le nissab : 2,5 % de ce montant, arrondi au centime. Sinon le bloc affiche « Le nissab n'est pas atteint : pas de zakat » et 0. |

Tant que le prix de l'or est vide, le bloc affiche « Saisissez le prix du gramme d'or pour connaître le nissab. ».

**Exemple.** Or à 23 500 DA le gramme : nissab = 1 997 500 DA. Stock 1 500 000 + caisse 300 000 + banque 400 000 + crédits clients 100 000 = 2 300 000 DA de biens. Dettes fournisseurs 200 000 + autres dettes 50 000 = 250 000 DA. Montant soumis : 2 050 000 DA, au-dessus du nissab. Zakat : 2,5 % = 51 250 DA.

Le serveur refuse un prix de l'or vide ou nul (« Saisissez le prix du gramme d'or »), un montant négatif (« Les montants ne peuvent pas être négatifs ») et une date invalide.

### Enregistrer, retrouver, imprimer

- « Enregistrer » garde le calcul (date, chiffres, résultat, utilisateur) dans l'historique. Message : « Calcul enregistré dans l'historique ». Le bouton devient « Enregistré » ; il redevient actif dès qu'un chiffre change. L'enregistrement est noté dans le journal d'audit (« Calcul de zakat enregistré »).
- « Calculs enregistrés » : les 200 derniers calculs, du plus récent au plus ancien : « Date du calcul », « Date hégirienne », « Montant soumis à la zakat », « Nissab », « Zakat » (ou « Non due »), « Par », « Remarque ». Un clic sur une ligne recharge ce calcul dans le formulaire.
- Au-dessus de l'historique : « Prochaine zakat après une année lunaire : le … (date hégirienne). » Le logiciel cherche le même jour du calendrier hégirien un an après le dernier calcul enregistré (environ 354 jours plus tard).
- « Imprimer / PDF » : feuille A4 avec l'en-tête de la société, la date (et la date hégirienne), le numéro du calcul s'il est enregistré, les biens, les dettes, le résultat, le prix de l'or, le nissab, la remarque, et une case de signature du gérant.

Un calcul enregistré ne se modifie pas et ne se supprime pas : pour corriger, faites un nouveau calcul.

---

## Ce que les rapports ne contiennent pas

- **Les réparations (SAV) dans les ventes.** Les réparations ne sont pas des tickets : elles ne sont pas dans les ventes, la TVA (G50) ni la marge des ventes. Elles ont leur bloc à part dans l'état des recettes (« Réparations SAV livrées », voir plus haut), compté dans le résultat. Côté argent : un acompte ou un solde payé en espèces dans une caisse apparaît comme « Entrée » du tiroir (rapport X, rapports Z, rapport journalier, état des recettes) ; payé par carte, Edahabia, BaridiMob ou mis au coffre, il se lit dans « SAV / Réparations » (« Encaissé ce mois »). Voir [SAV](09-sav.md).
- **Les pièces utilisées en réparation** ne sont pas dans le coût d'achat des marchandises vendues : leur coût est dans le bloc SAV.
- **Les achats** : ils servent seulement à la TVA déductible du rapport G50 et aux dettes fournisseurs de la zakat (voir [Achats et fournisseurs](06-achats-fournisseurs.md)).

> À voir avec le comptable : les réparations ne sont pas dans la TVA (G50) ; si elles doivent y figurer, reprendre les montants du bloc SAV de l'état des recettes.

---

## Questions fréquentes

**Pourquoi « Ventes nettes TTC » et « Total encaissé » ne sont-ils pas égaux ?**
Le total encaissé contient le droit de timbre payé sur les ventes en espèces ; les ventes nettes ne le contiennent pas.

**Pourquoi l'état des recettes d'une caisse n'a-t-il pas de charges ?**
Les charges appartiennent au magasin, pas à une caisse ni à un caissier. Retirez le filtre de caisse ou de caissier pour voir le bloc « Charges » et le « Résultat (marge − charges) ».

**Le rapport G50 affiche un crédit de TVA en janvier alors que décembre en avait déjà un : est-ce normal ?**
Le report part de zéro au premier mois affiché. Choisissez une période qui commence plus tôt (par exemple « Année dernière » puis « Cette année ») pour retrouver le crédit déjà accumulé.

**Le gérant ne voit pas l'onglet « Zakat ».**
Par défaut, seul l'administrateur a le droit « Calculer la zakat ». L'administrateur peut le donner à un autre rôle dans Administration › Rôles.

**La zakat affiche « pas de zakat » alors que le magasin a beaucoup de stock.**
Les dettes fournisseurs et les autres dettes sont retirées des biens. Vérifiez les dettes reprises par le logiciel, ajoutez l'argent en banque et au coffre, et choisissez la valeur du stock au prix de vente si c'est votre avis.

**J'ai une erreur « Période invalide ».**
La date de fin est avant la date de début. Corrigez « Du » et « Au ».
