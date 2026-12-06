# CloudWare — décisions d'architecture

> Journal de décisions (ADR condensés). Chaque décision indique le contexte, le
> choix, les alternatives écartées et les conséquences. Toute modification
> structurante doit mettre ce fichier à jour **avant** le code.

## D-001 — Monorepo Rust avec trois crates

**Contexte.** La plateforme combine un serveur, des primitives cryptographiques
partagées et un SDK client.

**Décision.** Un workspace Cargo :

- `cloudware-core` : certificats, signature et vérification Ed25519, types publics.
- `cloudware-server` : Axum, SQLite, services, API, MCP, binaire `cloudware`.
- `cloudware-sdk` : client Rust d'activation et de heartbeat.

Le frontend vit dans `web/` et est compilé séparément, puis servi par le binaire.

**Alternatives écartées.**

- Un crate unique : couplage du SDK et du serveur, compilation client lourde.
- Dépôts séparés : versions désynchronisées, tests d'intégration plus difficiles.

**Conséquences.** Le SDK ne dépend pas d'Axum ni de SQLite. `cloudware-core` doit
rester sans I/O et sans secret. Le serveur peut évoluer sans casser les clients.

## D-002 — Axum 0.8 + Tokio

**Contexte.** Besoin d'un serveur HTTP Rust moderne, maintenu, composable, avec
multipart, cookies, streaming et middlewares.

**Décision.** Axum 0.8 sur Tokio, Tower HTTP pour compression, CORS, traces et
fichiers statiques. Les handlers restent minces ; la logique métier est dans
`services/`.

**Alternatives écartées.** Actix-web (bon mais écosystème middleware différent),
Poem, Rocket (moins composable pour MCP et SPA), framework maison.

**Conséquences.** Les erreurs métier remontent via `AppError` et produisent une
enveloppe JSON homogène. Les routes sont regroupées par domaine.

## D-003 — SQLite en WAL comme base par défaut

**Contexte.** Le produit doit être auto-hébergé facilement, sauvegardable et
rapide à démarrer, sans administrateur de base de données.

**Décision.** SQLite avec `journal_mode=WAL`, `busy_timeout`, clés étrangères
activées et pool de connexions. Migrations SQLx embarquées.

**Alternatives écartées.**

- PostgreSQL : meilleur pour un SaaS multi-nœuds, mais ajoute un service, des
  identifiants, des sauvegardes et de l'exploitation pour un produit mono-nœud.
- JSON/fichiers : pas de transactions ni de contraintes.
- LibSQL/Turso : dépendance supplémentaire sans bénéfice v0.1.

**Conséquences.** Une seule instance écrivain. Les transactions courtes sont
obligatoires. Les lectures analytiques restent bornées. Une migration PostgreSQL
est possible plus tard derrière une couche de repository, mais n'est pas
abstraite prématurément.

## D-004 — Mono-instance, propriétaire unique, boutiques multiples

**Contexte.** La v0.1 vise le vendeur indépendant et le petit studio.

**Décision.** Chaque instance possède un compte propriétaire (`owner`) et jusqu'à
dix boutiques. Les données sont isolées par `store_id`. Les clés API sont
rattachées à une boutique. Aucune notion d'organisation ou d'équipe.

**Alternatives écartées.** SaaS multi-tenant natif, rôles avancés, invitations :
complexité de sécurité et d'UI non justifiée pour la première version.

**Conséquences.** Les scénarios d'équipe sont reportés. L'isolation par boutique
est néanmoins réelle et testée. Une future table de membres pourra s'ajouter sans
changer les identifiants.

## D-005 — Sessions HttpOnly + CSRF, pas de JWT en localStorage

**Contexte.** La console est une SPA same-origin servie par le binaire.

**Décision.** Cookie de session `cw_session` HttpOnly, SameSite=Lax, Secure si
HTTPS, durée bornée. Chaque session porte un jeton CSRF renvoyé par
`/auth/me` et exigé sur les mutations par cookie. Les clients API utilisent
`Authorization: Bearer` et ne sont pas soumis au CSRF.

**Alternatives écartées.**

- JWT dans localStorage : exposé au XSS, révocation difficile.
- Session en mémoire : perdue au redémarrage, incompatible multi-process.
- Basic auth : mauvaise UX et pas de révocation par appareil.

**Conséquences.** La SPA doit envoyer `X-CSRF-Token`. Les cookies exigent une
configuration correcte de `CW_PUBLIC_URL`, `CW_SECURE_COOKIES` et du proxy.

## D-006 — Secrets chiffrés au niveau applicatif avec une clé maîtresse

**Contexte.** La base contient des secrets replayables : clés Stripe, secrets
d'application, secrets webhook, clés de licence, clés d'inventaire, contenu de
livraison.

**Décision.** AES-256-GCM par valeur, clé de chiffrement dérivée par HKDF-SHA256
depuis une clé maîtresse de 32 octets. La clé provient de `CW_MASTER_KEY` ou, à
défaut, de `data/master.key` généré au premier démarrage. Chaque ciphertext
embarque un nonce aléatoire et un contexte de domaine.

**Alternatives écartées.** Chiffrement disque seul (ne protège pas une sauvegarde
de base), KMS cloud (dépendance et coût), chiffrement applicatif maison sans AEAD.

**Conséquences.** Perdre la clé maîtresse rend les secrets irrécupérables. La
sauvegarde doit inclure `master.key`. Les recherches sur les valeurs chiffrées
passent par des hashes dédiés (HMAC/SHA-256) et non par le ciphertext.

## D-007 — Argon2id pour les mots de passe, SHA-256 pour les jetons haute entropie

**Contexte.** Les mots de passe humains sont faibles ; les jetons générés ont
128 bits ou plus d'entropie.

**Décision.** Argon2id avec sel aléatoire et paramètres par défaut modernes pour
les mots de passe. SHA-256 pour les secrets API, tokens de commande, clés
d'inventaire et secrets d'application, car ils sont générés aléatoirement et
comparés à temps constant lorsque nécessaire.

**Alternatives écartées.** bcrypt (limite 72 octets, préférence Argon2id), SHA-1,
stockage en clair, HMAC avec une clé de serveur pour les jetons (rotation plus
complexe).

**Conséquences.** Les secrets ne sont affichés qu'une fois. La récupération d'une
clé de licence passe par le coffre, pas par une recherche en base.

## D-008 — Licences signées Ed25519, vérifiables hors ligne

**Contexte.** Un logiciel client doit pouvoir vérifier son droit d'utilisation
même si le serveur est temporairement indisponible, sans faire confiance au
réseau.

**Décision.** À l'activation, le serveur émet un `LicenseCertificate` signé
Ed25519 contenant `kid`, licence, application, HWID, plan, fonctionnalités,
émission et expiration. Le SDK vérifie la signature et la fenêtre de validité
hors ligne. Le heartbeat périodique valide la révocation et prolonge la session.

**Alternatives écartées.** Validation en ligne à chaque lancement (fragile,
latence), certificat HMAC (secret partagé côté client), JWT non signé.

**Conséquences.** La clé privée de signature reste sur le serveur. La clé publique
est publiée sur `/api/public/signing-keys`. La rotation de clé doit conserver les
anciennes clés publiques pour les certificats non expirés (non implémenté v0.1 :
rotation manuelle et réémission).

## D-009 — Checkout transactionnel, idempotent, avec réservation de stock

**Contexte.** Deux achats simultanés ne doivent pas vendre la même clé ni dépasser
le stock. Un double-clic ne doit pas créer deux commandes.

**Décision.** Le checkout :

1. valide le panier, le coupon, la blacklist et les règles de paiement ;
2. ouvre une transaction SQLite ;
3. réserve le stock ou sélectionne les clés `available` en `reserved` ;
4. crée la commande et ses lignes ;
5. renvoie un token capability ;
6. déclenche la livraison dans la même transaction ou après paiement confirmé.

La livraison (`mark_paid_and_fulfill`) est atomique : statut commande, inventaire,
licences, livraisons et événements. Un index d'idempotence empêche les doublons.
Aucune écriture via le pool ne doit être faite pendant une transaction ouverte
(risque de `database is locked`).

**Alternatives écartées.** Réservation en mémoire (perdue au redémarrage),
verrou applicatif global (sérialise tout), stock négatif puis compensation.

**Conséquences.** Les réservations expirent via le worker de maintenance. Une
commande annulée ou remboursée libère ou révoque les ressources de façon
idempotente.

## D-010 — Paiements : Stripe natif + manuel, pas de commission

**Contexte.** Les vendeurs veulent encaisser sans intermédiaire CloudWare.
L'intégration de dizaines de PSP dès la v0.1 dilue la qualité et la sécurité.

**Décision.** Deux modes :

- **Stripe Checkout** via API REST et webhook signé, clés stockées chiffrées.
- **Manuel** : instructions libres, commande `pending`, confirmation par le
  vendeur.

Le remboursement logique est distinct du remboursement Stripe, qui reste une
action du marchand. Les providers additionnels passeront par une abstraction
`PaymentProvider` (route webhook et création de session) sans changer le modèle
de commande.

**Alternatives écartées.** Stripe Connect (complexité KYC et commissions),
Paddle/Lemon Squeezy (revendeur de record, fiscalité), crypto natif (risque et
conformité), stockage de cartes (hors périmètre PCI).

**Conséquences.** La documentation ne prétend pas à une parité PSP complète.
L'ajout d'un provider doit être idempotent, vérifier les signatures et ne jamais
faire confiance au montant fourni par le client.

## D-011 — API keys hashées, scopées, et serveur MCP natif

**Contexte.** Les intégrations et agents doivent être limités au moindre
privilège et révocables instantanément.

**Décision.** Format `cw_<prefix>_<secret>`. Seul le hash SHA-256 est stocké.
Scopes : `store:read`, `store:write`, `products:read`, `products:write`,
`orders:read`, `orders:write`, `licenses:read`, `licenses:write`,
`analytics:read`, `webhooks:write`. L'API MCP réutilise exactement ces scopes.
Les tools destructifs sont immédiats mais audités.

**Alternatives écartées.** Une clé globale par instance (trop large), OAuth
complet (lourd pour un agent local), JWT courts sans révocation.

**Conséquences.** Le token n'est visible qu'une fois. Les agents MCP sont limités
par la clé fournie. Un outil non autorisé renvoie une erreur de scope, pas une
donnée partielle.

## D-012 — Frontend React 19, Vite 7, Tailwind 4, TanStack Query

**Contexte.** La console doit être dense, rapide, accessible et livrée par le même
binaire.

**Décision.** React 19 + TypeScript strict, React Router 7, TanStack Query pour
l'état serveur, Tailwind 4 via plugin Vite, composants maison inspirés des
systèmes d'interface modernes. Aucune bibliothèque de composants lourde. Le
storefront public a son propre layout, sans chrome de console.

**Alternatives écartées.** Next.js (SSR inutile ici, serveur Node supplémentaire),
Svelte (compétence et écosystème différents), Material UI (poids et identité
générique), CSS-in-JS runtime.

**Conséquences.** Le build produit `web/dist`, servi par Axum. La CSP autorise les
styles inline nécessaires aux couleurs dynamiques de boutique. Pas de SSR : le
storefront reste indexable mais dépend de JavaScript.

## D-013 — Licence AGPL-3.0-only

**Contexte.** Le produit doit rester ouvert, y compris lorsqu'il est proposé comme
service hébergé.

**Décision.** AGPL-3.0-only pour l'ensemble du workspace et du frontend.

**Alternatives écartées.** MIT/Apache (permettent une revente fermée sans
contribution), BSL (non open source), double licence propriétaire.

**Conséquences.** Un opérateur qui expose CloudWare modifié comme service doit
fournir le code correspondant. Les intégrations propriétaires doivent passer par
des API publiques ou des modules séparés.

## D-014 — Audit, webhooks et observabilité minimale

**Décision.** Les actions sensibles écrivent dans `audit_logs` (acteur, action,
cible, métadonnées, IP hashée). Les webhooks sont signés HMAC-SHA256 sur
`<timestamp>.<body>`, avec anti-replay, retries exponentiels et journal de
livraison. Les logs sont structurés via `tracing`, sans secrets.

**Conséquences.** Le support peut reconstituer une fraude ou un incident. Les
webhooks non livrés restent visibles et rejouables par un test manuel. Aucun
service d'observabilité externe n'est requis.

## D-015 — Ce que la v0.1 refuse de faire

- Promettre une compatibilité binaire avec les SDK KeyAuth/PWFAuth existants : un
  adaptateur pourra être écrit, mais aucun secret de ces plateformes n'est importé.
- Stocker des numéros de carte ou des coordonnées bancaires.
- Exécuter du code fourni par l'utilisateur dans le serveur.
- Utiliser des cookies marketing, du fingerprinting ou de la télémétrie.
- Masquer les limites de SQLite derrière un discours « scalable ».
- Ajouter une fonctionnalité de paiement sans webhook signé et idempotence.

## Risques connus

| Risque | Impact | Mitigation actuelle | Suite |
| --- | --- | --- | --- |
| Perte de `master.key` | Secrets irrécupérables | Documentation, sauvegarde | KMS optionnel |
| Fuite d'une clé API | Accès scopé | Hash, scopes, révocation, audit | Alertes d'usage |
| Compromission du serveur | Accès total | Surface réduite, chiffrement partiel, principes least privilege | Chiffrement disque, isolation |
| Abus de checkout | Spam de commandes | Rate limit, blacklist, e-mails jetables | Captcha optionnel |
| Migration de base | Perte de données | Migrations SQLx, sauvegardes | Tests de restauration |
| Rotation de clé de signature | Anciens certificats | `kid` prévu | Keystore multi-clés |
| Dépendance Stripe | Paiement indisponible | Mode manuel | Providers additionnels |
