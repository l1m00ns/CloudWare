# CloudWare — contexte du projet

> **Statut :** v0.1.0, première implémentation de référence.
> **Licence :** AGPL-3.0-only.
> **Dépôt :** monorepo Rust + React, auto-hébergé, sans télémétrie.

## 1. En une phrase

CloudWare est une plateforme open-source et auto-hébergeable qui réunit une
boutique de produits numériques, un checkout, un système de licences logicielles
et une API pour agents, dans un seul serveur contrôlé par le vendeur.

## 2. Le problème

Un vendeur de logiciel ou de contenu numérique doit aujourd'hui assembler :

- **SellAuth / SellPop** pour la boutique, le checkout, les clés et les coupons ;
- **Komerza** pour le paiement et la livraison numérique ;
- **PWFAuth / KeyAuth** pour les licences, le HWID et le kill-switch ;
- un backend maison pour l'API, les webhooks et les intégrations ;
- éventuellement un serveur MCP pour les agents IA.

Cette pile implique plusieurs abonnements, plusieurs tableaux de bord, plusieurs
modèles de données, des commissions, une dépendance à la disponibilité d'un tiers
et une question centrale : **qui possède les clients, les clés et l'historique ?**

Les plateformes fermées répondent : elles. CloudWare répond : vous.

## 3. Vision

> Vendre, livrer, licencier et automatiser depuis une infrastructure que vous
> pouvez sauvegarder, inspecter, modifier et déplacer.

CloudWare vise la **parité fonctionnelle utile** avec les cinq références citées,
sans en reproduire les défauts structurels :

- pas de commission sur les ventes ;
- pas de compte obligatoire chez un fournisseur ;
- pas de licence de logiciel qui dépend d'un serveur tiers non contrôlé ;
- pas de fonctionnalité cachée derrière un plan payant ;
- pas de données revendues ou exploitées.

## 4. Publics

| Persona | Besoin principal |
| --- | --- |
| Développeur indépendant | Vendre un logiciel, émettre des licences, bloquer le partage de clés. |
| Petit studio | Boutique, checkout Stripe, livraison automatique, coupons, analytics. |
| Vendeur de contenu numérique | Fichiers protégés, clés en stock, accès instantané. |
| Administrateur self-host | Déployer, sauvegarder, superviser et intégrer sans SaaS. |
| Agent IA / automatisation | Piloter la boutique via MCP ou REST avec des permissions précises. |

## 5. Promesse produit

1. **Un seul processus** : le binaire Rust sert l'API, le storefront, la console et
   le serveur MCP.
2. **Un seul fichier de données** : SQLite en mode WAL, sauvegardable à chaud.
3. **Zéro commission** : les paiements vont directement au compte Stripe du vendeur
   ou suivent les instructions manuelles configurées.
4. **Sécurité par conception** : Argon2id, AES-256-GCM, HKDF, CSRF, cookies
   HttpOnly, HMAC, signatures Ed25519, scopes, rate limiting et audit.
5. **Licences vérifiables hors ligne** : le client Rust du logiciel vérifie un
   certificat Ed25519 sans dépendre d'un appel réseau permanent.
6. **Automatisable** : REST, SDK Rust, webhooks signés, 17 outils MCP.
7. **Vraiment open source** : AGPL-3.0-only, pas de code propriétaire caché.

## 6. Périmètre de la v0.1

### Inclus

- Initialisation de l'instance et compte propriétaire.
- Boutiques multiples par propriétaire (10 maximum), storefront public.
- Produits et variantes, cinq modes de livraison.
- Stocks, pools de clés, fichiers uploadés, coupons.
- Checkout public idempotent, réservation de stock, Stripe Checkout et paiement
  manuel.
- Commandes, livraison atomique, remboursement logique, annulation.
- Applications licenciées, licences, HWID, heartbeat, kill-switch, essais,
  resets, OTA, variables.
- Clés API scopées, webhooks signés avec retries, journal de livraison.
- Analytics agrégées, journal d'audit, blacklist.
- MCP JSON-RPC 2.0 sur HTTP.
- Console React 19 : overview, commandes, clients, croissance, produits,
  licences, développeurs, configuration.
- Storefront React et page de commande privée.
- Dockerfile, docker-compose, documentation d'exploitation.

### Explicitement hors périmètre v0.1

- Hébergement SaaS multi-tenant géré par l'éditeur.
- Marketplace de thèmes, plugins tiers non audités, App Store.
- Facturation d'abonnements récurrents et gestion de TVA.
- Envoi d'e-mails transactionnels natif (le checkout et la page de commande
  restent accessibles par lien ; l'intégration SMTP est une extension).
- Remboursement automatique Stripe : la console effectue le remboursement
  logique ; le remboursement financier est émis dans Stripe.
- 2FA, SSO, rôles multiples granulaires, équipes.
- Chiffrement au repos de la base entière (seuls les secrets replayables sont
  chiffrés au niveau applicatif ; le disque doit être chiffré par l'hébergeur).
- Haute disponibilité multi-nœuds.
- Support natif d'autres langages que Rust pour le SDK (l'API REST est ouverte).

## 7. Architecture en un regard

```text
Navigateur                         SDK / logiciel client
    │                                       │
    │ HTTPS                                 │ HTTPS + X-App-Secret
    ▼                                       ▼
┌─────────────────────────── CloudWare (un processus) ───────────────────────────┐
│  Axum / Tokio                                                                  │
│  ├── /api/v1        console, CRUD, licensing seller                            │
│  ├── /api/v1/client activation, heartbeat, trial, HWID, OTA, variables          │
│  ├── /api/public    storefront, checkout, commande, téléchargements, Stripe     │
│  ├── /mcp           JSON-RPC 2.0, outils scopés                                │
│  └── /*             SPA React servie depuis web/dist                           │
│                                                                                │
│  Services : fulfillment, licensing, webhooks, maintenance, analytics           │
│  Sécurité : Argon2id · AES-256-GCM · Ed25519 · HMAC · sessions · scopes         │
│  Données  : SQLite WAL + fichiers dans data/uploads                            │
└────────────────────────────────────────────────────────────────────────────────┘
```

## 8. Vocabulaire

| Terme | Définition |
| --- | --- |
| **Store** | Boutique isolée : catalogue, commandes, clients, clés API, licences. |
| **Variant** | Unité achetable (prix, stock, mode de livraison). |
| **Delivery** | Contenu réel remis au client : clé, licence, fichier, texte, webhook. |
| **Application** | Logiciel déclaré, avec secret, règles HWID et politique d'essai. |
| **License** | Droit d'utiliser une application ; clé, statut, plan, expiration. |
| **Device / HWID** | Empreinte matérielle liée à une licence. |
| **Session** | Jeton court émis à l'activation, validé par heartbeat. |
| **Certificate** | Structure signée Ed25519 prouvant l'état de la licence. |
| **API key** | Jeton `cw_<prefix>_<secret>` hashé, limité à des scopes. |
| **MCP** | Model Context Protocol : outils exposés aux agents. |
| **Instance** | Un déploiement CloudWare, avec son propriétaire et sa clé maîtresse. |

## 9. Contraintes de conception

- **Souveraineté** : aucune dépendance réseau obligatoire hors paiement choisi.
- **Portabilité** : Linux x86_64/ARM64 en priorité, macOS et Windows en
  développement.
- **Ressources** : fonctionner sur un VPS modeste (1 vCPU, 1 Go RAM) pour un
  catalogue courant.
- **Sauvegarde** : un dossier `data/` et un fichier de clé maîtresse suffisent.
- **Transparence** : chaque décision structurante est documentée dans
  `DESICION.md`, chaque comportement attendu dans `SPECS.md`.
- **Sécurité** : pas de secret en clair, pas de webhook non signé, pas d'action
  destructive non auditée.
- **Accessibilité** : interface responsive, contrastes soignés, navigation clavier
  sur les contrôles natifs.

## 10. Indicateurs de réussite

- Une instance se déploie en moins de cinq minutes avec Docker.
- Un vendeur crée un produit, upload un fichier et réalise un achat de bout en
  bout sans documentation externe.
- Un développeur active une licence avec le SDK Rust et vérifie la signature hors
  ligne.
- Un agent MCP peut lire les analytics et lister les commandes avec une clé en
  lecture seule.
- Les tests d'intégration couvrent checkout, idempotence, licences, HWID, API keys
  et MCP.
- Aucun secret n'apparaît dans les logs ou les réponses API après configuration.

## 11. Références

- `Contexte/DESICION.md` — décisions d'architecture et compromis.
- `Contexte/SPECS.md` — spécification fonctionnelle et critères d'acceptation.
- `Contexte/CLAUDE.md` — instructions de contribution pour agents de code.
- `docs/ARCHITECTURE.md` — architecture détaillée.
- `docs/API.md` et `openapi.yaml` — contrat HTTP.
- `docs/SECURITY.md` — modèle de menace et exploitation sécurisée.
- `docs/DEPLOY.md` — déploiement, sauvegarde, mise à jour.
