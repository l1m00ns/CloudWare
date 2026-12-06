# Architecture technique

## 1. Vue d'ensemble

CloudWare est un **monolithe modulaire** : un unique processus Rust sert l'API, le
storefront, la console compilée et le serveur MCP. Les données vivent dans SQLite
et dans le système de fichiers local. Ce choix élimine les services externes
obligatoires et rend la sauvegarde triviale.

```text
                        Internet / reverse proxy TLS
                                    │
                                    ▼
┌─────────────────────────────── axum::Router ───────────────────────────────┐
│  middlewares : CORS, compression, limites de corps, en-têtes, traces        │
│                                                                             │
│  /api/v1       console + licensing vendeur + client SDK                     │
│  /api/public   storefront, checkout, webhook Stripe, commandes, downloads   │
│  /mcp          JSON-RPC 2.0 (outils scopés)                                 │
│  /healthz      liveness                                                     │
│  /*            SPA embarquée (rust-embed) + fallback client                 │
│                                                                             │
│  routes → services → SQLx / coffre / signer / webhooks                      │
└──────────────┬───────────────────────────────┬──────────────────────────────┘
               │                               │
        SQLite WAL (data/)              fichiers (data/uploads/)
               │
       workers : webhooks (retries), maintenance (expiration)
```

### Crates

| Crate | Rôle | Dépendances clés |
| --- | --- | --- |
| `cloudware-core` | Types publics, certificat, signature/vérification Ed25519. | ed25519-dalek, serde, chrono |
| `cloudware-server` | HTTP, DB, auth, services, MCP, SPA. | axum, sqlx, tokio, aes-gcm |
| `cloudware-sdk` | Client d'activation/heartbeat et vérification hors ligne. | reqwest, cloudware-core |

`cloudware-core` n'a aucune I/O et ne connaît aucun secret. Le SDK ne dépend ni
d'Axum ni de SQLite, ce qui permet de l'embarquer dans un logiciel client.

## 2. Modules serveur

```text
crates/cloudware-server/src/
├── main.rs            bootstrap, workers, graceful shutdown
├── lib.rs             Router, CORS, CSP, SPA, health
├── config.rs          env, clé maîtresse, chemins
├── state.rs           AppState : DB, coffre, signer, rate limiter, config
├── crypto.rs          Vault AES-GCM, LicenseSigner Ed25519, tokens, HMAC
├── auth.rs            sessions, CSRF, Auth extractor, authorize_store
├── db.rs              helpers temps, audit, utilisateurs
├── error.rs           AppError → enveloppe JSON
├── models.rs          structs SQLx
├── util.rs            validation, slugs, e-mails, HWID
├── routes/            auth, stores, products, orders, licensing, developers,
│                      analytics, public, mcp
└── services/          fulfillment, licensing, webhooks, maintenance, analytics
```

Règle : un handler ne contient pas de logique de livraison ou de licence
complexe. Il valide, autorise, appelle un service, sérialise.

## 3. Authentification et autorisation

### Console

1. `POST /api/v1/auth/login` vérifie Argon2id.
2. Création d'une session en base, cookie `cw_session` HttpOnly.
3. `/auth/me` renvoie le CSRF de session.
4. L'extracteur `Auth` résout l'acteur : cookie ou Bearer.
5. Une mutation par cookie compare `X-CSRF-Token` à la session.
6. `authorize_store` vérifie l'appartenance de la boutique et le scope.

### API

Une clé `cw_<prefix>_<secret>` est identifiée par son préfixe, son secret est
hashé SHA-256 et comparé à temps constant. L'acteur porte une boutique unique et
une liste de scopes. Aucune clé API ne peut gérer les utilisateurs ou les clés API
elles-mêmes.

### Licensing client

`X-App-Secret` authentifie l'application. L'activation vérifie la clé de licence,
le HWID, la limite de devices, l'expiration et le statut. Une session opaque
(`Bearer`) est émise ; son hash est stocké. Le heartbeat la prolonge de 24 h et
revalide la licence à chaque appel.

## 4. Modèle de données

| Table | Contenu |
| --- | --- |
| `users` | Propriétaire, hash Argon2id. |
| `sessions` | Sessions console, hash du token, CSRF, expiration. |
| `stores` | Boutiques, devise, marque, statut, Stripe chiffré, instructions. |
| `products` / `product_variants` | Catalogue et modes de livraison. |
| `product_files` | Métadonnées et chemin des fichiers. |
| `inventory_items` | Clés chiffrées, hash, statut, commande liée. |
| `coupons` | Remises, limites, compteur d'usage. |
| `orders` / `order_items` | Commande, montants en cents, token capability. |
| `deliveries` | Contenu chiffré, fichier, token de téléchargement, quota. |
| `applications` | App, secret hashé, règles HWID, essai, OTA. |
| `app_licenses` | Clé chiffrée + hash, statut, plan, expiration, commande. |
| `app_devices` | HWID masqué/hashé, première et dernière vue. |
| `app_sessions` | Token hashé, device, version, expiration, révocation. |
| `app_trials` | Unicité application + hash HWID. |
| `app_versions` / `app_variables` | OTA et configuration distante. |
| `app_hwid_resets` | Historique des resets. |
| `api_keys` | Préfixe, hash, scopes, expiration, révocation. |
| `webhook_endpoints` / `webhook_deliveries` | Secrets chiffrés, événements, retries. |
| `blacklist_entries` | E-mail, domaine, IP, pays. |
| `audit_logs` | Acteur, action, cible, métadonnées, IP hashée. |
| `storefront_events` | Vues et débuts de checkout agrégés. |

Tous les montants sont des entiers en cents. Toutes les dates sont RFC3339 UTC.
Les IDs sont des UUID v4 texte.

## 5. Flux checkout

```text
POST /api/public/stores/{slug}/checkout
  │
  ├─ rate limit, boutique active, e-mail, jetable, blacklist
  ├─ chargement variantes + stock/pool + coupon
  ├─ calcul serveur : sous-total, remise, total
  ├─ BEGIN IMMEDIATE
  │    ├─ réservation stock (UPDATE conditionnel)
  │    ├─ réservation clés (SELECT … available → reserved)
  │    ├─ INSERT orders + order_items
  │    └─ incrément coupon
  ├─ COMMIT
  ├─ total = 0 ? fulfillment immédiat
  ├─ stripe ? création session Checkout + URL
  └─ réponse : commande + access_token capability
```

Points critiques :

- le prix et la remise ne viennent jamais du client ;
- la réservation est conditionnelle (`WHERE stock >= ?` ou équivalent) ;
- l'idempotence empêche un second débit de stock ;
- l'`access_token` n'est jamais stocké en clair : hash + version chiffrée ;
- aucun appel réseau (Stripe, webhook dynamique) n'a lieu dans la transaction.

## 6. Flux fulfillment

```text
webhook Stripe / mark-paid
  │
  ├─ UPDATE orders SET status='fulfilling' (claim atomique)
  ├─ chargement des lignes et configurations de variantes
  ├─ appels dynamiques éventuels (hors transaction)
  ├─ BEGIN
  │    ├─ pour chaque ligne :
  │    │    ├─ clé réservée → delivered
  │    │    ├─ licence générée → insert_license_tx
  │    │    ├─ fichier → delivery + token signé
  │    │    └─ static → contenu chiffré
  │    ├─ INSERT deliveries
  │    └─ UPDATE orders status='fulfilled'
  ├─ COMMIT
  └─ webhooks order.paid / order.fulfilled
```

L'insertion de licence **doit** utiliser `insert_license_tx` avec la transaction
courante. Un insert via le pool pendant la transaction provoque `database is
locked` (un seul écrivain SQLite) et a déjà causé un bug corrigé.

## 7. Flux licensing

### Activation

```text
SDK → POST /client/apps/{app}/activate  (X-App-Secret)
      ├─ normalisation de la clé, lookup hash
      ├─ statut, expiration, application active
      ├─ vérification/création device (HWID hashé + poivre)
      ├─ limite max_devices
      ├─ création session opaque (hash en base)
      ├─ construction certificat
      └─ signature Ed25519 (kid + clé privée serveur)
```

### Heartbeat

```text
SDK → POST /heartbeat (Bearer session)
      ├─ hash token, session non révoquée et non expirée
      ├─ revalidation licence (statut, expiration)
      ├─ extension de 24 h
      └─ nouveau certificat signé
```

Un heartbeat refusé doit être traité par le logiciel comme une perte d'accès. Le
kill-switch est donc effectif au plus tard au prochain heartbeat.

### Certificat

Le certificat est signé sur une représentation canonique (champs ordonnés) avec
la clé Ed25519. La vérification côté client contrôle la signature, le `kid`
attendu, l'expiration et la cohérence application. La clé publique est exposée
sur `/api/public/signing-keys`.

## 8. Cryptographie

| Usage | Primitive | Détail |
| --- | --- | --- |
| Mots de passe | Argon2id | Sel aléatoire, hash PHC. |
| Secrets replayables | AES-256-GCM | Clé dérivée HKDF-SHA256, nonce aléatoire par valeur. |
| Clés de licence / API / tokens | SHA-256 | Jetons à haute entropie, comparaison constante. |
| HWID | SHA-256 + poivre serveur | Le HWID brut n'est pas stocké. |
| Certificats | Ed25519 | Clé privée serveur, clé publique publiée. |
| Webhooks | HMAC-SHA256 | `timestamp.body`, anti-replay. |
| Comparaisons sensibles | constant-time | `subtle` / helper dédié. |

La clé maîtresse est lue depuis `CW_MASTER_KEY` ou `data/master.key`. Elle ne doit
jamais être commitée. Les clés Stripe, secrets d'application, secrets webhook,
clés de licence, clés d'inventaire et contenus statiques sont chiffrés.

## 9. Workers

### Webhooks

Boucle périodique : sélectionne les livraisons à échéance, signe, envoie, met à
jour le statut, planifie un retry exponentiel. Les erreurs réseau ne bloquent pas
les autres endpoints. Le payload est stocké pour le journal.

### Maintenance

Toutes les 60 secondes :

- annule les commandes Stripe `pending` de plus de 2 h ;
- annule les commandes manuelles `pending` de plus de 7 jours ;
- passe les licences actives expirées à `expired` ;
- supprime les sessions console expirées ;
- révoque les sessions de licence expirées.

Les réservations sont libérées par l'annulation, jamais par un DELETE brut.

## 10. Frontend

```text
web/src/
├── main.tsx          QueryClient, Router, Auth, Toast
├── App.tsx           routes publiques et protégées
├── lib/              api, auth, types, format, toast, workspace, utils
├── components/       UI kit, Layout, charts, Logo, AuthShell
└── pages/            Landing, auth, dashboard, storefront, commande
```

- TanStack Query gère l'état serveur ; Zustand ne porte que l'état UI global (palette ⌘K).
- `api()` injecte `/api`, le cookie et le CSRF.
- Le storefront et la page de commande sont publics et n'utilisent pas le layout
  de console.
- La console est protégée par `RequireAuth`.
- Le build Vite produit `web/dist`, compilé dans le binaire par `rust-embed` ; Axum sert la SPA et son fallback client sans dossier externe.
- La CSP interdit les scripts inline et les CDN. Les couleurs dynamiques passent
  par `style` (autorisé pour les styles inline).

## 11. Déploiement et montée en charge

- Un conteneur, un volume `data/`, un reverse proxy TLS.
- SQLite WAL supporte un écrivain et plusieurs lecteurs.
- Les workers tournent dans le même processus ; ne pas lancer deux instances sur
  le même fichier de base.
- Pour un trafic important : augmenter les ressources, ajouter un cache HTTP pour
  les assets, surveiller la taille de la base et des uploads.
- Une évolution multi-nœuds nécessiterait PostgreSQL, un stockage objet et une
  queue distribuée. Ce n'est pas un objectif v0.1 et ne doit pas être simulé.

## 12. Décisions liées

Voir [`../Contexte/DESICION.md`](../Contexte/DESICION.md), en particulier D-003
(SQLite), D-008 (Ed25519), D-009 (checkout transactionnel) et D-011 (scopes/MCP).
