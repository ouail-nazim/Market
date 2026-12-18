# Mettre à jour l'application en magasin

La mise à jour se fait **sans Internet**, avec le nouvel installateur `Supermarche_<version>_x64-setup.exe`
apporté sur une clé USB. Les données (base, sauvegardes, certificat, licence) restent dans
`%APPDATA%\com.supermarche.app` : l'installateur ne les touche pas.

## Ordre : le PC serveur d'abord, puis chaque poste

1. **Choisir un moment calme** (avant l'ouverture ou après la fermeture), caisses fermées (Z fait).
2. Par prudence, faire une sauvegarde manuelle : **Admin › Sauvegarde › Sauvegarder maintenant**, de préférence
   vers la clé USB.
3. **Sur le PC serveur** : quitter l'application (icône de la zone de notification › Quitter), lancer le nouvel
   installateur depuis la clé USB, suivre les étapes, relancer l'application.
   Au premier démarrage, la nouvelle version met la base à jour ; **juste avant, elle en fait une copie
   automatique** (voir plus bas).
4. **Sur chaque poste** (caisses, PC du bureau) : même chose, quitter l'application, lancer le même installateur,
   relancer.
5. Les **téléphones** n'ont rien à installer : ils chargent les écrans depuis le PC serveur ; il suffit de
   recharger la page.

Un poste qui n'a pas encore été mis à jour affiche « **Mise à jour nécessaire** : ce poste doit être mis à jour
(version X, serveur Y) » et ne peut pas travailler tant qu'il n'a pas la même version que le serveur. C'est
voulu : une caisse ancienne ne doit pas vendre sur une base plus récente. Il suffit d'y passer l'installateur.

L'application vérifie la version auprès du serveur (`server_info` : version de l'application et version de la
base) à chaque ouverture d'écran et toutes les 5 minutes.

## La sauvegarde automatique avant mise à jour

Quand une nouvelle version doit modifier la base, elle copie d'abord la base entière dans le dossier `backups`
à côté de la base, sous le nom `supermarche-avant-mise-a-jour-<version>-<date>.db`.

- Seules les **5 dernières** copies automatiques sont gardées ; les sauvegardes manuelles ne sont jamais
  effacées par ce tri.
- Si la copie échoue (disque plein, dossier protégé…), la mise à jour **ne se fait pas** et l'application
  affiche « La sauvegarde avant mise à jour a échoué » : libérer de la place puis relancer.
- Une installation neuve ou une base déjà à jour ne fait pas de copie.

## Revenir en arrière

**Les données seulement** (la nouvelle version fonctionne, mais on veut retrouver les données d'avant) :
**Admin › Sauvegarde**, choisir la copie `supermarche-avant-mise-a-jour-…`, **Restaurer**. Tout le monde se
reconnecte. Ce qui a été saisi depuis la mise à jour est perdu (une copie de l'état actuel est faite juste avant
la restauration, elle peut donc être annulée de la même façon).

**La version précédente** (la nouvelle version pose problème) :

1. Sur le PC serveur, réinstaller l'**ancien** installateur (gardez toujours le précédent sur la clé USB).
2. Se connecter en administrateur, **Admin › Sauvegarde**, restaurer la copie
   `supermarche-avant-mise-a-jour-<nouvelle version>-<date>.db` : c'est la base telle qu'elle était avant la mise à
   jour, au format de l'ancienne version.
3. Réinstaller l'ancien installateur sur chaque poste.

Une sauvegarde faite par une version **plus récente** ne peut pas être restaurée dans une version plus ancienne
(« Cette sauvegarde vient d'une version plus récente du logiciel ») : c'est pourquoi il faut restaurer la copie **avant** mise à jour.
