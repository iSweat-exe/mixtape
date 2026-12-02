# Textes de l'installeur. Mêmes clés et mêmes { $variables } que en.ftl.
# Typographie française : espace insécable (U+00A0) après « et avant » ; ! ? :

language-name = Français
language-label = Langue

window-title-install = Installation de mixtape
window-title-uninstall = Désinstallation de mixtape
window-minimize = Réduire
window-close = Fermer

rail-label = Étapes
rail-install-0 = Bienvenue
rail-install-1 = Options
rail-install-2 = Installation
rail-install-3 = Terminé
rail-uninstall-0 = Confirmation
rail-uninstall-1 = Désinstallation
rail-uninstall-2 = Terminé

sidebar-signed = Signé et vérifié
sidebar-unsigned = Version de développement, non signée

channel-dev = dev
channel-alpha = alpha
channel-beta = bêta
channel-rc = version candidate

welcome-title = Installer mixtape
welcome-title-update = Mettre à jour mixtape
welcome-title-reinstall = Réinstaller mixtape
welcome-title-downgrade = Installer une version antérieure
welcome-body = Le lecteur pour Spotify, YouTube Music et SoundCloud, avec des playlists partagées entre amis. Aucun compte mixtape à créer.
welcome-body-update = La version { $from } est installée et sera remplacée par la { $to }. Vos réglages et vos playlists sont conservés.
welcome-body-reinstall = La version { $version } est déjà installée. Ses fichiers seront remplacés ; vos données sont conservées.
welcome-body-downgrade = La version { $from } est installée, mais cet installeur porte la version antérieure { $to }. Vos données sont conservées, mais une version plus ancienne peut ne pas lire ce qu'une plus récente a écrit.
stat-size = Taille
stat-duration = Durée
stat-duration-value = Moins d'une minute
stat-updates = Mises à jour
stat-updates-value = Automatiques
welcome-folder = Dossier :
welcome-shortcuts = Raccourcis sur le bureau et dans le menu Démarrer
accept-before = J'accepte la
accept-link = licence du projet
accept-after = .

btn-customize = Personnaliser
btn-cancel = Annuler
btn-install = Installer
btn-update = Mettre à jour
btn-reinstall = Réinstaller
btn-downgrade = Installer quand même
btn-back = Retour
btn-finish = Terminer
btn-retry = Réessayer
btn-change-folder = Changer de dossier
btn-copy-report = Copier le rapport
btn-copied = Rapport copié
btn-uninstall = Désinstaller
btn-browse = Parcourir…

options-title = Options d'installation
options-folder = Dossier d'installation
options-space = { $size } requis · { $free } libres sur { $volume }
options-space-unknown = { $size } requis
folder-issue-empty = Saisissez un dossier.
folder-issue-not-absolute = Le chemin doit être complet, par exemple C:\Users\vous\mixtape.
folder-issue-root = Choisissez un dossier, pas la racine d'un disque.
folder-issue-invalid-chars = Ce chemin contient des caractères que Windows n'accepte pas.
folder-issue-unnormalized = Le chemin ne doit pas contenir « . » ni « .. ».
folder-issue-is-file = Un fichier porte déjà ce nom.
options-system = Intégration au système
opt-desktop = Raccourci sur le bureau
opt-start = Raccourci dans le menu Démarrer
opt-boot = Lancer au démarrage de Windows
opt-boot-hint = pour rester joignable par vos amis
opt-protocol = Ouvrir les liens mixtape://
opt-protocol-hint = invitations de playlists
options-services = Services inclus
svc-spotify-hint = Lecture avec Premium. Module non officiel.
svc-ytmusic-hint = Recherche sans compte.
svc-soundcloud-hint = Écoute publique, sans compte.

progress-title-install = Installation en cours
progress-title-uninstall = Désinstallation en cours
progress-subtitle = Vous pouvez continuer à utiliser votre ordinateur.
time-almost = presque fini
time-seconds = environ { $n } s
time-minutes = environ { $n } min
details-show = Afficher les détails
details-hide = Masquer les détails
task-install-0 = Vérification de la signature
task-install-1 = Copie des fichiers
task-install-2 = Création des raccourcis
task-install-3 = Enregistrement des liens mixtape://
task-install-4 = Nettoyage
task-uninstall-0 = Vérification de mixtape
task-uninstall-1 = Suppression des raccourcis
task-uninstall-2 = Suppression des fichiers
task-uninstall-3 = Nettoyage du registre

done-title-install = mixtape est installé
done-title-update = mixtape est à jour
done-body = Au premier lancement, vous choisirez vos services et votre langue. Les liens d'invitation de vos amis ouvriront mixtape directement.
done-launch = Lancer mixtape maintenant
done-title-uninstall = mixtape est désinstallé
done-body-uninstall = L'application et ses raccourcis ont été supprimés. Vos playlists partagées restent chez vos amis.
done-body-uninstall-kept = L'application et ses raccourcis ont été supprimés. Vos données restent sur cet appareil.

error-title-install = L'installation n'a pas pu se terminer
error-title-uninstall = La désinstallation n'a pas pu se terminer
error-code = code { $code }
error-message-access-denied = Le dossier choisi est protégé en écriture. Rien n'a été modifié sur votre ordinateur.
error-message-in-use = Un fichier est utilisé par mixtape. Fermez-le, puis réessayez. Rien n'a été modifié sur votre ordinateur.
error-message-disk-full = Il n'y a pas assez de place sur le disque. Rien n'a été modifié sur votre ordinateur.
error-message-signature = Le fichier d'installation est altéré ou n'est pas signé. Téléchargez-le de nouveau depuis le site officiel.
error-message-payload = Le fichier d'installation est illisible ou corrompu. Téléchargez-le de nouveau.
error-message-registry = L'enregistrement de mixtape dans Windows a échoué. Rien n'a été modifié sur votre ordinateur.
error-message-not-installed = Aucune installation de mixtape n'a été trouvée ici. Rien n'a été supprimé.
error-message-bad-folder = Le dossier choisi ne peut pas être créé. Choisissez-en un autre. Rien n'a été modifié sur votre ordinateur.
error-message-other = Une erreur inattendue a interrompu l'opération. Rien n'a été modifié sur votre ordinateur.
error-detail-access-denied = Accès refusé : { $path }
error-detail-in-use = Fichier utilisé : { $path }
error-detail-disk-full = Espace insuffisant : { $path }
error-detail-signature = Signature invalide : { $path }
error-detail-payload = Paquet illisible : { $path }
error-detail-registry = Écriture du registre impossible : { $path }
error-detail-not-installed = Pas une installation : { $path }
error-detail-bad-folder = Dossier invalide : { $path }
error-detail-other = Erreur : { $path }

uninstall-title = Désinstaller mixtape
uninstall-body = L'application et ses raccourcis seront supprimés. Vos playlists partagées restent chez vos amis.
keep-title = Garder mes données sur cet appareil
keep-body = Playlists, thèmes et clé d'appareil. Une réinstallation les retrouvera.
keep-warning = Vos playlists locales seront perdues. La clé de cet appareil sera retirée de vos playlists partagées.

unit-kb = Ko
unit-mb = Mo
unit-gb = Go
unit-decimal = ,
