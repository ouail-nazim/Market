# Storyboard — série de vidéos explicatives

Série de 13 vidéos sur la version finale du logiciel, pour les propriétaires et le personnel des magasins.
Chaque vidéo existe en deux versions : narration **française** (interface en français) et narration **arabe**
(interface en arabe, bouton « العربية »). Le guide écrit correspondant est dans `docs/guide/`.

## La série

| N° | Titre | Durée estimée | Diapos | Narration seule (≈140 mots/min) | Base de démo | Connexions |
|---|---|---|---|---|---|---|
| 01 | Présentation et installation | 4 min | 7 | 3.2 min | base vierge + Jannah Market | Mourad, Karim |
| 02 | Rôles et droits | 4 min | 7 | 2.6 min | Jannah Market | Mourad, Samira, Karim, Nadia |
| 03 | Les articles | 7 min | 13 | 5.5 min | Jannah Market | Nadia |
| 04 | Étiquettes, codes-barres et fiche article | 5 min | 9 | 3.5 min | Jannah Market | Samira |
| 05 | La caisse : vendre | 6 min | 10 | 4.7 min | Jannah Market | Samira, Karim |
| 06 | Clôture de caisse et rapport Z | 5 min | 9 | 3.3 min | Jannah Market | Samira, Karim, Amina |
| 07 | Le stock | 5 min | 12 | 3.9 min | Jannah Market | Samira, Nadia |
| 08 | Les inventaires | 6 min | 10 | 3.7 min | Jannah Market | Samira, Nadia |
| 09 | Achats et fournisseurs | 6 min | 11 | 5.3 min | Jannah Market | Samira, Nadia |
| 10 | Clients, crédit, fidélité et promotions | 6 min | 11 | 5.8 min | Jannah Market | Mourad, Samira, Karim |
| 11 | Rapports et zakat | 6 min | 11 | 5.6 min | Jannah Market | Mourad |
| 12 | Téléphones : IMEI, garantie et SAV | 5 min 30 | 11 | 4.5 min | Phone Store | Riad, Samir |
| 13 | Paramètres et sauvegarde | 5 min | 10 | 3.8 min | Jannah Market | Mourad |

La « durée estimée » compte aussi les manipulations à l'écran ; la « narration seule » est le temps de parole FR.

## Règles de tournage

- **Bases de démo** (ne jamais filmer sur l'original ; toujours une **copie jetable** quand une diapo porte
  *(modifie les données)*) :
  - Jannah Market (supermarché) : `~/.local/share/com.supermarche.app/shops/jannah-market.db` — admin Mourad
    Haddad PIN 1234 (identifiant `admin`, mot de passe `demo1234`), gérante Samira Boudiaf 2222, caissiers Karim
    Mansouri 1111 et Amina Cherif 4444, magasinière Nadia Belkacem 3333. Un magasin (Jannah Market Ouled
    Fayet), deux caisses.
  - Phone Store (téléphonie) : `~/.local/share/com.supermarche.app/shops/phone-store.db` — admin Mourad Haddad
    1234, gérant Samir Bouzidi 2222, vendeurs (rôle Caissier) Riad Mekki 1111 et Lina Saadi 4444, magasinier Hakim
    Ferhat 3333. Un magasin (Phone Store Alger Centre), deux caisses.
  - Base vierge : un fichier qui n'existe pas encore, pour l'assistant de premier lancement (vidéo 01).
- Les bases de démo contiennent des ventes jusqu'au jour de leur création (14/12/2026) : certaines diapos
  dépendent de cette date (promotions en cours, DLC « J-3 »). Voir la ligne **Préparation** de chaque vidéo.
- Ces comptes et codes sont ceux des bases de démonstration uniquement.
- `card` = carte titre ou texte (intro, schéma, récapitulatif) ; `app` = enregistrement de l'écran.
- Narration FR : phrases courtes, style parlé, nombres écrits en toutes lettres, vocabulaire = libellés de
  l'écran. Narration AR : arabe standard compréhensible en Algérie, libellés de l'interface arabe entre « ».
- Tout ce qui est marqué « (en cours) » est encore en développement : revérifier l'écran avant de filmer.

---

## Vidéo 01 — Présentation et installation (durée estimée : 4 min)

- **Objectif** : comprendre ce que fait le logiciel, comment les postes du magasin travaillent ensemble sans Internet, faire le premier lancement et se connecter par code PIN.
- **Base de démo** : base vierge pour les diapos 3 et 4 (un fichier vide, par exemple `~/.local/share/com.supermarche.app/video-vierge.db`) ; Jannah Market (`~/.local/share/com.supermarche.app/shops/jannah-market.db`) pour les diapos 5 et 6.
- **Connexion** : diapo 3 : création du compte « Mourad Haddad » (identifiant `admin`, PIN 1234) ; diapo 5 : Karim Mansouri, Caissier, PIN 1111 (sur Jannah Market).
- **Données modifiées** : diapo 3 (création de la société, du magasin, de la caisse et de l'admin dans la base vierge) ; diapo 5 (connexion, note du journal) → à filmer sur une copie jetable de chaque base.
- **Préparation** : démarrer le serveur sur la base vierge (variable `SUPERMARCHE_DB` vers un fichier qui n'existe pas encore), puis, pour la diapo 5, le redémarrer sur une copie de Jannah Market. Pour la diapo 6, pouvoir arrêter puis relancer le serveur pendant l'enregistrement. Langue de l'interface : français pour la version FR, arabe pour la version AR (bouton « العربية » / « Français » de l'écran de connexion).

### Diapo 1 — `presentation_intro` (card)
**À l'écran** :
1. Carte titre : « Supermarché — le logiciel de votre magasin » ; sous-titre : « Caisse · Stock · Achats · Clients · Rapports · SAV ».
2. En bas : « Français / العربية · Sans Internet ».

**Narration FR** :
> Bienvenue. Ce logiciel gère tout votre magasin : la caisse, les articles, le stock, les achats, les clients et les rapports.
> Il parle français et arabe.
> Et il fonctionne sans Internet.
> Dans cette première vidéo, on voit comment il s'installe et comment on se connecte.

**Narration AR** :
> مرحبًا. هذا البرنامج يسيّر محلّك كلّه: الصندوق، والسلع، والمخزون، والمشتريات، والزبائن، والتقارير.
> يعمل بالفرنسية والعربية.
> ويعمل دون إنترنت.
> في هذا الفيديو الأول نرى كيف يُثبَّت وكيف ندخل إليه.

### Diapo 2 — `postes_reseau_local` (card)
**À l'écran** :
1. Schéma : au centre « PC serveur (la base) », reliés par des traits « réseau du magasin » : « Caisse 1 », « Caisse 2 », « PC du bureau », « Téléphones ».
2. Sous chaque caisse et le bureau : `http://…:3000` ; sous les téléphones : `https://…:3443` et une icône appareil photo.
3. Un nuage « Internet » barré.

**Narration FR** :
> Voici l'installation type.
> Un PC serveur garde toutes les données.
> Les deux caisses et le PC du bureau ouvrent simplement le logiciel à son adresse, sur le réseau du magasin.
> Les téléphones servent à compter le stock en rayon, avec l'appareil photo : ils passent par une adresse sécurisée.
> Rien ne part sur Internet. Si Internet est coupé, vous vendez quand même.
> Le seul poste à garder allumé, c'est le PC serveur.

**Narration AR** :
> هذا هو التركيب المعتاد.
> حاسوب خادم يحفظ كل البيانات.
> الصندوقان وحاسوب المكتب يفتحون البرنامج بعنوان الخادم، عبر شبكة المحل.
> الهواتف تُستعمل لعدّ المخزون في الرفوف بالكاميرا، وتمرّ عبر عنوان آمن.
> لا شيء يخرج إلى الإنترنت. إذا انقطع الإنترنت، تواصل البيع.
> الجهاز الوحيد الذي يجب أن يبقى مشتعلًا هو الحاسوب الخادم.

### Diapo 3 — `assistant_premier_lancement` (app)
**À l'écran** :
1. Base vierge : l'écran « Bienvenue » s'ouvre tout seul. Surligner la phrase « Premier lancement : créez la société, le premier magasin et le compte administrateur. »
2. Remplir « Nom de la société » : Jannah Market ; « Nom du magasin » : Jannah Market Ouled Fayet ; « Votre nom » : Mourad Haddad ; « Identifiant » : admin.
3. Remplir « Mot de passe » et « Confirmer le mot de passe » (mot de passe de démonstration, 6 caractères minimum) ; « Code PIN (4 à 6 chiffres) » : 1234.
4. Surligner la case « Remplir avec des données de démonstration » et son aide ; la laisser **décochée**.
5. Cliquer « Créer et commencer ». Le logiciel s'ouvre, connecté en admin.

**Narration FR** :
> Au tout premier lancement, l'écran Bienvenue apparaît.
> On donne le nom de la société, puis celui du premier magasin.
> Ensuite le compte de l'administrateur : son nom, un identifiant, un mot de passe d'au moins six caractères, et un code PIN de quatre à six chiffres.
> Cette case remplit le logiciel avec des données de démonstration : pratique pour essayer, mais à laisser vide pour un vrai magasin.
> On clique sur Créer et commencer.
> Le logiciel crée la société, le magasin, une première caisse, et nous connecte directement.

**Narration AR** :
> عند التشغيل الأول تظهر شاشة «مرحبًا».
> نكتب «اسم الشركة»، ثم «اسم المحل» الأول.
> بعد ذلك حساب المدير: «اسمك»، و«اسم المستخدم»، و«كلمة المرور» من ستة أحرف على الأقل، و«الرمز السري» من أربعة إلى ستة أرقام.
> هذا الخيار «ملء البرنامج ببيانات تجريبية» مفيد للتجربة، لكن نتركه فارغًا في محل حقيقي.
> ننقر على «إنشاء والبدء».
> ينشئ البرنامج الشركة والمحل وصندوقًا أول، ويُدخلنا مباشرة.

*(modifie les données)*

### Diapo 4 — `ecran_principal` (app)
**À l'écran** :
1. Surligner le menu de gauche : « Caisse », « Articles », « Stock », « Comptage », « Clients », « Fournisseurs », « SAV / Réparations », « Rapports », « Administration ».
2. Surligner la barre du haut : nom du magasin › page ouverte, puis l'avatar « Mon compte ».
3. En bas du menu : cliquer « Mode sombre », puis « Mode clair ».
4. Cliquer « العربية » : l'écran passe en arabe, de droite à gauche ; recliquer « Français ».
5. Cliquer « Réduire le menu » puis « Agrandir le menu ».

**Narration FR** :
> Voici l'écran principal.
> À gauche, le menu. L'administrateur voit tout ; chaque employé ne verra que ce que son rôle permet.
> En haut, le nom du magasin, la page ouverte et votre compte.
> En bas du menu, trois boutons : le mode sombre, la langue, et la taille du menu.
> En un clic, tout passe en arabe, écrit de droite à gauche. Chaque poste garde sa langue.
> Prochaine étape : compléter la société et créer les utilisateurs. On le verra dans la vidéo sur les paramètres.

**Narration AR** :
> هذه هي الشاشة الرئيسية.
> على اليسار القائمة. المدير يرى كل شيء، وكل موظف لا يرى إلا ما يسمح به دوره.
> في الأعلى اسم المحل، والصفحة المفتوحة، وحسابك.
> في أسفل القائمة ثلاثة أزرار: «الوضع الداكن»، واللغة، وحجم القائمة.
> بنقرة واحدة يصبح كل شيء بالعربية، من اليمين إلى اليسار. كل جهاز يحتفظ بلغته.
> الخطوة التالية: إكمال معلومات الشركة وإنشاء المستخدمين. سنراها في فيديو الإعدادات.

### Diapo 5 — `connexion_code_pin` (app)
**À l'écran** :
1. Copie de Jannah Market. Écran « Connexion » : surligner « Qui êtes-vous ? » et les tuiles (nom + rôle) : Amina Cherif, Karim Mansouri, Mourad Haddad, Nadia Belkacem, Samira Boudiaf.
2. Cliquer la tuile « Karim Mansouri ». Taper un code faux (1112) : message « Identifiant, mot de passe ou code PIN incorrect ».
3. Taper 1111 : Karim arrive sur la « Caisse » (sa caisse est déjà ouverte dans la démo).
4. Cliquer le bouton de déconnexion. Cliquer « Connexion avec mot de passe » : surligner « Identifiant » et « Mot de passe » ; revenir avec « Connexion avec code PIN ».

**Narration FR** :
> Chaque matin, on se connecte ici.
> Qui êtes-vous ? Chacun touche sa tuile, puis tape son code PIN, à la souris, au tactile ou au clavier.
> Un code faux est refusé. Après cinq erreurs, le compte est bloqué cinq minutes.
> Karim tape le bon code : il arrive directement à la caisse.
> Le bureau peut aussi se connecter avec un identifiant et un mot de passe.
> Une session qui reste douze heures sans activité se ferme toute seule.

**Narration AR** :
> كل صباح ندخل من هنا.
> «من أنت؟» كل شخص يلمس بطاقته ثم يكتب رمزه السري، بالفأرة أو باللمس أو بلوحة المفاتيح.
> الرمز الخاطئ يُرفض. وبعد خمسة أخطاء يُغلق الحساب خمس دقائق.
> يكتب كريم الرمز الصحيح فيصل مباشرة إلى «الصندوق».
> يمكن للمكتب أيضًا الدخول باسم مستخدم وكلمة مرور: «الدخول بكلمة المرور».
> الجلسة التي تبقى اثنتي عشرة ساعة دون نشاط تُغلق وحدها.

*(modifie les données)* (connexion notée dans le journal)

### Diapo 6 — `serveur_injoignable` (app)
**À l'écran** :
1. Karim connecté sur la caisse. Arrêter le serveur.
2. L'écran affiche « Serveur injoignable » : surligner « Le serveur ne répond pas. Nouvel essai automatique toutes les 3 secondes. » et le bouton « Réessayer ».
3. Relancer le serveur : la caisse revient toute seule, Karim toujours connecté.

**Narration FR** :
> Et si le PC serveur s'éteint ?
> Les postes affichent Serveur injoignable, et réessaient toutes les trois secondes.
> Dès que le serveur revient, chacun retrouve sa page, sans se reconnecter.
> Conseil : branchez le PC serveur sur un onduleur.

**Narration AR** :
> وإذا انطفأ الحاسوب الخادم؟
> تعرض الأجهزة «الخادم غير متاح»، وتعيد المحاولة كل ثلاث ثوانٍ.
> بمجرد عودة الخادم يجد كل واحد صفحته، دون إعادة الدخول.
> نصيحة: صِلوا الحاسوب الخادم بمموّج كهربائي (onduleur).

### Diapo 7 — `presentation_recap` (card)
**À l'écran** :
1. Trois points : « Un PC serveur, des caisses et des téléphones sur le réseau du magasin » · « Premier lancement : société, magasin, admin » · « Connexion par tuile et code PIN ».
2. « Prochaine vidéo : les rôles et les droits ».

**Narration FR** :
> En résumé : un PC serveur, des caisses et des téléphones, sans Internet.
> Un premier lancement en une minute.
> Et une connexion rapide par code PIN.
> Dans la prochaine vidéo, on voit qui a le droit de faire quoi.

**Narration AR** :
> باختصار: حاسوب خادم، وصناديق، وهواتف، دون إنترنت.
> تشغيل أول في دقيقة واحدة.
> ودخول سريع بالرمز السري.
> في الفيديو القادم نرى من يحق له فعل ماذا.

---

## Vidéo 02 — Rôles et droits (durée estimée : 4 min)

- **Objectif** : comprendre les quatre rôles (Admin, Gérant, Caissier, Magasinier), ce que chacun voit, l'approbation par le code PIN du gérant, le tableau des droits et le journal qui garde la trace des approbations.
- **Base de démo** : Jannah Market (`~/.local/share/com.supermarche.app/shops/jannah-market.db`)
- **Connexion** : Karim Mansouri, Caissier, PIN 1111 ; Nadia Belkacem, Magasinier, PIN 3333 ; Samira Boudiaf, Gérant, PIN 2222 (tape son code dans la fenêtre d'approbation) ; Mourad Haddad, Admin, PIN 1234.
- **Données modifiées** : diapo 4 (ligne supprimée avec approbation, notée au journal), diapo 5 (droit « Accorder une remise » du Caissier changé puis remis) → à filmer sur une copie jetable de la base.
- **Préparation** : dans la copie, la session de Karim sur « Caisse 1 » est ouverte (c'est le cas dans la démo) et son ticket en cours est vide. Avoir le code 6131020000955 (Eau minérale Ifri 1,5 L) à scanner.

### Diapo 1 — `roles_intro` (card)
**À l'écran** :
1. Carte titre : « Rôles et droits » ; sous-titre : « Chacun voit et fait ce qui le concerne ».

**Narration FR** :
> Dans un magasin, tout le monde ne fait pas le même travail.
> Le logiciel donne à chaque personne un rôle.
> Le rôle décide ce qu'elle voit, ce qu'elle peut faire, et ce qui demande l'accord d'un responsable.

**Narration AR** :
> في المحل، لا يقوم الجميع بنفس العمل.
> يعطي البرنامج لكل شخص دورًا.
> الدور يحدد ما يراه، وما يمكنه فعله، وما يحتاج موافقة مسؤول.

### Diapo 2 — `quatre_roles` (card)
**À l'écran** :
1. Quatre colonnes avec une icône : « Admin » (tout, réglages, sauvegardes, zakat) · « Gérant » (prix, achats, paiements, rapports, approuve) · « Caissier » (vend, encaisse, clôture) · « Magasinier » (articles, réceptions, stock, inventaires).

**Narration FR** :
> Il y a quatre rôles de base.
> L'Admin a tous les droits : il règle le logiciel, crée les comptes et fait les sauvegardes.
> Le Gérant fait tourner le magasin : prix, commandes, paiements des fournisseurs, rapports. Et il approuve les actions sensibles.
> Le Caissier vend, encaisse et clôture sa caisse.
> Le Magasinier s'occupe de la marchandise : articles, réceptions, stock et inventaires.

**Narration AR** :
> هناك أربعة أدوار أساسية.
> «مدير النظام» لديه كل الصلاحيات: يضبط البرنامج، وينشئ الحسابات، ويقوم بالنسخ الاحتياطي.
> «المسيّر» يدير المحل: الأسعار، والطلبيات، والدفع للموردين، والتقارير. ويوافق على العمليات الحساسة.
> «أمين الصندوق» يبيع، ويحصّل، ويغلق صندوقه.
> «أمين المخزن» يهتم بالسلع: المنتجات، والاستلام، والمخزون، والجرد.

### Diapo 3 — `menus_par_role` (app)
**À l'écran** :
1. Connexion Karim Mansouri (PIN 1111). Surligner son menu : « Caisse », « Articles », « Stock », « Clients », « SAV / Réparations », « Rapports » ; pas de « Fournisseurs ». Ouvrir « Rapports » : un seul onglet, « Rapports Z », avec ses propres clôtures.
2. Déconnexion. Connexion Nadia Belkacem (PIN 3333). Surligner son menu : « Articles », « Stock », « Comptage », « Fournisseurs », « SAV / Réparations » ; pas de « Caisse ».
3. Déconnexion.

**Narration FR** :
> Regardons Karim, caissier.
> Son menu commence par la Caisse. Il voit les articles et le stock, les clients et le SAV.
> Dans les rapports, il ne trouve que ses propres rapports Z. Et pas de fournisseurs.
> Maintenant Nadia, magasinière.
> Pour elle, pas de caisse : elle a les articles, le stock, le comptage et les fournisseurs.
> Le menu s'adapte tout seul au rôle de chacun.

**Narration AR** :
> لننظر إلى كريم، «أمين الصندوق».
> تبدأ قائمته بـ«الصندوق». يرى «المنتجات» و«المخزون» و«الزبائن» وخدمة ما بعد البيع.
> في «التقارير» لا يجد إلا تقارير Z الخاصة به. ولا يرى «الموردون».
> والآن نادية، «أمين المخزن».
> لا صندوق لها: لديها «المنتجات» و«المخزون» و«العدّ» و«الموردون».
> القائمة تتكيف وحدها مع دور كل شخص.

### Diapo 4 — `approbation_code_gerant` (app)
**À l'écran** :
1. Connexion Karim Mansouri (PIN 1111) : écran « Caisse ».
2. Scanner 6131020000955 : ligne « Eau minérale Ifri 1,5 L », 40,00 DA.
3. Ligne choisie, touche Suppr : la fenêtre « Approbation du gérant » s'ouvre. Surligner « Action demandée : Supprimer une ligne du ticket ».
4. Samira tape 2222 dans « Code PIN du gérant », clique « Approuver » : la ligne disparaît.

**Narration FR** :
> Certaines actions demandent l'accord d'un responsable.
> Karim scanne une bouteille d'eau, puis veut supprimer la ligne.
> Pour un caissier, ce droit est réglé sur Approbation.
> La fenêtre Approbation du gérant s'ouvre, avec l'action demandée.
> Samira, la gérante, tape son code PIN sur la caisse de Karim, et clique sur Approuver.
> La ligne est supprimée. Pas besoin de changer d'utilisateur.
> L'accord vaut pour cette seule action, pendant deux minutes.

**Narration AR** :
> بعض العمليات تحتاج موافقة مسؤول.
> يمسح كريم قارورة ماء، ثم يريد حذف السطر.
> بالنسبة لأمين الصندوق، هذه الصلاحية مضبوطة على «بموافقة».
> تُفتح نافذة «موافقة المسير» مع العملية المطلوبة: «حذف سطر من التذكرة».
> تكتب سميرة، المسيّرة، رمزها السري في صندوق كريم، وتنقر «موافقة».
> يُحذف السطر، دون تغيير المستخدم.
> الموافقة صالحة لهذه العملية وحدها، لمدة دقيقتين.

*(modifie les données)*

### Diapo 5 — `tableau_des_droits` (app)
**À l'écran** :
1. Déconnexion ; connexion Mourad Haddad (PIN 1234). « Administration » › « Rôles et droits ».
2. Surligner les colonnes « Admin », « Gérant », « Caissier », « Magasinier » et la note « L'Admin a tous les droits. »
3. Surligner les groupes : « Caisse », « Tiroir et espèces », « Clients », « Stock », « Articles », « Rapports », « Administration ».
4. Ligne « Accorder une remise », colonne Caissier : passer de « Oui » à « Approbation ». Surligner le badge « Modifications non enregistrées ». Cliquer « Enregistrer » : « Enregistré. »
5. Remettre « Oui » et « Enregistrer ».
6. Montrer le champ « Nom du rôle » et le bouton « Nouveau rôle » sans créer.

**Narration FR** :
> Tous ces réglages sont dans Administration, Rôles et droits.
> Une colonne par rôle, une ligne par droit, rangés par groupes : caisse, tiroir, clients, stock, articles, rapports.
> Chaque case vaut Oui, Non ou Approbation.
> Par exemple, pour que les remises des caissiers passent par le gérant, on met Approbation, et on enregistre.
> La colonne Admin est bloquée : l'Admin garde toujours tous les droits.
> On peut aussi créer un nouveau rôle. Il commence avec tout à Non.

**Narration AR** :
> كل هذه الإعدادات في «الإدارة»، ثم «الأدوار والصلاحيات».
> عمود لكل دور، وسطر لكل صلاحية، مرتبة في مجموعات: «الصندوق»، و«الدرج والنقد»، و«الزبائن»، و«المخزون»، و«السلع»، و«التقارير».
> كل خانة قيمتها «نعم» أو «لا» أو «بموافقة».
> مثلًا، لكي تمرّ تخفيضات أمناء الصندوق عبر المسيّر، نختار «بموافقة» في سطر «منح تخفيض»، ثم «حفظ».
> عمود مدير النظام مقفل: «مدير النظام لديه كل الصلاحيات.»
> يمكن أيضًا إنشاء «دور جديد». يبدأ وكل صلاحياته «لا».

*(modifie les données)*

### Diapo 6 — `journal_des_approbations` (app)
**À l'écran** :
1. « Administration » › « Journal d'audit ».
2. Filtre « Approbations » : surligner la ligne « Approbation accordée » de la diapo 4.
3. Filtre « Tout » : surligner la ligne « Ligne supprimée » et sa colonne « Approuvé par » : Samira Boudiaf.

**Narration FR** :
> Et tout est tracé.
> Dans le Journal d'audit, le filtre Approbations montre chaque accord donné ou refusé.
> Ici, la ligne supprimée par Karim, avec dans la colonne Approuvé par : Samira.
> Ce journal ne peut pas être effacé.

**Narration AR** :
> وكل شيء مسجَّل.
> في «سجل التدقيق»، يعرض الفلتر «الموافقات» كل موافقة ممنوحة أو مرفوضة.
> هنا السطر الذي حذفه كريم، وفي عمود «وافق عليها»: سميرة.
> هذا السجل لا يمكن مسحه.

### Diapo 7 — `roles_recap` (card)
**À l'écran** :
1. « 4 rôles » · « Oui / Non / Approbation » · « Code PIN du gérant sur place » · « Tout est dans le journal ».
2. « Prochaine vidéo : les articles ».

**Narration FR** :
> Retenez : quatre rôles, trois valeurs, Oui, Non ou Approbation.
> Le gérant approuve sur place avec son code, et le journal garde tout.
> Prochaine vidéo : les articles.

**Narration AR** :
> تذكّروا: أربعة أدوار، وثلاث قيم: «نعم» أو «لا» أو «بموافقة».
> المسيّر يوافق في عين المكان برمزه، والسجل يحفظ كل شيء.
> الفيديو القادم: السلع.

---

## Vidéo 03 — Les articles (durée estimée : 7 min)

- **Objectif** : montrer comment le magasinier crée tous les types d'articles (simple, avec packs, avec variantes, plafonné, au poids, suivi par lots), range les catégories et marques, importe un fichier Excel, et ce qu'il ne peut pas faire (changer un prix existant).
- **Base de démo** : Jannah Market (`~/.local/share/com.supermarche.app/shops/jannah-market.db`)
- **Connexion** : Nadia Belkacem, Magasinier, PIN 3333 (magasin « Jannah Market Ouled Fayet »). Nadia a « Créer ou modifier un article » et « Importer des articles (Excel) », mais pas « Modifier les prix et listes de prix » : elle donne le prix d'un **nouvel** article, pas celui d'un article existant (montré diapo 11).
- **Données modifiées** : création de la marque « Lipton », de 6 articles (Thé à la menthe Lipton x25, Eau minérale Lalla Khedidja 1,5 L, Jus Ramy 1 L, Huile de table Lesieur, Figues sèches, Raïb Trèfle 1 L) avec stock d'ouverture, import de 2 articles → à filmer sur une copie jetable de la base.
- **Préparation** :
  - Copier la base, ouvrir l'application sur la copie.
  - Préparer sur le bureau le fichier `nouveaux-articles.csv` (séparateur « ; ») :
    ```
    name;category;tva;barcode;sale_price;cost_price;opening_qty
    Pois cassés 500 g;Épicerie / Pâtes, riz et couscous;19;6139990000098;120;90;30
    Fèves sèches 1 kg;Épicerie / Pâtes, riz et couscous;19;6139990000104;280;210;20
    Lentilles corail 500 g;Épicerie / Pâtes, riz et couscous;19;6139990000110;190;140;25
    ```
    La 3ᵉ ligne a une clé EAN fausse exprès ; garder à côté la version corrigée `nouveaux-articles-ok.csv` (code `6139990000111`).
  - Codes-barres à scanner ou taper (valides, inutilisés dans la base) : Thé `6139990000012` ; Eau unité `6139990000029`, pack de 6 `6139990000036`, fardeau de 24 `6139990000043` ; Raïb `6139990000081`.
  - Étiquette de balance pour le test : `2100301012509` (Bananes, 1,25 kg).

### Diapo 1 — `intro_articles` (card)
**À l'écran** :
1. Titre « Les articles », sous-titre « Créer, ranger, importer — Jannah Market ».

**Narration FR** :
> Dans cette vidéo, nous créons des articles avec Nadia, la magasinière de Jannah Market. Article simple, packs, variantes, prix plafonné, vente au poids, lots et dates limites, puis import d'un fichier Excel.

**Narration AR** :
> في هذا الفيديو، ننشئ المنتجات مع نادية، أمينة المخزن في جنة ماركت. منتج بسيط، علب، أنواع، سعر مسقف، بيع بالوزن، حصص وتواريخ صلاحية، ثم استيراد ملف إكسل.

### Diapo 2 — `liste_articles` (app)
**À l'écran** :
1. Menu « Articles » › onglet « Articles », vue liste.
2. Surligner les filtres « Toutes les catégories », « Toutes les marques », la recherche.
3. Taper « Huile » : surligner les badges « 3 variantes » et « Plafonné » sur « Huile Elio ».
4. Effacer, filtrer la catégorie « Fruits et légumes » : surligner le badge « Au poids » sur « Bananes ».
5. Basculer « Vue kanban » puis revenir en « Vue liste ».

**Narration FR** :
> Menu « Articles », onglet « Articles ». On cherche par nom ou par code-barres, et on filtre par catégorie ou par marque. Les petits badges résument l'article : « Huile Elio » a trois variantes et un prix « Plafonné ». Les bananes sont vendues « Au poids ». Les vignettes de la « Vue kanban » montrent la même chose.

**Narration AR** :
> قائمة « المنتجات »، تبويب « المنتجات ». نبحث بالاسم أو بالرمز الشريطي، ونرشّح حسب « الصنف » أو « العلامة ». الشارات الصغيرة تلخّص المنتج: « زيت إليو » له ثلاثة أنواع وسعر « سعر مسقف ». والموز يباع بالوزن.

### Diapo 3 — `categories_marques` (app)
**À l'écran** :
1. Onglet « Catégories et marques ».
2. Montrer l'arbre : « Épicerie / Café et thé ».
3. Partie « Marques » : taper « Lipton » dans « Nouvelle marque », « Enregistrer ».
4. Taper « Cevital » en majuscules « CEVITAL », « Enregistrer » : surligner le refus « Ce nom existe déjà ».

**Narration FR** :
> Avant de créer l'article, on vérifie le rangement. Les catégories forment un arbre : « Café et thé » est sous « Épicerie ». Nadia ajoute la marque « Lipton ». Une marque déjà connue, même écrite en majuscules, est refusée : pas de doublon dans les rapports.

**Narration AR** :
> قبل إنشاء المنتج، نتحقق من الترتيب. الأصناف على شكل شجرة. تضيف نادية العلامة « ليبتون » في « علامة جديدة ». والعلامة الموجودة مسبقًا تُرفض حتى لو كُتبت بحروف كبيرة.

*(modifie les données)*

### Diapo 4 — `article_simple` (app)
**À l'écran** :
1. Onglet « Articles » › « Nouvel article ». Le curseur est dans « Code-barres ».
2. Scanner `6139990000012`, Entrée → « Nom » : « Thé à la menthe Lipton x25 ».
3. « Type » : « Article (stocké) ». « Catégorie » : « Épicerie / Café et thé ».
4. « Prix de vente (DA) » : 180. « Prix d'achat (DA) » : 130. Surligner la « Marge » (hors TVA).
5. « TVA % » : 19 %. « Unité de stock » : « Unité ». « Stock d'ouverture » : 24.
6. Surligner « Entrée : champ suivant · Ctrl+S : enregistrer ». Cliquer « Enregistrer et nouveau ».
7. Surligner « Article enregistré. Vous pouvez en saisir un autre. »

**Narration FR** :
> « Nouvel article ». Le curseur attend le code-barres : on scanne le paquet, puis on tape le nom. La touche Entrée passe au champ suivant. Prix de vente : cent quatre-vingts dinars, toutes taxes comprises. Prix d'achat : cent trente dinars, hors taxe. La marge se calcule toute seule, hors TVA. On choisit la TVA, dix-neuf, neuf ou zéro pour cent, puis le « Stock d'ouverture » : vingt-quatre paquets déjà en rayon. « Enregistrer et nouveau » garde la catégorie et la TVA pour l'article suivant.

**Narration AR** :
> « منتج جديد ». المؤشر ينتظر « الرمز الشريطي »: نمسح العلبة ثم نكتب الاسم. زر الإدخال ينقل إلى الخانة التالية. « سعر البيع »: مئة وثمانون دينارًا بكل الرسوم. « سعر الشراء »: مئة وثلاثون دينارًا دون رسم. « الهامش » يُحسب وحده. نختار الرسم على القيمة المضافة، ثم « المخزون الافتتاحي »: أربع وعشرون علبة. « حفظ وإضافة منتج جديد » يحتفظ بالصنف والرسم للمنتج التالي.

*(modifie les données)*

### Diapo 5 — `doublons` (app)
**À l'écran** :
1. Dans le formulaire vide, taper le code `6131001000011`.
2. Surligner « Code déjà utilisé par « Huile Elio 1 L » » et le bouton « Ouvrir l'article existant ».
3. Effacer, taper le nom « thé à la menthe lipton X25 » : surligner « Un article porte déjà ce nom ».
4. Vider les deux champs.

**Narration FR** :
> Le logiciel évite les doublons. Ce code-barres appartient déjà à « Huile Elio un litre » : on peut ouvrir l'article existant. Même chose pour le nom, sans tenir compte des majuscules ni des accents. Un code n'existe qu'une seule fois dans tout le catalogue.

**Narration AR** :
> البرنامج يمنع التكرار. هذا الرمز مستعمل في « زيت إليو لتر واحد »، ويمكن « فتح المنتج الموجود ». ونفس الشيء للاسم، دون اعتبار الحروف الكبيرة أو العلامات. الرمز موجود مرة واحدة فقط في كل الفهرس.

### Diapo 6 — `packs_contenu_net` (app)
**À l'écran** :
1. Code `6139990000029`, nom « Eau minérale Lalla Khedidja 1,5 L », catégorie « Boissons / Eaux », prix 40, achat 28, stock d'ouverture 120.
2. Cliquer « Plus d'options ». « Marque » : « Lalla Khedidja ».
3. « Contenu net » : taper 1,5 ; surligner l'unité « L » proposée d'après le nom.
4. Section « Codes et packs » : surligner l'aide « Un code par conditionnement… ». « Ajouter un code » : `6139990000036`, « Quantité » 6, « Libellé (pack, fardeau…) » « Pack de 6 ». Encore : `6139990000043`, 24, « Fardeau de 24 ».
5. Ctrl+S → « Article enregistré ».

**Narration FR** :
> Une eau qui se vend à la bouteille, en pack et en fardeau. Dans « Plus d'options », on indique le « Contenu net », un litre et demi : l'étiquette affichera le prix au litre. Puis, dans « Codes et packs », un code par conditionnement : le pack de six et le fardeau de vingt-quatre. En caisse, scanner le fardeau ajoute directement vingt-quatre bouteilles, et le stock baisse d'autant.

**Narration AR** :
> مياه تُباع بالقارورة وبالعلبة وبالرزمة. في « خيارات أخرى » نكتب « المحتوى الصافي »، لتر ونصف: سيُظهر الملصق السعر للتر. ثم في « الرموز والعلب »، رمز لكل تعبئة: علبة من ستة ورزمة من أربع وعشرين. في الصندوق، مسح الرزمة يضيف أربعًا وعشرين قارورة مباشرة.

*(modifie les données)*

### Diapo 7 — `variantes` (app)
**À l'écran** :
1. Onglet « Attributs » : montrer « Parfum » et ses valeurs (Orange, Pêche, Ananas…), surligner « {n} variantes ».
2. Onglet « Articles » › « Nouvel article », nom « Jus Ramy 1 L », catégorie « Boissons / Jus », prix 230.
3. « Plus d'options » › section « Variantes (taille, parfum, contenance…) » : cocher Orange, Pêche, Ananas.
4. « Générer toutes les combinaisons » : 3 lignes apparaissent. Surligner l'aide « Cet article a plusieurs variantes : prix, codes et stock se saisissent dans le tableau des variantes. »
5. Saisir « Stock » 12 sur chaque ligne ; changer le prix de « Ananas » à 240.
6. Ctrl+S → les noms deviennent « Jus Ramy 1 L Orange », etc.

**Narration FR** :
> Un même jus en plusieurs parfums ? On crée un seul article avec des variantes. Les parfums sont définis une fois dans l'onglet « Attributs ». Dans l'article, on coche les parfums vendus, puis « Générer toutes les combinaisons ». Chaque variante a son prix, ses codes et son stock. Son nom est construit tout seul : « Jus Ramy un litre Orange ».

**Narration AR** :
> نفس العصير بعدة نكهات؟ ننشئ منتجًا واحدًا بأنواع. النكهات تُعرّف مرة واحدة في تبويب « الخصائص ». في المنتج نختار النكهات المباعة، ثم « توليد كل التركيبات ». لكل نوع سعره ورموزه ومخزونه، واسمه يُبنى وحده.

*(modifie les données)*

### Diapo 8 — `prix_plafonne` (app)
**À l'écran** :
1. « Nouvel article » « Huile de table Lesieur », catégorie « Épicerie / Huiles », « TVA % » 9 %.
2. « Plus d'options » : « Prix maximum légal (DA) » 160 ; surligner « Produit plafonné : un prix au-dessus est refusé ».
3. Variantes « Contenance » : cocher 1 L et 5 L, « Générer toutes les combinaisons ».
4. Ligne 1 L : prix 155. Ligne 5 L : « Prix max légal » 750, prix 780 → surligner « Au-dessus du prix maximum légal ».
5. Ctrl+S : surligner le refus « Prix au-dessus du prix maximum légal Huile de table Lesieur 5 L ».
6. Corriger le prix 5 L à 740, Ctrl+S → « Article enregistré ».

**Narration FR** :
> Pour un produit à prix réglementé, on saisit le « Prix maximum légal ». Ici cent soixante dinars pour la bouteille d'un litre. La grande bouteille a son propre plafond, dans la colonne « Prix max légal » : sept cent cinquante dinars. Un prix au-dessus est refusé à l'enregistrement. Ce plafond s'applique aussi en caisse et dans les listes de prix.

**Narration AR** :
> للمنتج المسقّف سعره، نكتب « السعر الأقصى القانوني ». هنا مئة وستون دينارًا للتر. والقارورة الكبيرة لها سقفها الخاص في عمود « السعر الأقصى القانوني »: سبعمئة وخمسون دينارًا. السعر الأعلى يُرفض عند الحفظ، وفي الصندوق وفي قوائم الأسعار أيضًا.

*(modifie les données)*

### Diapo 9 — `article_au_poids` (app)
**À l'écran** :
1. « Nouvel article » « Figues sèches », catégorie « Fruits et légumes / Fruits secs et dattes ».
2. « Plus d'options » › cocher « Vendu au poids (balance) » : surligner « Unité de stock » bloquée sur kg et le libellé « Prix au kg (DA) ».
3. Prix au kg 1 200, achat au kg 900. « Code balance » : 00601. « Stock d'ouverture (kg) » : 15.
4. Ctrl+S.
5. Onglet « Balance » : montrer « Préfixe poids » 21, « Préfixe prix » 23, « Prix imprimé en » dinars (champs grisés pour Nadia).
6. « Tester un code » : `2100301012509`, « Tester » → surligner « Bananes : quantité 1.25 ».

**Narration FR** :
> Un article vendu au poids : on coche « Vendu au poids ». L'unité passe en kilo et on saisit le « Prix au kg ». Le « Code balance », cinq chiffres, est le numéro programmé dans la balance. Dans l'onglet « Balance », on voit les préfixes des étiquettes : vingt et un pour le poids, vingt-trois pour le prix. Seul l'administrateur les change. On teste une étiquette : un kilo deux cent cinquante de bananes. La caisse la lira sans redemander le poids.

**Narration AR** :
> منتج يباع بالوزن: نختار « يُباع بالوزن (ميزان) ». الوحدة تصبح الكيلوغرام ونكتب « السعر للكيلوغرام ». « رمز الميزان » من خمسة أرقام. في تبويب « الميزان » نرى « بادئة الوزن » واحد وعشرون و« بادئة السعر » ثلاثة وعشرون، والمدير وحده يغيّرها. نجرّب ملصقًا: كيلوغرام ومئتان وخمسون غرامًا من الموز.

*(modifie les données)*

### Diapo 10 — `lots_dlc` (app)
**À l'écran** :
1. Onglet « Articles » › « Nouvel article » : code `6139990000081`, « Raïb Trèfle 1 L », catégorie « Frais / Produits laitiers », prix 120, achat 95.
2. « Plus d'options » : marque « Trèfle », cocher « Suivi des lots et des DLC ». Surligner aussi « Suivi par numéro de série (IMEI) » et « Garantie (mois) » sans les cocher.
3. Ctrl+S.

**Narration FR** :
> Pour les produits frais, on coche « Suivi des lots et des DLC ». Le numéro de lot et la date limite seront saisis à chaque réception, et le stock suivra les dates. Pour un téléphone, on choisirait plutôt le suivi par numéro de série, avec sa garantie en mois : les deux ne vont pas ensemble.

**Narration AR** :
> للمنتجات الطازجة، نختار « تتبع الحصص وتواريخ الصلاحية ». رقم الحصة وتاريخ الصلاحية يُكتبان عند كل استلام. وللهاتف نختار « تتبع بالرقم التسلسلي » مع « الضمان (بالأشهر) »، ولا يجتمع الاثنان.

*(modifie les données)*

### Diapo 11 — `prix_existant_grise` (app)
**À l'écran** :
1. Rechercher « Huile Elio », ouvrir la fiche, cliquer « Modifier ».
2. Surligner la colonne « Prix de vente (DA) » grisée dans le tableau des variantes.
3. « Retour ».

**Narration FR** :
> Nadia peut créer des articles avec leur premier prix. Mais pour un article déjà enregistré, le prix est grisé : changer un prix demande le droit « Modifier les prix et listes de prix », donné au gérant et à l'administrateur.

**Narration AR** :
> تستطيع نادية إنشاء المنتجات بسعرها الأول. لكن سعر المنتج المسجّل مسبقًا يظهر رماديًا: تغيير السعر يتطلب صلاحية « تعديل الأسعار وقوائم الأسعار »، وهي للمسيّر والمدير.

### Diapo 12 — `import_excel` (app)
**À l'écran** :
1. Onglet « Import » : surligner l'aide (une ligne par variante, import en entier ou pas du tout).
2. « Télécharger le modèle (CSV) » (montrer le fichier téléchargé, sans l'ouvrir longtemps).
3. Choisir `nouveaux-articles.csv`, « Vérifier le fichier ».
4. Surligner « 2 lignes correctes, 1 avec erreurs » et, ligne 4, « Clé de contrôle EAN-13 fausse ». Le bouton d'import est désactivé.
5. Choisir `nouveaux-articles-ok.csv`, « Vérifier le fichier », puis « Importer 3 lignes ».
6. Surligner « Import terminé : 3 articles, 3 variantes ».

**Narration FR** :
> Pour saisir beaucoup d'articles d'un coup, on passe par l'onglet « Import ». On télécharge le modèle, on le remplit dans Excel : une ligne par variante. « Vérifier le fichier » montre les erreurs sans rien enregistrer. Ici, un code-barres a une clé fausse : rien ne sera importé tant qu'il reste une erreur. Une fois corrigé, on importe : trois articles créés, avec leur stock d'ouverture.

**Narration AR** :
> لإدخال منتجات كثيرة دفعة واحدة، نستعمل تبويب « استيراد ». نحمّل النموذج ونملؤه في إكسل: سطر لكل نوع. « فحص الملف » يُظهر الأخطاء دون حفظ شيء. هنا رمز شريطي بمفتاح خاطئ: لا شيء يُستورد ما دام هناك خطأ. بعد التصحيح نستورد ثلاثة منتجات مع مخزونها الافتتاحي.

*(modifie les données)*

### Diapo 13 — `recap_articles` (card)
**À l'écran** :
1. Carte récapitulative : « Code-barres d'abord » · « Plus d'options » · « Variantes et packs » · « Prix maximum légal » · « Au poids : code balance » · « Lots et DLC » · « Import tout ou rien ».

**Narration FR** :
> En résumé : on scanne d'abord, les options sont dans « Plus d'options », les variantes et les packs évitent les doublons, le plafond légal est contrôlé partout, et l'import se fait en entier ou pas du tout. Prochaine vidéo : les étiquettes et la fiche article.

**Narration AR** :
> باختصار: نمسح الرمز أولًا، والخيارات في « خيارات أخرى »، والأنواع والعلب تمنع التكرار، والسعر الأقصى مراقَب في كل مكان، والاستيراد كامل أو لا شيء. الفيديو القادم: الملصقات وبطاقة المنتج.

---

## Vidéo 04 — Étiquettes, codes-barres et fiche article (durée estimée : 5 min)

- **Objectif** : imprimer les étiquettes de rayon (file « À réimprimer », impression à la demande, formats), donner un code-barres interne aux articles qui n'en ont pas, et lire la fiche d'un article.
- **Base de démo** : Jannah Market (`~/.local/share/com.supermarche.app/shops/jannah-market.db`)
- **Connexion** : Samira Boudiaf, Gérant, PIN 2222 (magasin « Jannah Market Ouled Fayet »). Gérant choisi car il change les prix et voit tous les onglets de la fiche (« Ventes », « Achats »). Le magasinier peut aussi imprimer les étiquettes.
- **Données modifiées** : changement du prix de « Lben Hodna 1 L » (110 → 115 DA), contenu net sur « Huile Elio 1 L », création de l'article « Matlouâ maison » et de son code interne, vidage de la file « À réimprimer » → à filmer sur une copie jetable de la base.
- **Préparation** :
  - Copier la base. Sur la base d'origine, la file « À réimprimer » contient déjà « Dentifrice 75 ml » (180 → 190 DA).
  - Installer une imprimante PDF (« Enregistrer au format PDF ») pour filmer la boîte d'impression sans papier, et préparer un PDF d'une feuille « Moyenne » à montrer en gros plan.

### Diapo 1 — `intro_etiquettes` (card)
**À l'écran** :
1. Titre « Étiquettes, codes-barres et fiche article », sous-titre « Jannah Market ».

**Narration FR** :
> Un prix change, une étiquette doit changer en rayon. Voyons comment le logiciel prépare les étiquettes, crée des codes-barres internes, et résume chaque article dans sa fiche.

**Narration AR** :
> عندما يتغيّر السعر، يجب تغيير الملصق على الرف. لنرَ كيف يحضّر البرنامج الملصقات، وينشئ رموزًا داخلية، ويلخّص كل منتج في بطاقته.

### Diapo 2 — `changer_un_prix` (app)
**À l'écran** :
1. « Articles » › « Articles », chercher « Lben », ouvrir la fiche, « Modifier ».
2. « Prix de vente (DA) » : 110 → 115. Ctrl+S → « Article enregistré ».
3. « Retour » : surligner le badge « Étiquette à réimprimer » dans la fiche.

**Narration FR** :
> Samira, la gérante, change le prix du lben : cent quinze dinars au lieu de cent dix. Dès l'enregistrement, la fiche affiche « Étiquette à réimprimer » : l'ancienne étiquette en rayon n'est plus juste.

**Narration AR** :
> سميرة، المسيّرة، تغيّر سعر اللبن: مئة وخمسة عشر دينارًا بدل مئة وعشرة. بعد الحفظ تُظهر البطاقة « ملصق يجب إعادة طباعته ».

*(modifie les données)*

### Diapo 3 — `file_a_reimprimer` (app)
**À l'écran** :
1. Onglet « Étiquettes ». Bloc « Format des étiquettes » : survoler « Petite », « Moyenne », « Grande » (tailles et nombre par feuille A4). Choisir « Moyenne ».
2. Bloc « À réimprimer » : surligner l'aide « Prix changé ou nouvel article depuis la dernière étiquette, dans ce magasin. »
3. Surligner les lignes « Dentifrice 75 ml » (180 → 190) et « Lben Hodna 1 L » (110 → 115), et la colonne « Rayon ».
4. « Imprimer la sélection (2) » → boîte d'impression (PDF) → montrer la feuille A4 en gros plan.
5. Question « Les étiquettes sont-elles posées ? (2) » → OK. Surligner « 2 étiquette(s) retirée(s) de la liste. » puis « Toutes les étiquettes sont à jour. »

**Narration FR** :
> Onglet « Étiquettes ». On choisit le format : petite pour le bord de rayon, moyenne pour l'usage courant, grande pour un présentoir. La liste « À réimprimer » contient chaque prix changé et chaque nouvel article, triés par rayon, avec l'ancien et le nouveau prix. « Imprimer la sélection », puis on pose les étiquettes. On répond OK à la question : la liste se vide.

**Narration AR** :
> تبويب « الملصقات ». نختار « حجم الملصقات »: صغير لحافة الرف، متوسط للاستعمال العادي، كبير للعروض. قائمة « للطباعة من جديد » فيها كل سعر تغيّر وكل منتج جديد، مرتبة حسب الرف. « طباعة المحدد »، ثم نضع الملصقات ونجيب بموافق: تُفرغ القائمة.

*(modifie les données)*

### Diapo 4 — `contenu_etiquette` (app)
**À l'écran** :
1. Gros plan sur une étiquette moyenne du PDF : surligner nom français, nom arabe, prix, code-barres EAN-13, marque, rayon.
2. « Articles » › « Huile Elio » › « Modifier » : dans le tableau des variantes, colonne « Contenu net » de la ligne 1 L : 1, unité « L ». Ctrl+S.
3. « Étiquettes » › « Choisir des articles » : chercher « Huile Elio », « Ajouter » la 1 L, « Imprimer la liste » : surligner « 125,00 DA / l » sous le prix.

**Narration FR** :
> Sur l'étiquette : le nom en français et en arabe, le prix du magasin, le code-barres, la marque et le rayon. Si l'on indique le contenu net, ici un litre, l'étiquette ajoute le prix au litre. Pour un article au poids, elle affiche le prix au kilo.

**Narration AR** :
> على الملصق: الاسم بالفرنسية والعربية، سعر المحل، الرمز الشريطي، العلامة والرف. وإذا كتبنا « المحتوى الصافي »، هنا لتر واحد، يضيف الملصق السعر للتر. ولمنتج يباع بالوزن، يُظهر السعر للكيلوغرام.

*(modifie les données)*

### Diapo 5 — `impression_a_la_demande` (app)
**À l'écran** :
1. « Choisir des articles » : champ « Rayon (ex. R3) » : R3 → la liste des articles des rayons R3-E1, R3-E2, R3-E3.
2. « Tout ajouter (n) ». Sur une ligne, mettre « Copies » à 3.
3. Format « Grande ». « Imprimer la liste » (PDF).
4. « Vider ».

**Narration FR** :
> Pour refaire tout un rayon, on utilise « Choisir des articles ». On tape le rayon, R3 : tous ses emplacements apparaissent. « Tout ajouter », on règle le nombre de copies, puis « Imprimer la liste ». Cette impression ne touche pas la liste « À réimprimer ».

**Narration AR** :
> لإعادة رف كامل، نستعمل « اختيار منتجات ». نكتب الرف R3 فتظهر كل مواضعه. نضيف الكل، ونحدد عدد « النسخ »، ثم « طباعة القائمة ». هذه الطباعة لا تغيّر قائمة « للطباعة من جديد ».

### Diapo 6 — `code_interne` (app)
**À l'écran** :
1. « Articles » › « Nouvel article » : sans code-barres, nom « Matlouâ maison », catégorie « Frais / Boulangerie », prix 30. « Enregistrer ».
2. « Étiquettes » : bloc « Articles sans code-barres (1) » ; surligner l'aide « Ces articles ne peuvent pas être scannés… ».
3. « Créer les codes internes (1) » → surligner « 1 code(s) créé(s). Les articles sont dans la liste « À réimprimer ». »
4. Ouvrir la fiche « Matlouâ maison » : surligner le code qui commence par 20 dans « Variantes et codes ».
5. (Mention) Dans le formulaire, section « Codes et packs », le bouton « Code interne » fait la même chose pour un seul article.

**Narration FR** :
> Le matlouâ fait maison n'a pas de code-barres : impossible de le scanner. Dans « Étiquettes », le bloc « Articles sans code-barres » le signale. « Créer les codes internes » lui donne un code EAN treize qui commence par vingt, réservé au magasin et différent des codes de la balance. Il passe dans la liste « À réimprimer » : il suffit d'imprimer son étiquette et de la coller sur le panier.

**Narration AR** :
> المطلوع المنزلي ليس له رمز شريطي، فلا يمكن مسحه. في « الملصقات » يظهر في « منتجات بدون رمز شريطي ». « إنشاء الرموز الداخلية » يعطيه رمزًا يبدأ بعشرين، خاصًا بالمحل ومختلفًا عن رموز الميزان. ثم يدخل قائمة « للطباعة من جديد ».

*(modifie les données)*

### Diapo 7 — `fiche_apercu` (app)
**À l'écran** :
1. « Articles » › ouvrir « Yaourt aromatisé Soummam 110 g ».
2. Onglet « Aperçu » : surligner « Prix de vente », « Coût moyen HT » (marge), « Stock » et « ≈ n jours de vente », « Ventes 30 jours », « Marge 30 jours », « Dernière vente », « Dernier achat ».
3. Faire défiler : « Ventes par mois (TTC) », « Stock par magasin » (« Rayon », « Dernier comptage », « Minimum »), « Variantes et codes », « Promotions en cours » (3 pour 2 Soummam).
4. Choix « Variante » : passer de « Toutes les variantes » à « Fraise ».

**Narration FR** :
> Cliquer sur un article ouvre sa fiche. L'« Aperçu » répond aux questions du quotidien : à quel prix, quelle marge, combien en stock et pour combien de jours de vente. On y voit aussi les ventes des douze derniers mois, le rayon, le dernier comptage, les codes de chaque variante et les promotions en cours. Le choix « Variante » limite la fiche à un seul parfum.

**Narration AR** :
> النقر على منتج يفتح بطاقته. « نظرة عامة » تجيب عن أسئلة كل يوم: بأي سعر، أي هامش، كم في المخزون ولكم يوم بيع. ونرى أيضًا مبيعات الأشهر الأخيرة، الرف، آخر جرد، رموز كل نوع و« العروض الجارية ». واختيار « النوع » يحصر البطاقة في نكهة واحدة.

### Diapo 8 — `fiche_onglets` (app)
**À l'écran** :
1. Onglet « Ventes » : tableau par mois (« CA TTC », « CA HT », « Coût », « Marge »).
2. Onglet « Achats » : « Fournisseurs », « Évolution du coût d'achat », « Achats reçus ».
3. Ouvrir la fiche « Lben Hodna 1 L » › onglet « Prix » : surligner la ligne 110 → 115, « Origine » « Fiche article », utilisateur Samira.
4. Onglet « Mouvements » : la liste des mouvements de stock.
5. Surligner le bouton « Modifier » en haut.

**Narration FR** :
> Les autres onglets détaillent. « Ventes » : chiffre d'affaires et marge mois par mois. « Achats » : les fournisseurs, l'évolution du coût et chaque facture reçue. « Prix » : l'historique des changements de prix, avec qui et d'où ; on retrouve le changement fait par Samira. « Mouvements » : chaque entrée et sortie de stock. Le caissier et le magasinier voient une fiche réduite, sans les ventes ni les marges.

**Narration AR** :
> التبويبات الأخرى تفصّل. « المبيعات »: رقم الأعمال والهامش شهرًا بشهر. « المشتريات »: الموردون وتطور التكلفة وكل فاتورة. « الأسعار »: تاريخ تغييرات السعر، من غيّره ومن أين؛ نجد التغيير الذي قامت به سميرة. « الحركات »: كل دخول وخروج. أمين المخزن والصندوق يرون بطاقة مختصرة دون المبيعات والهوامش.

### Diapo 9 — `recap_etiquettes` (card)
**À l'écran** :
1. Carte récapitulative : « Prix changé → À réimprimer » · « Imprimer, poser, OK » · « Choisir des articles par rayon » · « Code interne pour les articles sans code » · « Fiche : Aperçu, Ventes, Achats, Prix, Mouvements ».

**Narration FR** :
> En résumé : chaque prix changé ou nouvel article attend dans « À réimprimer ». On imprime, on pose, on confirme. Les articles sans code reçoivent un code interne. Et la fiche article réunit prix, marge, stock, ventes et achats sur un seul écran.

**Narration AR** :
> باختصار: كل سعر تغيّر وكل منتج جديد ينتظر في « للطباعة من جديد ». نطبع، نضع، ثم نؤكد. المنتجات بدون رمز تأخذ « رمز داخلي ». وبطاقة المنتج تجمع السعر والهامش والمخزون والمبيعات والمشتريات في شاشة واحدة.

---

## Vidéo 05 — La caisse : vendre (durée estimée : 6 min)

- **Objectif** : montrer une journée de vente au comptoir : scanner, étiquette de balance, pesée, quantité, remise, prix, suppression avec le code du gérant, client fidèle et paiement en points + espèces avec droit de timbre, attente d'un ticket, vente à crédit au-delà du plafond, remboursement sur le carnet.
- **Base de démo** : Jannah Market (`~/.local/share/com.supermarche.app/shops/jannah-market.db`)
- **Connexion** : Karim Mansouri, Caissier, PIN 1111 ; approbations par Samira Boudiaf, Gérant, PIN 2222
- **Données modifiées** : ventes, suppression de ligne, ticket en attente, vente à crédit, remboursement → à filmer sur une copie jetable de la base
- **Préparation** :
  - La base de démo a déjà une session ouverte de Karim sur « Caisse 1 » (fond 10 000 DA, ouverte à 08:00) : après la connexion, l'écran de vente s'affiche directement (l'ouverture est montrée dans la vidéo 06).
  - La promotion « -10 % sur le café » court jusqu'au 24/12/2026 : après cette date, le café est à 400 DA et les totaux dits ci-dessous changent.
  - Imprimante : décocher l'impression ou avoir une imprimante PDF, la case « Ticket auto » est cochée par défaut sur la caisse (la fenêtre d'impression s'ouvre après chaque paiement ; la fermer avec Échap).
  - Douchette ou saisie des codes au clavier : 6131009000419 (Café moulu Facto 250 g), 2100201004505 (étiquette balance Olives vertes 0,450 kg), 6131013000641 (Lait UHT Candia 1 L Entier), 6131020000955 (Eau minérale Ifri 1,5 L), 6131009000426 (Café moulu Facto 500 g), carte de fidélité 2990000000224 (Naima Guerroudj).

### Diapo 1 — `intro_caisse_vendre` (card)
**À l'écran** :
1. Titre « La caisse : vendre », sous-titre « Jannah Market · Karim, caissier ».

**Narration FR** :
> Dans cette vidéo, nous tenons la caisse avec Karim, caissier chez Jannah Market. Nous allons scanner, peser, accorder une remise, encaisser un client fidèle, vendre à crédit et faire un retour.

**Narration AR** :
> في هذا الفيديو نعمل على الصندوق مع كريم، أمين الصندوق في جنة ماركت. سنمسح المنتجات، ونزنها، ونمنح تخفيضًا، ونستقبل زبونًا وفيًا، ونبيع بالكريدي، ونقوم بإرجاع.

### Diapo 2 — `ecran_de_vente` (app)
**À l'écran** :
1. Écran de connexion : clic sur « Karim Mansouri », taper 1111.
2. Menu « Caisse » : l'écran de vente s'ouvre. Surligner la barre « Caisse 1 · Karim Mansouri · depuis 08:00 ».
3. Surligner le champ « Scanner ou chercher (3*code pour 3 articles)… », puis le panneau de droite « À payer », « Client de passage » et les boutons F9 à F8.
4. Surligner la ligne des raccourcis sous le ticket.

**Narration FR** :
> Karim se connecte avec son code. Sa caisse est déjà ouverte depuis huit heures, l'écran de vente s'affiche. Au centre, le champ de scan. À droite, le montant à payer, le client, et les gros boutons. Chaque bouton a sa touche de fonction, rappelée en bas de l'écran : Karim travaille sans souris.

**Narration AR** :
> يدخل كريم برمزه السري. صندوقه مفتوح منذ الساعة الثامنة، فتظهر شاشة البيع مباشرة. في الوسط خانة المسح. على اليمين «المبلغ المطلوب» و«الزبون» والأزرار الكبيرة. لكل زر مفتاح وظيفة مكتوب أسفل الشاشة، فيعمل كريم دون فأرة.

### Diapo 3 — `scanner_et_balance` (app)
**À l'écran** :
1. Scanner 6131009000419 deux fois : une seule ligne « Café moulu Facto 250 g », Qté 2, badge « -10 % sur le café », total 720,00 DA. Surligner le prix barré et le badge.
2. Scanner l'étiquette 2100201004505 : ligne « Olives vertes », 0,450 kg, 270,00 DA. Surligner le poids grisé.
3. Taper « tomat » dans le champ, la liste s'ouvre ; ↓ sur « Tomates », Entrée.
4. Fenêtre « Pesée » : taper 1,250, surligner « Prix au kg » 120,00 DA × 1,250 = « Total de la ligne » 150,00 DA, « Valider ».

**Narration FR** :
> Karim scanne deux paquets de café. Ils vont sur la même ligne, et la promotion moins dix pour cent s'applique toute seule : sept cent vingt dinars. Il scanne ensuite l'étiquette imprimée par la balance du rayon olives : quatre cent cinquante grammes, deux cent soixante-dix dinars. Le poids vient de l'étiquette, il ne se change pas. Pour les tomates, il n'y a pas d'étiquette. Karim tape « tomat », choisit « Tomates » avec les flèches, et la fenêtre « Pesée » s'ouvre. Il pèse et tape un virgule deux cent cinquante. Le total de la ligne s'affiche : cent cinquante dinars.

**Narration AR** :
> يمسح كريم علبتين من القهوة. تذهبان في نفس السطر، ويُطبَّق التخفيض بعشرة في المائة تلقائيًا: سبعمائة وعشرون دينارًا. ثم يمسح الملصق الذي طبعه ميزان قسم الزيتون: أربعمائة وخمسون غرامًا، بمائتين وسبعين دينارًا. الوزن يأتي من الملصق ولا يُغيَّر. أما الطماطم فليس لها ملصق. يكتب كريم «tomat»، ويختار بالأسهم، فتُفتح نافذة «الوزن». يزن ويكتب واحد فاصلة مائتين وخمسين، فيظهر «مجموع السطر»: مائة وخمسون دينارًا.

*(modifie les données)*

### Diapo 4 — `remise_et_prix` (app)
**À l'écran** :
1. Cliquer la ligne « Olives vertes », F3 : fenêtre « Remise sur la ligne (DA) », taper 20, Entrée. Surligner « − 20,00 DA » dans la colonne « Remise ».
2. Scanner 6131013000641 (Lait UHT Candia 1 L Entier, 160,00 DA).
3. F5 : fenêtre « Nouveau prix unitaire (DA) », taper 150, Entrée.
4. La fenêtre « Approbation du gérant » s'ouvre : surligner « Action demandée : Modifier un prix en caisse ». Samira tape 2222.
5. Surligner le prix 150,00 DA et l'ancien prix barré 160,00 DA.

**Narration FR** :
> Le client signale un pot d'olives abîmé : Karim fait F3 et accorde vingt dinars de remise sur la ligne. Pour un caissier, la remise est permise sans demander. Ensuite, le lait est affiché cent cinquante dinars en rayon : Karim fait F5 et tape le nouveau prix. Changer un prix demande l'accord d'un responsable. La fenêtre « Approbation du gérant » s'ouvre, Samira tape son code. Le nouveau prix s'affiche, l'ancien reste barré à côté.

**Narration AR** :
> يلاحظ الزبون علبة زيتون متضررة: يضغط كريم F3 ويمنح «تخفيض على السطر» بعشرين دينارًا. التخفيض مسموح لأمين الصندوق دون طلب. ثم يجد أن الحليب معروض في الرف بمائة وخمسين دينارًا: يضغط F5 ويكتب السعر الجديد. «تغيير السعر في الصندوق» يحتاج موافقة مسؤول. تُفتح نافذة «موافقة المسير» وتكتب سميرة رمزها. يظهر السعر الجديد، والسعر القديم مشطوب بجانبه.

*(modifie les données)*

### Diapo 5 — `supprimer_une_ligne` (app)
**À l'écran** :
1. Scanner 6131020000955 (Eau minérale Ifri 1,5 L) : nouvelle ligne.
2. La ligne est choisie : touche Suppr.
3. Fenêtre « Approbation du gérant », « Action demandée : Supprimer une ligne du ticket » ; Samira tape 2222. La ligne disparaît.

**Narration FR** :
> Une bouteille d'eau a été scannée par erreur. Karim appuie sur la touche Suppr. Supprimer une ligne demande aussi le code du gérant, et à chaque fois : un seul accord n'ouvre pas tout le ticket. Samira valide, la ligne disparaît. Les lignes supprimées seront comptées dans le rapport Z.

**Narration AR** :
> مُسحت قارورة ماء بالخطأ. يضغط كريم على مفتاح الحذف. «حذف سطر من التذكرة» يحتاج أيضًا رمز المسير، وفي كل مرة: موافقة واحدة لا تفتح التذكرة كلها. توافق سميرة فيختفي السطر. الأسطر المحذوفة تُحسب في تقرير Z.

*(modifie les données)*

### Diapo 6 — `client_fidele_et_paiement` (app)
**À l'écran** :
1. Scanner la carte 2990000000224 : message « Client : Naima Guerroudj ». Surligner le bouton client : « Doit … · plafond 15 000,00 DA · 2807 points ».
2. F9 : fenêtre « Paiement ». Surligner les modes F2 « Espèces » à F8 « Points ».
3. F8 « Points » : surligner « 2807 points disponibles, soit 2 807,00 DA au plus ». Taper 500, Entrée (« Ajouter »).
4. Surligner « Reste en espèces » 770,00 DA, « Droit de timbre » + 8,00 DA, « À encaisser en espèces » 778,00 DA.
5. Taper 1000 dans « Reçu du client (DA) » : « Rendu » 222,00 DA. F9.
6. Message « Ticket n° … — total … », grand « Rendu ». Fermer la fenêtre d'impression.

**Narration FR** :
> La cliente tend sa carte de fidélité. Karim la scanne dans le même champ : Naima est choisie, avec sa dette, son plafond et ses points. F9 ouvre le paiement. Les modes ont chacun leur touche : espèces, carte CIB, Edahabia, BaridiMob, crédit, bon d'achat, points. Naima paie cinq cents dinars en points. Le reste, sept cent soixante-dix dinars, se paie en espèces. Le droit de timbre s'ajoute seulement à la part en espèces : un dinar par tranche de cent dinars, ici huit dinars. Naima donne mille dinars, le rendu s'affiche : deux cent vingt-deux dinars. F9 valide, et le ticket s'imprime.

**Narration AR** :
> تقدّم الزبونة بطاقة الوفاء. يمسحها كريم في نفس الخانة، فتُختار نعيمة مع دينها وسقفها ونقاطها. يفتح F9 نافذة «الدفع». لكل طريقة مفتاحها: «نقدًا»، «بطاقة CIB»، «الذهبية»، «بريدي موب»، «كريدي»، «قسيمة شراء»، «نقاط». تدفع نعيمة خمسمائة دينار بالنقاط. والباقي، سبعمائة وسبعون دينارًا، يُدفع نقدًا. «حق الطابع» يُضاف فقط على الجزء النقدي: دينار عن كل مائة دينار، أي ثمانية دنانير هنا. تعطي نعيمة ألف دينار، فيظهر «الباقي»: مائتان واثنان وعشرون دينارًا. يؤكد F9 وتُطبع التذكرة.

*(modifie les données)*

### Diapo 7 — `ticket_en_attente` (app)
**À l'écran** :
1. Scanner 6131009000419 (café) : nouveau ticket d'une ligne.
2. F7 « Mettre en attente » : l'écran se vide.
3. F8 « Tickets en attente » : surligner la ligne « heure · Client de passage », « 1 article(s) (1 ligne(s)) · Karim Mansouri ». Clic : le ticket revient.

**Narration FR** :
> Un client a oublié un article et repart en rayon. Karim ne le fait pas attendre : F7 met le ticket en attente, et il sert la personne suivante. Au retour du client, F8 affiche les tickets en attente de cette caisse. Un clic, et le ticket revient avec ses lignes, ses remises et son client.

**Narration AR** :
> نسي زبون منتجًا وعاد إلى الرفوف. لا يجعله كريم ينتظر: يضغط F7 «تعليق التذكرة» ويخدم الشخص التالي. عند عودة الزبون، يعرض F8 «التذاكر المعلقة» لهذا الصندوق. بنقرة واحدة تعود التذكرة بأسطرها وتخفيضاتها وزبونها.

*(modifie les données)*

### Diapo 8 — `vente_a_credit` (app)
**À l'écran** :
1. Cliquer « Annuler le ticket », « Valider », PIN 2222 de Samira (le ticket repris est vidé).
2. F4 : fenêtre « Client », taper « Amel » : surligner « Amel Bensalem » et le badge « Plafond dépassé ». Clic.
3. Scanner 6131009000426 (Café moulu Facto 500 g) : 702,00 DA avec la promotion.
4. F9, puis F6 « Crédit » : surligner le bandeau « Doit déjà 15 599,44 DA · plafond 15 000,00 DA · plafond dépassé, le code du gérant sera demandé ».
5. Entrée (« Ajouter »), puis F9. Fenêtre « Approbation du gérant », « Action demandée : Dépasser le plafond de crédit » ; Samira tape 2222. Ticket enregistré.

**Narration FR** :
> Le client ne reprend finalement rien : Karim annule le ticket, avec l'accord de Samira. Arrive Amel, qui achète au carnet. F4, Karim tape son nom : le badge rouge « Plafond dépassé » prévient déjà. Il scanne un café de cinq cents grammes, ouvre le paiement et choisit Crédit avec F6. Le bandeau rappelle la dette et le plafond. Dépasser le plafond demande le gérant : Samira tape son code, la vente passe sur le carnet d'Amel.

**Narration AR** :
> في النهاية لا يأخذ الزبون شيئًا: يلغي كريم التذكرة بموافقة سميرة. تأتي أمل التي تشتري بالدفتر. يضغط F4 ويكتب اسمها: الشارة الحمراء «تجاوز السقف» تنبّه مسبقًا. يمسح قهوة خمسمائة غرام، ويفتح الدفع ويختار «كريدي» بـ F6. يذكّر الشريط بالدين والسقف. «تجاوز سقف الدين» يحتاج المسير: تكتب سميرة رمزها، فتُسجَّل العملية في دفتر أمل.

*(modifie les données)*

### Diapo 9 — `remboursement` (app)
**À l'écran** :
1. Bouton « Remboursement » de la barre. Dans « Derniers tickets », cliquer le ticket d'Amel (702,00 DA).
2. Surligner les colonnes « Remboursable » et « À rendre » ; cliquer « Tout ».
3. Surligner l'aide « Ticket payé en partie à crédit : la part à crédit est d'abord retirée du carnet de Amel Bensalem, le reste est rendu en espèces. »
4. Cliquer « Rembourser (carnet d'abord) · 702,00 DA » ; Samira tape 2222 (« Rembourser un ticket »).
5. Message « Retour n° … enregistré : 702,00 DA retirés du carnet ».

**Narration FR** :
> Amel revient : elle avait déjà du café. Karim ouvre Remboursement et choisit son ticket dans les derniers tickets. Il clique « Tout ». Le ticket avait été payé à crédit : le remboursement va sur son carnet, sa dette baisse. Rembourser demande le code du gérant. Le paquet revient en stock, et le message dit où est allé l'argent.

**Narration AR** :
> تعود أمل: كان لديها قهوة. يفتح كريم «إرجاع» ويختار تذكرتها من «آخر التذاكر». ينقر «الكل». التذكرة دُفعت بالكريدي، لذلك يذهب الإرجاع إلى دفترها وينقص دينها. «استرجاع تذكرة» يحتاج رمز المسير. تعود العلبة إلى المخزون، وتقول الرسالة أين ذهب المال.

*(modifie les données)*

### Diapo 10 — `recap_caisse_vendre` (card)
**À l'écran** :
1. Liste : « Scanner, 3*code, étiquettes de balance, Pesée » · « F3 Remise, F5 Prix, Suppr » · « Code du gérant pour les actions sensibles » · « F9 Paiement : 7 modes, droit de timbre sur les espèces » · « F7 / F8 attente » · « Crédit et plafond » · « Remboursement ».

**Narration FR** :
> En résumé : on scanne, on pèse, on encaisse au clavier. Les actions sensibles, comme un prix changé, une ligne supprimée ou un remboursement, demandent le code d'un responsable et restent dans le journal. Dans la prochaine vidéo, Karim clôture sa caisse.

**Narration AR** :
> باختصار: نمسح ونزن ونحصّل بلوحة المفاتيح. العمليات الحساسة، مثل تغيير سعر أو حذف سطر أو إرجاع، تحتاج رمز مسؤول وتبقى مسجلة. في الفيديو القادم، يغلق كريم صندوقه.

---

## Vidéo 06 — Clôture de caisse et rapport Z (durée estimée : 5 min)

- **Objectif** : montrer la fin de journée : sortie d'argent, ouverture du tiroir, rapport X, clôture à l'aveugle avec un écart approuvé par le gérant, rapport Z, nouvelle ouverture avec fond de caisse, puis reprise de la caisse par une autre caissière.
- **Base de démo** : Jannah Market (`~/.local/share/com.supermarche.app/shops/jannah-market.db`)
- **Connexion** : Karim Mansouri, Caissier, PIN 1111 ; Amina Cherif, Caissier, PIN 4444 (reprise) ; approbations par Samira Boudiaf, Gérant, PIN 2222
- **Données modifiées** : sortie d'argent, ouverture du tiroir, clôture et Z, ouverture de session, reprise → à filmer sur une copie jetable de la base
- **Préparation** :
  - Partir d'une copie neuve de la base (pas celle de la vidéo 05) : la session de Karim sur « Caisse 1 » (fond 10 000 DA, 13 tickets) attend 17 097,56 DA dans le tiroir. Après la sortie de 1 500 DA de la diapo 2, l'attendu est 15 597,56 DA ; le comptage de la diapo 5 (15 000 DA) donne un écart de − 597,56 DA. Si la base a changé, recalculer et garder un écart de plus de 200 DA.
  - Fermer la fenêtre d'impression du système avec Échap quand elle s'ouvre.

### Diapo 1 — `intro_cloture_z` (card)
**À l'écran** :
1. Titre « Clôture de caisse et rapport Z », sous-titre « Jannah Market · Karim, Amina, Samira ».

**Narration FR** :
> Fin de journée chez Jannah Market. Karim sort de l'argent pour une dépense, consulte son rapport X, compte son tiroir et clôture. Puis Amina reprend une caisse restée ouverte.

**Narration AR** :
> نهاية اليوم في جنة ماركت. يُخرج كريم مالًا لمصروف، ويطّلع على تقرير X، ويحسب درجه ويغلق. ثم تستلم أمينة صندوقًا بقي مفتوحًا.

### Diapo 2 — `sortie_d_argent` (app)
**À l'écran** :
1. Connexion Karim (1111), menu « Caisse ».
2. Bouton « Entrée / sortie » : choisir « Sortie », « Montant (DA) » 1500, « Motif » « Achat sacs ». « Valider ».
3. Fenêtre « Approbation du gérant », « Action demandée : Entrée ou sortie d'espèces » ; Samira tape 2222. Message « Enregistré ».

**Narration FR** :
> Karim a payé des sacs avec l'argent du tiroir. Il l'enregistre : Entrée, sortie, il choisit Sortie, tape mille cinq cents dinars et le motif. Le motif est obligatoire. Pour un caissier, toute entrée ou sortie d'argent demande le code du gérant. Samira valide. Cette sortie sera déduite de l'argent attendu.

**Narration AR** :
> دفع كريم ثمن أكياس من مال الدرج. يسجّل ذلك: «إدخال / إخراج»، يختار «إخراج»، ويكتب ألفًا وخمسمائة دينار و«السبب». السبب إجباري. لأمين الصندوق، كل إدخال أو إخراج للمال يحتاج رمز المسير. توافق سميرة. يُطرح هذا الإخراج من المال المنتظر.

*(modifie les données)*

### Diapo 3 — `ouvrir_le_tiroir` (app)
**À l'écran** :
1. Bouton « Ouvrir le tiroir ».
2. Fenêtre « Approbation du gérant », « Action demandée : Ouvrir le tiroir-caisse » ; Samira tape 2222. Message « Tiroir ouvert ».

**Narration FR** :
> Un client demande de la monnaie. Ouvrir le tiroir sans vente demande aussi le gérant. Chaque ouverture est comptée dans les rapports X et Z.

**Narration AR** :
> يطلب زبون صرف نقود. «فتح الدرج» بدون بيع يحتاج أيضًا المسير. كل فتح يُحسب في تقريري X وZ.

*(modifie les données)*

### Diapo 4 — `rapport_x` (app)
**À l'écran** :
1. Bouton « Rapport X » : fenêtre « Rapport X (caisse ouverte) ».
2. Surligner « Tickets », « Ventes », « Total net », « Droit de timbre », « Lignes supprimées », « Ouvertures du tiroir sans vente ».
3. Surligner « Par mode de paiement », puis le bloc « Tiroir-caisse » : « Fond de caisse », « Espèces », « Sortie » − 1 500,00 DA. Montrer qu'il n'y a pas de ligne « Attendu ».
4. Fermer avec Échap.

**Narration FR** :
> Le rapport X montre l'état de la caisse sans la fermer : nombre de tickets, ventes, remises, droit de timbre, lignes supprimées, ouvertures du tiroir, et le total par mode de paiement. En bas, le tiroir : fond de caisse, espèces encaissées, sortie. Le caissier ne voit pas l'argent attendu : il comptera à l'aveugle.

**Narration AR** :
> يعرض «تقرير X» حالة الصندوق دون إغلاقه: عدد التذاكر، والمبيعات، والتخفيضات، و«حق الطابع»، والأسطر المحذوفة، وفتح الدرج، والمجموع «حسب طريقة الدفع». في الأسفل «درج النقود»: «رصيد الافتتاح»، والنقود المحصّلة، والإخراج. لا يرى أمين الصندوق المبلغ المنتظر: سيحسب دون أن يعرفه.

### Diapo 5 — `cloture_a_l_aveugle` (app)
**À l'écran** :
1. Bouton « Clôturer la caisse » : fenêtre « Clôture de la caisse ». Surligner la phrase « Le montant attendu s'affiche après la clôture. »
2. Taper 7 sur la ligne 2 000,00 DA, Entrée, 1 sur 1 000,00 DA, Entrée jusqu'au bas. Surligner « Total compté » 15 000,00 DA.
3. « Clôturer et éditer le Z ».
4. Fenêtre « Approbation du gérant », « Action demandée : Clôturer la caisse avec un écart » ; Samira tape 2222.

**Narration FR** :
> Karim clôture. Il compte son tiroir billet par billet : sept billets de deux mille, un billet de mille. La touche Entrée passe à la coupure suivante. Total compté : quinze mille dinars. Il clique « Clôturer et éditer le Z ». L'écart dépasse deux cents dinars : la clôture demande le code du gérant. Samira valide.

**Narration AR** :
> يغلق كريم الصندوق. يحسب الدرج ورقة بورقة: سبع أوراق من ألفين، وورقة من ألف. مفتاح الإدخال ينقل إلى الفئة التالية. «المجموع المحسوب»: خمسة عشر ألف دينار. ينقر «إغلاق وطباعة Z». الفارق يتجاوز مائتي دينار، فيُطلب رمز المسير. توافق سميرة.

*(modifie les données)*

### Diapo 6 — `rapport_z` (app)
**À l'écran** :
1. Écran du Z : surligner « Rapport Z n° … », « Ouverture », « Clôture ».
2. Surligner « Attendu » 15 597,56 DA, les lignes « 7 × 2 000,00 DA » et « 1 × 1 000,00 DA », « Total compté » 15 000,00 DA, « Écart » − 597,56 DA, « Écart approuvé par Samira Boudiaf ».
3. Surligner « TVA par taux (prix TTC) ». Cliquer « Imprimer », fermer la fenêtre d'impression.

**Narration FR** :
> Le rapport Z s'affiche. Il a un numéro qui se suit pour toutes les caisses. On y lit enfin l'attendu, le détail du comptage, le total compté et l'écart : il manque cinq cent quatre-vingt-dix-sept dinars. Le nom de Samira, qui a approuvé l'écart, est imprimé. Le Z est figé : il ne change plus. Le gérant le retrouve dans Rapports, Rapports Z.

**Narration AR** :
> يظهر تقرير Z. له رقم متسلسل لكل الصناديق. نقرأ أخيرًا «المنتظر»، وتفاصيل العد، و«المجموع المحسوب» و«الفارق»: ينقص خمسمائة وسبعة وتسعون دينارًا. ويُطبع اسم سميرة التي وافقت على الفارق. تقرير Z ثابت لا يتغير. يجده المسير في «التقارير»، «تقارير Z».

### Diapo 7 — `ouverture_fond_de_caisse` (app)
**À l'écran** :
1. Cliquer « Nouvelle ouverture de caisse » : écran « Ouverture de caisse », tuiles « Caisse 1 » et « Caisse 2 ».
2. Cliquer « Caisse 1 ». Sous « Fond de caisse » : 2 × 1 000,00 DA, 4 × 500,00 DA, 10 × 100,00 DA. Surligner « Total compté » 5 000,00 DA.
3. « Ouvrir la caisse » : l'écran de vente s'affiche.

**Narration FR** :
> Le lendemain matin, ou pour l'équipe suivante, on ouvre une nouvelle session. Karim choisit sa caisse et compte le fond de caisse : deux billets de mille, quatre de cinq cents, dix pièces de cent. Cinq mille dinars. Il ouvre la caisse : sans caisse ouverte, aucune vente n'est possible.

**Narration AR** :
> في الصباح الموالي، أو للفريق التالي، نفتح جلسة جديدة. يختار كريم صندوقه ويحسب «رصيد الافتتاح»: ورقتان من ألف، وأربع من خمسمائة، وعشر قطع من مائة. خمسة آلاف دينار. يفتح الصندوق: بدون صندوق مفتوح لا يمكن البيع.

*(modifie les données)*

### Diapo 8 — `reprise_de_caisse` (app)
**À l'écran** :
1. Karim clique l'icône « Déconnexion » sans clôturer.
2. Connexion d'Amina Cherif (4444), menu « Caisse » : la tuile « Caisse 1 » affiche « Ouverte par Karim Mansouri ». Cliquer dessus.
3. Surligner les deux messages : « Cette caisse est restée ouverte par Karim Mansouri… » et « Karim Mansouri a utilisé cette caisse il y a moins de 30 minutes : l'accord d'un responsable est demandé pour la reprendre. »
4. Sous « Argent dans le tiroir » : 2 × 1 000,00, 4 × 500,00, 10 × 100,00 DA. Cliquer « Reprendre la caisse ».
5. Fenêtre « Approbation du gérant », « Action demandée : Reprendre une caisse en cours d'utilisation par un autre » ; Samira tape 2222.
6. Le Z de la session de Karim s'affiche : surligner « Écart » 0,00 DA et « Caisse en cours d'utilisation, reprise par Amina Cherif avec l'accord d'un responsable ».
7. Cliquer « Nouvelle ouverture de caisse » : l'écran de vente d'Amina s'affiche, « Caisse 1 · Amina Cherif ».

**Narration FR** :
> Karim doit partir d'urgence, sans clôturer. Amina prend sa place. Sur l'écran d'ouverture, la caisse un est marquée « Ouverte par Karim ». Amina la choisit et compte l'argent du tiroir. Ce comptage clôture la session de Karim, avec un Z à son nom, et devient le fond de caisse d'Amina : le tiroir n'est compté qu'une fois. Karim a utilisé la caisse il y a moins de trente minutes : la reprise demande l'accord de Samira. Une caisse oubliée depuis plus longtemps se reprend sans code.

**Narration AR** :
> يضطر كريم للمغادرة دون إغلاق. تأخذ أمينة مكانه. في شاشة الفتح، يظهر الصندوق الأول «مفتوح من طرف كريم». تختاره أمينة وتحسب «النقود في الدرج». هذا العد يغلق جلسة كريم بتقرير Z باسمه، ويصبح رصيد افتتاح أمينة: يُحسب الدرج مرة واحدة فقط. استعمل كريم الصندوق منذ أقل من ثلاثين دقيقة، لذلك يحتاج «استلام الصندوق» موافقة سميرة. أما الصندوق المنسي منذ مدة أطول فيُستلم دون رمز.

*(modifie les données)*

### Diapo 9 — `recap_cloture_z` (card)
**À l'écran** :
1. Liste : « Entrée / sortie et tiroir : code du gérant » · « Rapport X : sans l'attendu pour le caissier » · « Clôture à l'aveugle, écart au-delà de 200 DA approuvé » · « Rapport Z numéroté et figé » · « Fond de caisse compté à l'ouverture » · « Reprise : un seul comptage ».

**Narration FR** :
> En résumé : chaque mouvement d'argent est tracé, le caissier compte à l'aveugle, un écart de plus de deux cents dinars demande le gérant, et le rapport Z garde tout, avec les noms. Une caisse oubliée se reprend en un seul comptage.

**Narration AR** :
> باختصار: كل حركة مال مسجلة، وأمين الصندوق يحسب دون معرفة المنتظر، والفارق الذي يتجاوز مائتي دينار يحتاج المسير، وتقرير Z يحفظ كل شيء مع الأسماء. والصندوق المنسي يُستلم بعدّ واحد.

---

## Vidéo 07 — Le stock (durée estimée : 5 min)

- **Objectif** : montrer au magasinier et au gérant comment lire le stock, retrouver l'origine d'une quantité, retirer la casse, suivre les DLC, préparer les commandes avec le min/max et ranger les articles par rayon.
- **Base de démo** : Jannah Market (`~/.local/share/com.supermarche.app/shops/jannah-market.db`)
- **Connexion** : Nadia Belkacem, Magasinier, PIN 3333 (diapos 2 à 10) ; Samira Boudiaf, Gérant, PIN 2222 (diapo 11)
- **Données modifiées** : ajustement « Casse » de 1 « Lait UHT Candia 1 L Entier » (diapo 5), règle min/max sur « Lait concentré sucré 397 g » (diapo 7), emplacement de « Lait concentré sucré 397 g » (diapo 9) → à filmer sur une copie jetable de la base
- **Préparation** : la base contient un inventaire à l'aveugle en cours « Rayon boissons 14/12 » (rayon R3) : il faut le laisser en brouillon (il sert aux diapos 3 et 11 et à la vidéo 08). Date du poste au 14 décembre 2026 (le lot de Danette doit être à J-3). Écran 1366×768, interface en français pour la version FR, en arabe pour la version AR.

### Diapo 1 — `stock_intro` (card)
**À l'écran** :
1. Titre « Le stock » ; sous-titre « Niveaux, mouvements, casse, DLC, commandes, rayons ».

**Narration FR** :
> Dans ce logiciel, une quantité ne change jamais toute seule. Chaque entrée et chaque sortie est un mouvement, daté et signé. Voyons comment lire le stock et le tenir propre, avec Nadia, notre magasinière.

**Narration AR** :
> في هذا البرنامج لا تتغير أي كمية من تلقاء نفسها. كل دخول وكل خروج هو حركة مؤرخة وموقعة. لنرَ كيف نقرأ المخزون ونحافظ عليه نظيفًا، مع نادية، أمينة المخزن.

### Diapo 2 — `stock_levels` (app)
**À l'écran** :
1. Connexion Nadia (PIN 3333), menu « Stock », onglet « Niveaux de stock ».
2. Surligner les colonnes « Qté », « Coût moyen », « Valeur », « Min / max », « État ».
3. Descendre jusqu'à la ligne « Total » en bas du tableau, la surligner.

**Narration FR** :
> Menu Stock, onglet Niveaux de stock. Pour chaque article : la quantité dans le magasin, le coût moyen d'achat, la valeur, le minimum et le maximum, et un état. En bas, le total donne la valeur de tout le stock. Un stock négatif compte pour zéro dans cette valeur.

**Narration AR** :
> القائمة «المخزون»، التبويب «مستويات المخزون». لكل منتج: الكمية في المحل، «متوسط التكلفة»، «القيمة»، الحد الأدنى والأقصى، و«الحالة». في الأسفل، المجموع يعطي قيمة كل المخزون. المخزون السالب يُحسب صفرًا في هذه القيمة.

### Diapo 3 — `stock_filters_blind` (app)
**À l'écran** :
1. Filtre « État » › « Sous le minimum » : surligner « Riz basmati 1 kg » (stock 0, min 5).
2. Filtre « Stock négatif » : surligner « Mayonnaise 250 g » (−2).
3. Filtre « Tous », taper « Eau » dans « Rechercher… » : surligner le badge « À l'aveugle » et le bandeau « Comptage à l'aveugle en cours… ».

**Narration FR** :
> Le filtre État trie les urgences. Sous le minimum : le riz basmati est à zéro. Stock négatif : la mayonnaise est à moins deux, il manque sûrement une réception. Et ici, les eaux affichent « À l'aveugle » : un inventaire est en cours sur le rayon boissons. Tant qu'il n'est pas validé, Nadia ne voit pas ces quantités. Le gérant, lui, les voit.

**Narration AR** :
> مرشّح الحالة يُظهر الأولويات. «تحت الحد الأدنى»: الأرز البسمتي عند الصفر. «مخزون سالب»: المايونيز عند ناقص اثنين، أكيد هناك استلام لم يُسجَّل. وهنا المياه تُظهر «دون رؤية»: جرد جارٍ على رف المشروبات. ما دام لم يُعتمد، لا ترى نادية هذه الكميات. أما المسيّر فيراها.

### Diapo 4 — `stock_history` (app)
**À l'écran** :
1. Filtre « Stock négatif », bouton « Historique » sur « Mayonnaise 250 g ».
2. Surligner les colonnes « Motif », « Référence (BL, facture) », « Qté », « Solde », « Par ».

**Narration FR** :
> Le bouton Historique montre tous les mouvements de l'article, du plus récent au plus ancien. Le motif dit d'où il vient : vente, réception, retour client, casse, inventaire. Le solde donne le stock juste après chaque mouvement. On voit tout de suite quand le stock est passé sous zéro, et qui était là.

**Narration AR** :
> زر «السجل» يُظهر كل حركات المنتج، من الأحدث إلى الأقدم. «السبب» يقول من أين جاءت: «بيع»، «استلام»، «إرجاع من زبون»، «كسر»، «جرد». و«الرصيد» يعطي المخزون مباشرة بعد كل حركة. نرى فورًا متى صار المخزون تحت الصفر، ومن كان حاضرًا.

### Diapo 5 — `stock_adjust_breakage` (app)
**À l'écran** :
1. Onglet « Ajustements », champ « Chercher un article… », taper « Candia », choisir « Lait UHT Candia 1 L Entier ».
2. « Motif » › « Casse » ; « Quantité retirée » : 1 ; surligner la phrase « Seule la correction peut ajouter du stock… ».
3. « Enregistrer » : la ligne apparaît en tête de la liste (« Casse », −1, « Valeur », « Par » Nadia).

**Narration FR** :
> Une brique de lait est tombée. Onglet Ajustements, on cherche l'article, motif Casse, quantité retirée : un. Enregistrer. Casse, périmé, vol et usage interne retirent toujours. Seule la correction peut ajouter. La ligne garde la valeur perdue, au coût moyen, et le nom de Nadia.

**Narration AR** :
> سقطت علبة حليب. التبويب «التسويات»، نبحث عن المنتج، السبب «كسر»، «الكمية المسحوبة»: واحد. «حفظ». الكسر وانتهاء الصلاحية والسرقة والاستعمال الداخلي تسحب دائمًا. «التصحيح» وحده يمكنه الإضافة. السطر يحفظ القيمة الضائعة بمتوسط التكلفة، واسم نادية.

*(modifie les données)*

### Diapo 6 — `stock_lots` (app)
**À l'écran** :
1. Onglet « Lots et DLC ».
2. Surligner le bandeau « {n} lot(s) périmé(s), {n} lot(s) à écouler dans les 7 jours ».
3. Surligner la ligne « Danette chocolat 100 g », lot L261209CD, badge « J-3 ».

**Narration FR** :
> Onglet Lots et DLC : tous les lots en stock, du plus proche de sa date au plus lointain. Les Danette périment dans trois jours : badge J moins trois. Les lots périmés s'enlèvent en un clic avec « Retirer tous les lots périmés ». Et à la caisse, le logiciel vend toujours d'abord le lot qui périme le plus tôt.

**Narration AR** :
> التبويب «الحصص وتواريخ الصلاحية»: كل الحصص الموجودة، من الأقرب تاريخًا إلى الأبعد. حصة دانيت تنتهي بعد ثلاثة أيام: الشارة «3 أيام». الحصص المنتهية تُسحب بنقرة واحدة على «سحب كل الحصص المنتهية». وعند الصندوق، يبيع البرنامج دائمًا الحصة التي تنتهي أولًا.

### Diapo 7 — `stock_minmax` (app)
**À l'écran** :
1. Onglet « Niveaux de stock », rechercher « Lait concentré », bouton « Min / max ».
2. « Min » : 15 ; « Max » : 40 ; « Enregistrer ».
3. Surligner le badge « Sous le minimum » qui apparaît (stock 12).

**Narration FR** :
> Pour ne plus tomber en rupture, on donne à l'article un minimum et un maximum. Lait concentré : minimum quinze, maximum quarante. Avec douze en stock, il passe aussitôt sous le minimum.

**Narration AR** :
> حتى لا ينفد المنتج، نعطيه حدًا أدنى وحدًا أقصى. الحليب المركز: «الأدنى» خمسة عشر، «الأقصى» أربعون. بما أن في المخزون اثني عشر، يصبح فورًا «تحت الحد الأدنى».

*(modifie les données)*

### Diapo 8 — `stock_to_order` (app)
**À l'écran** :
1. Onglet « À commander ».
2. Surligner la ligne « Lait concentré sucré 397 g » : « À commander » 28, puis « Riz basmati 1 kg » : 39.
3. Surligner « Total estimé » et les boutons « Imprimer », « Exporter CSV ».

**Narration FR** :
> L'onglet À commander liste les articles au minimum ou en dessous. La quantité proposée remonte jusqu'au maximum : quarante moins douze, vingt-huit. Le total estimé est au coût moyen. On imprime ou on exporte la liste. Attention : rien n'est commandé tout seul, c'est une suggestion.

**Narration AR** :
> التبويب «للطلب» يعرض المنتجات التي بلغت الحد الأدنى أو نزلت تحته. الكمية المقترحة تصل إلى الحد الأقصى: أربعون ناقص اثني عشر، ثمانية وعشرون. «المجموع التقديري» بمتوسط التكلفة. نطبع أو نصدّر القائمة. انتبه: لا شيء يُطلب تلقائيًا، إنه مجرد اقتراح.

### Diapo 9 — `stock_shelves` (app)
**À l'écran** :
1. Onglet « Emplacements », liste des rayons : choisir « R3 (14) », montrer les boissons.
2. Revenir à « Tous les rayons », rechercher « Lait concentré », taper « R1-E6 » dans sa case « Emplacement (rayon) », Entrée.
3. Surligner le message « Emplacement enregistré pour 1 article(s) » et la colonne « Dernier comptage ».

**Narration FR** :
> L'onglet Emplacements dit où se range chaque article : R trois tiret E deux, c'est le rayon trois, étagère deux. On tape l'emplacement dans la case, ou on coche plusieurs articles pour leur donner le même. Ces rayons servent ensuite aux inventaires et aux feuilles de comptage.

**Narration AR** :
> التبويب «أماكن الرفوف» يقول أين يوضع كل منتج: R3-E2 يعني الرف ثلاثة، الطابق اثنان. نكتب المكان في الخانة، أو نختار عدة منتجات لنعطيها نفس المكان. هذه الرفوف تُستعمل بعد ذلك في الجرد وفي أوراق العدّ.

*(modifie les données)*

### Diapo 10 — `stock_transfers` (app)
**À l'écran** :
1. Onglet « Transferts » : surligner le message « Les transferts déplacent la marchandise d'un magasin à un autre. Ajoutez un deuxième magasin (Administration) pour les utiliser. »

**Narration FR** :
> Jannah Market n'a qu'un magasin, donc pas de transfert. Avec deux magasins, on prépare un brouillon, on l'envoie : la marchandise passe en transit. Puis le magasin qui reçoit clique Réceptionner.

**Narration AR** :
> جنة ماركت عنده محل واحد، فلا توجد تحويلات. مع محلين، نحضّر مسودة ثم نضغط «إرسال»: تصبح السلع «قيد التحويل». ثم يضغط المحل المستقبِل على «استلام».

### Diapo 11 — `stock_manager_view` (app)
**À l'écran** :
1. Se déconnecter, connexion Samira (PIN 2222), « Stock › Niveaux de stock », rechercher « Eau » : les quantités s'affichent (plus de « À l'aveugle »).
2. Onglet « Valorisation » : surligner « Articles », « Valeur », « Total ».

**Narration FR** :
> Samira, la gérante, voit les quantités même pendant l'inventaire à l'aveugle. Dans Valorisation, elle lit la valeur du stock par magasin. La méthode est le coût moyen pondéré : il se recalcule à chaque réception, avec le prix de la facture.

**Narration AR** :
> سميرة، المسيّرة، ترى الكميات حتى أثناء الجرد دون رؤية. في «التقييم» تقرأ قيمة المخزون لكل محل. الطريقة هي متوسط التكلفة المرجّح: يُعاد حسابه عند كل استلام، بسعر الفاتورة.

### Diapo 12 — `stock_recap` (card)
**À l'écran** :
1. Récapitulatif en 5 lignes : Niveaux et filtres · Historique et motifs · Ajustements · Lots et DLC · Min/max et À commander · Emplacements.

**Narration FR** :
> En résumé : les niveaux et leurs filtres pour voir les urgences, l'historique pour comprendre, les ajustements pour la casse, les DLC à surveiller, le min et le max pour commander à temps. Prochaine vidéo : les inventaires.

**Narration AR** :
> باختصار: المستويات ومرشحاتها لرؤية الأولويات، السجل للفهم، التسويات للكسر، تواريخ الصلاحية للمراقبة، والحد الأدنى والأقصى للطلب في الوقت. الفيديو القادم: الجرد.

---

## Vidéo 08 — Les inventaires (durée estimée : 6 min)

- **Objectif** : montrer un inventaire de rayon à l'aveugle de bout en bout : préparation, comptage sur téléphone par la magasinière, revue des écarts et recomptage par la gérante, impression, validation avec le PIN du gérant.
- **Base de démo** : Jannah Market (`~/.local/share/com.supermarche.app/shops/jannah-market.db`)
- **Connexion** : Nadia Belkacem, Magasinier, PIN 3333 (téléphone et PC) ; Samira Boudiaf, Gérant, PIN 2222 (PC, et PIN d'approbation)
- **Données modifiées** : saisies de comptage dans l'inventaire « Rayon boissons 14/12 » (diapos 4 et 5), recomptage demandé (diapo 7), validation de l'inventaire et correction du stock (diapo 9) → à filmer sur une copie jetable de la base
- **Préparation** :
  - L'inventaire « Rayon boissons 14/12 » (portée Rayons R3, à l'aveugle, 6 lignes comptées sur 14) doit être en brouillon.
  - Serveur lancé avec le HTTPS (port 3443) ; un téléphone **Android avec Chrome** sur le Wi-Fi du magasin, certificat du magasin déjà accepté, connecté à `https://<ip du serveur>:3443`. Avoir en main une bouteille ou une étiquette imprimée des codes 6131023000990 (Hamoud Boualem 2 L Selecto) et 6131024001033 (Jus Rouiba 1 L Orange), et 6139000001190 (Ail 250 g).
  - **Filmer le téléphone** : recopier l'écran du téléphone sur le PC avec `scrcpy --record telephone.mp4` (câble USB, débogage USB activé) et filmer en parallèle, avec un second appareil, la main qui scanne la bouteille (plan de coupe de 3 à 4 s pour la diapo 4). Mode portrait, luminosité au maximum, notifications coupées (mode « Ne pas déranger »). À défaut de téléphone : Chrome du PC en émulation 390×844 pour tout sauf le plan caméra, qu'on remplace par la saisie du code.

### Diapo 1 — `inv_intro` (card)
**À l'écran** :
1. Titre « Les inventaires » ; sous-titre « Compter sans fermer le magasin ».

**Narration FR** :
> Un inventaire, c'est compter ce qu'il y a vraiment en rayon, voir les écarts, puis corriger le stock. Ici, on peut compter un seul rayon, à plusieurs, sur téléphone, sans fermer le magasin.

**Narration AR** :
> الجرد هو أن نعدّ ما هو موجود فعلًا في الرفوف، ونرى الفروق، ثم نصحّح المخزون. هنا يمكن أن نعدّ رفًا واحدًا، بعدة أشخاص، على الهاتف، دون غلق المحل.

### Diapo 2 — `inv_create` (app)
**À l'écran** :
1. PC, connexion Nadia (PIN 3333), « Stock › Inventaires », bouton « Nouvel inventaire ».
2. Cliquer chaque puce de « Portée » : « Tout le magasin », « Catégories », « Marques », « Rayons » (montrer R3 et ses étagères), « Liste d'articles », « Tournant ».
3. Sur « Tournant » : « Nombre d'articles » 30, « Choisir d'abord » › « Les moins récemment comptés », bouton « Aperçu ».
4. Surligner la case cochée « Comptage à l'aveugle », puis cliquer « Annuler » (on ne crée rien).

**Narration FR** :
> Stock, Inventaires, Nouvel inventaire. On choisit la portée : tout le magasin, des catégories, des marques, des rayons, une liste d'articles, ou un inventaire tournant. Le tournant prend chaque semaine trente articles, les moins récemment comptés : en quelques mois, tout est compté. Le comptage à l'aveugle est coché : les compteurs ne voient pas la quantité attendue. Nadia a déjà créé ce matin l'inventaire du rayon boissons.

**Narration AR** :
> «المخزون»، «الجرد»، «جرد جديد». نختار «النطاق»: «كل المحل»، «الفئات»، «العلامات»، «الرفوف»، «قائمة منتجات»، أو «جرد دوري». الجرد الدوري يأخذ كل أسبوع ثلاثين منتجًا، «الأقدم في الجرد»: في بضعة أشهر يُجرد كل شيء. خانة «جرد دون رؤية الكمية» مفعّلة: العدّادون لا يرون الكمية المنتظرة. أنشأت نادية صباح اليوم جرد رف المشروبات.

### Diapo 3 — `inv_open_blind` (app)
**À l'écran** :
1. Ouvrir « Rayon boissons 14/12 » : surligner le badge « À l'aveugle », « Lignes comptées 6 / 14 », la ligne « Compteurs ».
2. Surligner l'absence de colonnes « Attendu » et « Écart », et le bandeau « Comptage à l'aveugle : la quantité attendue est cachée… ».
3. Liste « Feuilles de comptage… » › « R3-E3 » : aperçu d'impression, surligner la colonne « Compté » vide et les cases « Compté par », « Heure ». Fermer l'aperçu.

**Narration FR** :
> Voici l'inventaire du rayon trois. Nadia voit les articles et ce qui est déjà compté, mais pas l'attendu ni les écarts. Pour ceux qui préfèrent le papier, on imprime les feuilles de comptage : une page par étagère, une colonne vide à remplir au stylo.

**Narration AR** :
> هذا جرد الرف ثلاثة. ترى نادية المنتجات وما عُدّ منها، لكن لا ترى «المتوقع» ولا «الفرق». ومن يفضّل الورق، نطبع «أوراق العدّ»: صفحة لكل طابق، وعمود فارغ يُملأ بالقلم.

### Diapo 4 — `inv_phone_count` (app)
**À l'écran** :
1. Téléphone (recopie scrcpy) : menu « Comptage » ; surligner le nom de l'inventaire et la barre « 6 / 14 comptés ».
2. « Mon rayon » › « R3-E2 ».
3. Surligner la case cochée « Un scan = +1 directement ». Bouton « Caméra », viser la bouteille Hamoud Boualem Selecto (plan de coupe sur la main) : message « +1 … · total compté : 1 ». Scanner une seconde fois : « total compté : 2 ».
4. Taper « Selecto » dans le champ, choisir « Selecto canette 33 cl » : la fiche s'ouvre ; « Quantité trouvée » 12 avec le clavier, puis « Ajouter ».
5. Surligner « Mes derniers comptages ».

**Narration FR** :
> Sur le téléphone, menu Comptage. Nadia choisit son rayon : R trois, E deux. Un scan égale plus un : elle vise la bouteille avec la caméra, le téléphone vibre, c'est compté. Une deuxième bouteille : total deux. Pour les canettes, elle cherche par le nom, tape douze et ajoute. La caméra marche avec Chrome sur Android, sur l'adresse https du magasin. Sinon, une douchette fait le même travail.

**Narration AR** :
> على الهاتف، القائمة «العدّ». تختار نادية «رفّي»: R3-E2. «كل مسح = +1 مباشرة»: توجّه الكاميرا نحو القارورة، يهتز الهاتف، وتُعدّ. قارورة ثانية: المجموع اثنان. للعلب، تبحث بالاسم، تكتب اثني عشر ثم «إضافة». الكاميرا تعمل مع كروم على أندرويد، على عنوان https الخاص بالمحل. وإلا، فالقارئ اليدوي يقوم بنفس العمل.

*(modifie les données)*

### Diapo 5 — `inv_phone_outside_undo` (app)
**À l'écran** :
1. Téléphone : taper 6139000001190 (Ail 250 g) puis Entrée : surligner l'avertissement orange « Article hors de cet inventaire (emplacement : R4-E2), ajouté : comptez aussi ses autres emplacements. »
2. Bouton « Annuler le dernier » : message « Annulé : 1 Ail 250 g » ; dans « Mes derniers comptages », la ligne barrée.

**Narration FR** :
> Une tête d'ail traîne au milieu des boissons. Si on la scanne, le logiciel l'accepte mais prévient : elle est rangée en R quatre. À la validation, tout son stock prendrait cette quantité. Ici, c'est une erreur : Annuler le dernier. On n'annule que sa propre saisie.

**Narration AR** :
> رأس ثوم ضائع بين المشروبات. إذا مسحناه، يقبله البرنامج لكنه ينبّه: مكانه R4. عند الاعتماد، سيأخذ كل مخزونه هذه الكمية. هنا هو خطأ: «إلغاء الأخير». كل واحد لا يلغي إلا ما أدخله هو.

*(modifie les données)*

### Diapo 6 — `inv_manager_review` (app)
**À l'écran** :
1. PC, connexion Samira (PIN 2222), « Stock › Inventaires › Rayon boissons 14/12 ».
2. Surligner les cartes « Pertes », « Surplus », « Écart net · Au prix d'achat moyen » et leur ligne « Au prix de vente ».
3. Surligner les colonnes « Attendu », « Compté », « Écart », « Écart (achat) » ; la ligne « Compteurs » (Nadia, Samira, appareils).
4. Bouton « Écarts » ; puis « Détail » sur « Hamoud Boualem 2 L Selecto » : les deux saisies de Nadia avec l'appareil Android et le rayon R3-E2.
5. Surligner le texte « Attendu = stock au début + ventes, réceptions et transferts… ».

**Narration FR** :
> Samira, la gérante, ouvre le même inventaire. Elle voit l'attendu, le compté et l'écart, en dinars, au prix d'achat et au prix de vente. Le bouton Écarts ne garde que les lignes qui posent problème. Détail montre chaque saisie : qui, à quelle heure, sur quel appareil. Et les ventes faites pendant le comptage ne créent pas d'écart : l'attendu suit les ventes jusqu'au moment où l'article est compté.

**Narration AR** :
> سميرة، المسيّرة، تفتح نفس الجرد. ترى «المتوقع» و«المعدود» و«الفرق» بالدينار، بسعر الشراء وبسعر البيع. زر «الفروق» يُبقي فقط الأسطر التي فيها مشكلة. «التفاصيل» يُظهر كل إدخال: من، وفي أي ساعة، وعلى أي جهاز. والمبيعات التي تتم أثناء العدّ لا تصنع فرقًا: المتوقع يتبع المبيعات حتى لحظة عدّ المنتج.

### Diapo 7 — `inv_recount` (app)
**À l'écran** :
1. Cocher la case de la ligne « Hamoud Boualem 2 L Limonade » (écart −2), bouton « Faire recompter (1) ».
2. Surligner le message « 1 ligne(s) à recompter. Le nouveau comptage remplacera l'ancien. » et le badge « Comptage n° 2 ».
3. Montrer le bouton « Faire recompter les gros écarts » (sans cliquer).
4. Téléphone (recopie) : surligner la carte « À recompter » avec la limonade.

**Narration FR** :
> Deux limonades manquent. Avant de corriger, Samira fait recompter : elle coche la ligne, Faire recompter. Le nouveau comptage remplacera l'ancien. La ligne apparaît aussitôt sur le téléphone de Nadia, dans À recompter. Avec Faire recompter les gros écarts, on choisit un montant, et toutes les lignes au-dessus repartent au comptage.

**Narration AR** :
> تنقص قارورتا ليموناد. قبل التصحيح، تطلب سميرة إعادة العدّ: تختار السطر، ثم «إعادة العدّ (1)». العدّ الجديد يعوّض القديم. يظهر السطر فورًا على هاتف نادية، في «لإعادة العدّ». ومع «إعادة عدّ الفروق الكبيرة»، نحدد مبلغًا، فتعود كل الأسطر التي تتجاوزه إلى العدّ.

*(modifie les données)*

### Diapo 8 — `inv_report` (app)
**À l'écran** :
1. Bouton « Rapport d'inventaire » : aperçu A4, surligner « Provisoire : pas encore validé », le tableau « Articles avec écart », les totaux, les cases « Responsable du comptage » et « Le gérant ». Fermer.
2. Montrer le bouton « Exporter CSV ».

**Narration FR** :
> Le rapport d'inventaire résume tout sur une feuille : les compteurs, les articles avec écart, les pertes et les surplus, et deux cases pour signer. Tant que l'inventaire n'est pas validé, il porte la mention provisoire.

**Narration AR** :
> «تقرير الجرد» يلخّص كل شيء في ورقة: العدّادون، «المنتجات التي فيها فرق»، النقص والزيادة، وخانتان للتوقيع. ما دام الجرد غير معتمد، يحمل عبارة «مؤقت: لم يُعتمد بعد».

### Diapo 9 — `inv_validate` (app)
**À l'écran** :
1. Se reconnecter en Nadia (PIN 3333) sur le PC, ouvrir l'inventaire, bouton « Valider ».
2. Fenêtre « Approbation du gérant » : Samira tape son PIN 2222, « Approuver ».
3. Fenêtre « Valider l'inventaire » : surligner « {n} article(s) non compté(s). Que faire ? », choisir « Garder leur stock actuel », surligner « Les écarts seront corrigés au prix d'achat moyen (motif « Inventaire ») ».
4. « Valider et corriger le stock » : état « Validé ».
5. « Stock › Niveaux de stock », rechercher « Eau » : les quantités sont de nouveau visibles pour Nadia.

**Narration FR** :
> Les comptages sont finis. Nadia clique Valider. La magasinière a besoin de l'accord du gérant : Samira tape son code PIN. Il reste des articles non comptés : on garde leur stock actuel, ou on les met à zéro s'ils n'ont pas été trouvés. Valider et corriger le stock. Les écarts deviennent des mouvements Inventaire, et les quantités réapparaissent pour tout le monde.

**Narration AR** :
> انتهى العدّ. تضغط نادية «مصادقة». أمينة المخزن تحتاج موافقة المسيّر: تكتب سميرة رمزها السري. بقيت منتجات غير معدودة: «نترك مخزونها الحالي»، أو «نجعلها 0» إن لم نجدها. «اعتماد وتصحيح المخزون». تصبح الفروق حركات «جرد»، وتعود الكميات ظاهرة للجميع.

*(modifie les données)*

### Diapo 10 — `inv_recap` (card)
**À l'écran** :
1. Récapitulatif : Créer (portée, aveugle) · Compter (téléphone, plusieurs compteurs, Annuler le dernier) · Revoir (écarts, détail, recomptage) · Valider (PIN du gérant).

**Narration FR** :
> En résumé : on crée l'inventaire avec sa portée, on compte à plusieurs sur téléphone, le gérant revoit les écarts et fait recompter, puis on valide. Le stock est juste, et chaque correction est tracée.

**Narration AR** :
> باختصار: ننشئ الجرد بنطاقه، نعدّ بعدة أشخاص على الهاتف، يراجع المسيّر الفروق ويطلب إعادة العدّ، ثم نعتمد. يصبح المخزون صحيحًا، وكل تصحيح مسجَّل.

---

## Vidéo 09 — Achats et fournisseurs (durée estimée : 6 min)

- **Objectif** : montrer le circuit complet d'un achat : la fiche fournisseur, une commande suggérée d'après le stock minimum, la réception avec sa facture (unités gratuites, écart avec la facture papier approuvé par la gérante), puis le paiement depuis une caisse, l'ancienneté des dettes et une charge du magasin.
- **Base de démo** : Jannah Market (`~/.local/share/com.supermarche.app/shops/jannah-market.db`)
- **Connexion** : diapos 2 à 7 : Nadia Belkacem, Magasinier, PIN 3333 (la gérante Samira Boudiaf tape son PIN 2222 dans la fenêtre d'approbation, diapo 7) ; diapos 8 à 10 : Samira Boudiaf, Gérant, PIN 2222
- **Données modifiées** : création et envoi de la commande n° 12 (Hygiène Plus), réception validée (+50 « Liquide vaisselle Nadhif 1 L », coût moyen recalculé, dette +7 080 DA, écart approuvé dans le journal), paiement de 7 080 DA avec sortie de la Caisse 1, nouvelle charge « Électricité et gaz » puis son paiement → à filmer sur une copie jetable de la base
- **Préparation** : vérifier sur la copie que la Caisse 1 (session de Karim Mansouri) est ouverte avec au moins 7 080 DA en tiroir (17 097,56 DA dans la base au 14/12/2026), que « Liquide vaisselle Nadhif 1 L » est à 0 en stock avec un minimum de 7 et un maximum de 49 (sinon « Suggérer une commande » proposera autre chose), et que la prochaine commande porte bien le n° 12 (11 commandes existantes). Préparer une photo de facture (JPG) sur le poste si l'on filme l'ajout du scan (facultatif). Langue de l'interface : français pour la version FR, arabe pour la version AR.

### Diapo 1 — `achats_intro` (card)
**À l'écran** :
1. Carte titre : « Achats et fournisseurs » — sous-titre : « Commander, réceptionner la facture, payer ».
2. Trois pictos en ligne : bon de commande → camion de livraison → billets.

**Narration FR** :
> Dans cette vidéo, on suit un achat de bout en bout chez Jannah Market.
> Nadia, la magasinière, prépare une commande, reçoit la livraison et tape la facture.
> Puis Samira, la gérante, paie le fournisseur et note une charge du magasin.

**Narration AR** :
> في هذا الفيديو نتابع عملية شراء كاملة في Jannah Market.
> نادية، أمينة المخزن، تُحضّر طلبية، وتستلم التوريد، وتكتب الفاتورة.
> ثم تدفع سميرة، المسيّرة، للمورد وتسجّل مصروفًا من مصاريف المحل.

### Diapo 2 — `fournisseurs_liste_fiche` (app)
**À l'écran** :
1. Connexion Nadia Belkacem (PIN 3333). Menu « Fournisseurs », onglet « Fournisseurs ».
2. Surligner les quatre chiffres du haut : « Total dû aux fournisseurs », « Dont en retard », « Achats du mois », « Commandes en cours ».
3. Surligner la colonne « Solde dû » et un badge « En retard ».
4. Cliquer « Hygiène Plus Distribution ». Montrer l'onglet « Informations » : surligner « NIF », « RC (registre du commerce) », « NIS », « Article d'imposition (AI) », puis « Délai de paiement (jours, 0 = comptant) » (30).
5. Onglet « Articles » : surligner l'étoile « Préféré », la colonne « Colis » et « Dernier prix ».

**Narration FR** :
> Le menu Fournisseurs s'ouvre sur quatre chiffres : le total dû aux fournisseurs, la part en retard, les achats du mois et les commandes en cours.
> Ouvrons Hygiène Plus Distribution.
> La fiche garde les identifiants fiscaux : NIF, RC, NIS et article d'imposition, et le délai de paiement : ici trente jours.
> Dans l'onglet Articles, on voit tout ce que ce fournisseur nous livre, avec le dernier prix et la taille du colis.
> Cette liste se remplit toute seule à chaque réception.

**Narration AR** :
> تفتح قائمة «الموردون» على أربعة أرقام: «إجمالي المستحق للموردين»، و«منها متأخر»، و«مشتريات الشهر»، والطلبيات الجارية.
> لنفتح Hygiène Plus Distribution.
> تحفظ البطاقة المعرّفات الجبائية مثل «رقم التعريف الجبائي (NIF)»، ومدة الدفع: هنا ثلاثون يومًا.
> في تبويب «المنتجات» نرى كل ما يوردّه هذا المورد، مع آخر سعر وحجم الطرد.
> تمتلئ هذه القائمة وحدها مع كل استلام.

### Diapo 3 — `commande_suggeree` (app)
**À l'écran** :
1. Sur la fiche, cliquer « Nouvelle commande » : l'onglet « Commandes » s'ouvre, fournisseur déjà choisi.
2. Remplir « Livraison prévue le » (dans deux jours).
3. Cliquer « Suggérer une commande ». Surligner le message « 1 article(s) proposé(s) d'après le stock minimum. ».
4. Surligner la ligne « Liquide vaisselle Nadhif 1 L » : « Stock » 0, « Commandé » 49, « Prix HT » 121,42, « TVA » 19 %.
5. Surligner le pied : « Total HT » 5 949,58 DA, « TVA », « Total TTC » 7 080,00 DA.

**Narration FR** :
> On clique sur Nouvelle commande, puis sur Suggérer une commande.
> Le logiciel cherche les articles de ce fournisseur qui sont à leur stock minimum.
> Ici, le liquide vaisselle Nadhif est à zéro : il propose quarante-neuf bouteilles, pour revenir au stock maximum.
> Le prix hors taxe vient du dernier achat, la TVA de l'article.
> Total : sept mille quatre-vingts dinars toutes taxes comprises.

**Narration AR** :
> ننقر على «طلبية جديدة»، ثم على «اقتراح طلبية».
> يبحث البرنامج عن منتجات هذا المورد التي بلغت حدّها الأدنى في المخزون.
> هنا، سائل غسيل الأواني نظيف وصل إلى الصفر: يقترح تسعًا وأربعين قارورة للعودة إلى الحد الأقصى.
> «السعر دون رسوم» مأخوذ من آخر شراء، والـ TVA من المنتج.
> «المجموع بكل الرسوم»: سبعة آلاف وثمانون دينارًا.

*(modifie les données)*

### Diapo 4 — `commande_imprimer_envoyer` (app)
**À l'écran** :
1. Cliquer « Imprimer le bon de commande » : montrer l'aperçu A4 « Bon de commande n° 12 » (surligner « Commandé par », colonne « Réf. fournisseur », case « Signature et cachet »). Fermer l'aperçu.
2. Cliquer « Marquer comme envoyée », confirmer « Marquer la commande comme envoyée ? Elle ne pourra plus être modifiée. ».
3. Surligner l'état « Envoyée ».

**Narration FR** :
> Imprimer le bon de commande donne une page A4, avec nos coordonnées, les références du fournisseur et une case pour la signature.
> Le logiciel n'envoie pas d'e-mail : on remet ou on dicte ce bon au fournisseur.
> Ensuite, Marquer comme envoyée. La commande est figée : elle attend la livraison.

**Narration AR** :
> «طباعة وصل الطلب» يعطي صفحة A4 فيها معلوماتنا، ومراجع المورد، وخانة للإمضاء.
> البرنامج لا يرسل بريدًا إلكترونيًا: نسلّم الوصل للمورد أو نمليه عليه.
> ثم «تعليم كمرسلة». تُجمَّد الطلبية وتنتظر التوريد.

*(modifie les données)*

### Diapo 5 — `reception_lignes_ug` (app)
**À l'écran** :
1. Sur la commande n° 12, cliquer « Réceptionner la livraison ». Surligner le badge « Livraison de la commande n° 12 ».
2. Remplir « N° facture fournisseur » (ex. FA-2026-1187), « Date de la facture » (aujourd'hui), « N° bon de livraison ».
3. Sur la ligne Nadhif : laisser « Qté » 49, taper 1 dans « UG ». Surligner les colonnes « Prix HT », « Remise % », « TVA ».
4. Surligner « Coût réel » : 118,99 DA, avec la flèche vers le bas et « avant 121,42 ».

**Narration FR** :
> La livraison arrive. Depuis la commande, Réceptionner la livraison ouvre une réception déjà remplie avec ce qui reste à recevoir.
> On tape le numéro et la date de la facture, et le numéro du bon de livraison.
> Le fournisseur a ajouté une bouteille gratuite : on la met dans la colonne U G, unités gratuites.
> Regardez le coût réel : cent dix-huit dinars quatre-vingt-dix-neuf. Les unités gratuites, les remises et les frais baissent le coût de chaque bouteille.

**Narration AR** :
> وصل التوريد. من الطلبية، «استلام التوريد» يفتح استلامًا مملوءًا مسبقًا بما بقي للاستلام.
> نكتب رقم الفاتورة وتاريخها، ورقم وصل التسليم.
> أضاف المورد قارورة «مجاني»: نضعها في عمود الوحدات المجانية.
> لاحظوا «التكلفة الحقيقية»: مئة وثمانية عشر دينارًا وتسعة وتسعون سنتيمًا. الوحدات المجانية والتخفيضات والمصاريف تُخفّض تكلفة كل قارورة.

*(modifie les données)*

### Diapo 6 — `reception_bas_facture_ecart` (app)
**À l'écran** :
1. Faire défiler jusqu'au bloc « Bas de facture ». Surligner « Remise globale » (% / DA), « Droit de timbre » avec « À saisir si la facture est payée en espèces », « Autres frais » et « Ces frais sont sur la facture ».
2. Dans « Montant TTC de la facture papier », taper 7100.
3. Surligner dans les totaux « Facture papier : 7 100,00 DA » et « Écart +20,00 DA ».

**Narration FR** :
> En bas, on recopie le bas de la facture : remise globale, droit de timbre si la facture est payée en espèces, transport ou autres frais.
> Puis le plus important : le montant toutes taxes de la facture papier.
> Le papier dit sept mille cent dinars, le calcul donne sept mille quatre-vingts.
> Le logiciel affiche l'écart : plus vingt dinars. C'est le moment de vérifier les lignes.

**Narration AR** :
> في الأسفل ننقل أسفل الفاتورة: التخفيض الإجمالي، و«حق الطابع» إذا دُفعت الفاتورة نقدًا، والنقل أو مصاريف أخرى.
> ثم الأهم: «المبلغ بكل الرسوم في الفاتورة الورقية».
> الورقة تقول سبعة آلاف ومئة دينار، والحساب يعطي سبعة آلاف وثمانين.
> يعرض البرنامج «فرق» زائد عشرين دينارًا. هذا وقت مراجعة الأسطر.

*(modifie les données)*

### Diapo 7 — `reception_validation_approbation` (app)
**À l'écran** :
1. Cliquer « Valider ». Dans « Valider la réception », surligner « Le stock sera mis à jour… », la ligne « 7 080,00 DA s'ajoutent à ce que vous devez à Hygiène Plus Distribution. » et « 1 unité(s) gratuite(s) entrent aussi en stock. ».
2. Surligner le bloc d'écart et « Un responsable devra taper son code. ». Cocher « J'ai vérifié : valider avec cet écart ». Cliquer « Valider ».
3. La fenêtre « Approbation du gérant » s'ouvre : surligner « Action demandée : Valider une facture différente du papier ». Samira tape 2222 dans « Code PIN du gérant », clique « Approuver ».
4. La réception passe « Validé ». Surligner le bouton « Imprimer le bon de réception » et le bloc « Facture papier (photos, scans) » avec « Ajouter une photo ou un PDF ».

**Narration FR** :
> Valider la réception : le stock va augmenter de cinquante bouteilles, et sept mille quatre-vingts dinars s'ajoutent à notre dette envers Hygiène Plus.
> L'écart est réel, Nadia coche J'ai vérifié.
> Comme magasinière, elle n'a pas le droit seule de valider une facture différente du papier : Samira tape son code.
> C'est fait. Le coût moyen de l'article est recalculé, et l'écart est noté dans le journal avec le nom de Samira.
> On peut encore imprimer le bon de réception et joindre la photo de la facture.

**Narration AR** :
> «اعتماد الاستلام»: سيرتفع المخزون بخمسين قارورة، ويضاف سبعة آلاف وثمانون دينارًا إلى ديننا لـ Hygiène Plus.
> الفرق حقيقي، فتؤشّر نادية على «تحققت: اعتماد مع هذا الفرق».
> بصفتها أمينة مخزن، لا يحق لها وحدها «اعتماد فاتورة مختلفة عن الورقية»: تكتب سميرة رمزها في «الرمز السري للمسير».
> تمّ. أُعيد حساب التكلفة المتوسطة للمنتج، وسُجّل الفرق في السجل باسم سميرة.
> ويمكن «طباعة وصل الاستلام» وإرفاق صورة الفاتورة.

*(modifie les données)*

### Diapo 8 — `paiement_depuis_caisse` (app)
**À l'écran** :
1. Déconnexion, connexion Samira Boudiaf (PIN 2222). « Fournisseurs » › « Dettes et paiements ».
2. Dans « Ce que vous devez, par fournisseur », ligne Hygiène Plus Distribution, cliquer « Payer ».
3. « Montant (DA) » : 7080. « Mode de paiement » : « Espèces ». Surligner « L'argent sort de » : « Coffre ou banque » et « Caisse 1 · Karim Mansouri · 17 097,56 DA en caisse ». Choisir la Caisse 1.
4. Surligner l'avertissement « Une sortie de caisse est enregistrée maintenant sur cette caisse : elle apparaîtra dans son rapport Z. » et « Solde après paiement ».
5. Cliquer « Payer ». Dans « Derniers paiements », surligner « Pris dans Caisse 1 ».

**Narration FR** :
> Samira, la gérante, paie maintenant le fournisseur.
> Dettes et paiements, ligne Hygiène Plus, bouton Payer.
> Sept mille quatre-vingts dinars, en espèces.
> L'argent sort de… le coffre, ou une caisse ouverte. Elle choisit la caisse un, celle de Karim.
> Une sortie de caisse est enregistrée tout de suite : elle apparaîtra dans le rapport Z de Karim, et le logiciel refuse si le tiroir n'a pas assez d'espèces.
> Pour un chèque ou un virement, le numéro est obligatoire.

**Narration AR** :
> تدفع سميرة، المسيّرة، الآن للمورد.
> «الديون والمدفوعات»، سطر Hygiène Plus، زر «دفع».
> سبعة آلاف وثمانون دينارًا، «نقدًا».
> «يخرج المال من»: «الخزنة أو البنك»، أو صندوق مفتوح. تختار الصندوق واحد، صندوق كريم.
> يُسجَّل إخراج نقدي فورًا: سيظهر في تقرير Z الخاص بكريم، ويرفض البرنامج إذا لم يكن في الدرج ما يكفي من النقود.
> مع «صك» أو «تحويل بنكي»، يكون «رقم الصك أو التحويل» إلزاميًا.

*(modifie les données)*

### Diapo 9 — `anciennete_releve` (app)
**À l'écran** :
1. Faire défiler jusqu'à « Dettes par ancienneté des factures ». Surligner les colonnes « 0 à 30 jours » … « Plus de 90 jours » et « Plus ancienne ».
2. Surligner la phrase « Les paiements, avoirs et retours soldent d'abord les factures les plus anciennes. ».
3. Cliquer « Relevé » sur Hygiène Plus : surligner les colonnes « Achats (dû) », « Payé, retourné ou avoir » et le solde. Montrer le bouton « Imprimer le relevé » et, en haut de la fiche, « Nouvel avoir ».

**Narration FR** :
> Plus bas, les dettes par ancienneté : pour chaque fournisseur, ce qui date de moins de trente jours, de soixante, de quatre-vingt-dix, ou plus.
> Chaque paiement solde d'abord les factures les plus anciennes.
> Le relevé reprend toutes les opérations avec le solde après chacune, et s'imprime pour le fournisseur.
> Une remise de fin d'année ou une ristourne s'enregistre avec Nouvel avoir : la dette baisse sans retour de marchandise.

**Narration AR** :
> في الأسفل، «الديون حسب أقدمية الفواتير»: لكل مورد ما عمره أقل من ثلاثين يومًا، أو ستين، أو تسعين، أو أكثر.
> كل دفعة تسدّد أولًا أقدم الفواتير.
> يجمع «كشف الحساب» كل العمليات مع الرصيد بعد كل واحدة، ويُطبع للمورد.
> تخفيض نهاية السنة أو الخصم يُسجَّل بـ «أفوار جديد»: ينقص الدين دون إرجاع السلع.

### Diapo 10 — `charges_magasin` (app)
**À l'écran** :
1. Onglet « Charges ». Surligner « Charges du mois », « Charges à payer » et les totaux par catégorie.
2. « Nouvelle charge » : « Catégorie » « Électricité et gaz », « Montant (DA) » 12000, « Libellé » « Facture Sonelgaz », « Payée par » « À payer ». Surligner « Saisies mais pas encore payées : comptées comme dettes dans la zakat. ». « Enregistrer ».
3. Sur la nouvelle ligne (badge « À payer »), cliquer « Payer » : « Payer la charge » › « Banque », n° de virement. « Payer ». Surligner « Banque » et « Charge payée. ».

**Narration FR** :
> Dernier onglet utile : les charges du magasin. Loyer, électricité, salaires, transport…
> La facture Sonelgaz arrive : douze mille dinars. Samira la note tout de suite, en À payer.
> Tant qu'elle n'est pas payée, elle compte comme une dette, par exemple dans le calcul de la zakat.
> Le jour du paiement, bouton Payer, par la banque. La charge peut aussi sortir du coffre ou d'une caisse.
> Les charges sont déduites du résultat dans les rapports.

**Narration AR** :
> آخر تبويب مفيد: «المصاريف» الخاصة بالمحل. الإيجار، والكهرباء، والرواتب، والنقل…
> وصلت فاتورة سونلغاز: اثنا عشر ألف دينار. تسجّلها سميرة فورًا، في خانة «غير مدفوعة».
> ما دامت غير مدفوعة، تُحسب دَينًا، مثلًا في حساب الزكاة.
> يوم الدفع، زر «دفع»، عن طريق «البنك». ويمكن أن تُدفع أيضًا من «الخزنة» أو من صندوق.
> تُخصم المصاريف من النتيجة في التقارير.

*(modifie les données)*

### Diapo 11 — `achats_recap` (card)
**À l'écran** :
1. Carte récapitulative, quatre lignes :
   - Commande : « Suggérer une commande » d'après le stock minimum.
   - Réception : tapez la facture comme imprimée (UG, remises, timbre) + montant de la facture papier.
   - Écart de plus de 1 DA : confirmé, et code du gérant pour la magasinière.
   - Paiement : coffre, banque ou caisse ouverte ; charges dans l'onglet « Charges ».

**Narration FR** :
> Pour résumer : on commande d'après le stock minimum, on tape la facture telle qu'elle est imprimée, avec le total du papier.
> Un écart de plus d'un dinar doit être confirmé, et approuvé par un responsable.
> Les paiements sortent du coffre, de la banque ou d'une caisse, et la dette de chaque fournisseur est toujours à jour.

**Narration AR** :
> للتلخيص: نطلب حسب الحد الأدنى للمخزون، ونكتب الفاتورة كما هي مطبوعة، مع مجموع الفاتورة الورقية.
> أي فرق يتجاوز دينارًا واحدًا يجب تأكيده، وموافقة مسؤول عليه.
> تخرج المدفوعات من الخزنة أو البنك أو صندوق، ويبقى دين كل مورد محيّنًا دائمًا.

---

## Vidéo 10 — Clients, crédit, fidélité et promotions (durée estimée : 6 min)

- **Objectif** : montrer comment le gérant suit les clients et leur carnet de crédit, encaisse un versement, fait une facture, crée une promotion, puis comment la caisse applique seule les promotions, les points et le contrôle du plafond.
- **Base de démo** : Jannah Market (`~/.local/share/com.supermarche.app/shops/jannah-market.db`)
- **Connexion** : Samira Boudiaf, Gérant, PIN 2222 (diapos 2 à 7, et accord du gérant en diapo 10) ; Mourad Haddad, Admin, PIN 1234 (diapo 8 seulement : l'onglet « Fidélité et réglages » n'est visible que pour l'Admin) ; Karim Mansouri, Caissier, PIN 1111 (diapos 9 et 10, sur « Caisse 1 »)
- **Données modifiées** : versement de 5 000 DA pour Amel Bensalem (diapo 4), client marqué « Relancé » (diapo 5), facture du ticket n° 72748 de SARL Bureau d'Études Tarik (diapo 6), nouvelle promotion « -10 % sur les huiles » (diapo 7), vente avec promotions à Mohamed Benali (diapo 9), vente à crédit au-delà du plafond à Naima Guerroudj (diapo 10) → à filmer sur une copie jetable de la base
- **Préparation** :
  - Faire une copie de la base Jannah Market et lancer l'application dessus.
  - Vérifier dans « Clients » › « Promotions » que « -10 % sur le café » (jusqu'au 24/12/2026) et « 3 pour 2 sur les yaourts Soummam » (jusqu'au 03/01/2027) sont « En cours » le jour du tournage ; sinon, prolonger leur date de fin avant de filmer.
  - Ouvrir une session sur « Caisse 1 » pour Karim avant la diapo 9.
  - Diapo 6 : la base contient une seule facture (2026/00001) ; la nouvelle facture doit prendre le n° 2026/00002 si le tournage a lieu en 2026.
  - Ne pas imprimer réellement le relevé (diapo 3) : montrer le bouton seulement.

### Diapo 1 — `intro_clients` (card)
**À l'écran** :
1. Carte titre : « Clients, crédit, fidélité et promotions ».
2. Sous-titre : « Le carnet de crédit, les points, les factures et les promotions automatiques ».

**Narration FR** :
> Dans un magasin de quartier, on vend souvent à crédit, à des clients qu'on connaît bien.
> Le menu Clients remplace le cahier : il garde le carnet de chaque client, ses points de fidélité, ses factures.
> On y prépare aussi les promotions, que la caisse applique toute seule.

**Narration AR** :
> في متجر الحي، نبيع كثيرًا بالكريدي لزبائن نعرفهم جيدًا.
> قائمة «الزبائن» تعوّض الكراس: تحفظ دفتر كل زبون، ونقاط الوفاء، وفواتيره.
> ونُحضّر فيها أيضًا التخفيضات التي يطبّقها الصندوق وحده.

### Diapo 2 — `liste_clients` (app)
**À l'écran** :
1. Connexion de Samira (PIN 2222). Menu « Clients », onglet « Clients ».
2. Surligner les quatre cases du haut : « Total à encaisser », « Clients qui doivent », « Dettes de plus de 60 jours », « Avances des clients ».
3. Cliquer sur le filtre « Plafond dépassé ». Surligner le badge rouge « Plafond dépassé » sur la ligne « Amel Bensalem ».
4. Taper « Amel » dans la recherche « Nom, téléphone, carte ou NIF… ».

**Narration FR** :
> Samira, la gérante, ouvre le menu Clients.
> En haut, elle voit le total à encaisser, le nombre de clients qui doivent, les dettes de plus de soixante jours et les avances.
> Le filtre Plafond dépassé montre les clients qui doivent plus que leur limite.
> Amel Bensalem doit plus de quinze mille cinq cents dinars, pour un plafond de quinze mille.
> La recherche marche avec le nom, le téléphone, la carte de fidélité ou le NIF.

**Narration AR** :
> سميرة، المسيرة، تفتح قائمة «الزبائن».
> في الأعلى ترى «المجموع المطلوب تحصيله»، و«زبائن عليهم دين»، و«ديون أكثر من 60 يومًا»، و«تسبيقات الزبائن».
> فلتر «تجاوزوا السقف» يُظهر الزبائن الذين تجاوز دينهم الحد.
> أمال بن سالم عليها أكثر من خمسة عشر ألفًا وخمسمائة دينار، وسقفها خمسة عشر ألف دينار.
> البحث يعمل بالاسم أو الهاتف أو بطاقة الوفاء أو رقم التعريف الجبائي.

### Diapo 3 — `fiche_client` (app)
**À l'écran** :
1. Cliquer sur « Amel Bensalem » : la fiche s'ouvre sur l'onglet « Relevé ».
2. Surligner les cases « Doit », « Plafond », « Points », « Achats », « Ancienneté de la dette ».
3. Cliquer « Ce mois ». Surligner les colonnes « Doit (+) », « Payé (−) », « Solde » et la ligne « Solde au début ».
4. Survoler le bouton « Imprimer le relevé » (sans imprimer).
5. Onglet « Fiche » : surligner les boutons « Particulier », « Revendeur », « Entreprise », puis « Peut acheter à crédit » et « Plafond de crédit (DA, 0 = sans plafond) ».

**Narration FR** :
> La fiche du client montre ce qu'il doit, son plafond, ses points et ses achats.
> L'ancienneté de la dette dit depuis combien de temps l'argent attend.
> L'onglet Relevé, c'est le carnet : chaque achat à crédit, chaque versement, avec le solde après chaque ligne.
> Une ligne du carnet ne s'efface jamais : une erreur se corrige par une nouvelle ligne.
> On peut imprimer le relevé pour le faire signer au client.
> Dans l'onglet Fiche, on choisit le type : particulier, revendeur ou entreprise.
> Seul le gérant permet le crédit et fixe le plafond.

**Narration AR** :
> بطاقة الزبون تُظهر دينه، وسقفه، ونقاطه، ومشترياته.
> «عمر الدين» يبيّن منذ متى ينتظر المال.
> تبويب «كشف الحساب» هو الدفتر: كل شراء بالكريدي، وكل دفعة، مع الرصيد بعد كل سطر.
> سطر الدفتر لا يُمحى أبدًا: الخطأ يُصحَّح بسطر جديد.
> يمكن «طباعة كشف الحساب» ليوقّعه الزبون.
> في تبويب «البطاقة» نختار النوع: «فرد» أو «تاجر» أو «شركة».
> المسير وحده يسمح بالكريدي ويحدد السقف.

### Diapo 4 — `versement` (app)
**À l'écran** :
1. Sur la fiche d'Amel Bensalem, cliquer « Encaisser un versement ».
2. Remplacer le montant proposé par 5000. « Mode de paiement » : « Espèces ».
3. « L'argent va dans » : choisir « Coffre / banque ». Surligner la ligne « Après ce versement : ».
4. Cliquer « Encaisser un versement ». Le message « Versement de Amel Bensalem enregistré » apparaît ; une ligne « Versement » s'ajoute au relevé.

**Narration FR** :
> Amel passe payer cinq mille dinars.
> Samira clique sur Encaisser un versement, tape le montant et choisit Espèces.
> Depuis le bureau, elle dit où va l'argent : au coffre, ou dans une caisse ouverte.
> L'écran montre déjà le solde après le versement.
> Si le client verse plus que sa dette, le reste devient une avance.

**Narration AR** :
> أمال تمرّ لتدفع خمسة آلاف دينار.
> تضغط سميرة على «تسجيل دفعة»، تكتب المبلغ وتختار «نقدًا».
> من المكتب، تحدد أين يذهب المال: إلى «الخزنة / البنك» أو إلى صندوق مفتوح.
> الشاشة تُظهر الرصيد بعد الدفعة.
> إذا دفع الزبون أكثر من دينه، يصبح الباقي تسبيقًا.

*(modifie les données)*

### Diapo 5 — `carnet_credit` (app)
**À l'écran** :
1. Onglet « Carnet de crédit », vue « À relancer ».
2. Surligner la colonne « Raison » (badges « Plafond dépassé », « Dette de N jours »).
3. Cliquer « Relancé » sur la première ligne : le bouton disparaît, la colonne « Relancé » affiche « Aujourd'hui ».
4. Cliquer la vue « Dettes par ancienneté ». Surligner les colonnes « 0 à 30 jours », « 31 à 60 jours », « Plus de 60 jours » et le bouton « Imprimer la liste ».

**Narration FR** :
> Le carnet de crédit donne la liste des clients à relancer.
> Un client y entre quand il dépasse son plafond, ou quand sa dette a plus de trente jours.
> Après l'appel, Samira clique sur Relancé : elle saura demain qui elle a déjà appelé.
> La vue Dettes par ancienneté coupe chaque dette en trois : moins de trente jours, trente et un à soixante, plus de soixante.
> Les versements paient toujours d'abord les plus vieilles dettes.

**Narration AR** :
> «دفتر الكريدي» يعطي قائمة الزبائن «للتذكير».
> يدخلها الزبون إذا تجاوز سقفه، أو إذا كان عمر دينه أكثر من ثلاثين يومًا.
> بعد الاتصال، تضغط سميرة على «تم التذكير»: هكذا تعرف غدًا من اتصلت به.
> عرض «الديون حسب العمر» يقسم كل دين إلى ثلاثة: أقل من ثلاثين يومًا، من واحد وثلاثين إلى ستين، و«أكثر من 60 يومًا».
> الدفعات تسدّد دائمًا الديون الأقدم أولًا.

*(modifie les données)*

### Diapo 6 — `facture_entreprise` (app)
**À l'écran** :
1. Onglet « Clients », chercher « Tarik », ouvrir « SARL Bureau d'Études Tarik » (badge « Entreprise »).
2. Onglet « Fiche » : surligner la section « Identifiants fiscaux » (NIF, RC, NIS, AI).
3. Onglet « Achats » : sur le ticket #72748, cliquer « Faire la facture ». La facture A4 s'affiche pour impression.
4. Surligner sur la facture : « Facture n° 2026/00002 », les colonnes « P.U. HT », « TVA », « Montant HT », la ligne « Arrêtée la présente facture à la somme de : ».
5. Fermer l'aperçu. Onglet « Factures » : surligner la nouvelle ligne et le bouton « Imprimer la facture ».

**Narration FR** :
> Pour une entreprise, le NIF est obligatoire.
> Dans l'onglet Achats, Samira clique sur Faire la facture à côté du ticket.
> La facture reprend les identifiants fiscaux des deux côtés, le détail hors taxes, la TVA, et la somme en lettres.
> Le numéro suit l'année : deux mille vingt-six, barre, deux. Il repart à un le premier janvier.
> Un ticket ne donne qu'une facture : la réimprimer redonne le même numéro.
> Si le ticket est retourné, son retour donne une facture d'avoir.

**Narration AR** :
> بالنسبة للشركة، رقم التعريف الجبائي إلزامي.
> في تبويب «المشتريات»، تضغط سميرة على «إعداد الفاتورة» بجانب التذكرة.
> الفاتورة تحمل الأرقام الجبائية للطرفين، والتفاصيل دون رسوم، والرسم على القيمة المضافة، والمبلغ بالحروف.
> الرقم يتبع السنة: ألفان وستة وعشرون، ثم اثنان. ويعود إلى واحد في أول جانفي.
> التذكرة تعطي فاتورة واحدة فقط: إعادة طباعتها تعطي نفس الرقم.
> وإذا أُرجعت التذكرة، يعطي الإرجاع فاتورة «أفوار».

*(modifie les données)*

### Diapo 7 — `nouvelle_promotion` (app)
**À l'écran** :
1. Onglet « Promotions ». Surligner la colonne « État » : « En cours » sur « -10 % sur le café » et « 3 pour 2 sur les yaourts Soummam », « Hors jour / heure » sur « Week-end : -20 DA sur Hamoud Boualem 2 L » (si le tournage n'est pas un samedi ou un dimanche), « Terminée » sur les anciennes.
2. Surligner la colonne « Remise donnée ».
3. Cliquer « Nouvelle promotion ». Nom : « -10 % sur les huiles ».
4. Survoler les quatre offres : « Pourcentage », « Montant par unité », « N achetés = M offerts », « Prix du lot ». Garder « Pourcentage », « Remise (%) » : 10.
5. « Articles concernés » : choisir « Catégorie », puis « Huiles » dans la liste. Le badge « Catégorie · Huiles » apparaît.
6. « Du » : date du jour ; « au » : dans 7 jours. Montrer les boutons « Lun » … « Dim » et les heures sans les remplir.
7. « Enregistrer » : message « Promotion enregistrée », la ligne apparaît « En cours ».

**Narration FR** :
> L'onglet Promotions montre chaque offre, son état et la remise déjà donnée.
> Samira crée une nouvelle promotion : moins dix pour cent sur les huiles.
> Il y a quatre sortes d'offre : un pourcentage, un montant par pièce, N achetés M offerts, ou un prix pour un lot.
> Elle choisit les articles concernés : ici toute la catégorie Huiles. On peut aussi choisir un article, ou une marque.
> Elle donne les dates. On peut aussi limiter à certains jours, à certaines heures ou à certains magasins.
> Pour arrêter une promotion, on décoche Promotion active.

**Narration AR** :
> تبويب «التخفيضات» يُظهر كل عرض، و«حالته»، و«التخفيض الممنوح».
> تُنشئ سميرة «تخفيض جديد»: ناقص عشرة بالمائة على الزيوت.
> هناك أربعة أنواع من العروض: «نسبة مئوية»، «مبلغ لكل وحدة»، «اشترِ N واحصل على M مجانًا»، أو «سعر الحزمة».
> تختار «السلع المعنية»: هنا كل «صنف» الزيوت. ويمكن أيضًا اختيار «سلعة» أو «علامة».
> تحدد التواريخ. ويمكن أيضًا تحديد بعض الأيام، أو بعض الساعات، أو بعض المحلات.
> لإيقاف تخفيض، نزيل علامة «تخفيض نشط».

*(modifie les données)*

### Diapo 8 — `reglages_fidelite` (app)
**À l'écran** :
1. Se déconnecter, connexion de Mourad (Admin, PIN 1234). « Clients » › « Fidélité et réglages ».
2. Surligner « Les clients gagnent des points », « Montant pour gagner 1 point (DA) » (100), « Valeur d'un point au paiement (DA) » (1), « Points minimum pour payer avec » (200).
3. Surligner la phrase d'exemple « Exemple : un panier de 1 000 DA donne 10 points… ».
4. Surligner « Relancer après (jours) » (30). Ne rien enregistrer.

**Narration FR** :
> Les règles des points sont dans Fidélité et réglages. Seul l'administrateur les change.
> Ici, le client gagne un point pour chaque tranche de cent dinars, et un point vaut un dinar à la caisse.
> Il lui faut au moins deux cents points pour payer avec.
> L'exemple sous les champs se calcule tout seul : un panier de mille dinars rend un pour cent au client.
> Le dernier réglage fixe après combien de jours une dette passe dans la liste à relancer.

**Narration AR** :
> قواعد النقاط في «الوفاء والإعدادات». المدير وحده يغيّرها.
> هنا، يربح الزبون نقطة عن كل مائة دينار، والنقطة تساوي دينارًا واحدًا في الصندوق.
> يحتاج إلى مائتي نقطة على الأقل للدفع بها.
> المثال تحت الخانات يُحسب وحده: سلة بألف دينار تُرجع واحدًا بالمائة للزبون.
> الإعداد الأخير، «التذكير بعد (أيام)»، يحدد بعد كم يومًا يدخل الدين قائمة التذكير.

### Diapo 9 — `promo_en_caisse` (app)
**À l'écran** :
1. Connexion de Karim (Caissier, PIN 1111) sur « Caisse 1 », session ouverte.
2. Scanner (ou taper) la carte de fidélité 2990000000019 : message « Client : Mohamed Benali », le nom s'affiche dans la zone client.
3. Ajouter « Huile Elio 2 L » : badge « -10 % sur les huiles » − 25,00 DA sous la ligne.
4. Ajouter « Café moulu Facto 250 g » : badge « -10 % sur le café » − 40,00 DA.
5. Ajouter 2 × « Yaourt aromatisé Soummam 110 g Fraise » puis 1 × « Yaourt aromatisé Soummam 110 g Vanille » : badge « 3 pour 2 sur les yaourts Soummam » − 25,00 DA.
6. Surligner en bas « Promotions : − 90,00 DA » et le total 635,00 DA.
7. « Payer » › « Carte CIB » (F3) › valider. Sur le ticket imprimé, surligner « Promo … » sous les lignes, « Économies promotions », « Points gagnés / utilisés » (+6) et « Vos points ».

**Narration FR** :
> À la caisse, Karim scanne la carte de fidélité de Mohamed Benali.
> Il passe une huile, un café et trois yaourts Soummam.
> Il ne fait rien de plus : la caisse trouve seule la promotion de chaque ligne et l'affiche sous l'article.
> Pour les yaourts, deux fraises et une vanille comptent ensemble : la moins chère est offerte.
> Si deux promotions visent le même article, la caisse garde la plus grosse remise : elles ne s'additionnent pas.
> Le ticket montre les économies, et Mohamed gagne six points sur six cent trente-cinq dinars.

**Narration AR** :
> في الصندوق، يمسح كريم بطاقة الوفاء لمحمد بن علي.
> يمرّر زيتًا وقهوة وثلاثة ياغورت صومام.
> لا يفعل أي شيء آخر: الصندوق يجد وحده تخفيض كل سطر ويُظهره تحت السلعة.
> بالنسبة للياغورت، اثنان بالفراولة وواحد بالفانيليا يُحسبون معًا: الأرخص مجاني.
> إذا استهدف تخفيضان نفس السلعة، يحتفظ الصندوق بالتخفيض الأكبر: لا يُجمعان.
> التذكرة تُظهر «توفير التخفيضات»، ويربح محمد ست نقاط على ستمائة وخمسة وثلاثين دينارًا.

*(modifie les données)*

### Diapo 10 — `credit_plafond` (app)
**À l'écran** :
1. Toujours Karim sur « Caisse 1 ». Bouton « Client » (F4), chercher « Naima », choisir « Naima Guerroudj » (elle doit 14 999,81 DA pour un plafond de 15 000 DA ; ne pas prendre Amel Bensalem, repassée sous son plafond après le versement de la diapo 4).
2. Ajouter « Huile Elio 1 L ».
3. « Payer » › « Crédit » (F6). Surligner le message « Doit déjà … · plafond 15 000,00 DA · plafond dépassé, le code du gérant sera demandé ».
4. Valider : la fenêtre « Approbation du gérant » s'ouvre. Samira tape son PIN 2222 dans « Code PIN du gérant ».
5. La vente passe ; surligner « Reste dû au carnet » sur le ticket.

**Narration FR** :
> Naima achète une huile à crédit.
> Karim choisit le mode Crédit. L'écran rappelle sa dette et son plafond : avec ce ticket, elle le dépasse.
> Un caissier ne peut pas dépasser le plafond seul : la caisse demande le code du gérant.
> Samira tape son code, et la vente passe. L'accord est gardé dans le journal.
> Le ticket indique ce qui reste dû au carnet.

**Narration AR** :
> نعيمة تشتري زيتًا بالكريدي.
> يختار كريم طريقة الكريدي. الشاشة تذكّر بدينها وسقفها: مع هذه التذكرة تتجاوزه، «تجاوز السقف، سيُطلب رمز المسير».
> لا يستطيع البائع تجاوز السقف وحده: الصندوق يطلب «الرمز السري للمسير».
> تكتب سميرة رمزها، وتمرّ عملية البيع. الموافقة تبقى محفوظة في السجل.
> التذكرة تُظهر «الباقي في الدفتر».

*(modifie les données)*

### Diapo 11 — `recap_clients` (card)
**À l'écran** :
1. Carte récapitulative, cinq lignes :
   - Le carnet : chaque achat à crédit et chaque versement, jamais effacés.
   - Plafond : au-delà, le code du gérant.
   - Points : 1 point par 100 DA, réglé par l'administrateur.
   - Factures : à partir d'un ticket, numérotées par année, avoir pour les retours.
   - Promotions : la caisse applique seule la meilleure, une par ligne.

**Narration FR** :
> Pour résumer : le carnet garde chaque achat à crédit et chaque versement.
> Au-delà du plafond, il faut le code du gérant.
> Les points se gagnent à chaque achat et se dépensent à la caisse.
> Les factures se font à partir d'un ticket, avec un numéro par année.
> Et les promotions s'appliquent toutes seules, la meilleure sur chaque ligne.

**Narration AR** :
> للتلخيص: الدفتر يحفظ كل شراء بالكريدي وكل دفعة.
> بعد السقف، يجب رمز المسير.
> النقاط تُربح مع كل شراء وتُصرف في الصندوق.
> الفواتير تُعدّ انطلاقًا من تذكرة، برقم لكل سنة.
> والتخفيضات تُطبَّق وحدها، الأفضل على كل سطر.

---

## Vidéo 11 — Rapports et zakat (durée estimée : 6 min)

- **Objectif** : montrer au patron où lire ses chiffres : tableau de bord, journal des ventes, rapports Z, état des recettes avec charges, TVA G50, marges par article, puis le calcul de la zakat.
- **Base de démo** : Jannah Market (`~/.local/share/com.supermarche.app/shops/jannah-market.db`)
- **Connexion** : Mourad Haddad, Admin, PIN 1234 (la zakat est réservée à l'administrateur)
- **Données modifiées** : diapo 10 (« Enregistrer » un calcul de zakat) → à filmer sur une copie jetable de la base
- **Préparation** : poste « PC bureau », langue FR, thème clair. Vérifier que l'onglet « Zakat » propose 23 500 DA comme prix de l'or (dernier calcul enregistré de la base). Les chiffres changent avec la date du jour : la narration ne cite pas de montants de ventes. Avec cette base, les dettes fournisseurs dépassent le stock : sans saisie, le nissab n'est pas atteint ; la diapo 9 saisit un solde en banque pour montrer un cas où la zakat est due.

### Diapo 1 — `intro_rapports` (card)
**À l'écran** :
1. Carte titre : « Rapports et zakat » — logo du magasin, sous-titre « Jannah Market ».

**Narration FR** :
> Dans cette vidéo, nous allons lire les chiffres du magasin. Ventes du jour, rapports de caisse, état des recettes pour le comptable, TVA du mois, marges par article. Et pour finir, le calcul de la zakat du commerce.

**Narration AR** :
> في هذا الفيديو سنقرأ أرقام المحل: مبيعات اليوم، وتقارير الصناديق، وكشف المداخيل للمحاسب، والرسم على القيمة المضافة لكل شهر، والهوامش حسب المنتج. وفي الأخير، حساب زكاة التجارة.

### Diapo 2 — `tableau_de_bord` (app)
**À l'écran** :
1. Menu « Rapports » (surligner), onglet « Tableau de bord ».
2. Période « Aujourd'hui » : surligner les cartes « Ventes nettes TTC », « Panier moyen », « Marge brute », puis le badge de comparaison « vs même jour sem. dernière ».
3. Surligner « Espèces attendues », « Ruptures de stock », « Crédits clients ».
4. Choisir « Ce mois-ci » : montrer le graphique « Ventes des 30 derniers jours », survoler une colonne, puis « Ventes par heure » et « Top 10 des articles ».

**Narration FR** :
> Le menu « Rapports » s'ouvre sur le « Tableau de bord ». En haut, les ventes nettes du jour, le nombre de tickets, le panier moyen et la marge brute. Chaque carte se compare à hier et au même jour de la semaine dernière. La carte « Espèces attendues » dit combien il doit y avoir dans les tiroirs en ce moment. « Ruptures de stock » et « Crédits clients » signalent ce qui demande votre attention. En dessous, les ventes jour par jour, les heures de pointe et les dix articles qui rapportent le plus.

**Narration AR** :
> تُفتح قائمة «التقارير» على «لوحة القيادة». في الأعلى: «صافي المبيعات (متضمن الرسوم)» لليوم، وعدد التذاكر، و«متوسط السلة»، و«الهامش الإجمالي». كل بطاقة تُقارن بالأمس وبنفس اليوم من الأسبوع الماضي. بطاقة «النقد المنتظر» تقول كم يجب أن يكون في الأدراج الآن. و«نفاد المخزون» و«ديون الزبائن» تنبّهك إلى ما يحتاج إلى متابعة. وتحتها المبيعات يومًا بيوم، وساعات الذروة، وأفضل عشرة منتجات.

### Diapo 3 — `journal_ventes` (app)
**À l'écran** :
1. Onglet « Ventes », regroupement « Par jour », période « Ce mois-ci ».
2. Surligner les colonnes « Espèces », « Électronique », « Retours », « Droit de timbre », « Total », puis la ligne « Total ».
3. Cliquer sur la ligne d'hier : écran « Tickets du … ».
4. Bouton « Retours » pour filtrer, puis « Tous » ; cliquer un ticket : aperçu, surligner « Ticket 80 mm ». Fermer, « Retour ».

**Narration FR** :
> L'onglet « Ventes » est le journal du mois. Une ligne par jour : les espèces, les paiements électroniques, les retours, le droit de timbre et le total encaissé. Un clic sur un jour ouvre tous ses tickets. On peut ne garder que les retours. Et un clic sur un ticket le montre exactement comme il a été imprimé. Le bouton « Ticket 80 mm » le réimprime.

**Narration AR** :
> تبويب «المبيعات» هو سجل الشهر. سطر لكل يوم: النقد، والدفع الإلكتروني، و«المرتجعات»، و«حق الطابع»، والمجموع المحصّل. النقر على يوم يفتح كل تذاكره. ويمكن إظهار المرتجعات فقط. والنقر على تذكرة يعرضها كما طُبعت تمامًا، وزر «تذكرة 80 مم» يعيد طباعتها.

### Diapo 4 — `ventes_caisse_caissier` (app)
**À l'écran** :
1. Revenir à « Ventes », cliquer « Par caisse » : surligner « Caisse 1 » et « Caisse 2 ».
2. Cliquer « Par caissier » : surligner « Karim Mansouri » et « Amina Cherif ».
3. Cliquer « Par heure ».
4. Cliquer « Exporter (Excel) » : montrer le fichier ouvert dans le tableur (facultatif).

**Narration FR** :
> Les mêmes chiffres se regroupent autrement. « Par caisse », pour comparer Caisse 1 et Caisse 2. « Par caissier », pour voir ce que Karim et Amina ont encaissé. « Par heure », pour savoir quand renforcer l'équipe. Le bouton « Exporter (Excel) » enregistre le tableau avec sa ligne de total, prêt à ouvrir dans Excel.

**Narration AR** :
> يمكن تجميع نفس الأرقام بطريقة أخرى. «حسب الصندوق» لمقارنة الصندوق الأول والثاني. «حسب أمين الصندوق» لمعرفة ما حصّله كريم وأمينة. «حسب الساعة» لمعرفة متى نُعزّز الفريق. وزر «تصدير (Excel)» يحفظ الجدول مع سطر المجموع، جاهزًا للفتح في Excel.

### Diapo 5 — `rapports_z` (app)
**À l'écran** :
1. Onglet « Rapports Z », vue « Rapports Z », période « Ce mois-ci ».
2. Surligner les colonnes « Espèces comptées » et « Écart » (badges vert / orange / rouge).
3. Cliquer le Z le plus récent : fenêtre « Rapport Z n° … » ; surligner « Imprimer A4 / PDF » et « Ticket 80 mm ».
4. Fermer, cliquer « Rapport journalier », choisir hier : surligner les colonnes « Caisse 1 », « Caisse 2 », « Total », puis le bloc « Clôtures (rapports Z) du jour ».

**Narration FR** :
> Chaque clôture de caisse crée un rapport Z. La liste montre, pour chaque Z, les espèces comptées et l'écart : vert quand la caisse est juste, rouge quand il manque de l'argent. Un clic rouvre le Z : on le réimprime en A4 pour le classeur, ou sur l'imprimante de caisse. Le « Rapport journalier » met toutes les caisses d'une journée sur une seule page, avec la TVA, la marge et les clôtures du jour.

**Narration AR** :
> كل إغلاق صندوق يُنشئ تقرير Z. القائمة تعرض لكل تقرير «النقد المعدود» و«الفارق»: بالأخضر إذا كان الصندوق مضبوطًا، وبالأحمر إذا نقص المال. النقر يعيد فتح التقرير: نطبعه بـ«طباعة A4 / PDF» للأرشيف، أو بـ«تذكرة 80 مم» على طابعة الصندوق. و«التقرير اليومي» يجمع كل صناديق اليوم في صفحة واحدة، مع الرسم والهامش وإغلاقات اليوم.

### Diapo 6 — `etat_des_recettes` (app)
**À l'écran** :
1. Onglet « État des recettes », période « Mois dernier », « Par jour ».
2. Bloc « Chiffre d'affaires » : surligner « Ventes brutes TTC », « Remises », « Retours », « Ventes nettes TTC », « Total encaissé ».
3. Bloc « Marge » : surligner « Coût d'achat des marchandises vendues » et « Marge brute ».
4. Bloc « Charges » : surligner « Loyer », « Électricité et gaz », « Salaires », puis « Résultat (marge − charges) ».
5. Cliquer « Imprimer / PDF » : aperçu A4 avec cases de signature.

**Narration FR** :
> L'« État des recettes » est le document à donner au comptable. On part des ventes brutes, on retire les promotions, les remises et les retours : ce sont les ventes nettes, avec la TVA et le hors taxe. On retire ensuite le coût d'achat de ce qui a été vendu : c'est la marge brute. Enfin, les charges saisies dans le menu « Fournisseurs », comme le loyer, l'électricité ou les salaires, donnent le résultat du mois. Le bouton « Imprimer / PDF » sort une page A4 à signer.

**Narration AR** :
> «كشف المداخيل» هو الوثيقة التي تُسلَّم للمحاسب. ننطلق من «المبيعات الإجمالية متضمنة الرسوم»، ونطرح العروض والتخفيضات والمرتجعات: فنحصل على صافي المبيعات، مع الرسم والمبلغ خارج الرسوم. ثم نطرح «تكلفة شراء البضائع المبيعة»: فنحصل على «الهامش الإجمالي». وأخيرًا «المصاريف» المسجلة في قائمة «الموردون»، كالكراء والكهرباء والأجور، تعطي «النتيجة (الهامش − المصاريف)». وزر «طباعة / PDF» يُخرج صفحة A4 للتوقيع.

### Diapo 7 — `tva_g50` (app)
**À l'écran** :
1. Onglet « TVA (G50) », période « Cette année ».
2. Premier tableau : surligner « HT 19 % », « HT 9 % », « TVA collectée ».
3. Second tableau : surligner « TVA déductible (achats) », « Crédit du mois précédent », « TVA à payer », « Crédit à reporter ».
4. Surligner la note en bas du tableau.

**Narration FR** :
> Pour la déclaration G50, l'onglet « TVA » fait le calcul mois par mois. D'un côté, la TVA collectée sur les ventes, taux par taux. De l'autre, la TVA payée sur les factures fournisseurs validées, moins les avoirs. La différence est la TVA à payer. Si les achats dépassent les ventes, le crédit passe au mois suivant. Faites toujours vérifier ces chiffres par votre comptable.

**Narration AR** :
> لتصريح G50، يحسب تبويب الرسم كل شهر على حدة. من جهة «الرسم المحصّل» على المبيعات، نسبة بنسبة. ومن جهة أخرى الرسم المدفوع على فواتير الموردين المصادق عليها، مطروحًا منه التخفيضات. والفرق هو «الرسم الواجب دفعه». وإذا تجاوزت المشتريات المبيعات، يُرحَّل الرصيد الدائن إلى الشهر الموالي. واطلب دائمًا من محاسبك مراجعة هذه الأرقام.

### Diapo 8 — `produits_marges` (app)
**À l'écran** :
1. Onglet « Produits », « Par article », « Ce mois-ci ».
2. Cliquer l'en-tête « Taux de marge » pour trier : surligner un badge rouge et un badge orange.
3. Cliquer « Par catégorie ».
4. Cliquer « Sans vente », choisir « 90 jours » : surligner le résumé « … articles immobilisent … » et un badge « Jamais vendu ».

**Narration FR** :
> L'onglet « Produits » montre ce que rapporte chaque article : quantité, ventes, coût d'achat, marge et taux de marge. Un clic sur une colonne trie le tableau. En rouge, les articles vendus à perte. En orange, ceux qui gagnent moins de dix pour cent. La vue « Sans vente » liste les articles en stock qui ne se vendent plus, et l'argent qu'ils immobilisent.

**Narration AR** :
> تبويب «المنتجات» يبيّن ما يجلبه كل منتج: الكمية، والمبيعات، وتكلفة الشراء، والهامش، و«نسبة الهامش». النقر على عمود يرتّب الجدول. بالأحمر المنتجات المبيعة بخسارة، وبالبرتقالي التي تربح أقل من عشرة بالمائة. وعرض «بدون مبيعات» يسرد المنتجات الموجودة في المخزون التي لم تعد تُباع، والمال الذي تجمّده.

### Diapo 9 — `zakat_saisie` (app)
**À l'écran** :
1. Onglet « Zakat » : surligner le texte d'explication, puis « Date du calcul » et la date hégirienne dessous.
2. Surligner « Prix d'un gramme d'or (DA) » (23 500).
3. Surligner les champs remplis : « Marchandise en stock (DA) », « Argent en caisse (DA) », « Crédits clients à recevoir (DA) », « Dettes fournisseurs (DA) », « Autres dettes à court terme (DA) ».
4. Sous le stock, cliquer « Utiliser ce montant » (valeur au prix de vente hors TVA).
5. Saisir 6000000 dans « Argent en banque et CCP (DA) ».

**Narration FR** :
> L'onglet « Zakat » est réservé à l'administrateur. Le logiciel remplit tout seul ce qu'il connaît : la marchandise en stock, l'argent des caisses, les crédits clients, les dettes fournisseurs et les charges à payer. Vous saisissez le prix du gramme d'or du jour. Pour le stock, le logiciel propose aussi sa valeur au prix de vente hors TVA, retenue par la plupart des savants : un clic sur « Utiliser ce montant ». Ajoutons enfin l'argent en banque : six millions de dinars.

**Narration AR** :
> تبويب «الزكاة» خاص بالمدير. يملأ البرنامج وحده ما يعرفه: البضاعة في المخزون، ونقود الصناديق، وديون الزبائن، وديون الموردين، والمصاريف غير المدفوعة. وأنت تُدخل «سعر غرام الذهب (دج)» لهذا اليوم. وبالنسبة للمخزون، يقترح البرنامج أيضًا قيمته بسعر البيع دون الرسم، وهي التي يأخذ بها أكثر العلماء: نقرة على «استعمال هذا المبلغ». ولنُضف أخيرًا النقود في البنك: ستة ملايين دينار.

### Diapo 10 — `zakat_resultat` (app)
**À l'écran** :
1. Bloc « Résultat » : surligner « Total des biens », « Total des dettes », « Montant soumis à la zakat », « Nissab (85 g d'or) », puis « Zakat à verser (2,5 %) ».
2. Saisir une « Remarque » (« Zakat de l'année »), cliquer « Enregistrer » : message « Calcul enregistré dans l'historique », le bouton devient « Enregistré ».
3. Surligner la ligne ajoutée dans « Calculs enregistrés » et la phrase « Prochaine zakat après une année lunaire : … ».
4. Cliquer « Imprimer / PDF » : aperçu A4.

**Narration FR** :
> Le calcul est immédiat. On additionne les biens, on retire les dettes. Le nissab vaut quatre-vingt-cinq grammes d'or : ici, vingt-trois mille cinq cents dinars fois quatre-vingt-cinq, soit un million neuf cent quatre-vingt-dix-sept mille cinq cents dinars. Si le montant soumis l'atteint, la zakat est de deux et demi pour cent. Sinon, rien n'est dû. « Enregistrer » garde le calcul dans l'historique, avec la date hégirienne, et le logiciel annonce la date de la prochaine zakat, une année lunaire plus tard. La feuille s'imprime en A4.

**Narration AR** :
> الحساب فوري: نجمع الأموال ونطرح الديون. النصاب يساوي خمسة وثمانين غرامًا من الذهب: هنا ثلاثة وعشرون ألفًا وخمسمائة دينار مضروبة في خمسة وثمانين، أي مليون وتسعمائة وسبعة وتسعون ألفًا وخمسمائة دينار. إذا بلغه «المبلغ الخاضع للزكاة»، فالزكاة اثنان ونصف بالمائة. وإلا فلا شيء. زر «حفظ» يحفظ الحساب في السجل مع التاريخ الهجري، ويعلن البرنامج تاريخ الزكاة القادمة بعد حول هجري. وتُطبع الورقة بحجم A4.

*(modifie les données)*

### Diapo 11 — `recap_rapports` (card)
**À l'écran** :
1. Carte récapitulative : « Tableau de bord · Ventes · Rapports Z · État des recettes · TVA (G50) · Produits · Zakat ».

**Narration FR** :
> En résumé : le tableau de bord pour la journée, le journal des ventes et les rapports Z pour contrôler les caisses, l'état des recettes et la TVA pour le comptable, les marges pour vos prix, et la zakat calculée en quelques clics. Tout se lit sur place, sans internet.

**Narration AR** :
> باختصار: لوحة القيادة لمتابعة اليوم، وسجل المبيعات وتقارير Z لمراقبة الصناديق، وكشف المداخيل والرسم للمحاسب، والهوامش لضبط أسعارك، والزكاة تُحسب ببضع نقرات. وكل ذلك داخل المحل، بدون إنترنت.

---

## Vidéo 12 — Téléphones : IMEI, garantie et SAV (durée estimée : 5 min 30)

- **Objectif** : montrer la vente d'un téléphone avec son IMEI et sa garantie, puis le suivi d'une réparation : réception par l'IMEI, code de déverrouillage protégé, états, pièce, acompte, restitution.
- **Base de démo** : Phone Store (`~/.local/share/com.supermarche.app/shops/phone-store.db`)
- **Connexion** : Riad Mekki, Caissier (vendeur), PIN 1111 (diapos 2 à 7) ; Samir Bouzidi, Gérant, PIN 2222 (diapos 8 à 10)
- **Données modifiées** : vente en caisse (diapo 2), création de deux réparations avec acompte (diapos 5, 6 et 7), changements d'état, pièce sortie du stock et restitution (diapos 9 et 10) → à filmer sur une copie jetable de la base
- **Préparation** :
  - La base doit avoir été ouverte au moins une fois par la version actuelle du serveur : au 14/12/2026, le fichier de démo n'a pas encore les tables du SAV (elles sont créées au démarrage).
  - « Caisse 1 » doit être ouverte par Riad Mekki (c'est le cas dans la base du 14/12/2026 ; sinon l'ouvrir avant de filmer).
  - Article vendu : « Samsung Galaxy A16 128 Go Noir » (34 900 DA, garantie 12 mois, 5 IMEI en stock). Client : « Yacine Hadjadj ». Pièce : « Verre trempé Galaxy A16 » (700 DA, en stock).
  - Deuxième client, fictif : « Walid Kaci », 0550 12 34 56, « Redmi Note 12 », IMEI inconnu 860000000000001.
  - Noter l'IMEI choisi à la diapo 2 pour le retaper à la diapo 5.

### Diapo 1 — `intro_imei_sav` (card)
**À l'écran** :
1. Carte titre : « Téléphones : IMEI, garantie et SAV » — sous-titre « Phone Store ».

**Narration FR** :
> Dans un magasin de téléphones, chaque appareil a son numéro, l'IMEI. Nous allons vendre un téléphone avec son IMEI et sa garantie. Puis nous suivrons une réparation, du dépôt jusqu'au retour chez le client.

**Narration AR** :
> في محل الهواتف، لكل جهاز رقمه الخاص: رقم IMEI. سنبيع هاتفًا مع رقمه وضمانه. ثم نتابع عملية تصليح، من الإيداع إلى تسليم الجهاز للزبون.

### Diapo 2 — `vente_avec_imei` (app)
**À l'écran** :
1. Connexion Riad Mekki (PIN 1111), menu « Caisse ».
2. Taper « Galaxy A16 » dans « Scanner ou chercher (3*code pour 3 articles)… », choisir « Samsung Galaxy A16 128 Go Noir ».
3. Fenêtre « Quel numéro de série ? » (surligner la liste des IMEI en stock) : cliquer le premier IMEI.
4. Surligner sous la ligne du ticket « IMEI : … ».
5. F4 « Client » : chercher « Yacine », choisir « Yacine Hadjadj ».
6. F10 « Espèces sans rendu ».

**Narration FR** :
> Riad est à la caisse. Il cherche le Galaxy A16 cent vingt-huit gigas noir. Comme ce téléphone est suivi par IMEI, la caisse demande : « Quel numéro de série ? ». Riad scanne l'IMEI de la boîte, ou le choisit dans la liste des téléphones en stock. L'IMEI s'affiche sous la ligne. Il choisit le client, Yacine Hadjadj : il devient l'acheteur de ce téléphone. Paiement : trente-quatre mille neuf cents dinars en espèces.

**Narration AR** :
> رياض في الصندوق. يبحث عن هاتف Galaxy A16 بسعة مائة وثمانية وعشرين غيغا، باللون الأسود. ولأن هذا الهاتف متابَع برقم IMEI، يسأل الصندوق: «أي رقم تسلسلي؟». يمسح رياض الرقم من العلبة، أو يختاره من قائمة الهواتف الموجودة في المخزون. يظهر الرقم تحت السطر. ثم يختار «الزبون» ياسين حجاج، فيصبح مشتري هذا الهاتف. الدفع: أربعة وثلاثون ألفًا وتسعمائة دينار نقدًا.

*(modifie les données)*

### Diapo 3 — `ticket_et_garantie` (app)
**À l'écran** :
1. Ticket imprimé (filmer le papier ou l'aperçu d'impression) : surligner « IMEI : … » et « Garantie jusqu'au … » (un an plus tard).
2. Menu « Stock », onglet « Numéros de série » : chercher l'IMEI vendu.
3. Surligner l'état « Vendu », le client, la date de vente et la fin de garantie ; ouvrir la fiche et montrer « Historique ».

**Narration FR** :
> Sur le ticket, l'IMEI et la date de fin de garantie sont imprimés : douze mois à partir d'aujourd'hui. Dans « Stock », onglet « Numéros de série », on retrouve chaque téléphone : reçu de quel fournisseur, vendu quand, à quel client, et jusqu'à quand il est garanti.

**Narration AR** :
> على التذكرة يُطبع رقم IMEI وتاريخ نهاية الضمان: اثنا عشر شهرًا ابتداءً من اليوم. وفي «المخزون»، تبويب «الأرقام التسلسلية»، نجد كل هاتف: من أي مورد استُلم، ومتى بيع، ولأي زبون، وإلى متى هو مضمون.

### Diapo 4 — `sav_liste` (app)
**À l'écran** :
1. Menu « SAV / Réparations ».
2. Surligner les cartes « En cours », « En retard », « Prêts, non récupérés », « Encaissé ce mois ».
3. Surligner la recherche « N° de ticket, client, téléphone, appareil, IMEI… » et le bouton « Nouvelle réparation ».

**Narration FR** :
> Quelques jours plus tard, Yacine revient : l'écran de son téléphone clignote. Riad ouvre « SAV / Réparations ». En haut, les réparations en cours, celles en retard, les appareils prêts qui attendent leur client, et ce qui a été encaissé ce mois. On retrouve une réparation par son numéro, le nom, le téléphone ou l'IMEI.

**Narration AR** :
> بعد أيام، يعود ياسين: شاشة هاتفه ترمش. يفتح رياض «خدمة ما بعد البيع / التصليح». في الأعلى: عمليات التصليح «قيد المعالجة»، و«متأخرة»، والأجهزة «جاهزة ولم تُستلم»، و«المحصّل هذا الشهر». ونجد أي تصليح برقمه، أو باسم الزبون، أو بهاتفه، أو برقم IMEI.

### Diapo 5 — `reception_par_imei` (app)
**À l'écran** :
1. Cliquer « Nouvelle réparation ».
2. Bloc « Appareil » : taper l'IMEI vendu à la diapo 2 dans « IMEI / N° de série », cliquer « Chercher ».
3. Surligner le cadre : « Samsung Galaxy A16 128 Go Noir », badge « Sous garantie », « Acheté ici le … », « Garantie jusqu'au … ».
4. Cliquer « Reprendre l'acheteur : Yacine Hadjadj » ; surligner le client en haut et la case cochée « Réparation sous garantie (rien à payer pour le client) ».

**Narration FR** :
> Riad clique « Nouvelle réparation » et tape l'IMEI. Le logiciel reconnaît le téléphone : vendu ici, sous garantie jusqu'à l'an prochain. La marque et le modèle se remplissent tout seuls. Un clic sur « Reprendre l'acheteur » met Yacine comme client. Et la case « Réparation sous garantie » est déjà cochée : Yacine n'aura rien à payer.

**Narration AR** :
> ينقر رياض على «تصليح جديد» ويكتب رقم IMEI. يتعرّف البرنامج على الهاتف: بِيع هنا، و«تحت الضمان» حتى السنة القادمة. وتمتلئ العلامة والطراز تلقائيًا. نقرة على «استعمال المشتري» تضع ياسين كزبون. وخانة «تصليح تحت الضمان» مؤشَّرة مسبقًا: لن يدفع ياسين شيئًا.

### Diapo 6 — `reception_details_code` (app)
**À l'écran** :
1. « Panne décrite par le client » : « L'écran clignote et devient noir ».
2. « Accessoires laissés » : cliquer « Chargeur » et « Coque ».
3. « État de l'appareil » : « Petite rayure au dos ».
4. « Code de déverrouillage » : taper 1590 (surligner les points qui masquent le code et l'aide « Gardé secret… »).
5. « Date promise » : dans trois jours ; « Technicien » : Samir Bouzidi.
6. Cliquer « Enregistrer et imprimer le reçu » : aperçu du « Reçu de dépôt » ; surligner le numéro SAV, les conditions et « Code de déverrouillage : fourni (non imprimé) ».

**Narration FR** :
> Riad décrit la panne, coche les accessoires laissés, le chargeur et la coque, et note l'état de l'appareil. Yacine donne son code de déverrouillage : il est masqué à l'écran et ne sera jamais imprimé. Riad fixe la date promise et choisit le technicien, Samir. « Enregistrer et imprimer le reçu » : la réparation reçoit son numéro, et le reçu de dépôt sort, avec les conditions et deux signatures.

**Narration AR** :
> يصف رياض العطل، ويؤشّر على «الملحقات المتروكة»: الشاحن والغلاف، ويسجّل حالة الجهاز. يعطي ياسين «رمز فتح القفل»: يظهر مخفيًا على الشاشة ولن يُطبع أبدًا. يحدد رياض «تاريخ الموعد» ويختار التقني سمير. ثم «حفظ وطباعة الوصل»: يأخذ التصليح رقمه، ويخرج «وصل الإيداع» مع الشروط وخانتي التوقيع.

*(modifie les données)*

### Diapo 7 — `reparation_hors_garantie` (app)
**À l'écran** :
1. « Liste », « Nouvelle réparation ».
2. Client : « Nouveau (nom et téléphone) » : « Walid Kaci », « 0550 12 34 56 ».
3. IMEI 860000000000001, « Chercher » : surligner « IMEI inconnu de la boutique : appareil acheté ailleurs. » ; « Marque et modèle » : « Redmi Note 12 ».
4. Panne « Batterie qui ne charge plus », « Prix estimé (DA) » 4000, « Acompte versé maintenant (DA) » 1000.
5. Surligner « Mode de paiement » « Espèces » et le bouton présélectionné « Caisse 1 — Riad Mekki ».
6. « Enregistrer et imprimer le reçu ».

**Narration FR** :
> Autre client : Walid apporte un téléphone acheté ailleurs. L'IMEI est inconnu de la boutique : la réparation sera payante. Riad annonce un prix estimé de quatre mille dinars et encaisse un acompte de mille dinars en espèces. L'argent entre directement dans le tiroir de sa caisse, et apparaîtra comme une entrée d'espèces à la clôture.

**Narration AR** :
> زبون آخر: وليد يحمل هاتفًا اشتراه من مكان آخر. رقم IMEI غير معروف في المحل: التصليح سيكون مدفوعًا. يعلن رياض «السعر التقديري» أربعة آلاف دينار، ويقبض عربونًا بألف دينار نقدًا. يدخل المال مباشرة إلى درج صندوقه، ويظهر كإدخال نقود عند الإغلاق.

*(modifie les données)*

### Diapo 8 — `code_deverrouillage` (app)
**À l'écran** :
1. Ouvrir la réparation de Yacine : la ligne « Code de déverrouillage » affiche « •••••• », sans bouton (surligner).
2. Menu utilisateur › « Déconnexion ».
3. Connexion Samir Bouzidi (PIN 2222), « SAV / Réparations », ouvrir la réparation de Yacine.
4. Cliquer « Afficher » : le code 1590 apparaît ; puis « Masquer ».

**Narration FR** :
> Le code de déverrouillage est protégé. Sur l'écran de Riad, il reste caché, sans bouton pour l'afficher. Samir, le gérant et technicien, se connecte. Lui a le droit de le voir : un clic sur « Afficher ». Chaque consultation du code est notée dans le journal, avec le nom et l'heure.

**Narration AR** :
> «رمز فتح القفل» محمي. على شاشة رياض يبقى مخفيًا، بدون زر لإظهاره. يتصل سمير، المسيّر والتقني. له الحق في رؤيته: نقرة على «إظهار». وكل اطلاع على الرمز يُسجَّل في السجل، مع الاسم والساعة.

### Diapo 9 — `suivi_etats_piece` (app)
**À l'écran** :
1. Bouton « Passer en diagnostic », remarque « Nappe de l'écran à changer », « Confirmer ».
2. « Commencer la réparation », « Confirmer ».
3. « + Ajouter une pièce » : chercher « Verre trempé A16 », choisir « Verre trempé Galaxy A16 » (surligner « Stock : … »), « Quantité » 1, « Ajouter une pièce ».
4. Surligner la carte « Montants » : « Sous garantie : rien à payer », « À payer par le client » 0.
5. « Réparation terminée : prêt », « Confirmer ».
6. Surligner la carte « Historique » (chaque étape avec Samir et l'heure).

**Narration FR** :
> Samir fait avancer la réparation : diagnostic, avec une remarque, puis réparation. Il ajoute une pièce prise dans le stock, un verre trempé : elle sort du stock tout de suite. Comme le téléphone est sous garantie, le client n'a rien à payer. Réparation terminée : l'appareil passe à « Prêt ». L'historique garde chaque étape, avec qui l'a faite et quand.

**Narration AR** :
> يُقدّم سمير التصليح: «بدء التشخيص» مع ملاحظة، ثم «بدء التصليح». ويضيف قطعة من المخزون، واقي شاشة: تخرج من المخزون فورًا. ولأن الهاتف تحت الضمان، لا يدفع الزبون شيئًا. «انتهى التصليح: جاهز»: يصبح الجهاز «جاهز». و«السجل» يحفظ كل مرحلة، مع من قام بها ومتى.

*(modifie les données)*

### Diapo 10 — `restitution` (app)
**À l'écran** :
1. Bouton « Rendre l'appareil » : fenêtre « Rendre l'appareil », surligner « Rien à payer. ».
2. Cliquer « Appareil rendu » : état « Rendu », aperçu du « Bon de restitution » (surligner les travaux, la pièce sans prix, « Reste à payer »).
3. Revenir à « Liste » : surligner la réparation de Walid (état « Reçu », acompte déjà versé).

**Narration FR** :
> Yacine revient chercher son téléphone. « Rendre l'appareil » : sous garantie, rien à payer. Le bon de restitution s'imprime, avec les travaux et la pièce changée, et la signature du client. Pour Walid, ce sera différent : le technicien saisira la main-d'œuvre et les pièces, et à la restitution, le logiciel calculera le reste à payer, acompte déduit, et l'encaissera dans la caisse choisie.

**Narration AR** :
> يعود ياسين لاستلام هاتفه. «تسليم الجهاز»: تحت الضمان، «لا شيء للدفع.». يُطبع «وصل الاسترجاع» مع الأشغال المنجزة والقطعة المستبدلة وتوقيع الزبون. أما وليد فالأمر مختلف: سيُدخل التقني اليد العاملة والقطع، وعند التسليم يحسب البرنامج «الباقي للدفع» بعد خصم العربون، ويقبضه في الصندوق المختار.

*(modifie les données)*

### Diapo 11 — `recap_imei_sav` (card)
**À l'écran** :
1. Carte récapitulative : « IMEI scanné à la vente · Garantie sur le ticket · Réception par l'IMEI · Code protégé · Pièces du stock · Acompte en caisse · Bon de restitution ».

**Narration FR** :
> En résumé : l'IMEI est scanné à la vente, la garantie s'imprime sur le ticket, et au SAV, l'IMEI suffit pour retrouver l'achat et la garantie. Le code de déverrouillage reste protégé, les pièces sortent du stock, et chaque dinar encaissé est suivi jusqu'au retour de l'appareil.

**Narration AR** :
> باختصار: يُمسح رقم IMEI عند البيع، ويُطبع الضمان على التذكرة، وفي خدمة ما بعد البيع يكفي الرقم لإيجاد الشراء والضمان. يبقى رمز فتح القفل محميًا، وتخرج القطع من المخزون، وكل دينار مقبوض يُتابَع حتى تسليم الجهاز.

---

## Vidéo 13 — Paramètres et sauvegarde (durée estimée : 5 min)

- **Objectif** : régler la société et ses identifiants légaux, ajouter une caisse, créer un utilisateur, changer l'apparence, faire la sauvegarde du soir et savoir restaurer, consulter le journal, et préparer un téléphone (HTTPS).
- **Base de démo** : Jannah Market (`~/.local/share/com.supermarche.app/shops/jannah-market.db`)
- **Connexion** : Mourad Haddad, Admin, PIN 1234 (identifiant `admin`, mot de passe de la base de démo `demo1234`, à taper pour la restauration).
- **Données modifiées** : diapo 3 (nouvelle caisse « Caisse 3 »), diapo 4 (nouvel utilisateur), diapo 6 (fichier de sauvegarde créé à côté de la base), diapo 7 (restauration : toutes les sessions fermées) → à filmer sur une copie jetable de la base, placée dans un dossier à part (la sauvegarde s'écrit dans un dossier `backups` à côté de la base).
- **Préparation** : copier Jannah Market dans un dossier dédié et démarrer le serveur dessus ; aucune caisse ne doit vendre pendant la diapo 7. Pour la diapo 6, une clé USB branchée sur le PC serveur (facultatif). Une image PNG de logo sur le poste (facultatif).

### Diapo 1 — `parametres_intro` (card)
**À l'écran** :
1. Carte titre : « Paramètres et sauvegarde » ; sous-titre : « Société · Caisses · Utilisateurs · Apparence · Sauvegarde ».

**Narration FR** :
> Dernière vidéo : les réglages de l'administrateur.
> La société, les caisses, les comptes du personnel, l'apparence.
> Et surtout, la sauvegarde du soir.

**Narration AR** :
> الفيديو الأخير: إعدادات المدير.
> الشركة، والصناديق، وحسابات الموظفين، والمظهر.
> وخاصة النسخة الاحتياطية في المساء.

### Diapo 2 — `societe_identifiants` (app)
**À l'écran** :
1. Connexion Mourad Haddad (PIN 1234). « Administration » › « Société ».
2. Surligner l'aide « Ces informations figurent sur les factures (décret exécutif 05-468). »
3. Surligner « Forme juridique », « Capital social », « N° RC (registre du commerce) », « NIF (15 chiffres) », « NIS », « Article d'imposition (AI) ».
4. Effacer le dernier chiffre du NIF, cliquer « Enregistrer » : message « Le NIF doit contenir exactement 15 chiffres. » Remettre le chiffre (000116001234567), « Enregistrer » : « Enregistré. »

**Narration FR** :
> Dans Administration, l'onglet Société.
> Ces informations sont imprimées sur les factures : forme juridique, capital, registre du commerce, NIF, NIS et article d'imposition.
> Le logiciel vérifie les numéros : le NIF et le NIS ont quinze chiffres, l'article d'imposition onze.
> Il manque un chiffre ? Le NIF est refusé. On corrige, et on enregistre.

**Narration AR** :
> في «الإدارة»، تبويب «الشركة».
> هذه المعلومات تُطبع على الفواتير: «الشكل القانوني»، و«رأس المال»، و«رقم السجل التجاري»، ورقم التعريف الجبائي، ورقم التعريف الإحصائي، و«رقم المادة الجبائية (AI)».
> يتحقق البرنامج من الأرقام: الـNIF والـNIS خمسة عشر رقمًا، ورقم المادة أحد عشر رقمًا.
> ينقص رقم؟ يُرفض الـNIF. نصحح ثم نحفظ.

*(modifie les données)* (réenregistre la même valeur)

### Diapo 3 — `magasins_et_caisses` (app)
**À l'écran** :
1. Onglet « Magasins et caisses ». Surligner le magasin « Jannah Market Ouled Fayet » et sa ligne « Caisses » : « Caisse 1 », « Caisse 2 ».
2. Cliquer « Ajouter une caisse » ; « Nom de la caisse » : Caisse 3 ; valider.
3. Surligner « Renommer » et « Désactiver » à côté de « Caisse 3 ».
4. Surligner le bouton « Nouveau » (magasin) sans l'utiliser.

**Narration FR** :
> L'onglet Magasins et caisses.
> Jannah Market a deux caisses. Pour une troisième, on clique sur Ajouter une caisse, on la nomme, et c'est fait.
> Il suffit ensuite d'ouvrir le logiciel sur le nouveau PC.
> Une caisse se renomme ou se désactive, mais ne se supprime pas : son historique reste.
> Pour un deuxième magasin, le bouton Nouveau crée le magasin avec sa première caisse.

**Narration AR** :
> تبويب «المحلات والصناديق».
> لدى Jannah Market صندوقان. لإضافة ثالث، ننقر «إضافة صندوق»، نكتب «اسم الصندوق»، وانتهى.
> ثم يكفي فتح البرنامج في الحاسوب الجديد.
> الصندوق يمكن «إعادة التسمية» أو «تعطيل»، لكنه لا يُحذف: يبقى تاريخه.
> لمحل ثانٍ، زر «جديد» ينشئ المحل مع صندوقه الأول.

*(modifie les données)*

### Diapo 4 — `utilisateurs` (app)
**À l'écran** :
1. Onglet « Utilisateurs » : surligner les colonnes « Rôle », « Magasins », « Accès » (badges « Mot de passe », « PIN ») et « Statut ».
2. « Nouveau » : « Nom » : Yacine Larbi ; « Code PIN » : 5555 ; « Rôle » : Caissier ; cocher le magasin ; « Actif » coché ; « Enregistrer ».
3. Sur la ligne de Karim Mansouri, cliquer « Réinitialiser » : surligner la fenêtre « Nouvel accès pour Karim Mansouri » et son aide ; cliquer « Annuler ».
4. Surligner l'emplacement du bouton « Débloquer » (expliquer qu'il apparaît sur un compte « Bloqué »).

**Narration FR** :
> L'onglet Utilisateurs.
> Pour un nouveau caissier : son nom, un code PIN, le rôle Caissier, et son magasin. On enregistre.
> Pas besoin de mot de passe pour la caisse : le code PIN suffit. L'administrateur, lui, garde aussi un mot de passe.
> Quelqu'un a oublié son code ? Bouton Réinitialiser : on lui donne un nouveau code.
> Après cinq erreurs, un compte est bloqué ; le bouton Débloquer le libère tout de suite.
> Un employé qui part ? On décoche Actif. Son historique reste.

**Narration AR** :
> تبويب «المستخدمون».
> لأمين صندوق جديد: اسمه، و«الرمز السري»، و«الدور» أمين الصندوق، و«المحلات». ثم «حفظ».
> لا حاجة لكلمة مرور في الصندوق: الرمز السري يكفي. أما المدير فيحتفظ أيضًا بكلمة مرور.
> نسي أحدهم رمزه؟ زر «إعادة تعيين»: نعطيه رمزًا جديدًا.
> بعد خمسة أخطاء يُحظر الحساب، وزر «فتح الحساب» يحرّره فورًا.
> موظف يغادر؟ نزيل علامة «نشط». يبقى تاريخه.

*(modifie les données)*

### Diapo 5 — `boutique_apparence` (app)
**À l'écran** :
1. Onglet « Boutique et apparence ». Surligner « Nom du logiciel » (Jannah Market) et « Langue par défaut ».
2. Cliquer la couleur « Bleu » : tout l'écran change (aperçu). Surligner « Aperçu », « Mode clair », « Mode sombre ».
3. (Facultatif) « Choisir une image » pour le logo.
4. Cliquer « Annuler les modifications » : la couleur verte revient.

**Narration FR** :
> L'onglet Boutique et apparence.
> Le nom affiché dans le logiciel, la langue de l'écran de connexion, la couleur principale et le logo.
> Quand on choisit une couleur, tout l'écran la prend tout de suite, en aperçu, en mode clair comme en mode sombre.
> On enregistre si ça plaît. Sinon, Annuler les modifications.

**Narration AR** :
> تبويب «المتجر والمظهر».
> «اسم البرنامج» الظاهر، و«اللغة الافتراضية» لشاشة الدخول، و«اللون الرئيسي»، و«الشعار».
> عند اختيار لون، تأخذه الشاشة كلها فورًا كـ«معاينة»، في الوضع الفاتح والداكن.
> نحفظ إن أعجبنا، وإلا «إلغاء التغييرات».

### Diapo 6 — `sauvegarde_du_soir` (app)
**À l'écran** :
1. Onglet « Sauvegarde ». Surligner le texte d'aide et la ligne « Base de données ».
2. Cliquer « Sauvegarder maintenant » : « Copie en cours… » puis « Sauvegarde créée : … ».
3. Surligner la nouvelle ligne dans « Sauvegardes du dossier habituel » (« Date », « Fichier », « Taille »).
4. (Facultatif, clé USB) Taper le dossier de la clé dans « Ou dans un autre dossier de l'ordinateur serveur », cliquer « Sauvegarder dans ce dossier ».

**Narration FR** :
> La sauvegarde, c'est la copie complète de vos données : articles, ventes, clients, comptes.
> Chaque soir, après la clôture des caisses, cliquez sur Sauvegarder maintenant.
> Les caisses peuvent continuer à vendre pendant la copie.
> La sauvegarde apparaît dans la liste, avec sa date et sa taille.
> Et gardez une copie hors du magasin : sur une clé USB branchée au PC serveur, avec ce deuxième bouton.

**Narration AR** :
> النسخة الاحتياطية نسخة كاملة من بياناتك: السلع، والمبيعات، والزبائن، والحسابات.
> كل مساء، بعد غلق الصناديق، انقر «إنشاء نسخة الآن».
> يمكن للصناديق مواصلة البيع أثناء النسخ.
> تظهر النسخة في القائمة بتاريخها وحجمها.
> واحتفظ بنسخة خارج المحل: على مفتاح USB موصول بالحاسوب الخادم، بالزر الثاني «حفظ النسخة في هذا المجلد».

*(modifie les données)* (crée un fichier)

### Diapo 7 — `restaurer_une_sauvegarde` (app)
**À l'écran** :
1. Sur la ligne de la sauvegarde, cliquer « Restaurer ».
2. Surligner « Revenir aux données de la sauvegarde du … » et l'avertissement en orange.
3. Taper le mot de passe dans « Votre mot de passe administrateur » ; cliquer « Restaurer » : « Restauration… ».
4. Surligner « La sauvegarde du … est restaurée. » et « Copie des données remplacées : … ».
5. Cliquer « Recharger et se reconnecter » : écran « Connexion ».

**Narration FR** :
> En cas de problème, on peut revenir à une sauvegarde.
> Attention : tout ce qui a été saisi depuis disparaît. Les caisses doivent être arrêtées.
> Le logiciel demande le mot de passe de l'administrateur.
> Avant de restaurer, il garde une copie des données du jour : on peut donc revenir en arrière.
> Ensuite tout le monde se reconnecte.

**Narration AR** :
> عند حدوث مشكلة، يمكن الرجوع إلى نسخة احتياطية.
> انتبه: كل ما أُدخل بعدها سيُحذف. يجب أن تكون الصناديق متوقفة.
> يطلب البرنامج «كلمة مرور المدير».
> قبل الاسترجاع يحتفظ بنسخة من بيانات اليوم، فيمكن التراجع.
> بعد ذلك يعيد الجميع تسجيل الدخول.

*(modifie les données)*

### Diapo 8 — `journal_d_audit` (app)
**À l'écran** :
1. Reconnexion Mourad Haddad (PIN 1234). « Administration » › « Journal d'audit ».
2. Surligner les colonnes « Date », « Utilisateur », « Action », « Détails », « Approuvé par ».
3. Ouvrir la liste des filtres : surligner « Tiroir et clôtures », « Approbations », « Sauvegardes ». Choisir « Sauvegardes » : la ligne « Restauration d'une sauvegarde ».
4. Choisir « Tous les utilisateurs » › Karim Mansouri, et une période.

**Narration FR** :
> Le Journal d'audit garde la trace de tout : connexions, ventes annulées, remboursements, écarts de caisse, changements de prix, sauvegardes.
> On filtre par type, par personne et par période.
> Ici, la restauration qu'on vient de faire.
> Le gérant peut le consulter aussi. Personne ne peut l'effacer.

**Narration AR** :
> «سجل التدقيق» يحفظ أثر كل شيء: تسجيلات الدخول، والمبيعات الملغاة، والإرجاعات، وفوارق الصندوق، وتغييرات الأسعار، والنسخ الاحتياطية.
> نصفّي حسب النوع، والشخص، والفترة.
> هنا الاسترجاع الذي قمنا به للتو.
> يمكن للمسيّر الاطلاع عليه أيضًا. ولا أحد يستطيع مسحه.

### Diapo 9 — `telephones_https` (card)
**À l'écran** :
1. Schéma en trois étapes : « 1. Sur le téléphone, ouvrir http://<serveur>:3000/certificat.crt » → « 2. Installer le certificat (Paramètres › Sécurité › Certificat CA) » → « 3. Ouvrir https://<serveur>:3443 : le cadenas s'affiche ».
2. En bas : « Appareil photo : Chrome sur Android ».
3. Mention : « (en cours) ».

**Narration FR** :
> Pour compter le stock avec l'appareil photo d'un téléphone, il faut l'adresse sécurisée du serveur.
> Une seule fois par téléphone : on télécharge le certificat du magasin, on l'installe dans les paramètres du téléphone, puis on ouvre l'adresse en https.
> Le scan par l'appareil photo marche dans Chrome sur Android.

**Narration AR** :
> لعدّ المخزون بكاميرا الهاتف، يلزم العنوان الآمن للخادم.
> مرة واحدة لكل هاتف: نحمّل شهادة المحل، ونثبّتها في إعدادات الهاتف، ثم نفتح العنوان بـ https.
> المسح بالكاميرا يعمل في متصفح Chrome على أندرويد.

### Diapo 10 — `parametres_recap` (card)
**À l'écran** :
1. Liste : « Société : NIF, NIS, RC, AI » · « Une caisse = un poste » · « Un code PIN par employé » · « Sauvegarde chaque soir + clé USB » · « Journal d'audit ».
2. « Fin de la série ».

**Narration FR** :
> En résumé : des identifiants légaux justes, un code PIN pour chaque employé, et une sauvegarde chaque soir, copiée sur une clé USB.
> C'est la fin de cette série. Bon travail avec votre magasin !

**Narration AR** :
> باختصار: معرّفات قانونية صحيحة، ورمز سري لكل موظف، ونسخة احتياطية كل مساء تُنسخ على مفتاح USB.
> هذه نهاية السلسلة. عملًا موفقًا في محلّك!
