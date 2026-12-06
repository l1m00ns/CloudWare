# CloudWare — spécification fonctionnelle

> Version de référence : 0.1.0. Ce document décrit le comportement attendu du
> système, pas seulement son implémentation actuelle. Toute divergence entre le
> code et cette spécification est un bug, sauf mention « roadmap ».

## 1. Portée

CloudWare est une instance unique, auto-hébergée, avec :

- un compte propriétaire ;
- jusqu'à 10 boutiques ;
- un catalogue numérique par boutique ;
- un checkout public et une page de commande privée ;
- un système de licences pour logiciels ;
- une API REST, un SDK Rust et un serveur MCP ;
- une console d'administration et un storefront public.

Hors portée v0.1 : équipes, abonnements récurrents, TVA, e-mails natifs, autres
PSP que Stripe, haute disponibilité multi-nœuds.

## 2. Rôles et isolation

| Acteur | Authentification | Portée |
| --- | --- | --- |
| Propriétaire | Cookie de session + CSRF | Toutes ses boutiques. |
| Clé API | `Authorization: Bearer cw_...` | Une boutique, limitée aux scopes. |
| Client SDK | `X-App-Secret` + Bearer de session licence | Une application, une licence. |
| Acheteur | Token de commande capability | Une seule commande. |
| Visiteur | Aucune | Storefront public, checkout, événements. |

Règles d'isolation :

- toute route `/stores/{store_id}/...` vérifie que l'acteur possède la boutique ou
  que la clé API est rattachée à cette boutique ;
- une clé API d'une boutique ne peut jamais lire une autre boutique ;
- un token de commande ne donne accès qu'à cette commande et à ses livraisons ;
- un secret d'application n'autorise que les routes `/client/apps/{app_id}/...`
  de cette application.

## 3. Initialisation

### 3.1 Statut

`GET /api/v1/setup/status` renvoie :

```json
{ "needs_setup": true, "version": "0.1.0", "signing_key_id": "cw_..." }
```

### 3.2 Création du propriétaire

`POST /api/v1/setup` accepte `name`, `email`, `password`, `store_name` optionnel.

- Refusé si un utilisateur existe déjà (`409`).
- Rate limit : 5 tentatives / 5 minutes / IP.
- Mot de passe : 10 caractères minimum et au moins deux familles parmi
  minuscules, majuscules, chiffres.
- Crée le propriétaire, une boutique par défaut, la session et le cookie.
- Écrit un événement d'audit.

## 4. Authentification

| Route | Méthode | Comportement |
| --- | --- | --- |
| `/api/v1/auth/login` | POST | Vérifie Argon2id, crée une session, renvoie user, CSRF et boutiques. Rate limit 10/min/IP. |
| `/api/v1/auth/logout` | POST | Révoque la session, efface le cookie. |
| `/api/v1/auth/me` | GET | Renvoie l'utilisateur, le jeton CSRF et ses boutiques. |

Cookie `cw_session` : HttpOnly, SameSite=Lax, `Secure` si `CW_SECURE_COOKIES` ou
URL HTTPS. Toute mutation par cookie exige `X-CSRF-Token`; une requête Bearer en
est dispensée.

## 5. Boutiques

- `GET /api/v1/stores` : boutiques accessibles à l'acteur.
- `POST /api/v1/stores` : nom 2–80 caractères, devise supportée, slug unique.
- `GET /api/v1/stores/{id}` : détail.
- `PATCH /api/v1/stores/{id}` : nom, description (≤ 2000), devise, e-mail support,
  logo HTTP(S), couleur `#RRGGBB`, statut `active|paused`, instructions manuelles,
  clés Stripe.
- Création limitée à 10 boutiques par propriétaire.
- Passage en `paused` : storefront visible, checkout refusé.

Les clés Stripe sont écrites une fois, chiffrées, jamais renvoyées. La réponse
expose seulement `stripe_publishable_key` et `stripe_configured`.

## 6. Produits et variantes

### 6.1 Produit

Champs : `name` (2–120), `description` (≤ 20 000), `status`
(`active|draft|archived`), `variants` (1–20 à la création), `sales`.

- Un produit `active` apparaît sur le storefront s'il possède au moins une
  variante active avec du stock ou un stock illimité.
- Archiver retire du storefront ; les commandes et licences existantes restent.
- Le slug produit est unique par boutique.
- Routes : `GET/POST /stores/{id}/products`,
  `GET/PATCH/DELETE /stores/{id}/products/{product_id}`,
  `POST /stores/{id}/products/{product_id}/variants`,
  `PATCH/DELETE /stores/{id}/products/{product_id}/variants/{variant_id}`.

### 6.2 Variante

| Champ | Règle |
| --- | --- |
| `name` | 1–120 caractères. |
| `price_cents` | Entier ≥ 0, dans la devise de la boutique. |
| `stock` | `null` = illimité, sinon ≥ 0. |
| `delivery_type` | Voir ci-dessous. |
| `max_downloads` | ≥ 1, défaut 5. |
| `download_expiry_hours` | ≥ 1, défaut 72. |
| `active` | Une variante inactive n'est pas vendable. |

### 6.3 Modes de livraison

1. **`static`** — contenu texte obligatoire (≤ 20 000 caractères), stocké chiffré.
2. **`file`** — fichier de la boutique obligatoire, lien signé, quota et expiration.
3. **`license_keys`** — pool de clés uniques importées, livrées une par une.
4. **`generated_license`** — application de licensing obligatoire ; une licence est
   générée par unité achetée avec durée, devices et features configurés.
5. **`dynamic`** — URL HTTP(S) appelée au fulfillment avec les détails de la
   commande ; réponse utilisée comme livraison. Timeout et erreurs tracés.

Une livraison ne doit jamais exposer une clé déjà livrée. Une clé réservée mais
non payée retourne au pool après annulation/expiration.

## 7. Fichiers

- Upload multipart `file`, 50 Mo max.
- Nom assaini, SHA-256 calculé, stockage dans `data/uploads/{store_id}/`.
- Métadonnées : nom, type, taille, hash, date.
- Téléchargement public uniquement via un token de livraison signé, avec compteur
  et expiration.
- Suppression métadonnées ; ne casse pas les livraisons existantes (fichier
  référencé, politique à préciser en cas de suppression physique).

Routes : `GET/POST /stores/{id}/files`, `DELETE /stores/{id}/files/{file_id}`.

## 8. Inventaire de clés

- Import de 1 à 5 000 clés par appel, une par ligne (`keys_text`) ou tableau
  `keys`.
- Trim, refus des clés vides, longueur 3–500, déduplication SHA-256.
- Les clés sont chiffrées AES-256-GCM ; la liste n'expose qu'un masque.
- Statuts : `available`, `reserved`, `delivered`.
- Une clé livrée ne peut plus être supprimée ; une clé disponible peut l'être.

Routes : `GET/POST /stores/{id}/variants/{variant_id}/inventory`,
`DELETE /stores/{id}/variants/{variant_id}/inventory/{item_id}`.

## 9. Coupons

- Code 3–32 caractères alphanumériques, `-` ou `_`, normalisé en majuscules.
- Type `percent` (1–100) ou `fixed` (> 0, en cents).
- `min_order_cents`, `max_uses` optionnel, `expires_at` RFC3339 optionnel.
- Un coupon inactif, expiré ou épuisé est refusé au checkout.
- L'usage est incrémenté atomiquement lors de la création de commande.
- Routes : `GET/POST /stores/{id}/coupons`, `PATCH/DELETE /stores/{id}/coupons/{id}`.

## 10. Checkout public

### 10.1 Storefront

`GET /api/public/stores/{slug}` renvoie la boutique publique et les produits
actifs avec variantes actives et disponibles. Ne renvoie jamais : coûts, stock
interne détaillé, IDs de fichiers, secrets, licences.

`POST /api/public/stores/{slug}/events` accepte `kind: view|checkout_start` et un
`product_id` optionnel. Rate limit 120/min/IP. Aucun cookie de suivi.

### 10.2 Création de commande

`POST /api/public/stores/{slug}/checkout` :

```json
{
  "email": "buyer@example.com",
  "name": "Alex",
  "items": [{ "variant_id": "uuid", "quantity": 1 }],
  "coupon_code": "LAUNCH20",
  "payment_method": "stripe",
  "notes": "…"
}
```

Contrôles obligatoires :

1. Boutique `active`.
2. E-mail valide et non jetable.
3. Blacklist e-mail, domaine, IP, pays.
4. Rate limit 20/min/IP.
5. Variantes actives, produits actifs, quantités 1–10.
6. Stock ou pool suffisant ; réservation atomique.
7. Coupon valide ; remise calculée côté serveur, jamais fournie par le client.
8. Mode de paiement autorisé par la boutique.
9. Idempotence : un même panier/clé ne crée pas deux commandes.
10. Numéro `CW-YYMMDD-XXXXXX` et token d'accès `cwo_...` aléatoire.

Réponse : commande, articles, livraisons éventuelles, mode de paiement,
`checkout_url` pour Stripe, instructions manuelles, `access_token` et `order_url`.

Si le total est zéro : livraison immédiate et réponse `fulfilled`.

### 10.3 Stripe

- Crée une session Checkout avec la clé secrète chiffrée.
- URLs de succès et d'annulation basées sur `CW_PUBLIC_URL`.
- Webhook `POST /api/public/payments/stripe/{store_id}` :
  vérifie la signature `Stripe-Signature`, traite
  `checkout.session.completed`, marque la commande payée et livre.
- Un webhook rejoué ne doit jamais livrer deux fois.

### 10.4 Commande publique

`GET /api/public/orders/{token}` : accessible uniquement avec le token capability.
Ne renvoie que la commande, ses articles, ses livraisons, le support et les
instructions. En-tête `Cache-Control: no-store, private`.

`GET /api/public/downloads/{token}` : vérifie signature, expiration, quota,
incrémente le compteur et sert le fichier. Un token expiré ou épuisé renvoie une
erreur explicite.

## 11. Commandes et fulfillment

### 11.1 États

```text
pending ──paiement──▶ fulfilling ──livraison──▶ fulfilled
   │                      │
   ├──annulation──▶ cancelled
   └──échec───────▶ failed
fulfilled ──remboursement──▶ refunded
```

- `pending` : réservation active. Stripe expire après 2 h, manuel après 7 jours,
  via le worker de maintenance.
- `fulfilling` : la commande est réclamée par un seul worker ; les appels
  concurrents ne dupliquent pas la livraison.
- `fulfilled` : livraisons créées, stock consommé, licence liée.
- `refunded` : livraisons révoquées, licences révoquées, stock non remis.
- `cancelled` : stock et clés réservés libérés, coupon rendu si possible.

### 11.2 Actions vendeur

| Route | Effet |
| --- | --- |
| `GET /stores/{id}/orders` | Liste filtrable statut/recherche, limite 200. |
| `GET /stores/{id}/orders/{order_id}` | Détail + articles + livraisons. |
| `POST .../mark-paid` | Paiement manuel confirmé, fulfillment. |
| `POST .../refund` | Remboursement logique, révocation. Ne rembourse pas Stripe. |
| `POST .../cancel` | Annulation, libération des réservations. |

Toute action est idempotente et auditée.

## 12. Licensing vendeur

### 12.1 Applications

- Nom 2–100, slug unique, version, statut `active|paused`.
- `hwid_lock`, `force_hwid`, `min_hwid_len` (1–128).
- Essai : `trial_enabled`, `trial_days` (1–90).
- `update_url` HTTP(S) optionnelle.
- Secret `cwa_...` : affiché uniquement à la création ou à la rotation.
- Maximum 50 applications par boutique.

Routes : `GET/POST /stores/{id}/applications`,
`GET/PATCH /stores/{id}/applications/{app_id}`,
`POST .../rotate-secret`.

### 12.2 Licences

- Génération 1–100 clés par lot.
- Types : `hours`, `days`, `weeks`, `months`, `lifetime` (durée requise sauf
  lifetime, max 50 ans).
- `max_devices` 1–100, plan, features, note, e-mail client optionnel.
- Clé au format lisible avec tirets, hashée et chiffrée.
- Statuts : `inactive`, `active`, `paused`, `banned`, `expired`, `revoked`.
- Une licence bannie/remboursée révoque ses sessions immédiatement.
- Une licence expirée ne peut être réactivée sans extension.
- Routes : `GET /stores/{id}/licenses`, `POST .../generate`,
  `GET .../{license_id}`, `POST .../{license_id}/status|extend|reset-hwid`.

### 12.3 Devices, sessions, essais

- Le HWID est normalisé puis hashé avec un poivre serveur. Seul le masque est
  affiché.
- Un même HWID ne peut pas dépasser la limite de devices de la licence.
- Reset HWID : supprime les devices et révoque les sessions ; l'appareil suivant
  s'enregistre à l'activation.
- Essai : un seul par application + HWID. Crée une licence `trial` de
  `trial_days`.
- Sessions : token opaque, hash en base, expiration glissante 24 h, révocation.

### 12.4 OTA et variables

- Version : version, canal (`stable` par défaut), URL HTTP(S), notes, mandatory.
- Routes `GET/POST /stores/{id}/applications/{app_id}/versions`,
  `DELETE .../versions/{version_id}`.
- Variables : clé 1–100 (`A-Za-z0-9_.-`), valeur ≤ 20 000, `sensitive` chiffrée.
- Routes `GET/POST .../variables`, `DELETE .../variables/{key}`.

## 13. API client (SDK)

Toutes les routes exigent `X-App-Secret`. Rate limit 240/min/IP/application.

| Route | Corps | Résultat |
| --- | --- | --- |
| `POST /api/v1/client/apps/{app_id}/activate` | `license_key`, `hwid`, `app_version?` | Licence, session, certificat signé, clé publique. |
| `POST .../heartbeat` | `Authorization: Bearer <session>` | Nouveau certificat, expiration, statut. |
| `POST .../deactivate` | Bearer session | Révoque la session. |
| `POST .../trial` | `hwid`, `app_version?` | Activation d'essai. |
| `POST .../hwid-reset` | Bearer session + `new_hwid` | Déplace la licence vers un nouvel appareil (selon politique). |
| `GET .../variables` | Bearer session | Variables d'application. |
| `GET .../updates?channel=stable` | Bearer session | Dernière version OTA. |

### 13.1 Certificat

```json
{
  "v": 1,
  "kid": "cw_...",
  "licence_id": "...",
  "app_id": "...",
  "hwid": "sha256...",
  "plan": "pro",
  "features": ["export"],
  "issued_at": "2026-01-01T00:00:00Z",
  "expires_at": "2027-01-01T00:00:00Z",
  "session_id": "...",
  "signature": "base64url..."
}
```

Le SDK vérifie : algorithme Ed25519, `kid`, signature, expiration, cohérence de
l'application. Une signature invalide doit faire quitter le logiciel.

## 14. Clés API

- Format `cw_<prefix>_<secret>`, token affiché une seule fois.
- Nom 1–80, 1 à 10 scopes, expiration optionnelle en jours.
- 25 clés actives maximum par boutique.
- Hash SHA-256 stocké ; préfixe visible pour l'identification.
- Révocation immédiate et auditée.
- Routes : `GET/POST /stores/{id}/api-keys`, `DELETE .../{key_id}`.

### Scopes

`store:read`, `store:write`, `products:read`, `products:write`, `orders:read`,
`orders:write`, `licenses:read`, `licenses:write`, `analytics:read`,
`webhooks:write`.

Un scope `write` implique les lectures correspondantes selon les handlers ; ne
jamais élargir silencieusement.

## 15. Webhooks

- Endpoint URL HTTP(S), description, événements, actif.
- Secret `whsec_...` affiché une fois, chiffré en base.
- Événements : `order.created`, `order.paid`, `order.fulfilled`,
  `order.cancelled`, `order.refunded`, `license.created`, `license.activated`,
  `license.revoked`, `license.hwid_reset`, `product.created`, `coupon.created`,
  `webhook.test`.
- En-tête `X-CloudWare-Signature: t=<unix>,v1=<hex>` sur `<t>.<corps brut>`.
- Anti-replay : refuser un timestamp trop ancien (5 minutes recommandées).
- Retries exponentiels, statut HTTP enregistré, 200–299 = succès.
- Journal des livraisons consultable ; test manuel disponible.
- Routes : `GET/POST /stores/{id}/webhooks`, `PATCH/DELETE .../{id}`,
  `POST .../{id}/test`, `POST .../rotate-secret`, `GET .../{id}/deliveries`.

## 16. Analytics

`GET /stores/{id}/analytics?days=30` (1–365) renvoie :

- revenus, commandes, clients, panier moyen, remboursements ;
- vues storefront, taux de conversion, licences actives, activations ;
- série journalière `{date, revenue_cents, orders}` ;
- top produits `{product_id, name, units, revenue_cents}`.

Les vues sont agrégées sans cookie ni fingerprint. Les commandes annulées ne
comptent pas dans le revenu ; les remboursées sont suivies séparément.

## 17. MCP

- Endpoint `GET/POST /mcp`, JSON-RPC 2.0, transport HTTP.
- Authentification `Authorization: Bearer cw_...` obligatoire.
- Méthodes : `initialize`, `notifications/initialized`, `ping`, `tools/list`,
  `tools/call`, `resources/list`, `resources/read`.
- 17 outils `cloudware_*` documentés dans `docs/API.md`.
- Chaque outil vérifie le scope de la clé ; une erreur de scope ne divulgue pas
  de données.
- Les tools destructifs (`refund_order`, `set_license_status`, `reset_hwid`) sont
  immédiats et audités.

## 18. Interface

### Console

| Route | Contenu |
| --- | --- |
| `/` | Landing marketing, comparatif, architecture, sécurité. |
| `/login`, `/setup` | Authentification et initialisation. |
| `/app` | Métriques, revenus, top produits, dernières commandes. |
| `/app/orders` | Filtres, recherche, détail, mark-paid, remboursement, annulation. |
| `/app/products` | Catalogue, création multi-mode, stock de clés, édition de variante. |
| `/app/licensing` | Licences, applications, OTA, variables, sessions. |
| `/app/customers` | Clients agrégés, blacklist. |
| `/app/growth` | Analytics, tunnel, coupons. |
| `/app/developers` | Clés API, webhooks, MCP, SDK, clé publique. |
| `/app/settings` | Identité, Stripe, paiement manuel, pause. |

### Public

| Route | Contenu |
| --- | --- |
| `/s/{slug}` | Storefront, produits, achat, checkout. |
| `/s/{slug}/order/{token}` | Suivi privé, instructions, livraisons, téléchargements. |

Contraintes UI :

- thème sombre par défaut, couleur de marque du storefront respectée ;
- responsive 320 px → desktop ;
- états loading, vide, erreur et succès explicites ;
- confirmation avant action destructive ;
- jamais afficher un secret complet après sa création ;
- les liens de téléchargement utilisent le token fourni, jamais un chemin direct.

## 19. Sécurité et audit

- En-têtes : `X-Content-Type-Options`, `Referrer-Policy`, `X-Frame-Options`,
  `Permissions-Policy`, CSP.
- CORS limité aux origines configurées.
- Limite de corps HTTP 64 Mo (upload fichier 50 Mo).
- Journal d'audit : acteur, action, cible, métadonnées, IP hashée, date.
- Actions auditées au minimum : setup, login réussi/échoué, création boutique,
  produit, coupon, import de stock, commande, remboursement, clé API, webhook,
  rotation de secret, licence, reset HWID.
- Aucun secret dans les logs ; les erreurs internes ne fuient pas de détails SQL.

## 20. Limites et performances

- Une instance = un processus écrivain SQLite.
- Requêtes API courantes : < 100 ms sur un VPS 1 vCPU pour un catalogue moyen.
- Checkout : transaction courte, pas d'appel réseau pendant la transaction.
- Fichiers : 50 Mo max, stockage local.
- Rate limits par IP en mémoire : perdus au redémarrage ; suffisants pour une
  instance unique.
- Sauvegarde à chaud via `sqlite3 .backup` ou arrêt du service + copie de `data/`.
- Aucune garantie de haute disponibilité en v0.1.

## 21. Critères d'acceptation

1. Après `/setup`, la session est créée, le cookie est HttpOnly et `/auth/me`
   renvoie le CSRF.
2. Une mutation sans CSRF est refusée ; avec CSRF elle réussit.
3. Un produit `static` publié est visible sur son storefront et achetable.
4. Un achat avec stock limité réserve une unité ; deux checkouts simultanés ne
   peuvent pas vendre la même dernière unité.
5. Un double checkout avec la même clé d'idempotence renvoie la même commande et
   le même token.
6. `mark-paid` génère la livraison une seule fois, même appelé deux fois.
7. Un remboursement révoque les licences liées et les sessions.
8. Une clé de licence fonctionne sur un HWID, échoue au-delà du nombre de devices.
9. Un heartbeat après bannissement renvoie une erreur et la session est révoquée.
10. Un certificat modifié est rejeté par la vérification Ed25519.
11. Une clé API avec `products:read` ne peut pas créer de produit ni lire les
    commandes.
12. Le MCP refuse une clé invalide et applique le scope de l'outil.
13. Une signature webhook incorrecte est refusée ; la bonne signature est
    acceptée.
14. Le storefront ne divulgue aucun fichier, coût ou secret.
15. La console build sans erreur TypeScript et le serveur passe les tests
    d'intégration.

## 22. Roadmap explicite

- Providers de paiement additionnels (abstraction + webhooks idempotents).
- E-mails transactionnels (SMTP ou fournisseur) et relances de panier.
- 2FA, plusieurs rôles, invitations d'équipe.
- Abonnements et factures.
- Multi-clés de signature avec rotation.
- Chiffrement de la base ou KMS optionnel.
- Export comptable, TVA, remboursements PSP automatisés.
- Adaptateurs d'import KeyAuth/PWFAuth et SDK JS/Python.
- Observabilité Prometheus et traces OpenTelemetry.
