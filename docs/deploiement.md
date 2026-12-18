# Déploiement en magasin

Un PC **serveur** garde la base (SQLite) et sert l'application ; les **caisses**, le PC du **bureau** et les
**téléphones** s'y connectent par le réseau local (Wi-Fi ou câble).

**Fonctionne sans Internet.** Tout reste sur le réseau du magasin : les écrans, les polices et les icônes
sont servis par le PC serveur, et le certificat HTTPS est fabriqué par ce PC lui-même (pas de Let's
Encrypt, pas d'autorité en ligne, aucun téléchargement au démarrage).

## Avec l'installateur (recommandé)

Le plus simple : installer `Supermarche_<version>_x64-setup.exe` sur chaque PC et choisir au premier lancement
« Poste unique ou serveur » ou « Poste caisse ou bureau » (voir le [README](../README.md)). En poste serveur, l'application
fait tourner ce même serveur elle-même (HTTP 3000 et HTTPS 3443 ouverts au réseau local, base et certificat dans
`%APPDATA%\com.supermarche.app`), démarre avec Windows et reste dans la zone de notification ; l'installateur
ouvre déjà le pare-feu. La suite de ce document décrit le serveur seul (`server.exe`), et vaut pour le HTTPS des
téléphones dans les deux cas.

## Démarrer le serveur

```
SUPERMARCHE_DB=C:\Supermarche\magasin.db        (la base)
SUPERMARCHE_WEB=C:\Supermarche\dist              (les écrans, dossier `dist` de `npm run build`)
SUPERMARCHE_ADDR=0.0.0.0:3000                    (ouvert au réseau local ; par défaut 127.0.0.1:3000 = ce PC seul)
SUPERMARCHE_HTTPS=1                              (HTTPS en plus sur le port 3443 ; ou un port : 8443 ; ou ip:port)
server.exe
```

Au démarrage, le serveur affiche les adresses à utiliser, par exemple :

```
HTTP   http://localhost:3000  http://192.168.1.20:3000
HTTPS  https://localhost:3443  https://192.168.1.20:3443
```

- Les **caisses** et le **bureau** peuvent rester en `http://…:3000`.
- Les **téléphones** utilisent `https://…:3443` : le navigateur n'ouvre la caméra (scanner de codes-barres,
  comptage en rayon) que sur une adresse HTTPS.

Donnez au serveur une **adresse IP fixe** (réservation DHCP dans la box ou IP manuelle) : les téléphones
gardent la même adresse en favori.

Ouvrez les ports dans le pare-feu Windows (PowerShell administrateur, une fois) :

```
New-NetFirewallRule -DisplayName "Supermarche" -Direction Inbound -Protocol TCP -LocalPort 3000,3443 -Action Allow -Profile Private
```

## Le certificat HTTPS

Au premier démarrage avec `SUPERMARCHE_HTTPS`, le serveur crée, à côté de la base :

| Fichier | Rôle |
|---|---|
| `ca.pem`, `ca-key.pem` | l'« autorité » du magasin, créée une seule fois (20 ans). C'est elle que les téléphones acceptent. |
| `cert.pem`, `key.pem` | le certificat du serveur, signé par l'autorité : localhost, 127.0.0.1, le nom du PC et ses adresses IP. |
| `cert-names.txt` | sa date de fin et les noms couverts. |

Le certificat du serveur est refait tout seul si le PC change d'adresse IP ou de nom, et avant sa fin
(800 jours). Les téléphones qui ont accepté l'autorité continuent de fonctionner sans rien refaire.
Ne supprimez pas `ca.pem` / `ca-key.pem` (sauvegardez-les avec la base) : une nouvelle autorité oblige à
refaire l'installation sur chaque téléphone. `ca-key.pem` et `key.pem` sont secrets : ne les copiez pas
ailleurs.

### Accepter le certificat sur un téléphone (une fois)

**Rapide (Android, Chrome)** : ouvrir `https://<ip du serveur>:3443`, « Paramètres avancés » puis
« Continuer vers le site ». La caméra fonctionne, mais Chrome peut redemander après un certain temps.

**Durable : installer l'autorité du magasin**

1. Sur le téléphone, ouvrir `http://<ip du serveur>:3000/certificat.crt` (en **http**) : le fichier se
   télécharge.
2. Android : Paramètres › Sécurité › Chiffrement et identifiants › Installer un certificat › **Certificat
   CA** › choisir `certificat.crt` (le nom du menu varie selon la marque ; chercher « certificat » dans les
   paramètres).
3. iPhone : ouvrir le fichier dans **Safari**, accepter le profil, puis Réglages › Général › VPN et
   gestion de l'appareil › installer le profil ; enfin Réglages › Général › Informations › **Réglages des
   certificats** › activer la confiance totale pour « Supermarche - autorite locale ».
4. Ouvrir `https://<ip du serveur>:3443` : plus d'avertissement, le cadenas s'affiche.

Le même fichier s'installe sur un PC Windows (double-clic › Installer le certificat › Ordinateur local ›
« Autorités de certification racines de confiance ») si on veut aussi le HTTPS au bureau.

Note : le bouton caméra du comptage utilise `BarcodeDetector`, disponible dans Chrome Android, pas dans
Safari iPhone ni Firefox ; sur ces navigateurs il faut un scanner USB/Bluetooth.

## Plus tard : le serveur comme service Windows (notes)

Objectif : le serveur démarre avec le PC, sans session ouverte, et redémarre seul s'il s'arrête.

- Outil simple : **NSSM** (nssm.cc) ou **WinSW** enveloppent `server.exe` en service :
  `nssm install Supermarche C:\Supermarche\server.exe`, puis dans l'onglet *Environment* les variables
  `SUPERMARCHE_DB`, `SUPERMARCHE_WEB`, `SUPERMARCHE_ADDR`, `SUPERMARCHE_HTTPS` ; *I/O* : rediriger la sortie
  vers `C:\Supermarche\logs\server.log` ; *Exit actions* : redémarrer.
- Mettre la base et les certificats dans un dossier fixe (`C:\Supermarche`), pas dans le profil d'un
  utilisateur : le service tourne sous le compte `LocalSystem`.
- Sauvegarde : chaque soir, Administration › Sauvegarde (ne pas copier le fichier `.db` pendant que le
  serveur tourne) ; garder une copie et `ca.pem`/`ca-key.pem` hors du magasin (clé USB).
- Onduleur conseillé sur le PC serveur : une coupure pendant une écriture peut abîmer la base.
- Plus tard, l'application de bureau Tauri pourra lancer et surveiller ce même serveur.
