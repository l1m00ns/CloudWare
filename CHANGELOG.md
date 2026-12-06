# Changelog

Toutes les évolutions notables de CloudWare. Format inspiré de Keep a Changelog,
versionnage sémantique.

## [0.1.3] — 2026-12-06 — « Launch »

La console est désormais **embarquée dans le binaire**. Cette release ajoute le
Launch Center, étend la personnalisation du storefront, porte le MCP à 25 outils
et durcit la configuration de production.

### Console embarquée

- `rust-embed` compile le bundle Vite dans l'exécutable Rust.
- Un seul binaire sert l'API, le MCP, la console et les storefronts.
- Fallback SPA côté serveur : toutes les routes React fonctionnent sans serveur statique.
- Assets fingerprintés servis un an en `immutable`, index en `no-cache`.
- `build.rs` crée un placeholder explicite si `web/dist` n'existe pas.
- Dockerfile construit le frontend avant Cargo et n'installe plus `web/dist` au runtime.

### Launch Center

- Endpoint `GET /api/v1/stores/{id}/launch-audit` en lecture seule.
- Score pondéré sur 100, grade A–D et statut `ready` basé sur quatre contrôles obligatoires.
- Audit du catalogue : produits actifs, prix, images et sources de livraison.
- Audit des paiements, du SMTP, du support, du thème, du domaine et du captcha.
- Prochaine meilleure action et liens directs vers la correction.
- Export JSON et copie texte du rapport.
- Page `Launch Center` dans la console, entrée dédiée dans la palette ⌘K.

### MCP

- `cloudware_launch_audit` expose le même audit de readiness aux agents.
- `cloudware_get_store` expose les réglages non secrets et les moyens de paiement disponibles.
- 25 outils au total, toujours scopés et audités.
- Prompt `store_launch_audit` aligné sur le nouvel audit.

### Personnalisation

- Logo du storefront par URL HTTPS validée.
- Image de fond du hero avec voile de lisibilité.
- Libellé et cible du CTA personnalisables (ancre ou URL).
- Jusqu'à cinq liens de navigation, avec validation serveur.
- Tri éditorial des produits featured activable ou désactivable.
- Aperçu Theme Studio enrichi : logo, navigation et CTA réels.

### Sécurité & infrastructure

- CSP de production sans `localhost`, `object-src 'none'` et `upgrade-insecure-requests`.
- CORS : un wildcard n'est plus combiné avec `allow_credentials`.
- Rate limiter : récupération d'un mutex empoisonné au lieu d'un panic.
- CI GitHub Actions et release multi-plateformes (Linux, macOS Intel/ARM, Windows).
- Landing publique reconstruite : hero, bento, Launch Center, thème interactif, comparatif, MCP, sécurité, FAQ.
- Palette de commandes migrée sur Radix Dialog avec état Zustand.

## [0.1.2] — 2026-12-06 — « Studio »

La plus grande mise à jour de CloudWare : Theme Studio complet, imports SellAuth,
Sellix, JSON et CSV, MCP enrichi, palette de commandes et 100+ améliorations.

### Console & expérience

- Palette de commandes ⌘K avec recherche floue, navigation clavier et changement de boutique.
- Navigation réorganisée en cinq sections : Pilotage, Catalogue, Encaissement, Développeurs, Nouveautés.
- Recherche globale des destinations et actions depuis le header.
- Bascule de boutique au clavier, sélection mémorisée.
- Changelog intégré à la console, consultable hors ligne.
- Cartes de statistiques affinées avec accents par métrique.
- Skeletons unifiés sans saut de mise en page.
- États vides actionnables sur chaque écran.
- Badges de statut enrichis, cohérents en français.
- Toasts non bloquants et empilables.
- Modales accessibles : Échap, focus initial, clic extérieur, scroll verrouillé.
- Drawers larges pour les détails de commande.
- Version 0.1.2 visible dans la barre latérale.
- Routes paresseuses : le storefront public ne télécharge pas la console.
- Typographie Manrope servie localement, zéro CDN.
- Grille de fond discrète, sans image.
- Header collant avec contexte de boutique.
- Titres de page contextualisés.
- Raccourci d'ouverture du storefront depuis chaque page.
- Tables plus denses sur grand écran.
- Copie en un clic avec retour visuel.
- Erreurs API lisibles, jamais de stack technique.

### Theme Studio

- Studio de thème complet avec édition en direct.
- Huit presets : Midnight, Aurora, Solar, Mono, Sakura, Forest, Ocean, Cyber.
- Aperçu temps réel desktop et mobile.
- Mode clair et sombre par thème.
- Palette de sept tokens hex validés côté serveur.
- Typographies whitelistées : Manrope, Inter, Space Grotesk, DM Sans, Playfair, JetBrains Mono, système.
- Styles de boutons solid, outline et soft.
- Styles de cartes glass, solid et outline.
- Fonds aurora, mesh, grid et plain en CSS.
- Densité confortable ou compacte.
- Catalogue de 1 à 4 colonnes.
- Hero éditorial : eyebrow, titre, sous-titre et CTA.
- Bandeau d'annonce avec lien et tonalité.
- Jusqu'à six liens sociaux validés.
- SEO du storefront : titre, description et favicon emoji.
- CSS personnalisé limité à 20 Ko et sanitizé.
- Variables CSS documentées : `--cw-accent`, `--cw-bg`, `--cw-surface`, `--cw-text`, `--cw-muted`, `--cw-radius`.
- Recherche storefront activable.
- Produits à la une avec badge et tri.
- Stock masquable.
- Reset par preset sans toucher aux produits.

### Import de catalogues

- Import SellAuth par clé API et shop ID, pagination complète.
- Import Sellix via l'API v1.
- Import JSON par collage ou fichier.
- Import CSV avec colonnes name, price, description, stock, sku, image, compare_at.
- Aperçu avant écriture, aucun produit créé sans confirmation.
- Pipeline de normalisation unique partagé par l'UI, REST et MCP.
- Prix décimaux convertis en centimes entiers, arrondi half-up.
- Stock nul ou négatif interprété comme illimité.
- Idempotence par index unique `(store, source, external_id)`.
- Politique de conflit `skip` ou `update`.
- Création en brouillon avec livraison statique à configurer.
- Clés d'intégration chiffrées AES-256-GCM, jamais renvoyées.
- Test de connexion avant import.
- Historique des jobs avec compteurs créés, mis à jour, ignorés, échoués.
- Rapport d'erreur par produit, sans annuler le lot.
- Images importées et validées http(s).
- Slugs uniques dédupliqués par boutique.
- Avertissements sur les variantes à 0 €.
- Statistiques d'import : produits, variantes, prix min/max, stock, variantes illimitées.
- Import pilotable depuis MCP.

### MCP & agents

- Serveur MCP stateless JSON-RPC 2.0 sur Streamable HTTP.
- `cloudware_get_theme` et `cloudware_update_theme`.
- `cloudware_preview_import`, `cloudware_apply_import`, `cloudware_list_imports`.
- `cloudware_list_integrations` sans exposition de clé.
- `prompts/list` et `prompts/get` avec quatre briefs opérateur.
- Prompt audit de lancement.
- Prompt brief de thème.
- Prompt brief d'import.
- Prompt revue de licences.
- Ressources `cloudware://docs/theme` et `cloudware://docs/import`.
- Scopes granulaires `products:read`, `products:write`, `store:read`, `store:write`.
- Réponses texte + `structuredContent`.
- Clés MCP pinnées à une seule boutique.
- Mutations MCP auditées avec acteur et source.
- Erreurs actionnables par champ.
- Documentation MCP embarquée mise à jour.

### Commerce & catalogue

- Images produit avec URL validée.
- Flag `featured` et badge storefront.
- Références externes `external_source` et `external_id`.
- Variantes importées jusqu'à vingt par produit.
- Checkout idempotent.
- Paiements Stripe, PayPal, Mollie, Coinbase et manuel.
- Livraison statique immédiate pour les imports non configurés.
- Licences générées Ed25519 avec durée, appareils et features.
- Fichiers protégés avec limite et expiration.
- Coupons pourcentage ou montant fixe.
- Commandes manuelles marquées payées.
- Page de commande tokenisée sans compte.
- E-mails transactionnels avec file SMTP et réessais.
- Webhooks signés HMAC SHA-256 avec protection SSRF.
- Analytics revenus, conversion, panier moyen et top produits.
- Clients agrégés par e-mail.
- Domaines personnalisés avec vérification CNAME.
- Checkout embarqué en iframe.

### Licences logicielles

- Activation hors ligne avec clés publiques Ed25519.
- Verrouillage HWID et limite d'appareils.
- Sessions live avec heartbeat et révocation.
- Essais configurables par application.
- Applications isolées par boutique.
- Secrets masqués après création.
- Versions OTA stables ou bêta.
- Variables d'application avec valeurs sensibles chiffrées.
- Révocation immédiate.
- Journal des resets HWID.

### Sécurité & vie privée

- Zéro télémétrie, aucun appel de mesure.
- IP hachées HMAC, jamais en clair.
- Mode zéro rétention `CW_STORE_IP_HASHES=false`.
- Purge automatique des empreintes expirées.
- Anti-SSRF webhooks avec DNS épinglé.
- Clés d'intégration chiffrées via le vault.
- En-têtes CSP, frame-ancestors et permissions durcis.
- API `Cache-Control: no-store`.
- SPA `no-cache`.
- Sessions listables et révocables.
- Audit des thèmes, imports, intégrations, licences et paiements.
- CSS utilisateur sanitizé : pas d'`@import`, `url()`, `expression()`, `javascript:`, fixed ni HTML.
- Validation stricte : hex, enums, bornes, URLs http(s).
- Aucun secret sérialisé par un endpoint.

### Self-host & infrastructure

- Migration `0003_release_012.sql`.
- SQLite WAL.
- Healthcheck qui vérifie réellement la base.
- Configuration par variables d'environnement.
- Binaire Rust + Axum.
- Frontend statique embarqué.
- Chunks séparés pour le storefront public.
- CORS explicite sans wildcard par défaut.
- Cookies HttpOnly, SameSite et Secure.
- Rétention configurable.
- Aucune dépendance Redis, queue ou bucket.
- Journalisation minimale sans secrets.

## [0.1.1]

- Durcissement privacy : hachage IP, purge, mode zéro rétention.
- Protection SSRF des webhooks et vérification de domaine.
- Tests backend et smoke tests du storefront.
- Corrections de cache API/SPA.

## [0.1.0]

- Première version de référence : commerce, licensing, API REST, webhooks, MCP, console React et storefront.
