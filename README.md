# CloudWare

**Vendez des produits numériques. Licencez vos logiciels. Restez propriétaire de
votre infrastructure.**

CloudWare est une plateforme open-source, auto-hébergée et sans commission qui
réunit ce que SellAuth, Komerza, SellPop, PWFAuth et KeyAuth vendent séparément :
boutique, checkout, livraison numérique, licences logicielles, API, webhooks,
console et serveur MCP — dans un seul binaire Rust.

[![Rust](https://img.shields.io/badge/Rust-1.89+-000?logo=rust)](https://www.rust-lang.org/)
[![React](https://img.shields.io/badge/React-19-087ea4?logo=react)](https://react.dev/)
[![License](https://img.shields.io/badge/license-AGPL--3.0--only-a3e635)](LICENSE)
[![Self-hosted](https://img.shields.io/badge/self--hosted-yes-22d3ee)](#démarrage-rapide)

> **Statut :** v0.1.3 « Launch ». Console React embarquée dans le binaire, Launch
> Center, MCP à 25 outils et personnalisation complète du storefront. Le socle
> commerce, licensing, API et MCP est fonctionnel et testé. Les limites assumées
> sont listées dans [`Contexte/SPECS.md`](Contexte/SPECS.md#22-roadmap-explicite)
> et le détail des nouveautés dans [`CHANGELOG.md`](CHANGELOG.md).

## Pourquoi CloudWare

| Problème | Réponse CloudWare |
| --- | --- |
| 5 abonnements, 5 tableaux de bord | Un serveur, une base, une console |
| 5–15 % de commission | 0 % : Stripe encaisse directement chez vous |
| Clients et clés chez un tiers | Tout reste dans votre `data/` |
| Licence partagée dès sa fuite | HWID, heartbeat, kill-switch, certificats Ed25519 |
| Fonctionnalités réservées aux plans chers | Code source complet, AGPL-3.0 |
| Automatisation impossible | API REST scopée, webhooks signés, MCP natif |

## Fonctionnalités

### Commerce

- Boutiques multiples (10 max), storefront public, personnalisable, support.
- Theme Studio : huit presets, couleurs, typographies, logo, image de hero, CTA, navigation, annonce, SEO, réseaux sociaux, CSS sanitizé et aperçu live.
- Produits, variantes, stocks, brouillons, archivage, images et produits à la une.
- Import SellAuth, Sellix, JSON et CSV : aperçu, normalisation, politique de conflit, jobs idempotents et brouillons.
- Cinq modes de livraison : clés en stock, licence générée, fichier protégé,
  contenu statique, webhook dynamique.
- Coupons pourcentage ou montant fixe, limites et expiration.
- Checkout idempotent avec réservation de stock et anti-fraude.
- Stripe, PayPal Orders v2, Mollie, Coinbase Commerce et paiement manuel.
- Checkout embarqué par iframe (`/embed.js`) avec redimensionnement et redirection.
- Domaines custom : CNAME, vérification HTTPS `/.well-known/cloudware-domain.txt`,
  résolution du storefront par `Host`, protection SSRF du vérificateur.
- Commandes, livraison atomique, remboursement logique, annulation.
- Fichiers jusqu'à 50 Mo, liens signés, quota et expiration.
- Blacklist e-mail/domaine/IP/pays, refus des e-mails jetables.
- Support client en direct : tickets publics par token, fil de messages,
  priorités, statuts et back-office (rafraîchissement 4–8 s).
- SMTP personnalisé : file d'attente chiffrée AES-GCM, confirmation de commande,
  livraison, réponses support, test de configuration et worker de retry.
- Alertes Discord et Telegram, testables depuis la console.
- Captcha Turnstile et hCaptcha vérifiés côté serveur (IP optionnelle, désactivée par défaut).

### Licensing

- Applications avec secret dédié, version, règles HWID, essais.
- Licences à l'heure, jour, semaine, mois ou à vie.
- Activation par HWID, limite d'appareils, reset, heartbeat 24 h.
- Kill-switch immédiat : bannissement, pause, remboursement.
- Certificats signés Ed25519, vérifiables hors ligne avec le SDK Rust.
- OTA par canal, notes de version, mise à jour obligatoire.
- Variables d'application, dont valeurs sensibles chiffrées.
- Sessions live révocables depuis la console.

### Plateforme

- API REST complète, clés scopées et hashées, révocation immédiate.
- Webhooks HMAC-SHA256, anti-replay, retries, journal de livraison.
- 25 outils MCP, prompts et ressources pour Claude, Cursor ou tout client JSON-RPC 2.0.
- Launch Center : audit de readiness, score, blocages et prochaine action, partagé avec le MCP.
- Console React embarquée dans le binaire : API, MCP, panel et storefronts dans un seul exécutable.
- Palette de commandes ⌘K et console 0.1.3 avec changelog intégré.
- Analytics sans cookie : revenus, conversion, top produits, licences actives.
- Journal d'audit des actions sensibles.
- Console React 19 responsive, dashboard commerce et storefront public.
- Gestion des sessions actives et changement de mot de passe.
- Guides d'intégration intégrés (App ID, secret, snippets, embed, API).
- Docker, SQLite WAL, sauvegarde par simple copie de `data/`.

### Sécurité

- Argon2id pour les mots de passe.
- AES-256-GCM + HKDF pour les secrets replayables.
- Sessions HttpOnly, SameSite, CSRF sur les mutations.
- Rate limiting sur setup, login, checkout, support, événements et API client.
- En-têtes CSP, frame, contenu, permissions et HSTS sur l'ensemble du site, y compris la SPA.
- Scopes au moindre privilège pour API et MCP.
- Vérification de domaine sans redirection et refus des adresses privées/réservées.
- Webhooks sortants résolus et épinglés, refus des cibles privées/loopback (opt-in local).
- Réponses API `Cache-Control: no-store`, cache navigateur purgé à la déconnexion.
- Aucun tracker, aucun cookie marketing, aucune télémétrie.

## Confidentialité & fuite d'IP

Le modèle est simple : **tout est collecté localement, rien n'est envoyé à
CloudWare**. Il n'y a ni télémétrie, ni analytics distant, ni police externe, ni
cookie marketing.

- Les vues storefront, checkouts, commandes, licences et actions d'audit restent
  dans votre SQLite. Les adresses IP ne sont jamais stockées en clair : elles
  sont transformées en HMAC-SHA256 avec un secret dérivé de `CW_MASTER_KEY`.
  Les règles de blacklist IP sont également hachées à l'écriture.
- Rétention IP nulle possible : `CW_STORE_IP_HASHES=false` n'écrit aucune
  empreinte dans les audits, sessions, commandes, appareils ou sessions de
  licence. Au démarrage, les empreintes existantes et les règles IP de la
  blacklist sont purgées. Le rate limiting continue en mémoire.
- Les réponses API et MCP sont en `no-store`, et la déconnexion envoie
  `Clear-Site-Data: "cache"` pour purger les données sensibles du navigateur.
- Les IP brutes restent uniquement en mémoire pour le rate limiting et ne sont
  pas écrites dans les logs. Les spans HTTP ne contiennent pas les URLs, car
  celles-ci peuvent porter des tokens de commande ou de support.
- `Referrer-Policy: no-referrer` empêche un token présent dans une URL de fuiter
  vers un site externe. Les permissions intéress-cohort/browsing-topics sont
  désactivées.
- Le captcha ne reçoit **pas** l'IP du visiteur par défaut. Pour l'envoyer à
  Cloudflare/hCaptcha, activez explicitement `CW_CAPTCHA_SEND_IP=true`.
- Les prestataires que vous activez voient ce qui est strictement nécessaire :
  Stripe/PayPal/Mollie/Coinbase voient le navigateur au moment de la redirection
  de paiement, et votre SMTP voit les adresses e-mail des destinataires. Aucun
  pixel de suivi n'est ajouté aux e-mails.

### Masquer l'IP du serveur

Un domaine custom pointe vers votre origine : si le DNS est public et non
proxifié, n'importe qui peut lire l'IP du serveur. Trois protections :

1. Placez Cloudflare en mode proxy (orange cloud) ou un reverse proxy devant
   l'origine, avec pare-feu limité aux IP du proxy.
2. Configurez `CW_DOMAIN_CNAME_TARGET` vers un hostname de proxy public (par
   exemple `edge.example.com`) : c'est cette cible qui sera affichée dans la
   console, pas votre IP.
3. Ne mettez jamais une IP dans `CW_PUBLIC_URL`. Utilisez un hostname, et
   activez `CW_SECURE_COOKIES=true` derrière HTTPS.

`CW_TRUST_PROXY=true` ne doit être activé que si votre reverse proxy écrase
`X-Forwarded-For`. Sur une instance exposée directement, laissez-le à `false`,
sinon un client pourrait usurper son IP et fausser le rate limiting.

Pour une confidentialité maximale, chiffrez le disque, sauvegardez `data/` dans
un stockage chiffré et appliquez votre propre politique de rétention. Le détail
du modèle de menace et de la checklist est dans [`docs/SECURITY.md`](docs/SECURITY.md).

## Démarrage rapide

### Docker (recommandé)

```bash
git clone https://github.com/l1m00ns/CloudWare.git
cd CloudWare

# Facultatif mais recommandé : fournir la clé maîtresse
cp .env.example .env
openssl rand -base64 32   # coller dans CW_MASTER_KEY

docker compose up -d --build
```

Ouvrir <http://localhost:8080> et suivre l'assistant d'initialisation. Le premier
compte devient propriétaire de l'instance.

### Binaire autonome

Prérequis pour compiler : Rust 1.89+, Node.js 22+, une toolchain C (GCC ou MSVC).

```bash
# 1. Construire le frontend une fois : il sera embarqué dans le binaire.
cd web
npm ci
npm run build
cd ..

# 2. Compiler le serveur avec le bundle embarqué.
cp .env.example .env
cargo build --release -p cloudware-server
./target/release/cloudware
```

`web/dist` n'est **pas nécessaire à l'exécution** : `rust-embed` l'a compilé dans
le binaire. Vous pouvez copier uniquement `cloudware` sur le serveur. Sans build
frontend, un placeholder explicite est embarqué avec les liens API et santé.

### Développement

```bash
# Terminal 1 — API
cargo run -p cloudware-server

# Terminal 2 — Vite avec proxy /api, /mcp et /healthz
cd web
npm run dev
```

Windows sans SDK MSVC :

```bash
rustup toolchain install stable-x86_64-pc-windows-gnu --profile minimal
export PATH="/c/msys64/ucrt64/bin:$PATH"
export CC=gcc
cargo +stable-x86_64-pc-windows-gnu test --workspace
```

## Configuration

Toutes les variables sont documentées dans [`.env.example`](.env.example).

| Variable | Défaut | Rôle |
| --- | --- | --- |
| `CW_BIND` | `0.0.0.0:8080` | Adresse d'écoute. |
| `CW_PUBLIC_URL` | `http://localhost:8080` | URL publique, cookies et liens. **À définir en production.** |
| `CW_DATABASE_URL` | `sqlite://data/cloudware.db` | Base SQLite. |
| `CW_DATA_DIR` | `data` | Base, uploads et clé maîtresse générée. |
| `CW_MASTER_KEY` | auto-générée | Clé 32 octets base64. À sauvegarder. |
| `CW_SECURE_COOKIES` | selon HTTPS | Cookies `Secure`. |
| `CW_TRUST_PROXY` | `false` | Faire confiance à `X-Forwarded-For` (proxy de confiance uniquement). |
| `CW_CAPTCHA_SEND_IP` | `false` | Envoyer l'IP au fournisseur de captcha. |
| `CW_STORE_IP_HASHES` | `true` | Conserver les empreintes IP pseudonymisées. `false` = zéro rétention IP. |
| `CW_ALLOW_PRIVATE_WEBHOOKS` | `false` | Autoriser les webhooks vers le réseau local/privé. |
| `CW_DOMAIN_CNAME_TARGET` | vide | Cible CNAME affichée pour les domaines custom (proxy). |
| `CW_CORS_ORIGINS` | `http://localhost:5173` | Origines du front de dev. |
| `RUST_LOG` | `info` | Niveau de logs. |

> **Sauvegardez `data/master.key` avec la base.** Sans cette clé, les secrets
> chiffrés (Stripe, licences, webhooks, variables sensibles) sont irrécupérables.

## Premier parcours

1. **Setup** : créez le propriétaire et la boutique.
2. **Produit** : ajoutez un fichier ou une licence, définissez le prix.
3. **Paiement** : configurez Stripe dans *Configuration*, puis PayPal, Mollie,
   Coinbase et les alertes dans *Paiements*.
4. **E-mail & domaine** : connectez votre SMTP dans *E-mail* et votre domaine
   custom dans *Domaine*.
5. **Test** : ouvrez `/s/votre-slug`, achetez, vérifiez la page de commande.
6. **Support** : activez le widget et répondez aux tickets depuis *Support*.
7. **Licence** : créez une application dans *Licences*, générez une clé, testez
   l'activation avec le SDK.
8. **Automatisation** : créez une clé API dans *Développeurs* et connectez le MCP.

## Architecture

```text
cloudware/
├── crates/
│   ├── cloudware-core/     certificats et signatures Ed25519
│   ├── cloudware-server/   Axum, SQLite, services, API, MCP, SPA embarquée
│   └── cloudware-sdk/      client Rust d'activation/heartbeat
├── web/                    React 19 + Vite 7 + Tailwind 4
├── Contexte/               vision, décisions, specs, instructions agents
├── docs/                   architecture, API, sécurité, déploiement
├── crates/cloudware-server/migrations/   schéma SQLite
├── openapi.yaml            contrat HTTP
├── Dockerfile
└── docker-compose.yml
```

Détails : [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md).

## Tests

```bash
# Backend (Linux/macOS, ou toolchain GNU sous Windows)
cargo test --workspace

# Frontend (typecheck + build)
cd web && npm run build
```

Les tests d'intégration couvrent le setup/CSRF, l'achat complet avec licence,
l'idempotence et le stock, la limite HWID, les scopes API et MCP, les sessions et
le changement de mot de passe, les tickets support, la vérification de domaine,
les garde-fous des passerelles de paiement, le healthcheck SQLite et le mode zéro
rétention IP.

## Documentation

- [Contexte produit](Contexte/CONTEXTE.md)
- [Décisions d'architecture](Contexte/DESICION.md)
- [Spécification fonctionnelle](Contexte/SPECS.md)
- [Instructions agents](Contexte/CLAUDE.md)
- [Architecture technique](docs/ARCHITECTURE.md)
- [API REST & MCP](docs/API.md)
- [Sécurité](docs/SECURITY.md)
- [Déploiement & sauvegarde](docs/DEPLOY.md)
- [OpenAPI](openapi.yaml)

## Limites v0.1

- Un seul propriétaire, pas de rôles ni d'équipes.
- Passerelles natives : Stripe, PayPal, Mollie, Coinbase Commerce et manuel.
  Les autres prestataires peuvent être traités via le paiement manuel.
- Le remboursement CloudWare est logique : l'opération auprès de la passerelle
  reste manuelle.
- Le support est poussé par polling court, pas par WebSocket.
- SQLite mono-nœud, pas de haute disponibilité.
- SDK officiel Rust ; l'API REST est utilisable depuis tout langage.
- Pas de 2FA.

Ces limites sont des choix, pas des oublis : voir
[`Contexte/DESICION.md`](Contexte/DESICION.md).

## Contribuer

Lire [`Contexte/CLAUDE.md`](Contexte/CLAUDE.md) (valable pour humains et agents).
Les contributions doivent inclure tests, documentation et respecter les
invariants de sécurité. Pas de dépendance lourde sans justification.

## Licence

[AGPL-3.0-only](LICENSE). Vous pouvez héberger, modifier et vendre l'usage de
CloudWare. Si vous exposez une version modifiée comme service, vous devez rendre
le code source correspondant disponible.

---

Fait pour être hébergé chez vous. Aucun tracker. Aucune commission.
