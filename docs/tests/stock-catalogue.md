# Tests — Stock et catalogue (Articles, Stock, Comptage)

Base de test : copie de « Jannah Market » (1 mars → 14 décembre 2026). Postes : PC bureau 1366×768 et 1280×720, téléphone 390×844 (comptage). Langues FR et AR (RTL), thèmes clair et sombre.
Comptes : Mourad (admin), Samira (gérante, PIN 2222), Nadia (magasinière, PIN 3333), Karim (caissier, PIN 1111).

Résultat : **OK** = conforme ; **Corrigé** = défaut trouvé puis corrigé ; **Manquant** = à décider / non fait.

## Articles

1. **Liste des articles à 1366 px** — Rôle : admin. Poste : PC 1366×768. Étapes : Articles › Articles, vue liste. Attendu : nom, catégorie, marque, code-barres, prix, TVA, stock et bouton Archiver visibles sans défilement horizontal. Obtenu : **Corrigé** (le tableau débordait de 280 px : prix coupé, stock et actions invisibles ; les noms passent maintenant à la ligne).
2. **Quantités en stock dans la liste** — Rôle : admin. Étapes : regarder les articles au poids (Amandes, Bananes) en liste et en vignettes. Attendu : « 4,13 kg », virgule française. Obtenu : **Corrigé** (affichait « 4.130000000000002 kg »). Même correction dans la fiche article (tableau des variantes).
3. **Nouvel article simple, doublons** — Rôle : admin. Étapes : Nouvel article, scanner 6139000001190, puis taper le nom « Ail 250 g ». Attendu : avertissement « Code déjà utilisé par « Ail 250 g » » et « Un article porte déjà ce nom », avec lien « Ouvrir l'article existant ». Obtenu : **OK**.
4. **Marge affichée dans le formulaire** — Rôle : admin. Étapes : nouvel article TVA 19 %, prix de vente 450 DA, prix d'achat 363,61 DA. Attendu : marge calculée hors TVA (378,15 − 363,61 = 14,54 DA, +4 %), comme la fiche article et les rapports. Obtenu : **Corrigé** (affichait 86,39 DA / +23,8 % en comparant un prix TTC à un coût HT ; sur la base, la marge des articles à 19 % était montrée en moyenne à 47 % au lieu de 24 %). Les alertes « Sous le coût » (formulaire, liste, listes de prix, import) comparent aussi hors TVA.
5. **Variantes + prix maximum légal** — Rôle : admin. Étapes : « QA Huile Elio », Plus d'options, prix max légal 700 DA, cocher Contenance 1 L et 5 L, Générer, prix 350 et 1 600 DA, Enregistrer. Attendu : refus pour la 5 L (« Prix au-dessus du prix maximum légal QA Huile Elio 5 L »), enregistrement après avoir vidé le prix max. Obtenu : **OK**. Prix max par variante : **Fait** (scénario 31). Changer un prix max existant (article ou variante) demande « Modifier les prix et listes de prix » : scénario 45.
6. **Contenu net (prix au litre sur l'étiquette)** — Rôle : admin. Étapes : variante « 1 L », taper 1 dans Contenu net. Attendu : unité proposée « L » (déduite du nom : 1 L, 500 g, 33 cl → ml ; sinon unité de stock). Obtenu : **Corrigé** (l'unité restait « g » : l'étiquette affichait « 350 000,00 DA / kg » pour une huile à 350 DA). Libellé renommé « Contenu net » (il se confondait avec l'attribut « Contenance » dans le tableau des variantes).
7. **Article au poids, lots, IMEI, code interne** — Rôle : admin. Étapes : Plus d'options, cocher Vendu au poids / Suivi des lots / Suivi par numéro de série, bouton « Code interne ». Attendu : champs propres à chaque option. Obtenu : **OK** (affichage vérifié).
8. **Archiver / restaurer** — Rôle : admin. Étapes : Archiver un article, cocher « Voir les articles archivés », Restaurer. Obtenu : **OK**.
9. **Droits** — Rôle : caissier. Étapes : ouvrir Articles. Attendu : lecture seule, pas de Nouvel article, pas d'onglet Étiquettes/Import. Obtenu : **OK**.

## Catégories, marques, attributs, prix

10. **Catégorie en double** — Rôle : gérant. Étapes : créer « Boissons » à la racine (existe déjà), puis « boissons ». Attendu : refus « Ce nom existe déjà » ; le même nom reste permis sous un autre parent. Obtenu : **Corrigé** (le doublon était créé).
11. **Marque en double** — Rôle : gérant. Étapes : créer « CEVITAL » alors que « Cevital » existe. Attendu : refus. Obtenu : **Corrigé** (seule la casse identique était refusée).
12. **Nom vide** — Étapes : enregistrer une catégorie « » ou une marque « ». Attendu : « Nom obligatoire ». Obtenu : **OK**.
13. **Listes de prix / attributs / balance** — Étapes : ouvrir chaque onglet FR/AR, clair/sombre. Attendu : aucune erreur, mise en page correcte. Obtenu : **OK**.

## Étiquettes

14. **File « À réimprimer »** — Rôle : admin. Étapes : après le scénario 5, Articles › Étiquettes. Attendu : les 2 variantes « Nouveau » et le changement de prix du Dentifrice. Obtenu : **OK**.
15. **Impression A4** — Étapes : format Moyenne, « Imprimer la sélection (3) », répondre OK à « Les étiquettes sont-elles posées ? ». Attendu : feuille A4 (code-barres EAN, prix, prix au litre), file vidée « 3 étiquette(s) retirée(s) ». Obtenu : **OK** (prix au litre faux avant le scénario 6, corrigé).

## Import

16. **Modèle + vérification** — Rôle : admin. Étapes : Import › Télécharger le modèle (CSV) ; charger un fichier avec une ligne EAN faux, une ligne TVA 7 % et prix 0 ; Vérifier le fichier. Attendu : « 0 lignes correctes, 2 avec erreurs » : « Clé de contrôle EAN-13 fausse », « TVA invalide », « Prix de vente manquant » ; rien d'importé. Obtenu : **OK** (fichiers Excel .xlsx et CSV Windows-1252 acceptés).

## Stock

17. **Niveaux de stock sur téléphone** — Rôle : magasinière. Poste : téléphone, AR. Attendu : la quantité visible à côté du nom. Obtenu : **Corrigé** (la colonne quantité était hors écran ; code-barres et coût moyen sont masqués sous 640 px).
18. **Valorisation** — Rôle : gérant. Attendu : total = Σ max(stock, 0) × coût moyen (SQL). Obtenu : **OK** (874 349,88 DA ; écart de 1 centime dû aux arrondis par article).
19. **Transferts avec un seul magasin** — Rôle : magasinière. Attendu : explication au lieu d'un bouton qui mène à un formulaire sans destination. Obtenu : **Corrigé** (message « ajoutez un deuxième magasin »).
20. **Ajustements, lots et DLC, à commander, emplacements, historique, numéros de série** — Rôles : admin, gérant, magasinière, caissier ; FR/AR ; clair/sombre ; 1366, 1280, téléphone. Attendu : aucun message d'erreur, aucune requête en échec, pas de débordement de page. Obtenu : **OK**.

## Inventaires

21. **Inventaire à l'aveugle : quantités cachées partout** — Rôle : magasinière pendant l'inventaire « Rayon boissons » (zone R3, à l'aveugle). Étapes : Stock › Niveaux, filtre « Sous le minimum », Historique d'une eau, Articles (liste et fiche). Attendu : quantités des 14 articles comptés remplacées par « À l'aveugle », bandeau explicatif, absents des filtres négatif / sous le minimum, solde de l'historique masqué ; la gérante voit tout ; tout réapparaît à la validation. Obtenu : **Corrigé** (la magasinière voyait les quantités dans Niveaux, Historique, la liste et la fiche article).
22. **Comptage sur téléphone** — Rôle : magasinière. Poste : téléphone FR puis AR. Étapes : Comptage, scanner 2 fois 6131023000990 (mode +1), chercher « Selecto » par le nom, saisir 12, Annuler le dernier, scanner « 123 ». Attendu : totaux 1, 2, 14 puis annulation de 12 ; « Code-barres inconnu ». Obtenu : **OK**.
23. **Article hors périmètre** — Rôle : magasinière. Étapes : dans l'inventaire R3, scanner l'ail (rayon R4-E2). Attendu : comptage accepté mais avertissement « Article hors de cet inventaire (emplacement : R4-E2), ajouté : comptez aussi ses autres emplacements ». Obtenu : **Corrigé** (aucun avertissement : la validation mettait tout le stock de l'ail à la quantité trouvée en R3, ici 10 → 1).
24. **Plusieurs compteurs** — Rôles : magasinière (téléphone) + gérante (PC). Attendu : saisies additionnées, liste « Compteurs » avec nom, nombre de saisies et appareil. Obtenu : **OK**.
25. **Revue des écarts en DA** — Rôle : gérante. Attendu : pertes, surplus et écart net au prix d'achat et au prix de vente ; filtres Écarts / Non comptés (7) / À recompter. Obtenu : **OK** ; écarts des 4 inventaires validés identiques au SQL (−1 325,23 / −3 278,61 / −2 446,05 / −3 228,99 DA).
26. **Validation** — Rôle : gérante. Étapes : Valider › « Garder leur stock actuel » › Valider et corriger le stock. Attendu : stock = compté (Selecto 2, ail 1), non comptés inchangés, document « Validé ». Obtenu : **OK** (vérifié en SQL).
27. **Validation par la magasinière** — Attendu : PIN du gérant demandé. Obtenu : **OK** (test unitaire).
28. **Rapport, feuilles A4, CSV, recomptage** — Rôle : gérante. Attendu : boutons « Rapport d'inventaire », « Exporter CSV », « Faire recompter les gros écarts » disponibles. Obtenu : **OK** (présence vérifiée ; rendu A4 non contrôlé en détail).

## Numéros de série

29. **Retour fournisseur d'un téléphone rendu défectueux** — Rôle : gérant. Étapes : recevoir un téléphone (IMEI), le vendre, le rembourser « défectueux », puis Réceptions › retour fournisseur avec cet IMEI. Attendu : retour accepté, IMEI « Retourné au fournisseur », avoir fournisseur au coût d'achat, stock inchangé (le défectueux n'était plus en stock). Obtenu : **Corrigé** (refus « serial_not_available ») ; l'IMEI défectueux est aussi proposé dans la fenêtre de retour.
30. **Onglet Numéros de série de la fiche article** — Étapes : article à plusieurs variantes, onglet Numéros de série, choisir une variante. Attendu : texte « …voir ses numéros de série », liste de la variante sans « Aucun numéro de série » fugitif. Obtenu : **Corrigé** (texte copié des mouvements ; une réponse plus ancienne pouvait remplacer la liste et « Aucun » s'affichait avant la réponse).

## Deuxième passe (prix max par variante, promotions groupées, aveugle, arabe, paiement à la livraison)

31. **Prix maximum légal par variante** — Rôle : admin. Étapes : Articles › « Yaourt aromatisé Soummam 110 g » › Modifier ; colonne « Prix max légal » du tableau des variantes (visible quand les options sont ouvertes ou qu'une variante a déjà le sien) ; saisir 20 DA sur Fraise (prix 25 DA), Ctrl+S, puis 30 DA, Ctrl+S. Attendu : « Au-dessus du prix maximum légal » sous le prix, enregistrement refusé (« Prix au-dessus du prix maximum légal … Fraise ») puis accepté ; une variante sans prix max garde celui de l'article (affiché en grisé). La caisse, les listes de prix, l'import (prix max différents sur les lignes d'un même article → chaque variante) et la fiche d'une variante suivent la même règle. Obtenu : **OK** (product.max_price = 3000 pour Fraise ; tests unitaires).
32. **3 pour 2 sur des parfums différents** — Rôle : caissier (Karim, caisse ouverte). Promotion « 3 pour 2 sur les yaourts Soummam » (cible : la marque). Étapes : scanner 6131014000688 (fraise), 6131014000695 (vanille), 6131014000701 (banane). Attendu : 3 lignes, 75 DA → **50 DA**, « Promotions : − 25 DA » ; le moins cher de chaque groupe de 3 est offert. Une promotion sur **un seul article** reste ligne par ligne. Obtenu : **OK** (avant : 75 DA, rien d'offert).
33. **Liste des promotions** — Rôle : admin. Clients › Promotions sur cette base (14 promotions, 276 000 lignes de vente). Attendu : affichage immédiat. Obtenu : **OK** — `list_promotions` 2,6 ms au lieu de 0,85 s (une seule lecture des lignes de vente, par un index).
34. **Magasin inconnu dans une promotion** — `save_promotion` avec `store_ids: [999]`. Attendu : « Magasin inconnu ou inactif ». Obtenu : **Corrigé** (erreur SQL brute avant).
35. **Inventaire à l'aveugle : Lots et DLC, À commander** — Rôles : magasinière (Nadia) puis gérante (Samira), pendant un inventaire complet à l'aveugle. Attendu : magasinière : colonne Qté des lots « À l'aveugle », pas de bouton « Retirer » par lot, liste « À commander » vide ; gérante : quantités (Danette 5, Lben 18) et 7 lignes à commander. Obtenu : **Corrigé**.
36. **Arabe : liste des articles** — Rôle : admin, interface en arabe. Attendu : nom arabe en premier (français dessous), catégorie et filtre des catégories en arabe quand le nom arabe existe, tri sur le nom affiché ; idem Étiquettes, Listes de prix, fiche article. Les marques n'ont pas de nom arabe : elles restent telles quelles. Obtenu : **OK**.
37. **Réception payée à la livraison depuis une caisse** — Rôle : gérante. Étapes : Réceptions › réception brouillon › Valider › « Payé à la livraison » › Espèces › « L'argent sort de » : « Coffre ou banque » ou « Caisse 1 · Karim Mansouri · 17 097,56 DA en caisse » › Valider. Attendu : sortie de caisse « Paiement fournisseur : … (P-n) » sur la session ouverte, paiement fournisseur lié à la réception. Sans le droit « mouvement de caisse », un montant supérieur au tiroir ou une caisse fermée : refus **avant** la validation, la réception reste en brouillon. Obtenu : **OK** (sortie de 42,84 DA sur la caisse 1 ; refus testés en unitaire).

## Services, numéros de série entre magasins, marques en arabe

38. **Créer un service** — Rôle : admin. Articles › Nouvel article › Type « Service (pas de stock) », nom « Pose verre trempé », prix 300 DA, coût 50 DA. Attendu : pas de stock initial, rayon, lots, série, poids ni garantie ; le coût reste modifiable après création ; liste : badge « Service », stock « — ». Obtenu : **OK** (FR et AR).
39. **Un service n'a pas de stock** — Attendu : absent des niveaux de stock, des réceptions, du comptage, des rayons, des étiquettes et de « À commander » ; une réception ou un mouvement de stock d'un service est refusé (« … est un service : pas de stock »). Obtenu : **OK** (recherche du comptage : 0 résultat ; tests unitaires).
40. **Nom arabe d'une marque** — Rôle : admin. Catégories et marques › Samsung › Modifier › Nom en arabe « سامسونج » ; nouvelle marque « Baseus » + « باسيوس ». Attendu : en arabe, la marque s'affiche « سامسونج » (liste des articles, filtre, fiche, étiquettes, inventaire par marque) ; colonne « Nom en latin » dans l'écran des marques. Obtenu : **OK**.
41. **Transfert d'un téléphone suivi par IMEI** — Rôle : admin, Alger Centre. Stock › Transferts › Nouveau › Vers « Bab Ezzouar » › « Samsung Galaxy A16 128 Go Noir » › cliquer 2 IMEI en stock (quantité = nombre d'IMEI) › Envoyer › Réceptionner. Attendu : IMEI « En transit » après l'envoi, puis en stock à Bab Ezzouar ; stock 5 → 3 / 0 → 2 ; IMEI affichés en lecture sur le transfert. Sans IMEI : refus « numéros de série requis ». Obtenu : **OK** (FR et AR).
42. **Activer le suivi par IMEI sur un article en stock** — Rôle : admin. « Chargeur Samsung 45 W USB-C » (3 à Alger Centre, 1 à Bab Ezzouar) › Modifier › cocher « Suivi par numéro de série ». Attendu : fenêtre « Activer le suivi » : une zone par magasin, compteur 0/3 et 0/1 ; enregistrement seulement avec le bon nombre de numéros ; quantités inchangées, numéros « En stock » au bon magasin. Refus si stock en transit, négatif, en lots ou au poids. Obtenu : **OK** (FR : 4 numéros ; AR : « Écouteurs filaires USB-C », 2 numéros).
43. **Taper une quantité pour un article suivi par IMEI au comptage** — Rôle : magasinière, écran Comptage. Chercher « Galaxy A16 128 Go Noir ». Attendu : FR « Article suivi par numéro de série : ne tapez pas de quantité, scannez les numéros de série un par un » ; AR « منتج متتبع بالرقم التسلسلي: لا تكتب الكمية، امسح الأرقام التسلسلية واحدًا تلو الآخر ». Dans l'inventaire, la case quantité des lignes IMEI est grisée. Obtenu : **OK**.
44. **Caméra du comptage sans BarcodeDetector** — Téléphone iPhone (Safari) ou PC, en HTTPS (ou localhost). Comptage › Caméra › montrer un code EAN-13. Attendu : l'article est compté ; le lecteur zxing vient du serveur du magasin (`/assets/zxing_reader-….wasm`), aucune requête vers Internet. Obtenu : **OK** (Chromium sans BarcodeDetector, caméra simulée : « +1 Verre trempé Galaxy A16 », 0 requête externe).

## Manquant / à décider

- **Fait** : la caisse vérifie le prix max légal sur un prix saisi par le caissier (test `a_typed_price_stays_under_the_legal_maximum`).
- **Fait** : la validation d'une réception regarde le prix max de la variante (achats-clients, scénario 62).
- Promotion sur **un article entier** (toutes ses variantes) : gérée par le serveur (cible `template`), mais l'écran des promotions ne propose pas encore ce choix.
- Le bouton « Historique » des onglets Stock est hors écran à 1366 px (barre d'onglets partagée).
- Les commandes fournisseur (purchase.rs) proposent encore les services ; la réception les refuse.
- Les rapports (reports.rs) n'utilisent pas encore le nom arabe des marques.
- Le serveur HTTP envoie le `.wasm` en `application/octet-stream` : le navigateur se rabat sur une compilation plus lente (message en console) ; ajouter `"wasm" => "application/wasm"` dans bin/server.rs.

## Troisième passe (14/12/2026, soir)

45. **Prix maximum légal sans le droit des prix** — Rôle : magasinière (Nadia, « Modifier les prix et listes de prix » = Non). Articles › « Huile Elio » › Modifier. Attendu : « Prix maximum légal (DA) » et la colonne des variantes grisés (FR et AR) ; modifier le nom arabe et enregistrer : « Article enregistré » ; appel direct du serveur avec un autre prix max (article ou variante) : refus « forbidden ». Obtenu : **OK** (test unitaire `changing_a_legal_max_price_needs_the_price_right`).
46. **Réception d'un transfert hors du magasin destinataire** — Base téléphones avec un 2e magasin « Phone Store Oran ». Admin à Alger Centre : transfert de « Apple iPhone 13 256 Go Bleu » (1 IMEI) puis d'une coque + 2 IMEI « Galaxy A06 128 Go Bleu » (Enregistrer, rouvrir, Envoyer). Magasinier (Hakim) connecté à Alger Centre : pas de bouton « Réceptionner », texte « À réceptionner par le magasin destinataire à l'arrivée. » ; appel direct : « transfer_receive_elsewhere ». Le même, passé sur Oran : « Réceptionner » → « Reçu », IMEI « En stock » à Oran (FR et AR). Obtenu : **OK**, aucun message d'erreur pendant l'envoi ni la réception des IMEI.


## Collections (saisons) et grille tailles × couleurs (14/12/2026)

Base : copie de la boutique de vêtements (« Boutique Nour – Mode femme », 27 articles, ventes de 2026). Serveur sur 127.0.0.1:3144, FR et AR, 1366 px et téléphone (375 et 390 px).

C1. **Ranger les articles dans leur collection d'après le nom** — Rôle : admin. Articles › sous-onglet « Collections ». Attendu : bandeau « 20 article(s) portent leur collection dans leur nom (« … – Hiver 2025 ») : Hiver 2025 (6), Été 2026 (6), Aïd 2026 (2), Hiver 2026 (6) » › « Ranger d'après les noms » : 4 collections créées avec leur nom arabe (« شتاء 2025 »…), « Karakou algérois » reste sans collection ; le bandeau disparaît. Obtenu : **OK** (journal : product.season_from_names).
C2. **Taux d'écoulement par collection** — Même écran. Attendu : par collection, articles, reçus (réceptions + stock d'ouverture − retours fournisseur), vendus (ventes − retours clients), barre « Écoulé », stock restant et stock au coût ; ligne « Sans collection » en dernier ; tous magasins. Obtenu : **OK** — Hiver 2026 : 1 758 reçus, 1 681 vendus, 95,6 %, 70 en stock, 188 911,83 DA au coût. Aïd 2026 affiche 100,3 % (600 vendus pour 598 reçus : ventes en stock négatif dans la démo).
C3. **Ventes par saison** — Même écran, période « Cette année » (droit rapports des ventes). Attendu : barres et tableau par collection (quantité, ventes nettes TTC, part, marge, taux) avec les chiffres du rapport Articles ; total = total du rapport. Obtenu : **OK** (76 917 950 DA, Été 2026 19,6 %).
C4. **Filtrer les articles par collection** — Cliquer « Hiver 2026 » dans le tableau. Attendu : sous-onglet Articles filtré sur « Hiver 2026 » (6 articles) ; la collection s'affiche sous la catégorie (liste) et dans la ligne grise (kanban) ; « Sans collection » donne les basiques. Obtenu : **OK**.
C5. **Choisir la collection d'un article** — Articles › un article › Modifier. Attendu : liste « Collection » dans Général (si au moins une collection existe), collections archivées absentes sauf celle de l'article ; « Enregistrer et nouveau » garde la collection. Obtenu : **OK**.
C6. **Archiver une collection entière** — Rôle : gérante (2222). « Archiver la collection » sur « Été 2027 ». Attendu : confirmation « … et ses 1 articles ? », message « Collection archivée : 1 article(s) archivé(s) », la ligne disparaît (visible avec « Voir les collections archivées »), articles archivés ; « Restaurer la collection » les remet en vente. Obtenu : **OK** (journal : product.season_archive). Restaurer remet en vente **toutes** les variantes, même une case archivée à la main avant.
C7. **Grille sur la fiche article** — « Abaya crêpe – Hiver 2026 ». Attendu : carte « Grille Taille × Couleur » : lignes = tailles (52…58), colonnes = couleurs, stock de chaque case, totaux par ligne et colonne ; « Ce magasin / Tous les magasins » change les quantités ; clic sur une case = fiche de cette variante (case surlignée), second clic = toutes ; case inexistante « · », case archivée barrée ; « Inverser lignes et colonnes ». Pendant un inventaire à l'aveugle, « À l'aveugle » dans les cases et totaux concernés. Obtenu : **OK** (FR et AR, totaux lisibles après correction d'une classe CSS en conflit). La démo n'a qu'un magasin : stock par magasin et cases « À l'aveugle » vérifiés par test unitaire seulement.
C8. **Créer les variantes depuis la grille** — Rôle : admin. Nouvel article « Robe test grille », Plus d'options › cocher Taille S, M et Couleur Noir, Beige. Attendu : la grille apparaît avec 4 cases « + » ; « Créer les cases vides (4) » ; prix de la ligne S = 4 500, de la colonne Beige = 5 000, case M/Noir à 4 800 à la main avec Qté 3, « Coût des nouvelles cases » 2 000 ; « Retirer » S/Beige ; Enregistrer. Obtenu : **OK** — 3 variantes : S Noir 4 500, M Noir 4 800 (stock 3), M Beige 5 000, coût 2 000.
C9. **Archiver une case** — Même article enregistré › « Archiver » sous S/Noir › Enregistrer. Attendu : variante inactive, case grisée avec « Réactiver ». Obtenu : **OK** (FR 1366 et AR 390 px ; sur téléphone la grille défile dans son cadre, pas de défilement de la page).
C10. **Grille pour les réceptions (serveur)** — Commande `variant_grid` (template_id, row_attribute_id facultatif) : lignes, colonnes, cases avec product_id, prix, code-barres et stock par magasin ; `available: false` si l'article n'a pas exactement deux attributs. Droits : lecture du catalogue ou achats. Obtenu : **OK** (test unitaire `variant_grid_by_size_and_colour`) ; l'écran des réceptions ne l'utilise pas encore.

Tests unitaires : `variant_grid_by_size_and_colour`, `seasons_filter_archive_and_sell_through`, `season_sales_follow_the_product_report` (catalog.rs).

Manquant / à décider :
- Filtre par collection dans Stock › Niveaux (stock.rs, autre module) et saisie en grille dans les réceptions : serveur prêt, écrans à brancher.
- Bloc « Ventes par saison » dans Rapports › Articles (composant prêt : `SeasonSales`).
- L'import CSV ne lit pas encore de colonne « Collection ».
- Le taux d'écoulement est tous magasins confondus (pas par magasin).


## Démarques DLC, pertes, découpe / transformation (14/12/2026)

Bases : copies de la boucherie (« Boucherie El Hadj ») et des cosmétiques (« Cosmétiques Lina Beauty »), puis de la boutique de vêtements pour les intégrations ; serveur 127.0.0.1:3143, Playwright FR et AR, 1400 px.

D1. **Délais de démarque** — Rôle : gérante (2222), cosmétiques. Stock › « Démarques DLC » : aucun lot (DLC les plus proches dans 9 mois, délai 30 j). « Délais par catégorie » : défaut 365, une catégorie à 300, Enregistrer. Attendu : « Délais enregistrés », 7 lots listés avec « J-n » et « délai 365 j ». Obtenu : **OK** (FR et AR). Test unitaire `markdown_window_follows_the_category_then_the_setting` (catégorie parente → sous-catégorie → défaut ; lots périmés exclus).
D2. **Démarquer un lot** — « Démarquer » sur Sérum vitamine C (lot L26112900), remise 30 %. Attendu : aperçu 2 240,00 DA, « Lot démarqué : 2 240,00 DA », badge « -30 % » (isolé gauche-droite en arabe), ligne cochée pour les étiquettes. Obtenu : **OK**. Le magasinier (3333) reçoit « forbidden » (droit « Modifier les prix »).
D3. **Étiquettes de démarque** — « Étiquette » sur la ligne. Attendu : planche A4 (format moyen) avec nom FR/AR, 3 200,00 DA barré, 2 240,00 DA, code-barres, « -30 % · DLC 25/09/2027 · lot L26112900 ». Obtenu : **OK** (contenu de l'iframe d'impression lu).
D4. **Prix à la caisse (FEFO)** — Test unitaire `markdown_price_goes_to_the_lot_sold_first` : 5 unités dont 3 du lot démarqué à 100 et 2 du lot suivant à 200 → 140 /u, 700 ; seul le lot suivant démarqué : 2 unités au prix normal ; prix client plus bas gardé ; démarque par magasin ; lot épuisé → démarque supprimée. **La caisse n'appelle pas encore `stock::markdown_line`** (till.rs, autre module) : ligne à ajouter fournie au chef.
D5. **Nouveaux motifs** — `waste_and_tester_are_adjustment_reasons` : « Déchet / parure » et « Testeur » retirent du stock et apparaissent dans les ajustements ; « Vol » s'appelle « Vol / démarque inconnue ». Obtenu : **OK**.
D6. **Rapport des pertes** — Rôle : admin, boucherie. Rapports › « Pertes ». Ce mois : Périmé 27 110,43 DA (49 mouvements), Déchet / parure 4 800,00 DA (2 découpes) ; total 31 910,43 DA, 0,81 % des ventes. « Cette année », « Par mois » : 12 mois, total 965 103,75 DA, 0,85 %. Export CSV (FR et AR) et impression A4 (en-tête société, période, tableau par rayon) vérifiés sur les cosmétiques. Obtenu : **OK**. Test unitaire `losses_by_reason_category_and_share_of_sales` (reports.rs ; correction exclue, total = rayons = mois, ventes = résumé).
D7. **Découpe d'une carcasse avec modèle** — Article créé « Carcasse d'agneau » (unité, coût 15 000 DA, stock 2), modèle « Agneau entier » (18 kg ; gigot 33 %, côtelettes 22 %, épaule 17 %, viande chorba 12 %). Magasinier (3333) : modèle, poids 18,4, « Appliquer », « Valider la découpe ». Attendu : poids 18,4 / 15,456 kg, rendement 84 %, déchet 2,944 kg (2 400,00 DA), gigot 6,072 kg à 5 991,63 DA (986,76 DA/kg) ; détail « Découpe n° 1 » ; carcasse −1, déchet 0,16 carcasse au motif Déchet. Obtenu : **OK** (FR et AR, sans erreur console). Tests unitaires `cutting_spreads_the_cost_by_weight_and_value` (coefficients, arrondi, coût moyen, déchet, historique par magasin), `transformation_checks_and_dough_that_gains_weight` (poids obligatoire, même article, vide, farine → pains 150 %), `cutting_templates`.
D8. **Collection dans les niveaux** — Vêtements, collection « Hiver 2026 » sur « Pantalon tailleur ». Magasinier : liste « Toutes les collections » → Hiver 2026 : 18 lignes ; « Sans collection » : 124. Obtenu : **OK** (FR et AR). Test `levels_filter_by_season_and_show_reserved_units`.
D9. **Saisie en grille à la réception** — Nouvelle réception, recherche « Pantalon tail » : la grille Taille × Couleur (6 × 3) s'ouvre ; 36/Noir 3, 38/Beige 2, « Ajouter à la réception ». Attendu : « 2 variante(s) ajoutée(s) », 2 lignes à 3 et 2. Obtenu : **OK** (FR et AR).
D10. **Réservé dans les niveaux** — « Réservé n · dispo m » sous la quantité ; vérifié par test unitaire (réservation annulée non comptée). Pas de réservation dans les copies : écran non vu avec des données.

Manquant / à décider :
- Caisse : appeler `crate::stock::markdown_line` dans `till::ticket` (sinon la démarque s'affiche et s'imprime mais n'est pas appliquée en caisse).
- Pas de choix du lot à la caisse : si un lot plus récent est démarqué alors qu'un plus ancien reste, la démarque ne s'applique qu'après épuisement de l'ancien.
- Le droit utilisé pour la découpe est « Corriger le stock » (pas de droit « stock.transform » séparé).
- La valeur du déchet d'une découpe compte dans le rapport Pertes et reste aussi dans le coût des morceaux (indicateur, pas une charge en double dans la valorisation).
