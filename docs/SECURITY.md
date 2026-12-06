# Sécurité

## 1. Principes

CloudWare part du principe que le serveur peut être exposé à Internet et que les
données qu'il contient ont de la valeur : clés de licence, revenus, secrets
Stripe, accès aux logiciels des clients. La sécurité repose sur la défense en
profondeur, le moindre privilège et la traçabilité.

Trois invariants :

1. **Aucun secret en clair dans la base, les logs ou les réponses.**
2. **Aucune action sur une ressource sans autorisation vérifiée.**
3. **Aucune livraison ou licence ne peut être dupliquée par une requête rejouée.**

## 2. Actifs protégés

| Actif | Risque principal | Protection |
| --- | --- | --- |
| Mot de passe propriétaire | Vol de compte | Argon2id, rate limit. |
| Cookie de session | Détournement | HttpOnly, SameSite, Secure, CSRF. |
| Clés API | Accès automatisé | Hash, scopes, révocation, expiration. |
| Clés Stripe | Fraude financière | AES-256-GCM, jamais renvoyées. |
| Clés de licence | Revente/partage | Chiffrement, hash, HWID, heartbeat. |
| Secrets d'application | Usurpation du client | Hash, affichage unique, rotation. |
| Secrets webhook | Faux événements | HMAC, anti-replay, rotation. |
| Fichiers produits | Piratage | Liens signés, quota, expiration. |
| Données clients | Vie privée | Pas de vente, pas de tracker, accès minimal. |
| Clé maîtresse | Compromission totale des secrets | Hors base, sauvegarde séparée. |

## 3. Modèle de menace

### Adversaires considérés

- **Visiteur opportuniste** : scanne les routes, tente d'accéder aux fichiers ou
  aux commandes d'autrui.
- **Acheteur malveillant** : tente de réutiliser un coupon, de contourner le
  stock, de partager un token de commande, de revendre une licence.
- **Détenteur d'une clé API volée** : tente d'élargir son accès.
- **Utilisateur de logiciel licencié** : modifie le binaire, rejoue le heartbeat,
  change de machine.
- **Attaquant avec accès au serveur** : cherche la clé maîtresse, les uploads, les
  secrets.
- **Fournisseur compromis** : Stripe, reverse proxy, hébergeur.

### Hors modèle

- Attaquant capable d'exécuter du code arbitraire sur le serveur et de lire la
  mémoire : la clé maîtresse est alors accessible.
- Client dont le système d'exploitation est entièrement compromis.
- Déni de service volumétrique : doit être traité par l'hébergeur/CDN.
- Fuite physique du disque sans chiffrement disque.

## 4. Contrôles implémentés

### Authentification

- Argon2id avec sel aléatoire pour les mots de passe.
- Politique minimale : 10 caractères, deux familles de caractères.
- Rate limit login : 10/minute/IP ; setup : 5/5 minutes/IP.
- Session opaque, hash en base, cookie HttpOnly, SameSite=Lax.
- Rotation/révocation à la déconnexion.
- CSRF obligatoire pour les mutations par cookie.
- Comparaisons de secrets à temps constant lorsque nécessaire.

### Autorisation

- `authorize_store` sur chaque route de boutique : appartenance + scope.
- Une clé API ne peut pas gérer les utilisateurs, les clés API, ni sortir de sa
  boutique.
- Un token de commande ne donne accès qu'à une commande.
- Les outils MCP appliquent le scope de la clé, outil par outil.

### Cryptographie

- AES-256-GCM pour les secrets replayables, nonce aléatoire par valeur.
- HKDF-SHA256 pour dériver les clés de chiffrement.
- SHA-256 pour les jetons haute entropie et les HWID (avec poivre).
- Ed25519 pour les certificats de licence, `kid` inclus.
- HMAC-SHA256 pour les webhooks.

### Données

- SQLite WAL avec clés étrangères.
- Montants en cents entiers, pas de flottants.
- IDs UUID, dates UTC.
- Journal d'audit des actions sensibles.
- IP jamais stockées en clair : HMAC-SHA256 avec un poivre dérivé de la clé
  maîtresse. L'IP brute ne vit qu'en mémoire pour le rate limiting.
- Mode zéro rétention IP : `CW_STORE_IP_HASHES=false` n'écrit aucune empreinte
  dans `sessions`, `audit_logs`, `orders`, `app_devices` ou `app_sessions`.
  Au démarrage, les empreintes existantes et les entrées IP de la blacklist
  sont purgées. Les nouvelles règles IP sont refusées ; le rate limiting reste
  en mémoire.
- Les réponses `/api/*` et `/mcp` sont en `Cache-Control: no-store` et la
  déconnexion purge le cache navigateur via `Clear-Site-Data: "cache"`.
- Aucune télémétrie, aucun analytics distant, aucun cookie marketing. Les
  événements storefront sont agrégés localement sans identifiant visiteur.
- L'IP n'est pas envoyée au fournisseur de captcha par défaut ; elle ne l'est
  que si `CW_CAPTCHA_SEND_IP=true` est explicitement configuré.
- Les en-têtes proxy (`X-Forwarded-For`, `X-Real-IP`) sont parsés et validés
  comme adresses IP ; une valeur arbitraire ne peut pas polluer le rate limiting.

### Transport et en-têtes

- HTTPS attendu en production (reverse proxy).
- `Secure` sur les cookies si HTTPS.
- CSP restrictive, `frame-ancestors 'none'`, `X-Frame-Options: DENY`.
- `nosniff`, `Referrer-Policy: no-referrer`, `X-DNS-Prefetch-Control: off`,
  `Permissions-Policy` restrictive (capteurs, payment, interest-cohort et
  browsing-topics désactivés).
- CORS limité aux origines déclarées.
- Limite de corps 64 Mo, upload 50 Mo.
- Les spans HTTP ne journalisent pas les URLs : les tokens de commande et de
  support ne doivent jamais atterrir dans un collecteur de logs.

### Métier

- Prix, remise et total calculés côté serveur.
- Réservation conditionnelle du stock.
- Idempotence du checkout et du fulfillment.
- Blacklist e-mail/domaine/IP/pays.
- Refus des adresses e-mail jetables.
- Rate limits sur checkout et API client.
- Expiration des commandes en attente et des sessions.
- Révocation des sessions lors d'un bannissement.

### Confidentialité réseau et domaine custom

- Un enregistrement DNS public expose l'IP de l'origine, même si CloudWare ne
  la révèle jamais dans une réponse HTTP. Utiliser Cloudflare en proxy ou un
  reverse proxy devant l'origine, avec un pare-feu limité aux IP du proxy.
- La vérification de domaine résout l'hôte, refuse les adresses privées et
  épingle l'adresse publique validée dans le client HTTPS. Les redirections
  sont désactivées et la réponse est lue avec une limite de 4 Ko.
- `CW_DOMAIN_CNAME_TARGET` permet d'afficher une cible de proxy (par exemple
  `edge.example.com`) dans la console au lieu de l'IP ou du hostname d'origine.
- `CW_TRUST_PROXY=true` ne doit être activé que si le proxy écrase réellement
  les en-têtes de forward. Sur une instance exposée directement, un client
  pourrait sinon usurper son IP.
- `CW_PUBLIC_URL` doit être un hostname HTTPS, jamais une IP.
- Les prestataires activés voient inévitablement une partie de la requête : le
  navigateur du client est redirigé vers Stripe/PayPal/Mollie/Coinbase, et le
  SMTP voit les adresses des destinataires. Aucun pixel de suivi n'est ajouté
  aux e-mails et aucun appel n'est fait vers CloudWare.

## 5. Gestion des clés

### Clé maîtresse

- 32 octets aléatoires, base64.
- Source : `CW_MASTER_KEY` ou fichier `data/master.key`.
- Permissions recommandées : `0600`, propriétaire = utilisateur du service.
- **Sauvegarde séparée de la base.** Une copie compromise avec la base annule le
  bénéfice du chiffrement.
- Ne jamais la mettre dans une image Docker, un dépôt Git ou un log.
- La rotation de clé maîtresse n'est pas automatisée en v0.1. Prévoir un re-
  chiffrement hors ligne ou une procédure dédiée avant de changer la clé.

### Clés de signature Ed25519

- Générées au démarrage, conservées par le coffre/état serveur.
- Clé publique publiée sur `/api/public/signing-keys`.
- La rotation multi-clés n'est pas encore automatisée : ne pas supprimer une clé
  privée dont des certificats valides dépendent.

### Secrets d'application et webhooks

- Affichés une fois, hashés ou chiffrés ensuite.
- Rotation immédiate disponible dans la console/API.
- Une rotation invalide l'ancien secret instantanément.

### Clés API

- Affichées une fois, hashées SHA-256.
- Scopes minimaux, expiration optionnelle.
- Révocation immédiate ; audit de création et de révocation.

## 6. Sécurité du licensing

### Ce que le système garantit

- Un certificat non modifié et non expiré est vérifiable hors ligne.
- Une licence bannie ne peut plus obtenir de heartbeat valide.
- Une licence est limitée à un nombre de HWID.
- Un reset révoque les sessions existantes.
- Le secret d'application empêche un tiers de parler à l'API client.

### Ce qu'il ne peut pas garantir

- Un binaire client entièrement contrôlé par l'attaquant peut ignorer la
  vérification. Aucun système de licence côté client n'est inviolable.
- Un HWID peut être falsifié par un client modifié ou une VM.
- Le partage d'une session active peut fonctionner jusqu'au heartbeat suivant.

**Mitigations recommandées côté logiciel :** vérifier la signature à chaque
démarrage, appeler le heartbeat toutes les 30–60 s, quitter en cas d'erreur,
détecter les horloges incohérentes, obfusquer raisonnablement le binaire, ne pas
inclure de secret de signature.

## 7. Stripe

- Utiliser des clés restreintes si possible.
- Le webhook doit être configuré avec le secret de signature `whsec_...`.
- Vérifier la signature Stripe et l'idempotence avant tout fulfillment.
- Ne jamais faire confiance au montant ou à l'e-mail fourni par le client.
- Le remboursement logique CloudWare ne remplace pas le remboursement Stripe.
- Tester en mode test avant la production.

## 8. Webhooks sortants

- HTTPS obligatoire en production.
- Vérifier `t` (fenêtre 5 min) et `v1` en temps constant.
- Le secret ne doit jamais être loggé.
- Répondre 2xx rapidement ; traiter le payload de façon idempotente.
- Un endpoint compromis ne permet pas de forger des événements sans le secret.
- CloudWare résout l'hôte avant l'envoi et épingle l'adresse publique dans le
  client HTTP, avec redirections désactivées. Les cibles loopback, privées,
  link-local, CGNAT et réservées sont refusées. `CW_ALLOW_PRIVATE_WEBHOOKS=true`
  est requis pour un bot local de confiance ; ne l'activez pas par défaut.

## 9. Déploiement durci

Checklist minimale :

- [ ] HTTPS terminé par un reverse proxy de confiance.
- [ ] `CW_PUBLIC_URL` en HTTPS.
- [ ] `CW_SECURE_COOKIES=true`.
- [ ] `CW_TRUST_PROXY=true` **uniquement** derrière un proxy connu qui écrase XFF.
- [ ] `CW_CAPTCHA_SEND_IP=false` sauf besoin explicite de lier le captcha à l'IP.
- [ ] `CW_STORE_IP_HASHES=false` si aucune empreinte IP ne doit être conservée.
- [ ] `CW_ALLOW_PRIVATE_WEBHOOKS=false` sauf bot local explicitement voulu.
- [ ] `CW_DOMAIN_CNAME_TARGET` pointe vers un proxy si l'origine doit rester cachée.
- [ ] DNS du domaine custom proxifié (Cloudflare orange cloud) ou origine filtrée.
- [ ] `CW_CORS_ORIGINS` limité aux origines réellement utilisées.
- [ ] Conteneur non-root, `no-new-privileges`, capabilities supprimées.
- [ ] Volume `data/` avec permissions restreintes et sauvegarde chiffrée.
- [ ] Clé maîtresse sauvegardée hors du serveur.
- [ ] Firewall : seuls 80/443 exposés, pas la base ni le port interne.
- [ ] Mises à jour de l'OS et des dépendances suivies.
- [ ] Logs centralisés, sans secrets, avec rétention.
- [ ] `RUST_LOG` non réglé sur `trace` en production.
- [ ] Stripe en mode live uniquement après test complet.
- [ ] Test de restauration de sauvegarde effectué.
- [ ] Accès SSH par clé, pas de mot de passe.
- [ ] Utilisateur système dédié, pas root.

## 10. Réponse à incident

1. **Isoler** : couper l'exposition publique ou passer la boutique en pause.
2. **Préserver** : sauvegarder logs, base et état avant modification.
3. **Révoquer** : clés API, sessions console, secrets d'application, secrets
   webhook, licences compromises.
4. **Faire tourner** : secrets Stripe, clé maîtresse si compromise (avec
   re-chiffrement), secrets d'app.
5. **Informer** : clients concernés, selon les obligations légales.
6. **Corriger** : cause racine, test de non-régression, mise à jour de cette page.
7. **Revoir** : audit des accès, recherche d'autres traces.

Commandes utiles :

```bash
docker compose stop cloudware
cp -a data data.incident.$(date +%s)
# analyser les logs
docker compose logs --since 24h cloudware
```

## 11. Signalement

Pour une vulnérabilité, ne pas ouvrir d'issue publique contenant un exploit ou un
secret. Utiliser l'avis de sécurité privé du dépôt GitHub (onglet **Security**)
et fournir : version, scénario, impact, preuve de concept minimale. Un délai de
90 jours avant divulgation publique est souhaitable.

## 12. Limites connues v0.1

- Pas de 2FA ni de SSO.
- Un seul rôle propriétaire.
- Pas de chiffrement intégral de la base ni de chiffrement disque géré.
- Pas de rotation automatisée de la clé maîtresse ou de la clé de signature.
- Rate limiting en mémoire, par instance.
- Pas d'antivirus sur les fichiers uploadés.
- Pas de journal d'accès HTTP complet ; uniquement les traces et l'audit métier.
- Les secrets restent accessibles en mémoire au processus serveur.
- Une compromission root du serveur permet de lire les secrets déchiffrés.

Ces limites doivent être explicites dans toute offre commerciale ou audit.
