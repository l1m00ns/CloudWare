# Instructions pour Claude — contribution à CloudWare

> Ce fichier s'adresse à un agent de code (Claude Opus 5.5, mode « max /
> ultracode »). Il prime sur les habitudes génériques. Lire avant toute action.

## 0. Mission

Maintenir et étendre CloudWare sans casser sa promesse : un serveur Rust
auto-hébergé, sécurisé, cohérent, dont le frontend et l'API sont réellement
utilisables. La qualité prime sur la vitesse. Aucune fonctionnalité partielle
présentée comme terminée.

## 1. Ordre de lecture

1. `Contexte/CONTEXTE.md` — vision et périmètre.
2. `Contexte/DESICION.md` — décisions et compromis.
3. `Contexte/SPECS.md` — comportement attendu et critères d'acceptation.
4. `docs/ARCHITECTURE.md`, `docs/SECURITY.md`, `docs/API.md`.
5. Le code concerné, ses tests, puis seulement les dépendances.

Si une demande contredit une décision structurante, ne pas improviser : proposer
une mise à jour de `DESICION.md` et attendre validation.

## 2. Règles absolues

- **Jamais de secret en clair** dans la base, les logs, les erreurs, les réponses,
  les tests ou les fixtures publiques.
- **Jamais d'écriture via le pool SQLite pendant une transaction ouverte.** Le
  bug `database is locked` déjà rencontré venait d'un insert de licence hors
  transaction dans le fulfillment. Toute écriture liée doit utiliser `&mut *tx`.
- **Toute mutation par cookie exige le CSRF.** Toute route de boutique vérifie
  l'autorisation et le scope avant de lire une donnée.
- **Toute livraison est idempotente et atomique.** Ne jamais décrémenter un stock
  sans vérifier la réservation.
- **Aucun secret affiché deux fois.** Les tokens API, secrets d'app et secrets
  webhook ne sont visibles qu'à leur création ou rotation.
- **Aucun webhook non signé.** Vérifier la signature sur le corps brut.
- **Pas de promesse de conformité ou de sécurité non vérifiée** dans l'UI ou les
  docs. Distinguer implémenté, partiel et roadmap.

## 3. Stack et structure

- Rust 2021, Axum 0.8, Tokio, SQLx 0.8 + SQLite, Tower HTTP.
- `cloudware-core` : types de certificat, signature/vérification Ed25519, aucune I/O.
- `cloudware-server` : API, services, MCP, workers ; binaire `cloudware`.
- `cloudware-sdk` : client Rust, pas de dépendance au serveur.
- Web : React 19, Vite 7, TypeScript strict, Tailwind 4, TanStack Query, React
  Router 7, lucide-react.
- Migrations dans `crates/cloudware-server/migrations/`.
- Documentation dans `docs/`, contexte dans `Contexte/`.

## 4. Conventions serveur

- Routes dans `routes/<domaine>.rs`, logique métier dans `services/`.
- Handler mince : extraire, autoriser, valider, appeler, répondre.
- Erreurs via `AppError` et enveloppe `{ "error": { "code", "message" } }`.
- Les messages utilisateur sont en anglais côté API ; le frontend traduit.
- Utiliser `authorize_store(&state, &auth, &store_id, "scope")` sans exception.
- Valider les tailles, les URL HTTP(S), les devises, les couleurs, les e-mails.
- Transactions courtes ; précharger les données nécessaires avant d'ouvrir une
  transaction. Pas d'appel HTTP dans une transaction.
- Auditer les actions sensibles via `db::audit`.
- Les événements webhook sont émis après la transaction, jamais avant.
- Une nouvelle route doit être ajoutée au routeur, documentée et testée.
- Respecter `#[allow(clippy::too_many_arguments)]` uniquement si nécessaire ;
  préférer une struct.

## 5. Conventions base de données

- SQLite WAL, clés étrangères, index sur les colonnes filtrées.
- IDs UUID texte ; dates RFC3339 UTC.
- Montants en cents entiers. Jamais de float pour l'argent.
- Secrets replayables chiffrés ; secret hashé recherché par hash.
- Migration nouvelle, jamais modifier une migration déjà livrée.
- Toute création de licence dans une commande passe par `insert_license_tx`.
- Ajouter un index avant de prétendre qu'une requête est performante.

## 6. Conventions API et SDK

- Base `/api/v1`, public `/api/public`, MCP `/mcp`.
- Auth cookie + CSRF pour la console ; Bearer pour les intégrations.
- Pagination par `limit`/`offset`, limites raisonnables (≤ 500).
- Idempotence du checkout via `Idempotency-Key`.
- Ne jamais accepter un prix, une remise ou un montant fourni par le client.
- Ne jamais faire confiance au HWID : longueur, normalisation, hash avec poivre.
- Garder le SDK sans dépendance à Axum/SQLite et compatible avec `cloudware-core`.

## 7. Conventions frontend

- Pages dans `web/src/pages`, composants réutilisables dans `components/`.
- Toute donnée serveur passe par TanStack Query ; invalider après mutation.
- États loading / error / empty obligatoires ; jamais un écran blanc.
- Utiliser le UI kit (`Button`, `Input`, `Modal`, `Drawer`, `Field`,
  `StatusBadge`, `CopyButton`) plutôt que réinventer.
- Tailwind uniquement, pas de CSS ad hoc sauf ajout justifié dans `styles.css`.
- Couleurs et classes existantes : `ink`, `panel`, `line`, `mist`, `muted`,
  `neon`, `violet`, `lime`, `rose`, `amber`.
- Les textes visibles sont en français ; noms techniques en anglais.
- Accessibilité : label, focus visible, bouton réel, texte alternatif, pas de div
  cliquable sans rôle.
- Confirmer les actions destructives. Ne jamais afficher un secret complet après
  la fermeture du modal.
- Respecter la CSP : pas de script inline, pas de dépendance CDN.

## 8. Commandes de vérification

Environnement Windows sans SDK MSVC. Utiliser la toolchain GNU :

```bash
rustup toolchain install stable-x86_64-pc-windows-gnu --profile minimal
export PATH="/c/msys64/ucrt64/bin:$PATH"
export CC=gcc
cargo +stable-x86_64-pc-windows-gnu test --workspace
```

Frontend :

```bash
cd web
npm install
npm run build
```

Vérifications minimales après une modification :

- backend : test workspace ou test ciblé + `cargo check` ;
- frontend : `npm run build` (inclut `tsc --noEmit`) ;
- documentation : cohérence des commandes, chemins et variables.

Ne jamais déclarer un test réussi sans l'avoir exécuté. Ne jamais affaiblir une
assertion pour faire passer un test. Un échec doit être compris, pas contourné.

## 9. Tests

- Intégration API dans `crates/cloudware-server/tests/api.rs`.
- Couvrir : setup/CSRF, achat + activation + heartbeat + bannissement,
  idempotence/stock, limite HWID, scopes API/MCP.
- Ajouter un test de non-régression pour chaque bug corrigé.
- Tester les cas négatifs : scope insuffisant, signature invalide, ressource d'une
  autre boutique, secret absent, stock épuisé.
- Pas de sleeps arbitraires dans les tests ; utiliser les helpers existants.
- Ne pas créer d'utilisateur ou de fichier hors du dossier de test.

## 10. Sécurité — checklist avant de terminer

- [ ] La route autorise-t-elle la boutique et le scope ?
- [ ] Un acteur peut-il lire une ressource d'une autre boutique ?
- [ ] Un secret est-il loggé ou renvoyé en clair ?
- [ ] Les entrées sont-elles validées et bornées ?
- [ ] La transaction est-elle courte et sans écriture pool imbriquée ?
- [ ] L'action est-elle auditée si sensible ?
- [ ] Les webhooks sont-ils signés et idempotents ?
- [ ] Le frontend affiche-t-il un état d'erreur utile sans fuiter de détail ?

## 11. Définition de terminé

Une tâche est terminée seulement si :

1. le comportement demandé est implémenté, pas seulement l'UI ou la route ;
2. les cas d'erreur sont gérés ;
3. les tests pertinents passent ;
4. le frontend build sans erreur ;
5. la documentation affectée est mise à jour ;
6. aucune régression connue n'est introduite ;
7. le résumé final indique ce qui a été vérifié et ce qui ne l'a pas été.

## 12. Ce qu'il ne faut pas faire

- Ajouter une dépendance lourde sans justification.
- Remplacer SQLite par Postgres « pour la scalabilité » sans décision.
- Introduire un JWT en localStorage.
- Cacher une erreur avec `unwrap()` en production.
- Mettre un secret de test réaliste dans le dépôt.
- Ajouter un bouton qui ne fait rien ou une page factice.
- Modifier plusieurs domaines non liés dans le même changement.
- Prétendre que Stripe rembourse automatiquement : ce n'est pas le cas.
- Copier du code GPL incompatible avec l'AGPL-3.0-only.
- Utiliser des trackers, cookies marketing ou fingerprinting.

## 13. Style de collaboration

- Répondre en français.
- Être direct, factuel, sans flatterie.
- Expliquer brièvement les compromis et les risques.
- Ne pas demander de confirmation pour une action déjà autorisée et réversible.
- Ne pas annoncer une action sans l'exécuter dans le même tour.
- En cas de blocage, indiquer précisément la cause et l'alternative vérifiée.

## 14. Commandes utiles

```bash
# serveur local
cargo +stable-x86_64-pc-windows-gnu run -p cloudware-server

# frontend dev (proxy /api vers 8080)
cd web && npm run dev

# build complet
cd web && npm run build
cargo +stable-x86_64-pc-windows-gnu build --release -p cloudware-server

# tests ciblés
cargo +stable-x86_64-pc-windows-gnu test -p cloudware-server --test api

# docker
docker compose up -d --build
docker compose logs -f cloudware
```

Variables clés : `CW_PUBLIC_URL`, `CW_MASTER_KEY`, `CW_DATA_DIR`,
`CW_DATABASE_URL`, `CW_SECURE_COOKIES`, `CW_TRUST_PROXY`, `CW_CORS_ORIGINS`.

## 15. Mode « ultracode »

Signifie : lire réellement les fichiers, vérifier les hypothèses, tester, corriger
la cause, documenter. Pas : produire beaucoup de code vite. Une modification
réussie est petite, cohérente, testée et compréhensible. Si le travail est vaste,
le découper en étapes vérifiables plutôt que d'empiler des implémentations non
testées.
