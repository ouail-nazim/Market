# Postes et caisses

Un **poste** est un PC, un navigateur ou un téléphone qui utilise le logiciel du magasin. Chaque poste a un
identifiant fixe (gardé dans `config.json` pour l'application installée, dans le navigateur sinon). Le serveur
le reconnaît à chaque appel.

- **Contrôle des postes** activé : seuls les postes acceptés par un administrateur ou un gérant peuvent se
  connecter. Un PC inconnu branché sur le réseau du magasin ne peut pas encaisser.
- Un poste de **caisse** est lié à **sa** caisse (« Caisse 3 ») : il l'ouvre tout seul, et son en-tête affiche la
  caisse et le nom du poste.
- Une caisse n'est ouverte que sur **un seul poste** à la fois.
- Le poste du **bureau** et les **téléphones** n'ont pas de caisse (pas de menu « Caisse »).
- Le **PC serveur** peut aussi être une caisse (c'est le cas d'un magasin à un seul PC).

L'écran : **Administration › Postes** (droit « Accepter et gérer les postes » : Admin et Gérant).

## Ajouter un nouveau PC de caisse

1. **Sur le nouveau PC** : installez `Supermarche_<version>_x64-setup.exe` (voir le [README](../README.md)).
2. Ouvrez Supermarché. Écran **« Type de poste »** : choisissez **« Poste caisse ou bureau »**, puis
   « Ce poste est : **une caisse** ».
3. Le logiciel cherche le serveur sur le réseau et le propose. S'il ne le trouve pas, tapez l'adresse du serveur
   (ex. `192.168.1.10`, affichée sur le PC serveur dans le menu de son icône près de l'horloge) et cliquez sur
   **« Tester »** : « Serveur trouvé. ». Cliquez sur **« Valider »**.
4. Le PC affiche **« Poste non enregistré »** et un **code d'appairage** à 6 chiffres (ex. `033 904`).
   Tapez un nom clair dans « Nom du poste » (ex. « Caisse 3 – PC entrée ») et cliquez sur
   **« Enregistrer le nom »**.
5. **Sur un poste déjà en service** (le serveur ou le bureau), connecté en administrateur ou gérant :
   **Administration › Postes**. Le nouveau poste est en haut de la liste, sur fond orange, avec
   « En attente » et son code. **Vérifiez que le code est le même** que sur le nouveau PC.
6. Cliquez sur **« Accepter »** sur sa ligne. Dans le formulaire :
   - « Nom » : le nom du poste (modifiable) ;
   - « Type » : **Caisse** ;
   - « Magasin » : le magasin du PC ;
   - « Caisse » : une caisse existante, ou **« Nouvelle caisse… »** pour la créer tout de suite (le nom proposé
     est la caisse suivante, ex. « Caisse 3 »).
   Cliquez sur **« Accepter »**.
7. **Le nouveau PC passe tout seul** à l'écran de connexion (en 3 secondes environ). Le caissier se connecte
   avec son PIN : l'ouverture de caisse ne propose que **la caisse de ce poste**, et l'écran affiche
   « Poste : Caisse 3 – PC entrée · Caisse de ce poste : Caisse 3 ». Après l'ouverture, l'en-tête de la caisse
   affiche « Caisse 3 · <caissier> · depuis <heure> · Poste : Caisse 3 – PC entrée ».

Le PC du bureau s'ajoute de la même façon, avec « le bureau » à l'étape 2 et le type **Bureau** à l'étape 6.
Un téléphone ouvre l'adresse du serveur dans Chrome : il apparaît dans la liste comme « Téléphone » et
s'accepte de la même façon.

## La liste des postes

| Colonne | Contenu |
|---|---|
| « Nom » | nom du poste ; « Ce poste » sur celui que vous utilisez ; le code d'un poste en attente ; « Caisse ouverte : Caisse 3 · Karim » si une caisse tourne dessus |
| « Statut » | « En attente », « Accepté » ou « Révoqué » ; « En ligne » si le poste a donné signe de vie depuis moins d'une minute, sinon « Hors ligne » |
| « Type » | Caisse, Bureau, Téléphone ou Serveur |
| « Magasin · Caisse » | le magasin et la caisse liée (« Sans caisse » sinon) |
| « Dernier contact » | date et heure, adresse IP, version du logiciel |

Boutons de chaque ligne :
- **« Accepter »** (poste en attente), **« Accepter de nouveau »** (poste révoqué) : formulaire ci-dessus.
- **« Modifier »** : renommer, changer le type, le magasin ou la caisse liée.
- **« Révoquer »** : le poste est déconnecté tout de suite et affiche « Poste révoqué ». Il ne peut plus rien
  faire jusqu'à ce qu'il soit accepté de nouveau. Même avec le contrôle désactivé, un poste révoqué reste dehors.
- **« Oublier »** : le poste disparaît de la liste ; s'il revient, il redemande l'accès comme un nouveau poste.

On ne peut ni révoquer ni oublier le poste qu'on utilise. La liste se met à jour toute seule toutes les
5 secondes.

## Réglages

En haut de l'onglet (modifiables par un administrateur seulement) :
- **« Contrôle des postes »** : activé, seuls les postes acceptés se connectent. Il est **activé sur une nouvelle
  installation** (le PC qui fait la première installation est accepté comme « Serveur » et lié à « Caisse 1 ») et
  **désactivé sur un magasin déjà en service** avant cette version : tout fonctionne comme avant, et chaque
  poste qui se connecte apparaît quand même dans la liste. Pour l'activer, faites-le depuis un poste
  accepté (sinon : « Ce poste doit d'abord être accepté. »).
- **« Accepter automatiquement les nouveaux postes »** (désactivé par défaut) : les nouveaux postes sont acceptés
  dès leur arrivée, dans le premier magasin, sans caisse liée. Pratique pendant l'installation de plusieurs PC ;
  à désactiver ensuite.

## Une caisse, un poste

- Un poste lié à une caisse ouvre **toujours** celle-là, quelle que soit la caisse demandée.
- Une caisse ouverte sur un poste ne peut pas être ouverte sur un autre : la tuile affiche
  « Ouverte par Karim · sur le poste Caisse 1 – PC » et le message « Cette caisse est déjà ouverte sur le poste
  « Caisse 1 – PC » ». La **reprise** d'une caisse garde ses règles habituelles : comptage du tiroir, et accord
  d'un responsable (PIN) si la caisse a servi il y a moins de 30 minutes.
- Si un caissier se connecte sur un autre poste que celui où sa caisse est ouverte, l'écran « Votre caisse est
  ouverte sur un autre poste » lui propose de vendre depuis l'autre poste ou de **clôturer** la caisse ici
  (comptage du tiroir).
- Une caisse ouverte avant que le poste soit lié à une autre caisse : « Une autre caisse est ouverte à votre
  nom » ; on la clôture, puis on ouvre la caisse du poste.
- Un PC changé à la même caisse (même caisse liée) reprend la session en cours.
- Dans **Magasins et caisses**, chaque caisse affiche son poste (« Poste : Caisse 3 – PC entrée » ou
  « aucun poste »), et « Ajouter une caisse » crée directement la caisse suivante.

## Journal d'audit

Filtre « Postes » : « Demande d'un nouveau poste », « Poste accepté », « Poste accepté automatiquement »,
« Poste modifié », « Poste révoqué », « Poste oublié », « Réglages des postes ». La création d'une caisse depuis
le formulaire d'un poste écrit aussi sa ligne « Caisse créée ».

## Sans Internet ni Wi-Fi

Le logiciel n'a **jamais** besoin d'Internet, ni d'un routeur, ni d'une passerelle, ni d'un DNS.

**Un seul PC (le cas le plus simple).** Au premier lancement, écran « Type de poste » : laissez
**« Poste unique ou serveur (serveur et caisse sur ce PC) »** (choix proposé par défaut) et validez. Puis
l'écran « Bienvenue » (société, magasin, administrateur). Ce PC est aussitôt accepté comme « Serveur » et lié à
« Caisse 1 » : pas de code d'appairage, pas d'adresse à taper, aucun câble réseau nécessaire. Si ce PC est
réinstallé plus tard, il est accepté de nouveau tout seul au démarrage.

**Plusieurs PC reliés par câble à un petit switch.** Un switch Ethernet simple (4 ou 8 ports, sans
configuration) et un câble par PC suffisent ; une box ou un routeur sans abonnement Internet marche aussi.
- Le PC serveur choisit « Poste unique ou serveur », les autres « Poste caisse ou bureau » (voir plus haut).
- « Rechercher sur le réseau » trouve le serveur par un message diffusé sur le réseau local : rien d'autre à
  régler. Sinon, tapez l'adresse du serveur et « Tester ».
- Sans routeur, Windows donne tout seul à chaque PC une adresse en `169.254.x.x` au bout d'une minute environ ;
  elle fonctionne, mais elle peut changer. D'où le conseil suivant.

**Adresse IP fixe du serveur (conseillé dès qu'il y a plusieurs PC).** Ainsi l'adresse tapée sur les caisses
ne change jamais. Sur le PC serveur, sous Windows 10 ou 11 :
1. Paramètres › Réseau et Internet › **Ethernet** › cliquez sur la connexion.
2. « Attribution d'adresse IP » › **Modifier** › choisissez **Manuel** › activez **IPv4**.
3. Adresse IP : `192.168.1.10` ; Masque de sous-réseau (ou longueur du préfixe) : `255.255.255.0` (ou `24`) ;
   **laissez vides** la passerelle et le DNS. Enregistrez.
4. Sur chaque caisse, faites de même avec `192.168.1.11`, `192.168.1.12`, … (même masque, passerelle et DNS
   vides), ou laissez-les automatiques si un routeur distribue les adresses.
5. Vérifiez que le profil du réseau est **Privé** (Paramètres › Réseau et Internet › Ethernet › Profil réseau) :
   le pare-feu n'ouvre les ports du logiciel que sur un réseau privé.

Avec un routeur qui distribue les adresses (box), choisissez plutôt une adresse fixe hors de sa plage, ou
réservez l'adresse du serveur dans le routeur.

## Pour le développeur

- Chaque appel API porte l'identifiant du poste dans `args._device` (`src/api.ts`, `device.id()`).
- `device_hello {device_id, name, kind, version}` → `{status, pairing_code, store, register, control, …}` :
  premier appel de chaque poste, puis battement toutes les 30 s ; l'écran d'appairage le rappelle toutes
  les 3 s. Code : `src-tauri/src/device.rs` (table `device`, réglages `device_control` et
  `device_auto_accept`), `till.rs` (`post_register`, `current`), `api.rs` (`dispatch_from`).
- Avant acceptation, seuls `device_hello`, `setup_status`, `setup` et `shop_branding` passent ; sinon les erreurs
  `device_pending`, `device_unknown`, `device_revoked` renvoient l'écran à l'appairage.
- Le PC serveur appelle sa base sans passer par le réseau (pas d'adresse IP) : un `device_hello` de type
  `server` arrivé ainsi est accepté d'office. Par HTTP, « server » n'est qu'un souhait, soumis à l'acceptation.
- Tests : `cargo test device` ; scénarios manuels : [docs/tests/postes.md](tests/postes.md).
