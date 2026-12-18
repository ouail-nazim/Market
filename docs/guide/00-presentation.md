# 00. Présentation du logiciel

**À quoi ça sert** : « Supermarché » est un logiciel de gestion de magasin fait pour l'Algérie. Il gère la vente
en caisse, les articles, le stock, les inventaires, les achats et les fournisseurs, les clients (crédit, fidélité,
promotions, factures), les rapports (TVA G50, rapports Z, zakat) et les réparations (SAV). Il marche en français
et en arabe, et **sans Internet**.

**Un seul logiciel, plusieurs types de magasins.** Le même logiciel sert une maroquinerie, une boutique de
cosmétiques, un magasin de téléphones, une supérette, une parfumerie, une boutique de vêtements ou une boucherie.
Au premier lancement, on choisit l'activité du magasin : le logiciel n'affiche alors que les fonctions utiles à ce
métier (IMEI et SAV pour les téléphones, dates d'expiration pour les cosmétiques, tailles et couleurs pour les
vêtements, balance et découpe pour la boucherie…) et propose des catégories de départ. Tout se change ensuite dans
Administration › Activité, sans perdre aucune donnée (voir [Paramètres § Activité](10-parametres.md#5-ter-activité-type-de-magasin)).

Ce guide est découpé par domaine :

| Fichier | Sujet |
|---|---|
| [01. Rôles et droits](01-roles-et-droits.md) | qui voit quoi, qui fait quoi, le tableau des droits |
| [02. Articles](02-articles.md) | fiches articles, variantes, packs, balance, lots, IMEI, étiquettes, import |
| [03. Caisse](03-caisse.md) | ouverture, vente, paiements, remboursements, clôture, rapport Z |
| [04. Stock](04-stock.md) | niveaux, mouvements, corrections, transferts, DLC, réassort, valeur |
| [05. Inventaires](05-inventaires.md) | comptage (aussi au téléphone), écarts, validation |
| [06. Achats et fournisseurs](06-achats-fournisseurs.md) | commandes, réceptions, factures, paiements, dettes, charges |
| [07. Clients](07-clients.md) | carnet de crédit, versements, fidélité, promotions, factures |
| [08. Rapports](08-rapports.md) | tableau de bord, ventes, résultat, TVA G50, Z, zakat |
| [09. SAV](09-sav.md) | réparations, garantie par IMEI |
| [10. Paramètres](10-parametres.md) | société, magasins, caisses, utilisateurs, activité, apparence, sauvegarde, journal |

---

## 1. Les postes du magasin

Le logiciel tourne sur le **réseau local** du magasin (câble ou Wi-Fi). Un exemple courant :

| Poste | Rôle | Adresse à ouvrir |
|---|---|---|
| **PC serveur** | garde la base de données et sert les écrans à tous les autres postes. Il doit rester allumé pendant les heures d'ouverture. | — |
| **Caisse 1** et **Caisse 2** | les PC de caisse (écran, douchette, imprimante ticket) | `http://<adresse du serveur>:3000` |
| **PC du bureau** | gérant et administrateur : articles, achats, rapports, paramètres | `http://<adresse du serveur>:3000` |
| **Téléphones** | comptage d'inventaire en rayon avec l'appareil photo | `https://<adresse du serveur>:3443` |

Chaque poste ouvre simplement le logiciel dans son navigateur à l'adresse du serveur. Rien d'autre à installer
sur les caisses.

Conseils d'installation (détails techniques pour l'installateur dans le document de déploiement) :
- Donnez au PC serveur une **adresse fixe** sur le réseau : les caisses et les téléphones la gardent en favori.
- Les téléphones ont besoin de l'adresse **https** pour ouvrir l'appareil photo. Le serveur fabrique lui-même
  son certificat. Une fois par téléphone, on installe « l'autorité du magasin » (fichier `certificat.crt` à
  télécharger depuis le serveur). Ensuite le cadenas s'affiche sans avertissement.
- L'appareil photo pour scanner fonctionne dans **Chrome sur Android**. Sur iPhone (Safari) ou Firefox, tapez
  le code ou utilisez une douchette Bluetooth.
- Un **onduleur** sur le PC serveur est conseillé : une coupure de courant pendant une écriture peut abîmer la base.

Le logiciel existe aussi en **application de bureau** (Windows `.exe`/`.msi`, Linux) pour un magasin à un seul
poste : la base est alors sur ce PC.

> À vérifier : démarrer le serveur en service Windows automatique (au démarrage du PC) n'est pas encore fourni ;
> c'est une note « plus tard » du document de déploiement. Le HTTPS du serveur est encore en cours de finition
> (en cours).

## 2. Sans Internet

Tout reste dans le magasin : les écrans, les polices, les icônes et le certificat sont servis par le PC
serveur. Aucune donnée ne part sur Internet. Une coupure d'Internet ne bloque donc pas la caisse.

Si le **PC serveur** ne répond plus (éteint, câble débranché), les postes affichent « Serveur injoignable » :
« Le serveur ne répond pas. Nouvel essai automatique toutes les 3 secondes. » Un bouton « Réessayer » est
aussi là. Quand le serveur revient, chacun retrouve sa session là où il était.

## 3. Premier lancement : l'assistant d'installation

À la toute première ouverture (base vide, aucun utilisateur), l'écran « Bienvenue » s'affiche :
« Premier lancement : créez la société, le premier magasin et le compte administrateur. »

| Champ | Ce qu'il faut mettre |
|---|---|
| « Nom de la société » | le nom légal (il sera sur les tickets et factures ; les autres mentions légales se complètent ensuite dans Administration › « Société ») |
| « Nom du magasin » | le premier magasin, par exemple « Jannah Market Ouled Fayet » |
| « Votre nom » | le nom de l'administrateur |
| « Identifiant » | le nom de connexion de l'administrateur |
| « Mot de passe » / « Confirmer le mot de passe » | 6 caractères au moins ; les deux doivent être identiques (« Les deux mots de passe sont différents ») |
| « Code PIN (4 à 6 chiffres) » | le code rapide pour se connecter |
| « Remplir avec des données de démonstration » | case facultative : « Catalogue, fournisseurs, clients et 3 mois de ventes fictives, pour essayer le logiciel. » |

Le bouton « Créer et commencer » crée :
- la société, le magasin, une caisse nommée « Caisse 1 » ;
- le compte administrateur (rôle Admin) rattaché à ce magasin ;
- les quatre rôles de base avec leurs droits par défaut (voir [Rôles et droits](01-roles-et-droits.md)).

L'administrateur est connecté tout de suite. Avec la case de démonstration, le logiciel se remplit pendant
quelques secondes (« Préparation des données de démonstration… ») en gardant la société, le magasin et l'admin
saisis. Ne cochez pas cette case pour un vrai magasin : les ventes fictives se mélangeraient aux vraies.

L'assistant ne s'affiche qu'une fois. Ensuite : « Le logiciel est déjà configuré ».

Étapes suivantes conseillées (dans [Paramètres](10-parametres.md)) : compléter la « Société » (NIF, NIS, RC, AI),
créer les autres caisses, les utilisateurs avec leur code PIN, puis les articles ([Articles](02-articles.md)).

## 4. Se connecter

L'écran « Connexion » propose deux façons :

**Par code PIN (le cas courant en caisse)**
1. « Qui êtes-vous ? » : touchez votre tuile (nom et rôle). Seuls les utilisateurs actifs qui ont un code PIN
   ont une tuile.
2. Tapez votre code sur le pavé (écran tactile ou clavier, y compris les chiffres arabes et le clavier AZERTY
   sans majuscule).
3. « Retour » (ou la touche Échap) revient à la liste.

**Par mot de passe**
- « Connexion avec mot de passe » : « Identifiant » puis « Mot de passe », bouton « Se connecter ».
- « Connexion avec code PIN » revient aux tuiles.
- S'il n'y a encore aucun utilisateur avec PIN : « Aucun utilisateur avec code PIN : connectez-vous avec un mot de passe. »

Sécurité :
- Après **5 essais faux**, le compte est bloqué **5 minutes** : « Trop d'essais : réessayez dans 5 minutes ».
  L'administrateur peut le « Débloquer » plus tôt (Administration › « Utilisateurs »).
- Une session inactive pendant **12 heures** se ferme : « Session terminée : reconnectez-vous ».
- Chaque connexion, échec et déconnexion est noté dans le « Journal d'audit ».

## 5. L'écran principal

- **Le menu à gauche** : « Caisse », « Articles », « Stock », « Comptage », « Clients », « Fournisseurs »,
  « SAV / Réparations », « Rapports », « Administration ». Chacun ne voit que les menus permis par son rôle
  (voir [Rôles et droits](01-roles-et-droits.md)). Le dernier menu ouvert revient après un rechargement.
- En bas du menu : « Mode sombre » / « Mode clair », « العربية » / « Français » (la langue est gardée sur ce
  poste ; l'arabe s'affiche de droite à gauche) et « Réduire le menu » / « Agrandir le menu ». En caisse, le menu
  est toujours réduit pour laisser la place au ticket.
- **La barre du haut** : nom du magasin › page ouverte ; le choix du « Magasin » si l'utilisateur travaille
  dans plusieurs magasins ; le menu « Mon compte » (« Changer mon mot de passe », « Changer mon code PIN »,
  « Déconnexion ») ; le bouton de déconnexion.
- **Les onglets** de chaque page sont sous la barre du haut.
- **Approbation du gérant** : quand une action demande l'accord d'un responsable, une fenêtre « Approbation du
  gérant » s'ouvre sur le poste même. Le responsable tape son « Code PIN du gérant » puis « Approuver ».
  Voir [Rôles et droits § Approbation](01-roles-et-droits.md#3-lapprobation-par-code-pin).

## 6. Montants et dates

- Les montants sont en dinars (DA), avec deux décimales (centimes).
- Les dates suivent l'horloge du PC serveur : réglez bien sa date et son heure.

## Questions fréquentes

**Faut-il Internet pour vendre ?** Non. Seul le réseau local entre les caisses et le PC serveur est nécessaire.

**Que se passe-t-il si le PC serveur s'éteint ?** Les caisses affichent « Serveur injoignable » et réessaient
toutes les 3 secondes. Rallumez le serveur : chacun reprend là où il était.

**J'ai oublié mon code PIN.** Demandez à l'administrateur : Administration › « Utilisateurs » › « Réinitialiser ».

**Peut-on relancer l'assistant de premier lancement ?** Non, il ne s'affiche que sur une base vide.

**Pourquoi l'appareil photo ne s'ouvre pas sur mon téléphone ?** Il faut l'adresse en **https** (port 3443) et
Chrome sur Android. Voir [Inventaires](05-inventaires.md).
