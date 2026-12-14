# Supermarché

Logiciel de gestion de supermarché, installable sous Windows (`.exe`, `.msi`) et Linux (`.deb`, AppImage).
L'installateur contient l'interface, la logique et la base de données : rien d'autre à installer.

## Technologies

| Couche | Choix |
|---|---|
| Application de bureau | [Tauri 2](https://tauri.app) |
| Interface | React 19 + TypeScript (Vite), français / arabe (RTL) |
| Logique | Rust (`src-tauri/src/`) |
| Base de données | SQLite intégrée (`rusqlite`, mode WAL), créée au premier lancement |

Montants stockés en **centimes** (entiers) : 1 DA = 100.

La base est dans le dossier de données de l'application :
- Linux : `~/.local/share/com.supermarche.app/supermarche.db`
- Windows : `%APPDATA%\com.supermarche.app\supermarche.db`

## Ce que fait la version 0.1

- **Caisse** : scan du code-barres ou recherche par nom (français ou arabe), panier, paiement espèces / carte / crédit, client facultatif.
- **Articles** : création, modification, TVA 19 / 9 / 0 %, stock, ajustement de stock, alerte de stock bas, articles de démonstration.
- **Clients** : crédit (le carnet) avec plafond, versements, carte de fidélité, points (1 point par 100 DA).
- **Journal** : ventes par jour et par mois, par mode de paiement.

## Prérequis

Linux (Ubuntu 22.04+) :

```bash
sudo apt install libwebkit2gtk-4.1-dev build-essential curl wget file libssl-dev libayatana-appindicator3-dev librsvg2-dev libxdo-dev
```

Windows : [Microsoft C++ Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) et WebView2 (déjà présent sur Windows 10/11).

Partout : Node.js 20+ et Rust (`https://rustup.rs`).

## Développer

```bash
npm install
```

```bash
npm run tauri dev
```

Tests de la logique (base de données) :

```bash
cd src-tauri && cargo test
```

## Base de démonstration

Une supérette algérienne fictive (Supérette Essalam, magasins Bab Ezzouar et Kouba) avec catalogue, fournisseurs,
clients et plusieurs mois de ventes jusqu'à aujourd'hui :

```bash
cd src-tauri
cargo run --bin demo -- ~/.local/share/com.supermarche.app/demo.db --months 3
SUPERMARCHE_DB=~/.local/share/com.supermarche.app/demo.db cargo run --bin server
```

Le fichier ne doit pas exister (ou être vide). Le même remplissage est proposé à l'écran de premier lancement
(case « Remplir avec des données de démonstration ») : il garde alors la société, le magasin et l'admin saisis.

## Comptes de test (base locale de développement et de démonstration uniquement)

Créés par la base de démonstration et pendant les tests dans le navigateur. À ne jamais réutiliser en production.

| Nom | Rôle | Identifiant | Mot de passe | PIN |
|---|---|---|---|---|
| Mourad Haddad (démo) ou Admin Test | Admin | `admin` | `demo1234` | `1234` |
| Samira Boudiaf | Gérant (Kouba, approuve les caissiers) | — | — | `2222` |
| Karim Mansouri | Caissier (Bab Ezzouar, Caisse 1, session ouverte aujourd'hui) | — | — | `1111` |
| Amina Cherif | Caissière (Bab Ezzouar, Caisse 2) | — | — | `4444` |
| Nadia Belkacem | Magasinier | — | — | `3333` |

La commande `demo` affiche aussi des étiquettes de balance à scanner (préfixe 21 : poids, 23 : prix).

Pour repartir de zéro : arrêter le serveur et supprimer `~/.local/share/com.supermarche.app/supermarche.db*`.

## Construire les installateurs

```bash
npm run tauri build
```

- Sous Linux : `src-tauri/target/release/bundle/deb/*.deb` et `appimage/*.AppImage`
- Sous Windows : `src-tauri/target/release/bundle/nsis/*.exe` et `msi/*.msi`

Le `.exe` se construit sous Windows. Le workflow `.github/workflows/release.yml` construit les deux
automatiquement sur GitHub à chaque tag `v*` (par exemple `git tag v0.1.0 && git push --tags`).

## Feuille de route

1. Impression du ticket (ESC/POS), tiroir-caisse, balance (codes-barres « 2x »).
2. Achats et fournisseurs, inventaire, lots et DLC.
3. Utilisateurs, rôles, ouverture / clôture de caisse, rapport Z.
4. Mode serveur / caisse sur le réseau local, puis multi-magasins.
5. Comptabilité SCF, TVA et G50, zakat.
