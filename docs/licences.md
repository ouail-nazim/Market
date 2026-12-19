# Licences (clés d'installation)

Chaque magasin reçoit une **clé annuelle** signée par le fournisseur. Tout se fait **sans Internet** : la clé
contient le client, le magasin, la date de début, la date de fin et, si besoin, le nombre maximum de postes et de
magasins. Elle est signée avec la **clé privée** du fournisseur (Ed25519) ; l'application la vérifie avec la
**clé publique** compilée dedans (`src-tauri/licence_public.key`). Une lettre changée, une date modifiée ou une
clé fabriquée par quelqu'un d'autre est refusée.

Une clé ressemble à : `SMKT-0G0AB-1C2DE-…` (les tirets, les espaces et les majuscules ne comptent pas ;
`O` vaut `0`, `I` et `L` valent `1`). Elle peut aussi être livrée dans un fichier `.lic` (clé USB).

## Créer la licence d'un nouveau client, pas à pas

1. Sur le PC du fournisseur (celui qui a la clé privée), ouvrir un terminal dans le dépôt :

   ```bash
   cd ~/Documents/GitHub/supermarche/src-tauri
   ```

2. Émettre la clé, avec les vrais noms du client et du magasin, la durée et le nombre de PC :

   ```bash
   cargo run -q --features tools --bin licence -- new --client "Marambags" --shop "Marambags" --days 365 --posts 1
   ```

   Si le terminal répond `command not found: cargo`, remplacer `cargo` par `~/.cargo/bin/cargo`, ou ajouter
   une fois `source "$HOME/.cargo/env"` à la fin de `~/.zshrc` (ou `~/.bashrc`).

3. La commande affiche le n° de la licence, ses dates, la clé `SMKT-…` et le fichier `.lic` créé dans
   `~/.config/supermarche-vendor/issued/`. **Chaque lancement crée une nouvelle clé** : pour retrouver une clé
   déjà émise, ouvrir son fichier `.lic` ou lire le registre `ledger.csv`, ne pas relancer `new`.

4. Donner la clé au client : la clé `SMKT-…` par SMS ou e-mail, ou le fichier `.lic` sur une clé USB.

5. Chez le client, sur le PC serveur : **Administration › Licence › Entrer une nouvelle clé**, coller la clé ou
   importer le fichier `.lic`, valider. Le bandeau « Version d'essai » disparaît. Les autres PC suivent le serveur.

6. Copier le dossier `~/.config/supermarche-vendor/` sur les clés USB de sauvegarde (le registre a changé).

Voir toutes les clés émises et celles à renouveler : `cargo run -q --features tools --bin licence -- list`.

## Partie fournisseur

L'outil `licence` n'est **jamais** livré aux magasins. Il se lance depuis le dépôt :

```
cd src-tauri
cargo run -q --features tools --bin licence -- <commande>
```

Le dossier du fournisseur est `~/.config/supermarche-vendor/` (Windows : `%APPDATA%\supermarche-vendor\`),
ou celui donné par `--dir <dossier>` ou la variable `SUPERMARCHE_VENDOR_DIR`. Il contient :

| Fichier | Rôle |
|---|---|
| `licence_private.key` | la clé privée, qui signe les clés. **Secrète.** Jamais dans le dépôt (`.gitignore` la refuse). |
| `licence_public.key` | la clé publique, copiée dans l'application |
| `ledger.csv` | le registre de toutes les clés émises (n°, client, magasin, dates, limites, clé) |
| `issued/` | les fichiers `.lic` émis |

### Les commandes

**`licence init`** : crée la paire de clés, une seule fois.

```
cargo run -q --features tools --bin licence -- init --write-public ..
```

`--write-public <dépôt>` copie la clé publique dans `src-tauri/licence_public.key` : commitez ce fichier, puis
recompilez l'application. Si une paire existe déjà, elle est gardée. `--force` en crée une nouvelle (l'ancienne
est renommée `.old`) : **toutes** les applications installées devront alors être remplacées, et toutes les clés
réémises. À éviter.

**`licence new`** : émet une clé.

```
cargo run -q --features tools --bin licence -- new --client "Jannah SARL" --shop "Jannah Market Oran" --days 365 --posts 4 --stores 1
```

| Option | Défaut | Sens |
|---|---|---|
| `--client` | obligatoire | nom du client (société) |
| `--shop` | obligatoire | nom du magasin |
| `--days` | 365 | durée ; le dernier jour valide est `début + jours - 1` |
| `--start AAAA-MM-JJ` | aujourd'hui | date de début |
| `--posts N` | sans limite | postes acceptés au maximum (PC serveur compris, Admin › Postes) |
| `--stores N` | sans limite | magasins actifs au maximum |
| `--edition` | Standard | nom de la formule, affiché dans Admin › Licence |
| `--out fichier.lic` | `issued/<n°>-<client>-<fin>.lic` | où écrire le fichier |

La commande affiche la clé, écrit le fichier `.lic` et ajoute une ligne au registre.

**`licence show <clé ou fichier.lic>`** : vérifie la signature et affiche le contenu (utile quand un client
lit sa clé au téléphone).

**`licence list [--expiring 30]`** : les clés émises, triées par date de fin, avec les jours restants.
`--expiring 30` ne garde que celles qui finissent dans les 30 jours : la liste des clients à appeler.

### Le renouvellement annuel

1. Chaque mois : `licence list --expiring 45`.
2. Pour chaque client : émettre la clé de l'année suivante, **qui commence le lendemain de la fin** de la clé
   actuelle, pour ne perdre aucun jour :

   ```
   cargo run -q --features tools --bin licence -- new --client "Jannah SARL" --shop "Jannah Market Oran" --start 2027-12-15 --days 365 --posts 4
   ```

3. Envoyer la clé (SMS, e-mail, ou fichier `.lic` sur clé USB). Le client peut la saisir **à l'avance** :
   elle s'ajoute à la suite de la clé en cours, sans trou.

Pour changer les limites (un poste de plus…), émettre une nouvelle clé avec les nouvelles limites, qui
commence aujourd'hui : la dernière clé saisie en cours de validité s'applique.

### Sauvegarder la clé privée (hors ligne)

La clé privée est **la seule** qui peut signer des clés. Perdue, plus aucune clé ne peut être émise : il faudrait
réinstaller une nouvelle application dans tous les magasins. Volée, n'importe qui peut fabriquer des clés.

- Copier tout le dossier du fournisseur sur **deux clés USB**, rangées dans deux lieux différents, et refaire la
  copie après chaque série de clés (le registre change).
- Ne jamais la mettre dans le dépôt, un e-mail, une messagerie ou un stockage en ligne.
- Le PC du fournisseur garde le fichier en lecture seule pour son seul compte (mode 600 sous Linux).

## Ce que voit le magasin

### Sans clé : 30 jours d'essai

Une installation neuve fonctionne 30 jours sans clé. Un bandeau indique « Version d'essai : N jours
restants ». Après, les ventes et les réceptions sont bloquées (pas de période de grâce pour l'essai).

### Entrer une clé

**Admin › Licence** (droit « Paramètres ») : coller la clé ou **importer le fichier `.lic`**, puis
« Valider la clé ». La page montre le client, le magasin, la validité, les jours restants, les postes et
magasins utilisés sur le maximum, et l'historique des clés saisies (date, par qui). Chaque saisie est
journalisée. On y saisit aussi le **contact du fournisseur** (téléphone, e-mail), affiché dans les rappels.

### Avant l'échéance

| Moment | Ce qui s'affiche |
|---|---|
| plus de 30 jours | rien |
| de 30 à 11 jours avant la fin | bandeau orange sur tous les écrans, à chaque connexion : « Votre licence expire dans N jours », avec le contact du fournisseur ; on peut le fermer |
| 10 derniers jours | bandeau **rouge**, impossible à fermer, aussi en tête de la caisse |
| à la connexion d'un administrateur | une fenêtre avec le même message et le bouton **« Entrer une nouvelle clé »** |

### Après l'échéance

- **7 jours de grâce** : tout fonctionne, bandeau rouge « Les ventes s'arrêteront le … ».
- Ensuite, licence expirée : **les nouvelles ventes, les échanges, les réservations, les commandes fournisseur
  et les réceptions sont refusés** (« Licence expirée »).
- Restent possibles : consulter, rapports, rapports Z, fermeture de caisse, sauvegardes, exports, paiements des
  clients (crédit), et bien sûr **entrer une nouvelle clé**, qui débloque tout de suite.

### Horloge reculée

L'application retient la date la plus récente qu'elle a vue. Si l'horloge du PC recule de plus de 2 jours, la
licence est calculée avec cette date retenue (reculer l'horloge ne prolonge rien) et un bandeau rouge demande de
corriger la date et l'heure.

### Limites de postes et de magasins

Si la clé fixe un maximum, accepter un poste de plus dans Admin › Postes, ou créer un magasin de plus, est refusé
avec « Nombre maximum de postes (magasins) atteint pour cette licence ». Il faut alors une nouvelle clé.
