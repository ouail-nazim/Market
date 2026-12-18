# Supermarché

Logiciel de gestion de magasin fait pour l'Algérie : caisse, articles, stock, achats, clients, rapports et SAV,
en français et en arabe. **Il fonctionne sans Internet**, sur le réseau local du magasin.

Un seul fichier d'installation par système : `Supermarche_<version>_x64-setup.exe` pour Windows,
`.deb` (ou `.AppImage`) pour Ubuntu. Il contient tout : l'interface, la logique, la base de données et, sous
Windows, le composant d'affichage WebView2. Rien d'autre à installer, rien à télécharger.

## Pour quels magasins

Le logiciel s'adapte à 8 types de commerce (une base de démonstration existe pour chacun) :

| Type | Exemple de démonstration | Particularités utilisées |
|---|---|---|
| Supermarché | `jannah` | plusieurs caisses, balance, promotions, gros volume d'articles |
| Téléphonie | `phone` | numéros IMEI, garantie, réparations (SAV), réservations |
| Supérette | `superette` | carnet de crédit des clients du quartier, réassort |
| Parfumerie | `parfumerie` | variantes (contenance), fidélité |
| Cosmétiques | `cosmetiques` | lots et dates limites, marques |
| Vêtements | `vetements` | tailles et couleurs (variantes), étiquettes |
| Sacs et accessoires | `sacs` | variantes, étiquettes, réservations |
| Boucherie | `boucherie` | articles pesés (codes-barres de balance) |

## Ce que fait le logiciel

- **Caisse** : douchette ou recherche (français / arabe), espèces, carte, crédit, remboursements, ouverture et clôture, rapport Z, ticket.
- **Articles et stock** : variantes, packs, balance, lots et DLC, IMEI, étiquettes, import Excel, transferts entre magasins, inventaires (aussi au téléphone).
- **Achats** : commandes, réceptions, factures fournisseurs, paiements, dettes, charges.
- **Clients** : carnet de crédit avec plafond, versements, fidélité, promotions, factures.
- **Rapports** : tableau de bord, ventes, résultat, TVA G50, rapports Z, zakat.
- **SAV et réservations**.
- **Administration** : société, magasins, caisses, utilisateurs, rôles et droits, approbation par PIN du gérant, sauvegardes, journal d'audit.

Le guide complet : [docs/guide](docs/guide/00-presentation.md).

## Architecture

```
                 réseau local du magasin (câble ou Wi-Fi, sans Internet)
   ┌──────────────┐
   │  PC serveur  │  garde la base de données (SQLite), sert les autres postes
   │  ports 3000  │  HTTP  : caisses et bureau
   │        3443  │  HTTPS : téléphones (appareil photo)
   └──────┬───────┘
          ├── Caisse 1, Caisse 2 (application installée, rôle « caisse »)
          ├── PC du bureau        (application installée, rôle « bureau »)
          └── Téléphones          (navigateur : https://<adresse du serveur>:3443)
```

- La même application est installée sur tous les PC. Au premier lancement, on choisit le **type de poste**.
- Le **PC serveur** démarre avec Windows, tourne dans la zone de notification (près de l'horloge) et garde la base.
  Il doit rester allumé pendant les heures d'ouverture. Un onduleur est conseillé.
- Les **caisses** et le **bureau** n'ont pas de base : ils travaillent sur celle du serveur. Si le serveur ne
  répond plus, ils affichent « Serveur injoignable » et réessaient seuls toutes les 3 secondes.
- Les **téléphones** n'installent rien : ils ouvrent l'adresse HTTPS du serveur dans Chrome.

## Installation sous Windows (10 et 11)

Le même fichier `Supermarche_<version>_x64-setup.exe` sert pour tous les PC. Installez **d'abord le PC serveur**,
puis chaque caisse.

> Le fichier n'est pas encore signé : Windows affiche « Windows a protégé votre ordinateur » (SmartScreen).
> Cliquez sur **Informations complémentaires**, puis **Exécuter quand même**. L'installation demande ensuite les
> droits d'administrateur (pour le pare-feu).

### 1. Le PC serveur

1. Donnez-lui une **adresse IP fixe** (réservation DHCP dans la box, ou adresse manuelle), par exemple `192.168.1.10`.
2. Vérifiez que le réseau Windows est en **Réseau privé** (Paramètres › Réseau et Internet › propriétés du
   réseau › Profil réseau : Privé). Les règles du pare-feu ne s'appliquent qu'aux réseaux privés.
3. Lancez le `.exe` et suivez l'assistant (cochez « Créer un raccourci sur le bureau » à la fin). L'installation :
   - copie le logiciel dans `C:\Program Files\Supermarche` ;
   - installe WebView2 s'il manque (sans Internet) ;
   - ouvre le pare-feu pour les ports du logiciel : TCP 3000 (caisses), TCP 3443 (téléphones),
     UDP 3000 (recherche du serveur par les caisses) ;
   - crée le raccourci du menu Démarrer et du bureau.
4. Ouvrez Supermarché. Écran **« Type de poste »** : choisissez **« Poste unique ou serveur »** (un magasin à un seul PC s'arrête là, sans réseau : voir [Sans Internet ni Wi-Fi](docs/postes.md#sans-internet-ni-wi-fi)). L'écran montre l'adresse que
   les autres postes utiliseront (`http://192.168.1.10:3000`). Validez.
5. Créez la société, le magasin et le compte administrateur (écran « Bienvenue »).

Le serveur démarre maintenant **avec Windows**, même sans ouvrir la fenêtre. Fermer la fenêtre ne l'arrête pas :
il reste dans la zone de notification. Menu de son icône : état et adresse du serveur, « Ouvrir »,
« Type de poste… », « Quitter (arrête le serveur) ».

### 2. Chaque caisse et le PC du bureau

1. Lancez le même `.exe` et suivez l'assistant.
2. Ouvrez Supermarché. Écran « Type de poste » : choisissez **« Poste caisse ou bureau »**, puis « une caisse » ou
   « le bureau ».
3. Le logiciel cherche le serveur sur le réseau et le propose. Sinon, tapez son adresse (`192.168.1.10`) et
   cliquez sur **« Tester »**. Validez.
4. Le poste affiche un **code** et « En attente de validation par l'administrateur » : voir
   [Ajouter un nouveau PC de caisse](#ajouter-un-nouveau-pc-de-caisse).

### Ajouter un nouveau PC de caisse

Un nouveau PC ne travaille qu'une fois accepté par l'administrateur, pour qu'un PC inconnu branché sur le
réseau ne puisse pas encaisser. Sur un poste déjà en service : **Administration › Postes**, vérifiez le code
affiché sur le nouveau PC, validez-le et choisissez sa caisse. Le nouveau PC s'ouvre tout seul.
Détails : [docs/postes.md](docs/postes.md).

### Changer le type de poste

- PC serveur : icône de la zone de notification › « Type de poste… ».
- Caisse ou bureau : bouton « Type de poste » sur l'écran de connexion ou sur l'écran « Serveur injoignable ».

## Installation sous Ubuntu (22.04 et plus)

```bash
sudo apt install ./Supermarche_1.0.0_amd64.deb
```

(ou rendez le fichier `.AppImage` exécutable et lancez-le). Ouvrez « Supermarche » depuis le menu des
applications, puis choisissez le type de poste comme sous Windows. En poste serveur, le logiciel s'ajoute au
démarrage de la session (`~/.config/autostart/Supermarche.desktop`) : la session de l'utilisateur doit s'ouvrir
automatiquement au démarrage du PC (Paramètres › Utilisateurs › Connexion automatique).

Le paquet ne modifie pas le pare-feu. Si `ufw` est actif sur le PC serveur, ouvrez les ports une fois :

```bash
sudo ufw allow from 192.168.0.0/16 to any port 3000 proto tcp
sudo ufw allow from 192.168.0.0/16 to any port 3443 proto tcp
sudo ufw allow from 192.168.0.0/16 to any port 3000 proto udp
```

(adaptez `192.168.0.0/16` au réseau du magasin).

## Téléphones (HTTPS)

Les téléphones ouvrent `https://<adresse du serveur>:3443` dans Chrome : l'appareil photo (scanner, comptage
en rayon) n'est permis que sur une adresse HTTPS. Le serveur fabrique lui-même son certificat ; chaque téléphone
accepte une fois « l'autorité du magasin » depuis `http://<adresse du serveur>:3000/certificat.crt`.
Pas à pas : [docs/deploiement.md](docs/deploiement.md).

## Données, réglages et sauvegardes

Tout est sur le **PC serveur**, dans le dossier de données de l'application :

| | Windows | Ubuntu |
|---|---|---|
| Dossier | `%APPDATA%\com.supermarche.app` | `~/.local/share/com.supermarche.app` |
| Base | `supermarche.db` (+ `-wal`, `-shm`) | idem |
| Sauvegardes | `backups\` | `backups/` |
| Certificat HTTPS | `ca.pem`, `ca-key.pem`, `cert.pem`, `key.pem` | idem |
| Réglages du poste | `config.json` | idem |

Sauvegarde : Administration › « Sauvegarde » (dans le dossier `backups`, ou sur une clé USB). Copiez
régulièrement les sauvegardes hors du PC serveur, avec `ca.pem` et `ca-key.pem`.

`config.json` (présent sur chaque poste, écrit par l'écran « Type de poste ») :

```json
{
  "role": "server",
  "server": null,
  "kind": null,
  "http_port": 3000,
  "https": true,
  "https_port": 3443,
  "device_id": "3f9c…"
}
```

| Clé | Valeur |
|---|---|
| `role` | `"server"` (garde la base), `"client"` (caisse ou bureau), `null` (l'écran « Type de poste » s'affiche) |
| `server` | poste client : adresse du serveur, `"192.168.1.10"` ou `"192.168.1.10:3000"` |
| `kind` | poste client : `"till"` (caisse) ou `"office"` (bureau) |
| `http_port` | port HTTP du serveur (3000) ; aussi le port UDP de la recherche du serveur, sur tous les postes |
| `https`, `https_port` | HTTPS pour les téléphones (activé, 3443) |
| `device_id` | identifiant de ce PC, créé au premier lancement ; ne pas le copier sur un autre PC |

Après une modification à la main, relancez le logiciel (sur le serveur : icône › « Quitter », puis rouvrir).
Si vous changez les ports, ouvrez-les aussi dans le pare-feu : l'installateur n'ouvre que 3000 et 3443.

## Mettre à jour

Lancez simplement le nouveau `.exe` (ou `sudo apt install ./Supermarche_<nouvelle version>_amd64.deb`) par-dessus
l'ancien : les données, les réglages et le type de poste sont gardés. Mettez à jour **le serveur d'abord**, puis
chaque caisse : une caisse dans une autre version que le serveur est invitée à se mettre à jour.
Détails : [docs/mise-a-jour.md](docs/mise-a-jour.md).

## Licence

Le logiciel s'active avec une clé de licence, vérifiée sur le PC serveur sans Internet
(Administration › Licence). Détails : [docs/licences.md](docs/licences.md).

## Désinstaller

Windows : Paramètres › Applications › Supermarche › Désinstaller. Les règles du pare-feu et le démarrage
automatique sont retirés. **Les données du magasin sont gardées**, sauf si vous cochez « Supprimer les données
de l'application » dans le désinstallateur.

Ubuntu : `sudo apt remove supermarche`. Les données (`~/.local/share/com.supermarche.app`) sont gardées ;
supprimez `~/.config/autostart/Supermarche.desktop` si le PC était serveur.

## Développer

Prérequis : **Node.js 22** et **Rust** stable (`https://rustup.rs`).

- Ubuntu :
  ```bash
  sudo apt install libwebkit2gtk-4.1-dev build-essential curl wget file libssl-dev libayatana-appindicator3-dev librsvg2-dev libxdo-dev
  ```
- Windows : [Microsoft C++ Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/).

```bash
npm install
npm run tauri dev                 # l'application de bureau
npm run build && SUPERMARCHE_WEB=dist npm run server   # ou le serveur seul, dans un navigateur : http://localhost:3000
```

Le serveur seul (`src-tauri/src/bin/server.rs`) se règle par variables d'environnement (`SUPERMARCHE_DB`,
`SUPERMARCHE_ADDR`, `SUPERMARCHE_WEB`, `SUPERMARCHE_HTTPS`, voir [docs/deploiement.md](docs/deploiement.md)) ;
l'application de bureau en poste serveur fait tourner le même code (`src-tauri/src/server.rs`).

### Tests

```bash
npm run build                     # la logique Rust embarque les écrans construits
cd src-tauri && cargo test
cd .. && npx tsc --noEmit -p .
```

Scénarios de test à la main : [docs/tests](docs/tests).

### Bases de démonstration

```bash
cd src-tauri
cargo run --bin demo -- /tmp/demo-jannah.db --profile jannah --from 2026-01-01
SUPERMARCHE_DB=/tmp/demo-jannah.db SUPERMARCHE_WEB=../dist cargo run --bin server
```

Profils : `jannah`, `phone`, `superette`, `parfumerie`, `cosmetiques`, `vetements`, `sacs`, `boucherie`.
Le fichier ne doit pas exister (ou être vide). Le même remplissage est proposé à l'écran « Bienvenue »
(case « Remplir avec des données de démonstration »).

### Construire les installateurs

```bash
npm run tauri build -- --bundles deb,appimage     # Ubuntu
npm run tauri build -- --bundles nsis,msi         # Windows (sur un PC Windows)
```

Résultat dans `src-tauri/target/release/bundle/`. Le `.msi` n'ouvre pas le pare-feu : préférez le `.exe`.

## Publier une version

1. Mettez le même numéro de version dans `package.json`, `src-tauri/Cargo.toml` et `src-tauri/tauri.conf.json`.
2. Créez et poussez le tag :
   ```bash
   git tag v1.0.0
   git push origin v1.0.0
   ```
3. Le workflow `.github/workflows/release.yml` lance les tests, construit l'installateur Windows (`.exe` et
   `.msi`) et celui d'Ubuntu (`.deb`, `.AppImage`), et les joint à une **Release en brouillon** sur GitHub.
4. Vérifiez la Release (onglet Releases), puis publiez-la.

Chaque push et pull request passe aussi par `.github/workflows/ci.yml` (types, construction des écrans, tests Rust).

## Documentation

| Dossier | Contenu |
|---|---|
| [docs/guide](docs/guide/00-presentation.md) | guide d'utilisation, par domaine |
| [docs/tests](docs/tests) | scénarios de test à la main |
| [docs/deploiement.md](docs/deploiement.md) | réseau du magasin, serveur, HTTPS et téléphones |
| [docs/postes.md](docs/postes.md) | ajouter et valider les postes (caisses, bureau) |
| [docs/mise-a-jour.md](docs/mise-a-jour.md) | mettre à jour sans perdre les données |
| [docs/licences.md](docs/licences.md) | clés de licence |
