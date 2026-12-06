# API CloudWare

Base URL : `https://votre-instance.example.com`
Préfixes : `/api/v1` (console/vendeur/client), `/api/public` (public), `/mcp`.

Le contrat machine est dans [`openapi.yaml`](../openapi.yaml). Ce document donne
les conventions et des exemples complets.

## 1. Authentification

### Cookie de session (console)

1. `POST /api/v1/auth/login` avec `{ "email", "password" }` renvoie un cookie
   `cw_session` HttpOnly et un `csrf_token`.
2. Envoyer `X-CSRF-Token: <csrf_token>` sur toute mutation.
3. `GET /api/v1/auth/me` renvoie l'utilisateur et les boutiques.

```bash
curl -c cookies.txt -X POST https://cloud.example.com/api/v1/auth/login \
  -H 'Content-Type: application/json' \
  -d '{"email":"owner@example.com","password":"…"}'
```

### Clé API

```
Authorization: Bearer cw_<prefix>_<secret>
```

Une clé ne cible qu'une boutique et les scopes qui lui ont été accordés.

### SDK de licence

```
X-App-Secret: cwa_<secret>
Authorization: Bearer <session_token>   # heartbeat, deactivate, variables, updates
```

### Commande publique

Le token `cwo_...` est une capability : il suffit dans l'URL
`/api/public/orders/{token}`. Ne jamais le placer dans un log ou un référent.

## 2. Erreurs

Toutes les erreurs utilisent la même enveloppe :

```json
{ "error": { "code": "validation_error", "message": "Enter a valid email address." } }
```

| HTTP | `code` | Signification |
| --- | --- | --- |
| 400 | `bad_request` | Corps malformé ou requête invalide. |
| 401 | `unauthorized` | Session, token ou clé invalide. |
| 403 | `forbidden` | Acteur authentifié mais non autorisé. |
| 404 | `not_found` | Ressource inexistante ou hors de portée. |
| 409 | `conflict` | Conflit métier, doublon, idempotence incohérente. |
| 422 | `validation_error` | Champ invalide ou règle métier non respectée. |
| 429 | `rate_limited` | Trop de requêtes. |
| 500 | `internal_error` | Erreur interne, détails uniquement dans les logs. |

Les messages sont en anglais. Le frontend les affiche tels quels ou les traduit.

## 3. Conventions

- JSON UTF-8. Montants en cents entiers. Dates RFC3339 UTC.
- Listes : `limit` (défaut variable, max 200–500) et `offset`.
- Checkout : envoyer `Idempotency-Key` (UUID) pour éviter les doublons.
- Rate limits par IP, en mémoire, non distribués.
- Aucun secret n'est renvoyé après sa création.

## 4. Setup et authentification

| Méthode | Route | Auth | Description |
| --- | --- | --- | --- |
| GET | `/api/v1/setup/status` | — | `needs_setup`, version, `kid` de signature. |
| POST | `/api/v1/setup` | — | Crée le propriétaire et la boutique par défaut. |
| POST | `/api/v1/auth/login` | — | Ouvre une session. |
| POST | `/api/v1/auth/logout` | cookie + CSRF | Révoque la session. |
| GET | `/api/v1/auth/me` | cookie | Utilisateur, CSRF, boutiques. |

```bash
curl -X POST https://cloud.example.com/api/v1/setup \
  -H 'Content-Type: application/json' \
  -d '{
    "name": "Alex",
    "email": "owner@example.com",
    "password": "mot-de-passe-solide",
    "store_name": "Nova Studio"
  }'
```

## 5. Boutiques

| Méthode | Route | Scope | Description |
| --- | --- | --- | --- |
| GET | `/api/v1/stores` | — | Boutiques de l'acteur. |
| POST | `/api/v1/stores` | — | Crée une boutique (max 10). |
| GET | `/api/v1/stores/{id}` | `store:read` | Détail. |
| PATCH | `/api/v1/stores/{id}` | `store:write` | Identité, statut, Stripe, instructions. |
| GET | `/api/v1/stores/{id}/customers` | `orders:read` | Clients agrégés. |
| GET | `/api/v1/stores/{id}/blacklist` | `orders:read` | Règles de blocage. |
| POST | `/api/v1/stores/{id}/blacklist` | `orders:write` | Ajoute une règle. |
| DELETE | `/api/v1/stores/{id}/blacklist/{entry}` | `orders:write` | Supprime une règle. |
| GET | `/api/v1/stores/{id}/audit` | `store:read` | Journal d'audit. |
| GET | `/api/v1/stores/{id}/launch-audit` | `store:read` | Audit de readiness en lecture seule : score, contrôles et prochaine action. |

```json
{
  "name": "Nova Studio",
  "description": "Logiciels macOS indépendants",
  "currency": "EUR",
  "support_email": "support@nova.example",
  "brand_color": "#22d3ee",
  "status": "active",
  "manual_instructions": "Virement IBAN…",
  "stripe_publishable_key": "pk_live_…",
  "stripe_secret_key": "sk_live_…",
  "stripe_webhook_secret": "whsec_…"
}
```

`stripe_secret_key` et `stripe_webhook_secret` sont optionnels au PATCH : absents
ou vides, ils conservent la valeur existante ; fournis, ils la remplacent.

## 6. Fichiers

| Méthode | Route | Scope | Description |
| --- | --- | --- | --- |
| GET | `/api/v1/stores/{id}/files` | `products:read` | Liste les fichiers. |
| POST | `/api/v1/stores/{id}/files` | `products:write` | Upload multipart `file`, 50 Mo max. |
| DELETE | `/api/v1/stores/{id}/files/{file_id}` | `products:write` | Supprime les métadonnées. |

```bash
curl -b cookies.txt -H "X-CSRF-Token: $CSRF" \
  -F "file=@Nova.dmg" \
  https://cloud.example.com/api/v1/stores/$STORE/files
```

## 7. Produits, variantes, inventaire, coupons

| Méthode | Route | Scope |
| --- | --- | --- |
| GET / POST | `/api/v1/stores/{id}/products` | `products:read` / `write` |
| GET / PATCH / DELETE | `/api/v1/stores/{id}/products/{product_id}` | `products:read` / `write` |
| POST | `/api/v1/stores/{id}/products/{product_id}/variants` | `products:write` |
| PATCH / DELETE | `.../variants/{variant_id}` | `products:write` |
| GET / POST | `/api/v1/stores/{id}/variants/{variant_id}/inventory` | `products:read` / `write` |
| DELETE | `.../inventory/{item_id}` | `products:write` |
| GET / POST | `/api/v1/stores/{id}/coupons` | `products:read` / `write` |
| PATCH / DELETE | `/api/v1/stores/{id}/coupons/{coupon_id}` | `products:write` |

### Créer un produit

```bash
curl -b cookies.txt -H "X-CSRF-Token: $CSRF" \
  -X POST https://cloud.example.com/api/v1/stores/$STORE/products \
  -H 'Content-Type: application/json' \
  -d '{
    "name": "Nova Desktop",
    "description": "Application native macOS",
    "status": "active",
    "variants": [{
      "name": "Pro",
      "price_cents": 4900,
      "delivery_type": "generated_license",
      "license_app_id": "…",
      "license_duration_hours": 8760,
      "license_max_devices": 2,
      "license_features": ["export", "api"]
    }]
  }'
```

### Modes de livraison

```json
{ "delivery_type": "static", "static_content": "Vos identifiants…" }
{ "delivery_type": "file", "file_id": "…", "max_downloads": 5, "download_expiry_hours": 72 }
{ "delivery_type": "license_keys" }
{ "delivery_type": "generated_license", "license_app_id": "…", "license_duration_hours": 720, "license_max_devices": 1, "license_features": [] }
{ "delivery_type": "dynamic", "dynamic_url": "https://api.example/fulfill" }
```

### Importer des clés

```json
{ "keys_text": "NOVA-AAAA-BBBB\nNOVA-CCCC-DDDD" }
```

Réponse : `{ "inserted": 2, "duplicates": 0, "available": 2 }`.

### Coupon

```json
{
  "code": "LAUNCH20",
  "discount_type": "percent",
  "amount": 20,
  "min_order_cents": 2000,
  "max_uses": 100,
  "expires_at": "2027-01-01T00:00:00Z"
}
```

## 8. Commandes

| Méthode | Route | Scope | Description |
| --- | --- | --- | --- |
| GET | `/api/v1/stores/{id}/orders?status=&q=&limit=&offset=` | `orders:read` | Liste. |
| GET | `/api/v1/stores/{id}/orders/{order_id}` | `orders:read` | Détail. |
| POST | `.../orders/{order_id}/mark-paid` | `orders:write` | Confirme et livre. |
| POST | `.../orders/{order_id}/refund` | `orders:write` | Rembourse logiquement et révoque. |
| POST | `.../orders/{order_id}/cancel` | `orders:write` | Annule et libère. |

`mark-paid`, `refund` et `cancel` n'ont pas de corps obligatoire.

## 9. Licensing vendeur

| Méthode | Route | Scope |
| --- | --- | --- |
| GET / POST | `/api/v1/stores/{id}/applications` | `licenses:read` / `write` |
| GET / PATCH | `.../applications/{app_id}` | `licenses:read` / `write` |
| POST | `.../applications/{app_id}/rotate-secret` | `licenses:write` |
| GET / POST | `.../applications/{app_id}/versions` | `licenses:read` / `write` |
| DELETE | `.../applications/{app_id}/versions/{version_id}` | `licenses:write` |
| GET / POST | `.../applications/{app_id}/variables` | `licenses:read` / `write` |
| DELETE | `.../applications/{app_id}/variables/{key}` | `licenses:write` |
| GET | `/api/v1/stores/{id}/licenses` | `licenses:read` |
| POST | `/api/v1/stores/{id}/licenses/generate` | `licenses:write` |
| GET | `.../licenses/{license_id}` | `licenses:read` |
| POST | `.../licenses/{license_id}/status` | `licenses:write` |
| POST | `.../licenses/{license_id}/extend` | `licenses:write` |
| POST | `.../licenses/{license_id}/reset-hwid` | `licenses:write` |
| GET | `/api/v1/stores/{id}/sessions` | `licenses:read` |
| POST | `.../sessions/{session_id}/revoke` | `licenses:write` |

### Application

```json
{
  "name": "Nova Desktop",
  "version": "1.0.0",
  "hwid_lock": true,
  "force_hwid": true,
  "min_hwid_len": 8,
  "trial_enabled": true,
  "trial_days": 7,
  "update_url": "https://releases.nova.example"
}
```

La création renvoie `{ "application": {…}, "secret": "cwa_…" }`. Ce secret n'est
plus jamais affiché.

### Générer des licences

```json
{
  "app_id": "…",
  "count": 10,
  "license_type": "days",
  "duration": 365,
  "max_devices": 2,
  "plan": "pro",
  "features": ["export"],
  "customer_email": "buyer@example.com",
  "note": "Lot revendeur"
}
```

`license_type` : `hours`, `days`, `weeks`, `months`, `lifetime`. Réponse :
`{ "keys": ["…"], "licenses": [...] }`.

### Statut et extension

```json
{ "status": "active" }   // active | paused | banned | revoked
{ "hours": 720 }         // extension en heures
```

Le reset HWID renvoie `{ "ok": true, "devices_removed": 1 }`.

### OTA

```json
{
  "version": "1.2.0",
  "channel": "stable",
  "download_url": "https://releases.example/Nova-1.2.0.dmg",
  "notes": "Corrections",
  "mandatory": false
}
```

## 10. API client (SDK)

Base : `/api/v1/client/apps/{app_id}`. En-tête `X-App-Secret` obligatoire.

| Méthode | Route | Corps / Auth |
| --- | --- | --- |
| POST | `/activate` | `{license_key, hwid, app_version?}` |
| POST | `/heartbeat` | Bearer session |
| POST | `/deactivate` | Bearer session |
| POST | `/trial` | `{hwid, app_version?}` |
| POST | `/hwid-reset` | Bearer session + `{new_hwid}` |
| GET | `/variables` | Bearer session |
| GET | `/updates?channel=stable` | Bearer session |

### Activation

```bash
curl -X POST https://cloud.example.com/api/v1/client/apps/$APP/activate \
  -H "X-App-Secret: $APP_SECRET" \
  -H 'Content-Type: application/json' \
  -d '{"license_key":"NOVA7-K4M9P-…","hwid":"sha256-machine","app_version":"1.0.0"}'
```

```json
{
  "success": true,
  "license": {
    "id": "…",
    "key_masked": "NOVA7-••••",
    "status": "active",
    "plan": "pro",
    "features": ["export"],
    "expires_at": "2027-01-01T00:00:00Z",
    "days_remaining": 365,
    "max_devices": 2
  },
  "session": { "token": "cws_…", "expires_at": "…" },
  "certificate": { "v": 1, "kid": "cw_…", "signature": "…", "…": "…" },
  "signing_key": { "kid": "cw_…", "algorithm": "Ed25519", "public_key": "…" },
  "application": { "id": "…", "name": "Nova Desktop", "version": "1.0.0" }
}
```

Le SDK Rust vérifie `certificate` hors ligne. Le heartbeat renvoie un nouveau
certificat et une nouvelle expiration. Un `401` signifie révocation ou expiration :
le logiciel doit fermer l'accès.

## 11. Clés API

| Méthode | Route | Description |
| --- | --- | --- |
| GET | `/api/v1/stores/{id}/api-keys` | Liste + scopes disponibles. |
| POST | `/api/v1/stores/{id}/api-keys` | Crée, renvoie le token une fois. |
| DELETE | `/api/v1/stores/{id}/api-keys/{key_id}` | Révoque. |

```json
{
  "name": "Backend production",
  "scopes": ["products:read", "orders:read"],
  "expires_in_days": 365
}
```

Réponse : `{ "api_key": {…}, "token": "cw_xxx_yyy" }`.

## 12. Webhooks

| Méthode | Route | Description |
| --- | --- | --- |
| GET / POST | `/api/v1/stores/{id}/webhooks` | Liste / crée. |
| PATCH / DELETE | `.../webhooks/{webhook_id}` | Met à jour / supprime. |
| POST | `.../webhooks/{webhook_id}/test` | Envoie `webhook.test`. |
| POST | `.../webhooks/{webhook_id}/rotate-secret` | Nouveau secret. |
| GET | `.../webhooks/{webhook_id}/deliveries` | Journal. |

Création :

```json
{
  "url": "https://api.example.com/cloudware",
  "description": "Sync ERP",
  "events": ["order.paid", "order.refunded"],
  "active": true
}
```

La réponse contient le secret `whsec_…` une seule fois.

### Vérification

```text
X-CloudWare-Signature: t=1730000000,v1=<hex>
```

1. Lire le corps **brut**, sans re-sérialiser.
2. Rejeter si `abs(now - t) > 300`.
3. Calculer `HMAC_SHA256(secret, `${t}.${rawBody}`)`.
4. Comparer à `v1` en temps constant.

```js
const expected = crypto
  .createHmac("sha256", secret)
  .update(`${timestamp}.${rawBody}`)
  .digest("hex");
```

Événements : `order.created`, `order.paid`, `order.fulfilled`,
`order.cancelled`, `order.refunded`, `license.created`, `license.activated`,
`license.revoked`, `license.hwid_reset`, `product.created`, `coupon.created`,
`webhook.test`.

## 13. Analytics

`GET /api/v1/stores/{id}/analytics?days=30` — scope `analytics:read`.

```json
{
  "revenue_cents": 125000,
  "orders": 27,
  "customers": 21,
  "average_order_cents": 4629,
  "refunded_cents": 4900,
  "conversion_rate": 4.2,
  "views": 840,
  "active_licenses": 18,
  "activations": 31,
  "series": [{ "date": "2026-01-01", "revenue_cents": 4900, "orders": 1 }],
  "top_products": [{ "product_id": "…", "name": "Nova", "units": 12, "revenue_cents": 58800 }]
}
```

## 14. API publique

| Méthode | Route | Description |
| --- | --- | --- |
| GET | `/api/public/stores/{slug}` | Storefront publié. |
| POST | `/api/public/stores/{slug}/events` | `view` / `checkout_start`. |
| POST | `/api/public/stores/{slug}/checkout` | Crée la commande. |
| GET | `/api/public/orders/{token}` | Commande privée. |
| GET | `/api/public/downloads/{token}` | Fichier protégé. |
| GET | `/api/public/signing-keys` | Clé publique Ed25519. |
| POST | `/api/public/payments/stripe/{store_id}` | Webhook Stripe. |

### Checkout

```bash
curl -X POST https://cloud.example.com/api/public/stores/nova-store/checkout \
  -H 'Content-Type: application/json' \
  -H 'Idempotency-Key: 7f5c…' \
  -d '{
    "email": "buyer@example.com",
    "name": "Alex",
    "items": [{ "variant_id": "…", "quantity": 1 }],
    "coupon_code": "LAUNCH20",
    "payment_method": "manual",
    "notes": "Pseudo Discord"
  }'
```

`payment_method` : `manual` ou `stripe` (si configuré). La réponse contient :

```json
{
  "order": { "id": "…", "number": "CW-260105-ABC123", "status": "pending", "total_cents": 3920, "currency": "EUR", "…": "…" },
  "store": { "name": "Nova Studio", "slug": "nova-store", "support_email": "…", "brand_color": "#22d3ee" },
  "items": [],
  "deliveries": [],
  "payment": { "method": "manual", "checkout_url": null, "instructions": "Virement…" },
  "access_token": "cwo_…",
  "order_url": "https://cloud.example.com/s/nova-store/order/cwo_…"
}
```

Un coupon, un stock insuffisant ou un e-mail jetable produisent une erreur
explicite. Un panier déjà payé avec la même clé d'idempotence renvoie la même
commande.

## 15. MCP

Endpoint : `POST /mcp`. Authentification :
`Authorization: Bearer cw_...`. JSON-RPC 2.0.

```bash
curl https://cloud.example.com/mcp \
  -H "Authorization: Bearer $CW_API_KEY" \
  -H 'Content-Type: application/json' \
  -d '{"jsonrpc":"2.0","id":1,"method":"tools/list","params":{}}'
```

```json
{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"cloudware_store_overview","arguments":{}}}
```

### Outils

| Outil | Scope | Effet |
| --- | --- | --- |
| `cloudware_store_overview` | `analytics:read` | Métriques et top produits. |
| `cloudware_list_products` | `products:read` | Produits et variantes. |
| `cloudware_get_product` | `products:read` | Produit par ID ou slug. |
| `cloudware_create_product` | `products:write` | Produit simple. |
| `cloudware_list_orders` | `orders:read` | Commandes récentes. |
| `cloudware_get_order` | `orders:read` | Détail + livraisons. |
| `cloudware_refund_order` | `orders:write` | Remboursement logique. |
| `cloudware_list_licenses` | `licenses:read` | Licences filtrables. |
| `cloudware_generate_licenses` | `licenses:write` | Lot de clés. |
| `cloudware_set_license_status` | `licenses:write` | Active/pause/ban/revoke. |
| `cloudware_reset_hwid` | `licenses:write` | Retire les devices. |
| `cloudware_verify_license` | `licenses:read` | Vérifie sans révéler la clé. |
| `cloudware_list_applications` | `licenses:read` | Applications et compteurs. |
| `cloudware_list_coupons` | `products:read` | Coupons. |
| `cloudware_create_coupon` | `products:write` | Coupon. |
| `cloudware_analytics` | `analytics:read` | Série et top produits. |
| `cloudware_list_customers` | `orders:read` | Clients agrégés. |
| `cloudware_get_store` | `store:read` | Réglages non secrets et moyens de paiement disponibles. |
| `cloudware_launch_audit` | `store:read` | Audit de readiness, score et blocages. |
| `cloudware_get_theme` | `store:read` | Thème, CSS et presets. |
| `cloudware_update_theme` | `store:write` | Remplace le thème validé. |
| `cloudware_list_integrations` | `store:read` | Intégrations sans clé. |
| `cloudware_preview_import` | `products:read` | Normalise sans écrire. |
| `cloudware_apply_import` | `products:write` | Crée des brouillons. |
| `cloudware_list_imports` | `products:read` | Jobs et rapports. |

Les outils destructifs sont immédiats et audités. Utiliser une clé dédiée avec le
strict nécessaire. Les erreurs JSON-RPC suivent la norme (`-32601` méthode
inconnue, `-32602` paramètres invalides, etc.).

## 16. Theme Studio & imports

### Thème

| Méthode | Route | Scope | Description |
| --- | --- | --- | --- |
| GET | `/api/v1/theme-presets` | session | Catalogue des huit presets. |
| GET | `/api/v1/stores/{id}/theme` | `store:read` | Thème, preset, CSS et catalogue. |
| PUT | `/api/v1/stores/{id}/theme` | `store:write` | Valide et publie le thème. |
| POST | `/api/v1/stores/{id}/theme/reset` | `store:write` | Réapplique un preset. |

```json
{
  "theme": {
    "preset": "cyber",
    "mode": "dark",
    "background": "#08040f",
    "surface": "#120a20",
    "text": "#f5e9ff",
    "muted": "#9d8bb5",
    "accent": "#f0abfc",
    "accent_2": "#22d3ee",
    "border": "#2c1b44",
    "body_font": "manrope",
    "heading_font": "space-grotesk",
    "radius": 6,
    "button_style": "soft",
    "card_style": "outline",
    "background_style": "grid",
    "density": "comfortable",
    "grid_columns": 3,
    "hero_eyebrow": "Boutique vérifiée",
    "hero_title": "Le futur est ici",
    "hero_subtitle": "Livraison instantanée.",
    "announcement": "Lancement vendredi",
    "announcement_link": "https://exemple.com",
    "announcement_tone": "accent",
    "footer_text": "",
    "seo_title": "Nova Studio",
    "seo_description": "Logiciels premium",
    "favicon_emoji": "✦",
    "show_stock": true,
    "show_search": true,
    "show_powered_by": true,
    "socials": [{ "label": "Discord", "url": "https://discord.gg/..." }]
  },
  "custom_css": ".cw-grid { gap: 2rem; }"
}
```

Toutes les couleurs sont des hex. Les enums, polices et bornes sont validés, puis
le CSS est sanitizé (pas d'`@import`, `url()`, `expression()`, `javascript:`,
`position:fixed` ni balise HTML). Un thème invalide renvoie `422`.

### Intégrations

| Méthode | Route | Scope | Description |
| --- | --- | --- | --- |
| GET | `/api/v1/stores/{id}/integrations` | `store:read` | Intégrations configurées, sans clé. |
| PUT | `/api/v1/stores/{id}/integrations/{provider}` | `store:write` | Enregistre la clé chiffrée (`sellauth`, `sellix`). |
| DELETE | `/api/v1/stores/{id}/integrations/{provider}` | `store:write` | Supprime l'intégration. |
| POST | `/api/v1/stores/{id}/integrations/{provider}/test` | `products:read` | Teste la connexion. |

### Import

| Méthode | Route | Scope | Description |
| --- | --- | --- | --- |
| POST | `/api/v1/stores/{id}/imports/preview` | `products:read` | Normalise et renvoie l'aperçu, sans écriture. |
| POST | `/api/v1/stores/{id}/imports` | `products:write` | Applique et crée des brouillons. |
| GET | `/api/v1/stores/{id}/imports` | `products:read` | Historique des jobs. |
| GET | `/api/v1/stores/{id}/imports/{job_id}` | `products:read` | Rapport détaillé. |

```json
{
  "provider": "sellauth",
  "shop_id": "12345",
  "conflict_policy": "skip",
  "api_key": "optionnel-si-intégration-enregistrée"
}
```

Pour `json` : `payload` (tableau, `{products:[…]}` ou réponse brute) ou `csv`.
Le corps d'application peut renvoyer `products` issu de l'aperçu, pour garantir
que ce qui est appliqué est exactement ce qui a été validé.

Les prix providers sont décimaux, stockés en cents entiers. Un stock `null` ou
négatif signifie illimité. Les imports sont idempotents par
`(store_id, external_source, external_id)` et créent des produits `draft` avec
livraison `static`.

## 17. Health

`GET /healthz` et `GET /api/health` renvoient :

```json
{ "status": "ok", "service": "cloudware", "database": "ok", "version": "0.1.3", "time": "…" }
```

Le endpoint exécute `SELECT 1` sur SQLite. Si la base est indisponible, il
renvoie `503` avec `"database": "unavailable"`. Aucune donnée sensible.
Utilisable par Docker, un load balancer ou Uptime Kuma.
