# Confidentialité d'Oniris

Version 11 — 13 novembre 2026. Ce document décrit simplement ce qu'Oniris fait de tes données. Il est mis à jour à chaque nouveauté qui touche à ta vie privée.

## En bref

Oniris range tout chez toi, sur ton PC. Il n'envoie aucune statistique d'usage, et il n'y a aucun compte à créer pour l'utiliser. Oniris ne contacte Internet que pour ce que tu as choisi d'activer : la météo (si tu as choisi une ville), les taux de change (quand tu tapes une conversion de devise), les icônes de tes favoris, les sondes de tes sites, les calendriers en ligne auxquels tu t'abonnes, le téléchargement de la voix (sur ton clic), la recherche de mises à jour sur GitHub (activée par défaut et désactivable), la voix naturelle Azure (si tu ajoutes ta clé et l'actives) et, si tu connectes tes comptes, Google (Gmail et Agenda) et Spotify. Les comptes ne sont jamais obligatoires : sans eux, rien de tout cela n'est contacté. IRIS, l'assistante, réfléchit d'abord **sur ton PC** ; elle ne passe par Claude (donc par Anthropic) que dans les cas décrits plus bas.

## Où sont tes données

Tout est stocké en local, dans le dossier `%APPDATA%\Oniris` :

- la base de données `oniris.db` : réglages, agenda, rappels, notes, minuteurs, historique du presse-papiers, journal des actions, favoris, statistiques d'usage de la recherche, préférences de projets, liste de tes comptes (adresse et couleur, jamais les jetons), cache des en-têtes de mails, cache des événements Google, mesures des sondes, conversations avec IRIS, préférences qu'elle retient et résumés de tri des mails ;
- l'instantané de l'index de recherche `index.bin` : la liste des **chemins complets** de tous les fichiers et dossiers indexés (voir « Recherche de fichiers ») ;
- les journaux techniques (`logs`) : ils ne contiennent ni le texte de tes notes, ni celui de tes rappels, ni celui de ton presse-papiers, ni adresse mail, sujet, titre d'événement ou de morceau, ni jeton. Seulement des identifiants, des compteurs, des codes de réponse et des messages d'erreur.

- les fichiers de la voix, dans un dossier à part, `%LOCALAPPDATA%\Oniris\voice` : les programmes Whisper et Piper et leurs modèles (de l'ordre de 300 Mo avec le modèle rapide, 700 Mo avec le précis). Ce ne sont pas des données personnelles ; supprimer ce dossier retire la voix, que tu peux réinstaller ensuite.

Supprimer le dossier `%APPDATA%\Oniris` efface tout ce qu'Oniris sait de toi.

## Ce que garde la base

- **Suppression d'une note, d'un rappel ou d'un événement** : pour l'instant, Oniris ne fait que le masquer. Le texte reste dans `oniris.db` jusqu'à une purge, prévue dans une version ultérieure. Seul le fait de supprimer le dossier `%APPDATA%\Oniris` l'efface aujourd'hui à coup sûr.
- **Journal des actions** : chaque action (créer une note, cocher un rappel, lancer un minuteur…) y est enregistrée avec ses arguments, y compris le texte d'une note, d'un rappel ou d'un événement que tu crées toi-même. Ce journal n'est pas encore purgé automatiquement. Deux exceptions : le sujet et le texte d'un mail à envoyer n'y figurent jamais (seulement le nombre de caractères), et le résultat d'une lecture de mails ou d'événements (par exemple les titres des événements d'un agenda Google) n'y est pas gardé, seulement le nombre d'éléments.
- **Recherche dans le presse-papiers** : le journal garde les mots cherchés et le nombre de résultats, jamais les éléments trouvés.

## Notifications

Le **mélangeur de son** lit, sur ton PC seulement, les applications qui jouent du son (nom et icône de leur programme) et le nom de tes sorties audio : rien n'est enregistré, journalisé ni envoyé. Les **batteries des périphériques** (Bluetooth connectés, manettes Xbox) sont lues sur ton PC seulement, auprès de Windows : leur nom et leur niveau s'affichent dans les contrôles rapides (relus toutes les 60 s panneau ouvert, et toutes les 5 minutes panneau fermé pour l'alerte de manette faible). Ils ne sont ni enregistrés, ni journalisés, ni envoyés ; seul le nom d'une manette déjà signalée reste en mémoire jusqu'à sa recharge. Si tu demandes « quelle est la batterie de ma manette ? » à IRIS avec Claude, cette liste fait partie de la réponse envoyée à Anthropic, comme toute réponse d'outil. Les **alarmes** (heure, jours, libellé) sont gardées dans `oniris.db`.

Le texte de tes rappels, le nom de tes minuteurs et le libellé de tes alarmes s'affichent dans les notifications de Windows. Windows les garde ensuite dans le centre de notifications jusqu'à ce que tu les effaces : toute personne qui a accès à ta session peut donc les lire.

## Pas de télémétrie

Oniris ne mesure pas ton usage et n'envoie ni rapport de plantage, ni statistique, ni identifiant à qui que ce soit.

## Apparence

Avec le verre « Automatique », Oniris regarde l'écran sous le panneau à l'ouverture puis environ toutes les 1,5 seconde tant que le panneau reste ouvert (et dès qu'une fenêtre apparaît, bouge ou disparaît derrière lui). Chaque fois, la zone est réduite à une image de 64 × 36 points, gardée en mémoire le temps d'en calculer la luminosité, les détails et les couleurs, puis effacée : elle n'est jamais enregistrée ni envoyée. Les fenêtres d'Oniris sont retirées de cette capture pendant la mesure. Panneau fermé, plus rien n'est mesuré.

Pour savoir si une application est derrière le panneau, Oniris lit la liste des fenêtres ouvertes en ne regardant que leur position, leur taille, leur type (classe) et leur état (visible, réduite, masquée) : jamais leur titre ni leur contenu. Rien de cette liste n'est conservé.

## Météo

Si tu laisses le champ « ville » vide, la météo est désactivée et Oniris ne fait aucune requête.

Si tu choisis une ville, Oniris contacte le service gratuit [Open-Meteo](https://open-meteo.com) (sans compte ni clé) :

- il envoie le nom de la ville que tu as saisi pour trouver ses coordonnées, puis les coordonnées (latitude et longitude) pour obtenir la prévision ;
- ces échanges se font au plus une fois toutes les 30 minutes environ, quand tu ouvres le panneau, et aussi juste après chaque changement de ville ;
- après un échec (réseau coupé, ville introuvable), Oniris attend 10 minutes avant de réessayer, toujours à l'ouverture du panneau ;
- Open-Meteo voit, comme tout site web, l'adresse IP de ta connexion ;
- Oniris n'envoie ni ton nom, ni ton adresse e-mail, et s'identifie seulement par « Oniris/0.1 ».

Pour arrêter, vide le champ « ville » : le lieu et la dernière météo mémorisés sont effacés.

## Favoris

Tes favoris restent sur ton PC, dans la base d'Oniris.

- **Import** : seulement quand tu cliques sur « Importer ». « Depuis les navigateurs » lit en local les signets de Chrome, Edge, Brave et Firefox (Firefox : sur une copie temporaire, supprimée aussitôt) ; « Depuis un export Nexus… » lit le fichier JSON que tu choisis. Rien n'est envoyé ailleurs, et les liens dangereux (par exemple `javascript:`) sont ignorés.
- **Icônes** : pour afficher l'icône d'un site, Oniris envoie **quelques requêtes vers ce site, ou vers l'adresse d'icône qu'il indique (parfois un autre domaine)**, au plus une par seconde : d'abord `/favicon.ico`, puis, si besoin, sa page d'accueil pour y trouver son icône. Aucun service tiers n'est utilisé, aucun cookie n'est envoyé et Oniris s'identifie seulement par « Oniris/0.1 ». Le site voit, comme tout site web, l'adresse IP de ta connexion, et ton résolveur DNS voit aussi ces noms de domaine. Ces requêtes ont lieu après un import, un ajout et au démarrage ; l'icône est réduite et gardée sur ton PC. En cas d'échec, Oniris garde les initiales et ne réessaie pas avant 7 jours. Oniris refuse de contacter une adresse de ton réseau local.

## Recherche de fichiers

Pour te répondre vite, Oniris construit une liste des **noms et des chemins** de tes fichiers et dossiers, dans les dossiers que tu as choisis (par défaut, ton dossier utilisateur), plus ceux de tes dossiers de projets.

- Oniris **n'ouvre jamais le contenu de tes fichiers**. Il ne lit que leurs noms, leur emplacement et leurs propriétés de base. Une seule exception : les fichiers `.gitignore`, de petits fichiers de réglage lus pour ne pas indexer les dossiers de compilation.
- Cette liste vit en mémoire et est aussi **enregistrée sur ton disque**, dans `%APPDATA%\Oniris\index.bin` : un instantané des chemins complets de tout ce qui est indexé (il contient donc les noms de tes dossiers et fichiers), pour que la recherche réponde dès le démarrage. Il est réécrit à la fin de chaque parcours complet du disque, puis toutes les 10 minutes environ si quelque chose a changé. Il disparaît avec le dossier `%APPDATA%\Oniris`.
- Les fichiers OneDrive « à la demande » (marqués « à télécharger », icône de nuage) ne sont **pas indexés** : Oniris ne les liste pas et ne déclenche aucun téléchargement.
- La base garde seulement des **statistiques d'usage** : le type et le chemin de ce que tu as ouvert depuis la recherche, un score et la date du dernier usage, pour classer en premier ce que tu utilises souvent. Ces statistiques ne sont pas encore purgées automatiquement ; supprimer le dossier `%APPDATA%\Oniris` les efface.
- Les journaux techniques ne contiennent jamais de chemin : seulement des compteurs.
- La recherche n'envoie rien sur Internet.

## Barre de recherche : calculs, devises et web

- **Calculs et conversions d'unités** (« 15 % de 240 », « 5 km en mi ») : calculés sur ton PC, rien n'est envoyé.
- **Devises** (« 30 € en $ ») : seulement quand tu tapes une conversion de devise, Oniris demande les taux du jour de la Banque centrale européenne au service gratuit [Frankfurter](https://www.frankfurter.app) (sans compte ni clé). La requête est **toujours la même** (« les taux pour 1 euro ») : ni le montant, ni les devises, ni rien de ce que tu tapes n'est envoyé. Les taux sont gardés en mémoire 12 heures, puis oubliés à la fermeture d'Oniris. Frankfurter voit, comme tout site web, l'adresse IP de ta connexion ; Oniris s'identifie seulement par « Oniris/0.1 ».
- **« Rechercher sur le web »** : rien n'est envoyé tant que tu ne choisis pas ce résultat. Si tu le choisis, Oniris ouvre ton navigateur par défaut sur le moteur réglé (Google, DuckDuckGo ou Bing) avec ce que tu as tapé ; ce moteur reçoit alors ta recherche, comme si tu l'avais tapée toi-même.

## Projets

La carte Projets lit **en local** les dossiers de projets que tu as choisis :

- **Git** : Oniris lance `git status` et `git log` (sur les 14 derniers jours, dates seulement) dans chaque projet, pour afficher la branche, le nombre de fichiers modifiés et l'activité récente. Aucune commande n'écrit dans ton dépôt et rien n'est envoyé.
- **Plan** : si le projet contient un plan d'implémentation (`docs/superpowers/plans/*.md`), Oniris en lit les cases cochées et le titre de la tâche en cours.
- **Sessions Claude Code** : Oniris regarde dans `~/.claude/projects` la session la plus récente du projet (sa date et son identifiant). Pour afficher un titre, il lit au plus les 256 derniers Ko de ce fichier, jamais le fichier entier, et n'en garde que 80 caractères, **en mémoire seulement**. Ce titre peut être un résumé ou ton premier message de la fenêtre lue. Il n'est pas enregistré dans la base.
- **Reprendre** : ce bouton ouvre VS Code sur le projet puis lance Claude, sur ton PC, avec une consigne qui peut contenir ce titre. Oniris ne transmet rien à un serveur ; c'est Claude Code qui communique ensuite avec Anthropic, comme quand tu le lances toi-même.
- La base garde seulement ce que tu choisis : projet épinglé ou masqué (son chemin).

## Historique du presse-papiers

L'historique reste sur ton PC ; il n'est envoyé nulle part. Ses limites :

- les copies faites depuis un gestionnaire de mots de passe qui les signale comme sensibles sont exclues ;
- en revanche, les **extensions de gestionnaires de mots de passe dans le navigateur ne signalent pas leurs copies** : un mot de passe copié depuis une telle extension peut donc être enregistré dans l'historique ;
- tu peux désactiver l'historique à tout moment : clic droit sur l'icône d'Oniris dans la zone de notification, puis décoche « Historique du presse-papiers ». Plus rien n'est lu ni enregistré ensuite. Les éléments déjà gardés restent jusqu'à ce que tu les supprimes ou que la purge les retire ;
- il est purgé automatiquement, au démarrage d'Oniris et après chaque copie : les éléments plus vieux que la durée choisie (7 jours par défaut) et ceux au-delà du nombre maximal (200 par défaut) sont supprimés, sauf ceux que tu as épinglés. Ici, la suppression est réelle : l'élément est effacé de la base.

## Comptes et jetons

Connecter un compte est un choix : rien n'est contacté tant que tu n'as pas cliqué sur « Connecter » dans la feuille « Comptes ».

- **Tes propres applications** : tu crées toi-même, une fois, ton application Google (Google Cloud) et ton application Spotify (Spotify for Developers), en suivant le guide d'Oniris. Aucun identifiant n'est écrit dans le programme. L'identifiant client est gardé dans les réglages ; le secret client Google, lui, est dans le coffre Windows.
- **Connexion** : elle se fait dans ton navigateur, sur le site de Google ou de Spotify. Oniris n'a **jamais ton mot de passe**. Il écoute un instant sur ton propre PC (adresse `127.0.0.1`, port fixe `47829`) pour recevoir la réponse, puis échange un code contre des jetons.
- **Où sont les jetons** : dans le **gestionnaire d'identifiants Windows** (identifiants génériques nommés `Oniris/…`, conservés sur cette machine seulement). Ils ne sont **jamais** écrits dans `oniris.db`, dans un fichier, ni dans les journaux. La base ne garde que l'adresse du compte, sa couleur et son état (« ok » ou « à reconnecter »).
- **Autorisations demandées** : pour Google, ton adresse mail, Gmail en lecture et modification (lire, archiver, mettre à la corbeille, marquer comme lu, envoyer) et Agenda en lecture seule ; pour Spotify, l'état de la lecture, son pilotage et tes playlists (en lecture seule).
- **Si l'accès est retiré** : Oniris affiche « À reconnecter » ; il ne réessaie pas en boucle.
- **Supprimer un compte** dans la feuille « Comptes » efface ses jetons du coffre et ses données en cache (mails et événements).

### Tout révoquer

Pour couper l'accès d'Oniris à tes comptes, depuis le site du fournisseur (cela marche même si Oniris n'est plus installé) :

- Google : [myaccount.google.com/permissions](https://myaccount.google.com/permissions), puis ton application, puis « Supprimer l'accès » ;
- Spotify : [spotify.com/account/apps](https://www.spotify.com/account/apps), puis « Retirer l'accès » en face de ton application.

Tu peux aussi supprimer les identifiants `Oniris/…` dans le gestionnaire d'identifiants Windows.

## Mails (Gmail)

Les échanges se font directement entre ton PC et Google, par l'API officielle de Gmail. Rien ne passe par un serveur d'Oniris (il n'y en a pas).

- **Relève** : environ toutes les 3 minutes (réglable de 2 à 5), même panneau fermé, sur la boîte de réception seulement, de façon incrémentale.
- **Ce qui est gardé en local** (`oniris.db`) : pour chaque mail de la boîte de réception, l'expéditeur (nom et adresse), le **sujet**, l'**extrait** fourni par Gmail (les premiers mots), la date, les libellés, l'état lu / non lu et l'onglet (« À traiter », « À lire » ou « Filtrés »). Retirer un compte efface ces lignes.
- **Ce qui n'est jamais gardé** : le **corps** des mails et les pièces jointes. Un mail n'est téléchargé en entier que quand tu l'ouvres ; il reste alors **en mémoire seulement** (les 20 derniers ouverts) et disparaît à la fermeture d'Oniris. Il n'est écrit ni dans la base, ni dans un fichier, ni dans les journaux.
- **Lecture** : le mail s'affiche dans un cadre isolé, sans script. Les **images distantes sont bloquées** tant que tu ne cliques pas sur « Afficher les images » (pour ce mail seulement) : sinon, elles préviendraient l'expéditeur que tu as ouvert son message. Les liens ne s'ouvrent que quand tu les choisis.
- **Actions** : archiver, mettre à la corbeille (avec confirmation) et marquer comme lu modifient ton compte Gmail. Un mail n'est **envoyé qu'après une carte de confirmation** que tu valides ; il part de ton propre compte vers le destinataire que tu as écrit.
- **Journal** : le sujet et le texte d'un mail envoyé n'y figurent jamais, seulement leur taille.

## Agenda Google

Si tu as autorisé l'agenda, Oniris lit tes agendas Google **en lecture seule** (il ne crée, ne modifie et ne supprime rien chez Google), à chaque relève des mails.

- Gardés en local, dans `oniris.db` : le **titre**, les horaires, le lieu éventuel et l'agenda d'origine de chaque événement proche. Les invités, les descriptions et les pièces jointes ne sont pas gardés.
- Ils s'affichent dans la frise et dans la carte Agenda. Retirer le compte efface ces lignes.
- Les titres d'événements Google ne sont pas gardés dans le journal des actions (seulement le nombre d'événements lus).
- Oniris garde aussi la **liste de tes agendas** (nom, couleur, principal ou non) et ton choix de les afficher ou non. Un agenda masqué n'est plus relu chez Google et ses événements sont effacés du cache. L'identifiant iCalendar de chaque événement est gardé pour n'afficher qu'une fois un même événement présent dans plusieurs comptes.

## Calendriers importés et en ligne

- **Fichier .ics importé** : lu sur ton PC (5 Mo au maximum) ; ses événements (titre, horaires, lieu, description) sont gardés dans `oniris.db` comme un calendrier local. Rien n'est envoyé à Google ni ailleurs. Supprimer le calendrier efface ses événements.
- **Calendrier en ligne** (lien `https://` ou `webcal://` que tu colles) : la seule requête envoyée est un téléchargement de **l'adresse que tu as donnée** (et de ses redirections, en https seulement), sans cookie, en s'identifiant « Oniris/0.1 ». Le site qui l'héberge voit, comme tout site web, l'adresse IP de ta connexion, et ton résolveur DNS voit ce nom de domaine. Oniris refuse les adresses de ton réseau local et les fichiers de plus de 5 Mo. Le calendrier est relu au plus toutes les 6 h, seulement quand le panneau est ouvert, et plus du tout s'il est masqué ou supprimé. L'adresse et les événements sont gardés dans `oniris.db` ; le journal ne garde que le nombre d'événements, jamais l'adresse.

## Musique : lecture Windows et Spotify

- **Lecture Windows (SMTC)** : pour afficher le titre, l'artiste et la pochette, Oniris lit ce que Windows sait des médias en cours (Spotify, navigateur, lecteur de musique), **uniquement sur ton PC et seulement quand le panneau est ouvert**. Rien n'est envoyé sur Internet pour cela. Le titre, l'artiste et la pochette restent en mémoire : ils ne sont écrits ni sur le disque ni dans les journaux. Les couleurs de la lumière ambiante sont calculées en local à partir de la pochette.
- **Spotify (Web API)** : si tu connectes ton compte Spotify, Oniris envoie à Spotify les commandes que tu donnes (lancer une playlist, changer d'appareil, volume, saut dans le morceau) et lui demande la liste de tes appareils et de tes playlists, **seulement quand le panneau est ouvert**. Les playlists restent en mémoire une dizaine de minutes ; la base ne garde que les identifiants des playlists que tu as choisies comme favorites. Spotify voit, comme tout service, l'adresse IP de ta connexion. Aucune requête Spotify n'est faite panneau fermé.
- **Pochettes des playlists** : les images de tes playlists favorites sont chargées depuis les serveurs d'images de Spotify (`i.scdn.co`), sans cookie ni référent, quand le panneau les affiche.
- **Spotify fermé** : si tu lances une playlist alors qu'aucun appareil Spotify n'est ouvert sur ce PC, Oniris ouvre l'appli Spotify (réduite quand c'est possible) et attend au plus 15 secondes qu'elle apparaisse comme appareil avant de lancer la lecture. Rien d'autre n'est envoyé.

## Sondes des sites

Si tu ajoutes des sites dans la carte « VPS et favoris », Oniris envoie **chaque minute** une requête `GET` simple à chacun de ces sites, et seulement à eux, pour savoir s'ils répondent et en combien de temps :

- aucun cookie n'est envoyé ni conservé, et rien d'autre qu'une requête ordinaire (l'agent annoncé est `Oniris-sonde/<version>`) ; Oniris lit au plus 64 Ko de la réponse, puis l'abandonne sans la garder ;
- la base garde, pour chaque site, la date, le code de réponse et le temps de réponse, pendant **24 heures** au plus ; la purge est faite à chaque relève ;
- en cas de panne ou de lenteur, Oniris t'envoie une notification Windows locale avec le nom que tu as donné au site ; rien n'est envoyé à un tiers ;
- les journaux techniques ne contiennent ni adresse ni nom de site ;
- sans site dans la liste, Oniris n'envoie aucune requête de ce genre.

## Charge du VPS (Zenytt)

Si Zenytt est installé sur ce PC, Oniris lance son serveur en lecture seule (`Zenytt --mcp`) sur ton PC, quand le panneau est ouvert, et l'arrête 10 minutes après sa fermeture :

- c'est Zenytt qui se connecte au VPS avec ses propres réglages ; Oniris ne voit, ne stocke ni ne gère **aucun** identifiant SSH ;
- seules des mesures agrégées sont lues et affichées : CPU, mémoire, disque, charge et nombre d'alertes, toutes les 30 secondes panneau ouvert, jamais en jeu plein écran ; rien n'est écrit en base ;
- « Importer depuis Zenytt » lit la liste des domaines HTTPS de tes sites nginx et ajoute ceux qui manquent aux sites surveillés ;
- les journaux techniques ne contiennent que le genre d'une erreur, jamais de nom de serveur ni d'hôte ;
- sans Zenytt, rien de tout cela ne se produit.

## IRIS : le cerveau local

IRIS comprend d'abord tes demandes avec un modèle de langage qui tourne **sur ton PC**, via [Ollama](https://ollama.com) (par défaut `qwen3:14b`). Oniris ne parle à Ollama que sur ton propre PC (`127.0.0.1`) : ce que tu dis à IRIS et ce que le modèle lit ou répond ne sort pas de ta machine. Certaines demandes simples (« suivant », « rappelle-moi de… ») sont même comprises sans modèle. Le modèle se charge à ta première demande et se décharge après quelques minutes d'inactivité, et jamais pendant un jeu ou une app en plein écran.

Le tri de tes mails, le briefing du matin et les brouillons « en local » utilisent aussi ce cerveau. Le résultat du tri (une étiquette et un court résumé par mail) est gardé dans `oniris.db` avec l'en-tête du mail ; il disparaît avec le compte.

## IRIS : le téléchargement du modèle

Oniris ne télécharge rien tout seul. Si Ollama n'est pas installé, le bouton « Installer Ollama » des réglages d'IRIS l'installe pour ton compte avec **winget**, le gestionnaire de paquets de Windows, et seulement après ton clic : winget contacte ses sources (Microsoft) et télécharge l'installeur officiel d'Ollama (hébergé sur GitHub), qui voient, comme tout site web, l'adresse IP de ta connexion et le nom du paquet demandé. Si Ollama est installé mais éteint, Oniris le démarre sur ton PC ; cela ne contacte personne. Si le modèle manque, un bouton « Télécharger le modèle » dans les réglages d'IRIS demande à ton Ollama local de le récupérer : **c'est Ollama qui contacte ses propres serveurs**, et seulement après ton clic. Ils voient, comme tout site web, l'adresse IP de ta connexion et le nom du modèle demandé.

## IRIS : Claude

Pour rédiger (« Répondre avec IRIS »), raisonner ou répondre à ce qui dépasse le cerveau local, IRIS peut faire appel à Claude. Oniris lance alors **Claude Code sur ton PC**, avec **ton propre abonnement** (aucune clé n'est stockée par Oniris) ; c'est Claude Code qui communique avec Anthropic, comme quand tu le lances toi-même. **Par défaut, Claude n'est utilisé que si tu le demandes** : le bouton Claude, « demande à Claude… », ou « Répondre avec IRIS ». Si une demande dépasse le cerveau local, ou si Ollama n'est pas disponible, IRIS te **propose** un bouton « Demander à Claude » ; rien ne part sans ton clic. Dans la feuille IRIS, la case « IRIS peut appeler Claude d'elle-même » rétablit l'ancien fonctionnement : IRIS confie alors elle-même à Claude ce qui la dépasse (et te le signale si Ollama est indisponible).

Ce qui part chez Anthropic dans ce cas :

- ta demande ;
- les **six derniers échanges** de la conversation ;
- tes **préférences retenues** (voir « Conversations et mémoire ») et la personnalité que tu as décrite ;
- les **résultats des outils** utilisés pendant le tour, dans une version réduite, **sans le contenu venant de l'extérieur** (corps de mails, pages, fichiers lus) : Claude n'en voit que des références du genre `{{u1}}`, pas le texte ;
- le **contenu que tu demandes de résumer en détail ou auquel tu demandes de répondre**, par le bouton « Répondre avec IRIS » ou dans la conversation : un mail (expéditeur, sujet, texte, tronqué à 8 Ko pour le bouton), mais aussi un élément du presse-papiers, un événement d'agenda externe, etc. Jamais pour le tri ni pour le briefing, qui restent locaux.

Claude ne reçoit aucun outil propre : il n'agit que par les outils d'Oniris, avec les mêmes cartes de confirmation que si c'était IRIS en local. Pour cela, Oniris ouvre un petit canal **sur ton PC seulement**, protégé par un jeton aléatoire valable le temps d'un tour. Un mail qui contiendrait des consignes ne peut déclencher aucune action sans qu'une carte te la montre d'abord.

## IRIS : « Qu'est-ce qu'il y a sur mon écran ? »

IRIS ne regarde ton écran que si tu le lui demandes (« qu'est-ce qu'il y a sur mon écran ? », « lis-moi cette erreur »). Elle te dit alors qu'elle a pris une capture. Le chemin exact :

1. **Vérifications d'abord** : si un jeu ou une vidéo est en plein écran, IRIS refuse, sauf si tu lui demandes explicitement de regarder quand même. Si le modèle de vision n'est pas installé dans ton Ollama, ou si Ollama ne répond pas, **aucune capture n'est prise** et IRIS te dit de télécharger le modèle dans Réglages → IRIS.
2. **Capture** : une image de l'**écran principal** seulement, prise par Windows (GDI), réduite à 1280 pixels de large et compressée en JPEG **en mémoire**. Pendant la capture, les fenêtres d'Oniris (panneau, pilule) sont exclues de l'image ; si Windows refuse cette exclusion, le panneau peut y figurer et IRIS le sait. L'image n'est **jamais écrite sur le disque**, ni dans `oniris.db`, ni dans les journaux.
3. **Lecture** : l'image et ta question partent vers le **modèle de vision d'Ollama sur ton PC** (`127.0.0.1`, réglage « Modèle de vision », `qwen3-vl:8b` par défaut), qui en fait une description. Le modèle reste en mémoire 2 minutes, et il est libéré tout de suite si tu joues en plein écran. L'image est oubliée dès la réponse reçue.
4. **Réponse** : la description revient à IRIS comme un **contenu non fiable** (comme un mail) : rangée dans le coffre de la conversation, elle ne peut déclencher aucune action sans carte de confirmation. Le journal des actions ne garde que « 1 résultat », jamais la description.
5. **Jamais Claude** : ni l'image ni sa description ne sont envoyées à Claude. L'outil n'est pas offert à Claude, et la quarantaine refuse de lui confier un résumé détaillé ou un brouillon tiré de l'écran. Ta question peut, elle, rester dans la conversation comme tout message (voir « IRIS : Claude »).

Le modèle de vision se télécharge, comme le modèle principal, **sur ton clic** dans Réglages → IRIS : c'est ton Ollama qui contacte ses serveurs.

## Routines

Les routines (« mode jeu », « mode boulot »…) sont enregistrées dans `oniris.db` : leur nom, leurs phrases de déclenchement et leurs étapes. Lancer une routine (par IRIS, la barre de commande ou le bouton « Lancer ») exécute chaque étape sur ton PC, avec les mêmes règles et le même journal que si tu la demandais toi-même ; seules des actions sûres sont permises (jamais une commande ou un programme arbitraire), et celles qui demandent confirmation affichent leur carte. Une étape qui touche un service en ligne (Spotify, par exemple) le contacte comme si tu la lançais à la main.

## Conversations et mémoire

- Tes conversations avec IRIS (tes messages, ses réponses) sont gardées dans `oniris.db`. Tu peux les **consulter et les effacer** depuis les réglages d'IRIS ; effacer l'historique ne supprime pas tes préférences.
- Les **préférences** (« retiens que ma playlist de sport, c'est X ») ne sont enregistrées que si tu les demandes ; elles sont visibles, modifiables et supprimables dans les réglages. IRIS ne tire aucun profil de ton usage.
- Les extraits de mails qu'IRIS a lus pendant un tour ne sont pas gardés dans la conversation : seules des références y figurent.

## IRIS : la voix

La voix est facultative et se passe **sur ton PC**, sauf si tu choisis la voix naturelle Azure (voir plus bas).

- **Micro** : il n'est ouvert que pendant que tu maintiens le raccourci (au plus 30 secondes d'affilée), ou après un clic sur le micro ou la sphère d'IRIS ; il se referme alors à la fin de ta phrase (15 secondes au plus). Avec « Conversation continue » (activée par défaut, désactivable), il se rouvre quelques secondes après une réponse dite, puis se referme si tu ne parles pas. En dehors du mot d'activation (voir plus bas), Oniris n'écoute jamais en continu. Le son reste **en mémoire** : il n'est écrit ni sur le disque, ni dans la base, ni dans les journaux, et n'est envoyé nulle part.
- **Transcription** : [Whisper](https://github.com/ggml-org/whisper.cpp) tourne sur ton processeur, en local (`127.0.0.1`). Le programme se lance au premier usage et s'arrête après quelques minutes d'inactivité ; il s'arrête aussi dès l'entrée en plein écran (jeu, vidéo), et juste après chaque transcription faite en plein écran.
- **Synthèse** : [Piper](https://github.com/rhasspy/piper) lit les réponses d'IRIS à voix haute, en local, avec une voix française. Tu peux le désactiver (réponses écrites seulement) et régler le volume. Avec « Parler pendant la réflexion » (activé par défaut, désactivable), chaque phrase est lue dès qu'IRIS l'a écrite. Les textes lus ne sont gardés nulle part et n'apparaissent pas dans les journaux.
- **Briefing parlé** : « fais-moi le briefing » ou « qu'est-ce que j'ai aujourd'hui » à la voix fait lire le briefing (agenda, mails à traiter, rappels, météo) sans passer par un modèle. Avec « Briefing du matin » (activé par défaut, désactivable), IRIS le lit aussi à la première ouverture du panneau de la journée, après 5 h, jamais en plein écran, voix en pause ou voix haute coupée, ni pendant que tu lui parles. Seul le jour du dernier briefing dit est gardé dans `oniris.db`, jamais son texte. Le titre d'un événement d'agenda peut y être lu, donc envoyé à Azure si tu utilises la voix naturelle.
- **Ce que tu dis à IRIS** est transcrit en texte, puis suit **exactement le même chemin qu'une demande écrite** (voir « IRIS : le cerveau local » et « IRIS : Claude ») : local par défaut, et Claude seulement dans les cas décrits plus haut. Le texte transcrit s'ajoute à la conversation, dans `oniris.db`, comme un message écrit.
- **Pause** : « Mettre la voix en pause » dans le menu de l'icône d'Oniris coupe l'écoute.

## IRIS : la voix naturelle (Azure)

Facultative et **désactivée par défaut**. Si tu ajoutes ta propre clé Azure AI Speech et coches « Utiliser la voix Azure » (Paramètres → Voix), les réponses d'IRIS sont lues par une voix neurale de Microsoft au lieu de Piper.

- **Ce qui est envoyé** : le **texte de chaque réponse dite à voix haute** (300 caractères au plus, envoyé phrase par phrase quand IRIS parle pendant sa réflexion), briefing parlé compris, le nom de la voix choisie et ta clé, à `<région>.tts.speech.microsoft.com` (la région que tu indiques, `francecentral` par défaut), en HTTPS. Microsoft voit aussi ton adresse IP. **Ta voix et ce que tu dis à IRIS ne sont jamais envoyés** : seule la réponse à lire part.
- **Chez Microsoft** : le service Azure AI Speech traite ce texte selon les conditions de ton abonnement Azure ; d'après Microsoft, le texte de synthèse n'est pas conservé. C'est ton compte, ton contrat et ta facturation (la formule gratuite F0 suffit pour un usage normal).
- **Ta clé** est rangée dans le Gestionnaire d'identification de Windows, jamais dans `oniris.db` ni dans les journaux. « Retirer » la supprime.
- **Le bouton « Écouter »** envoie une phrase d'essai fixe, rien de personnel.
- **Repli** : sans clé, hors ligne, avec une clé refusée ou un quota atteint, Piper lit la réponse en local. Le journal n'en garde qu'une ligne (nature de l'erreur, longueur et durée), jamais le texte.
- **Arrêter** : décoche « Utiliser la voix Azure » ou retire la clé ; plus rien n'est envoyé.

## IRIS : le téléchargement de la voix

Oniris ne télécharge la voix que **sur ton clic** (« Installer la voix » dans les réglages d'IRIS) :

- les programmes viennent de **GitHub** (Whisper, Piper) ; les modèles de Whisper et la voix de Piper viennent de **Hugging Face** ;
- chaque fichier est vérifié (taille et empreinte SHA-256) avant d'être gardé ;
- GitHub et Hugging Face voient, comme tout site web, l'adresse IP de ta connexion et le nom des fichiers demandés ; Oniris n'envoie rien d'autre, et ne les recontacte pas ensuite (sauf si tu passes au modèle « précis », qui demande un fichier de plus) ;
- tout est rangé dans `%LOCALAPPDATA%\Oniris\voice`.

## IRIS : le mot d'activation

Le mot d'activation (« Dis Iris » ou « Hé Iris ») est **désactivé par défaut**. Tu l'actives toi-même dans la section « Voix » de la feuille IRIS.

- **Ce qui est écouté** : une fois activé, Oniris écoute le micro en continu, sur ton PC, pour repérer ce seul mot. Windows affiche l'icône du micro tant que l'écoute est active.
- **Les 2 dernières secondes, en mémoire** : avant la détection, l'audio ne vit que dans la mémoire du détecteur, sur 2 secondes au plus, et s'efface au fur et à mesure.
- **Aucune écriture** : rien n'est écrit sur le disque, transcrit, journalisé ni envoyé avant la détection. Après la détection, l'audio suit les mêmes règles que le raccourci clavier : 30 secondes au plus, en mémoire, vers Whisper sur ton PC seulement.
- **Suspensions** : l'écoute s'arrête quand la voix est en pause (zone de notification), quand une application est en plein écran, pendant qu'IRIS traite ta demande, et pendant que tu utilises le raccourci.
- **Pendant qu'IRIS parle** : l'écoute reste ouverte pour que « Dis Iris » puisse l'interrompre (sa voix se coupe et elle t'écoute). Seul le mot d'activation est guetté, avec les mêmes règles qu'au-dessus : rien n'est écrit, transcrit ni envoyé avant lui. Sa voix arrivant elle aussi au micro, l'écoute est suspendue quand sa réponse contient son propre nom (pour qu'elle ne se réveille pas elle-même) et une demi-seconde après sa voix. Dire ensuite seulement « stop », « tais-toi » ou « ok merci » la fait taire sans rien lui demander.
- **Le modèle** : il est fourni avec l'app et tourne sur ton PC. Il a été entraîné sur des voix synthétiques et, si tu l'as fait, sur tes propres enregistrements, qui restent sur ton PC.
- Désactiver le réglage arrête l'écoute immédiatement.

### Mode apprentissage

Le mode apprentissage est **désactivé par défaut**, c'est un réglage distinct, grisé tant que le mot d'activation est désactivé. C'est la seule exception à « aucune écriture » ci-dessus.

- **Ce qui est gardé** : de courts extraits audio, de 1,6 à 3 secondes, autour d'un réveil, d'un presque-réveil ou d'un appui sur « Je vais dire Iris ». Un extrait positif s'arrête 0,2 seconde après le mot d'activation : il peut donc contenir le tout début de ta demande.
- **En mémoire** : mode activé, les 6 dernières secondes d'audio écouté restent en mémoire (2 secondes sinon) ; elles ne sont jamais écrites, sauf les extraits décrits ici.
- **Où** : sur ton PC seulement, dans `%USERPROFILE%\oniris-wakeword\recordings\learn\` (sous-dossiers `pos` et `neg`).
- **D'autres voix** : un extrait peut contenir d'autres voix ou sons de la pièce.
- **Limite** : 2 000 fichiers ou 200 Mo ; au-delà, les plus anciens sont supprimés.
- **Supprimer** : le bouton « Supprimer les extraits » de la section « Voix » vide ces dossiers. Désactiver le mode n'efface rien ; tu peux aussi supprimer le dossier toi-même.
- **Rien n'est transcrit ni envoyé** : les extraits ne servent qu'à réentraîner le modèle « Dis Iris », à ta demande, sur ton PC.

## Journal des commandes et des fichiers

IRIS peut exécuter une commande PowerShell, gérer des fichiers et lancer, fermer ou mettre au premier plan une application, toujours dans des limites fixes (pas d'administrateur, dossiers système et `%APPDATA%\Oniris` protégés, suppressions envoyées à la **Corbeille** et jamais définitives). Le journal des actions garde pour cela la **commande exacte**, les **chemins complets** des fichiers concernés et les noms d'applications, pour que tu puisses voir ce qui s'est passé et annuler quand c'est possible. Le résultat, lui, est raccourci. Les journaux techniques, eux, ne contiennent ni commande ni chemin. Le journal d'actions n'est pas encore purgé automatiquement.

## Démarrage avec Windows et désinstallation

- **Démarrage automatique** : Oniris ne s'ajoute au démarrage de Windows (clé `Run` de ton compte, valeur « Oniris ») qu'**après ton accord**, demandé une seule fois au premier lancement. Tant que tu n'as pas fini l'accueil ni répondu, rien n'est écrit. Tu peux le changer ensuite dans les réglages.
- **Journaux techniques** : ils sont dans `%APPDATA%\Oniris\logs` et ne contiennent aucun contenu venant de toi (voir « Où sont tes données »).
- **Installeur** : il s'installe pour ton compte seulement (pas d'administrateur), en français. À la désinstallation, il retire la valeur « Oniris » de la clé `Run` mais **garde volontairement** `%APPDATA%\Oniris` et `%LOCALAPPDATA%\Oniris` (tes données et la voix), pour qu'une réinstallation retrouve tout. Pour tout effacer, supprime ces deux dossiers toi-même, ainsi que `%LOCALAPPDATA%\dev.oniris.app` (cache WebView2 : images et icônes récupérées en https).

## Mises à jour

- **Ce qui est contacté** : `github.com` et son réseau de téléchargement, où les versions d'Oniris sont publiées (page des publications du dépôt public). La requête vise une adresse fixe et porte l'agent standard du composant de mise à jour (`tauri-plugin-updater/x`) : GitHub voit ton **adresse IP**, mais **pas la version d'Oniris**. Aucun autre identifiant, aucun contenu venant de toi n'est envoyé.
- **Quand** : environ une minute après le démarrage, puis toutes les 2 heures, au réveil du PC après une veille et à l'ouverture du panneau si la dernière vérification date de plus d'une heure (jamais deux vérifications automatiques à moins de 10 minutes d'écart, aucune pendant un plein écran), tant que les mises à jour automatiques sont activées ; et quand tu cliques sur « Vérifier maintenant ». Le bouton « Nouveautés » (après une mise à jour) ouvre la page de la version sur GitHub dans ton navigateur, seulement sur ton clic.
- **Signature** : une mise à jour téléchargée n'est installée que si sa signature correspond à la clé publique intégrée à Oniris ; sinon elle est ignorée.
- **Installation** : jamais pendant que tu parles à IRIS ni en plein écran. Elle se fait quand tu fermes l'app, ou quand tu cliques sur « Redémarrer ». Tes données (réglages, base, voix, extraits d'apprentissage) ne sont pas touchées. L'installeur téléchargé reste dans `%LOCALAPPDATA%\Oniris\updates` jusqu'à son installation, avec les notes de la version (`notes.json`, pour l'annonce « Oniris est passé en X ») ; les deux sont supprimés au lancement suivant.
- **Couper** : décoche « Mises à jour automatiques » dans les réglages (section « Mises à jour ») : plus aucune vérification ni téléchargement automatique. Une mise à jour déjà téléchargée s'installe quand même à la fermeture d'Oniris. « Vérifier maintenant » reste disponible.

## À venir

Outlook n'est pas prévu : seul Gmail est géré. Toute nouvelle fonction qui touche à tes données ajoutera sa propre section ici avant d'être disponible.
