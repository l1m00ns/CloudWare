# Déploiement et exploitation

## 1. Prérequis

- Un VPS Linux x86_64/ARM64, 1 vCPU et 1 Go RAM minimum.
- Un nom de domaine pointant vers le serveur (recommandé).
- Docker + Compose, ou Rust 1.89+ et Node.js 22+ pour un build natif.
- Un compte Stripe si vous encaissez par carte.
- Un reverse proxy TLS (Caddy, Nginx, Traefik) en production.

## 2. Docker Compose

```bash
git clone https://github.com/cloudware-dev/cloudware.git
cd cloudware
cp .env.example .env
```

Éditer `.env` :

```dotenv
CW_PUBLIC_URL=https://cloud.example.com
CW_SECURE_COOKIES=true
CW_TRUST_PROXY=true
CW_MASTER_KEY=<base64 32 octets>
RUST_LOG=info
```

Générer la clé :

```bash
openssl rand -base64 32
```

Lancer :

```bash
docker compose up -d --build
docker compose logs -f cloudware
curl -fsS http://127.0.0.1:8080/healthz
```

Ouvrir l'URL publique et suivre l'assistant. Le premier compte est propriétaire.
Le volume `cloudware_data` contient `data/`, donc la base, les uploads et
éventuellement `master.key`.

### Mise à jour de l'image

```bash
git pull
docker compose build --pull
docker compose up -d
```

Les migrations SQLx s'appliquent au démarrage. Sauvegarder avant toute montée de
version.

## 3. Build natif

```bash
cd web
npm ci
npm run build
cd ..

cargo build --release -p cloudware-server
```

Le bundle `web/dist` est embarqué par `rust-embed` au moment de la compilation.
Copier uniquement le binaire sur le serveur :

```text
cloudware
data/          (vide au premier démarrage)
.env
```

Lancer avec un utilisateur dédié :

```bash
sudo useradd --system --home /opt/cloudware --shell /usr/sbin/nologin cloudware
sudo mkdir -p /opt/cloudware/data
sudo chown -R cloudware:cloudware /opt/cloudware
sudo -u cloudware env $(cat /opt/cloudware/.env | xargs) /opt/cloudware/cloudware
```

Service systemd minimal :

```ini
[Unit]
Description=CloudWare
After=network.target

[Service]
Type=simple
User=cloudware
WorkingDirectory=/opt/cloudware
EnvironmentFile=/opt/cloudware/.env
ExecStart=/opt/cloudware/cloudware
Restart=on-failure
RestartSec=3
NoNewPrivileges=true
PrivateTmp=true
ProtectSystem=strict
ProtectHome=true
ReadWritePaths=/opt/cloudware/data

[Install]
WantedBy=multi-user.target
```

```bash
sudo systemctl daemon-reload
sudo systemctl enable --now cloudware
sudo journalctl -u cloudware -f
```

## 4. Variables d'environnement

| Variable | Défaut | Notes |
| --- | --- | --- |
| `CW_BIND` | `0.0.0.0:8080` | Écoute HTTP interne. |
| `CW_PUBLIC_URL` | `http://localhost:8080` | URL externe exacte, sans slash final. |
| `CW_DATABASE_URL` | `sqlite://data/cloudware.db` | En Docker : `sqlite:///app/data/cloudware.db`. |
| `CW_DATA_DIR` | `data` | Uploads, clé générée, base par défaut. |
| `CW_MASTER_KEY` | auto | 32 octets base64. Prioritaire sur `master.key`. |
| `CW_SECURE_COOKIES` | selon HTTPS | `true` en production. |
| `CW_TRUST_PROXY` | `false` | `true` uniquement derrière un proxy maîtrisé. |
| `CW_CAPTCHA_SEND_IP` | `false` | Envoyer l'IP au captcha (désactivé par défaut). |
| `CW_STORE_IP_HASHES` | `true` | `false` = aucune empreinte IP persistée. |
| `CW_ALLOW_PRIVATE_WEBHOOKS` | `false` | Autoriser les cibles webhook privées/loopback. |
| `CW_DOMAIN_CNAME_TARGET` | vide | Cible CNAME proxy affichée pour les domaines custom. |
| `CW_CORS_ORIGINS` | `http://localhost:5173` | En production same-origin, laisser par défaut ou restreindre. |
| `RUST_LOG` | `info` | Éviter `trace` en production. |

## 5. Reverse proxy

### Caddy (TLS automatique)

```caddyfile
cloud.example.com {
    encode zstd gzip
    request_body {
        max_size 64MB
    }
    reverse_proxy 127.0.0.1:8080
}
```

Caddy transmet `X-Forwarded-For`. Mettre `CW_TRUST_PROXY=true`.

### Nginx

```nginx
server {
    listen 443 ssl http2;
    server_name cloud.example.com;

    ssl_certificate     /etc/letsencrypt/live/cloud.example.com/fullchain.pem;
    ssl_certificate_key /etc/letsencrypt/live/cloud.example.com/privkey.pem;

    client_max_body_size 64m;

    location / {
        proxy_pass http://127.0.0.1:8080;
        proxy_http_version 1.1;
        proxy_set_header Host $host;
        proxy_set_header X-Real-IP $remote_addr;
        proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
        proxy_set_header X-Forwarded-Proto $scheme;
        proxy_read_timeout 120s;
    }
}

server {
    listen 80;
    server_name cloud.example.com;
    return 301 https://$host$request_uri;
}
```

Si Cloudflare ou un autre CDN est devant, vérifier la chaîne d'IP et la
configuration `CW_TRUST_PROXY`. Ne jamais faire confiance à `X-Forwarded-For` si
le port 8080 est directement accessible.

## 6. Premier lancement et Stripe

1. Créer le propriétaire via l'assistant.
2. *Configuration* → identité, support, devise, couleur.
3. Coller `pk_live_…`, `sk_live_…`, puis enregistrer.
4. Dans Stripe → Developers → Webhooks, ajouter :
   `https://cloud.example.com/api/public/payments/stripe/{store_id}`.
5. Événement : `checkout.session.completed`.
6. Coller le `whsec_…` dans *Configuration*.
7. Faire un achat test (mode test recommandé d'abord).

L'URL exacte du webhook est affichée dans la console, avec un bouton de copie.

## 7. Sauvegarde

### Ce qu'il faut sauvegarder

- `data/cloudware.db` (+ `-wal` et `-shm` si copie à chaud) ;
- `data/uploads/` ;
- `data/master.key` **si** `CW_MASTER_KEY` n'est pas utilisée ;
- `.env` (sans le committer).

### Méthode cohérente à chaud

SQLite en WAL :

```bash
sqlite3 data/cloudware.db ".backup '/backup/cloudware-$(date +%F).db'"
tar -czf /backup/uploads-$(date +%F).tgz data/uploads
```

Ou arrêter brièvement le service puis copier `data/` :

```bash
docker compose stop cloudware
tar -czf /backup/cloudware-$(date +%F).tgz data
docker compose start cloudware
```

### Restauration

```bash
docker compose down
mv data data.broken
tar -xzf /backup/cloudware-YYYY-MM-DD.tgz
# vérifier permissions et présence de master.key
docker compose up -d
curl -fsS http://127.0.0.1:8080/healthz
```

**Tester la restauration** sur une instance de test au moins une fois. Une
sauvegarde non testée n'est pas une sauvegarde.

## 8. Supervision

- Liveness : `GET /healthz` ou `/api/health`.
- Logs : `docker compose logs -f cloudware`, JSON possible via tracing.
- Surveiller : taille de `data/`, espace disque, erreurs 5xx, échecs de webhooks,
  latence du checkout.
- Les webhooks en échec sont visibles dans *Développeurs → Livraisons*.
- Les actions sensibles sont dans le journal d'audit.

Exemple de healthcheck Docker déjà inclus dans le `Dockerfile` et
`docker-compose.yml`.

## 9. Mise à jour et migration

1. Sauvegarder base, uploads et clé.
2. Lire les notes de version et les migrations.
3. `docker compose build --pull && docker compose up -d`.
4. Vérifier `/healthz` et les logs.
5. Tester une connexion, un produit, un checkout en mode test.

Ne jamais éditer une migration déjà appliquée. En cas d'échec, restaurer la
sauvegarde correspondant à la version précédente.

## 10. Dépannage

| Symptôme | Cause probable | Solution |
| --- | --- | --- |
| `database is locked` | Écriture pool pendant une transaction, ou deux instances sur le même fichier. | Une seule instance, utiliser la transaction, redémarrer. |
| 401 CSRF | Header absent ou session expirée. | Recharger `/auth/me`, renvoyer `X-CSRF-Token`. |
| Cookie absent | HTTPS sans `CW_SECURE_COOKIES`, ou `CW_PUBLIC_URL` incorrect. | Aligner URL, proxy et variable. |
| 413 upload | Corps > 64 Mo ou fichier > 50 Mo. | Ajuster la limite proxy et la taille. |
| Stripe indisponible | Clé absente/invalide ou webhook non configuré. | Vérifier console et dashboard Stripe. |
| Webhook échoue | Signature, URL, timeout, 5xx. | Consulter le journal, tester l'endpoint. |
| Secrets illisibles | `master.key` perdu ou changé. | Restaurer la clé sauvegardée ; sinon irrécupérable. |
| UI en placeholder | Le binaire a été compilé sans `web/dist`. | `cd web && npm run build`, puis recompiler le serveur. |
| Conteneur unhealthy | Port, bind ou base inaccessible. | `docker compose logs`, vérifier `CW_BIND` et permissions `data/`. |

## 11. Montée en charge

- Un seul conteneur par base SQLite. Ne pas lancer deux réplicas sur le même
  volume.
- Augmenter CPU/RAM avant de changer d'architecture.
- Servir les assets via un CDN si nécessaire, sans proxyfier les cookies.
- Pour plusieurs nœuds : PostgreSQL, stockage objet et queue distribuée requis.
  Ce n'est pas supporté en v0.1.
- Réduire la rétention des événements storefront et des logs si la base grossit.

## 12. Checklist de mise en production

- [ ] HTTPS et redirection HTTP → HTTPS.
- [ ] `CW_PUBLIC_URL` exacte en HTTPS.
- [ ] `CW_SECURE_COOKIES=true`.
- [ ] `CW_MASTER_KEY` générée et sauvegardée hors serveur.
- [ ] `data/` permissions restreintes.
- [ ] Stripe testé, webhook signé configuré.
- [ ] Un produit de test acheté et livré.
- [ ] Une licence activée, heartbeat, bannissement testés.
- [ ] Sauvegarde et restauration testées.
- [ ] Supervision `/healthz` en place (le endpoint vérifie SQLite et renvoie 503 si la base est indisponible).
- [ ] Logs sans secrets.
- [ ] Accès SSH durci, pare-feu actif.
