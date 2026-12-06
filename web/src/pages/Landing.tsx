import { Link } from "react-router-dom";
import {
  ArrowRight,
  BarChart3,
  Boxes,
  Check,
  Code2,
  CreditCard,
  Database,
  Download,
  ExternalLink,
  Fingerprint,
  Globe2,
  KeyRound,
  Layers,
  LockKeyhole,
  Package,
  Server,
  ShieldCheck,
  Sparkles,
  Terminal,
  Truck,
  Webhook,
  Zap,
} from "lucide-react";
import { Logo, LogoMark } from "../components/Logo";
import { useAuth } from "../lib/auth";
import { cn } from "../lib/utils";

const FEATURES = [
  {
    icon: Package,
    title: "Commerce numérique complet",
    body: "Produits, variantes, stocks, coupons, remboursements, clients et checkout idempotent. Pensé pour les fichiers, clés et accès instantanés.",
    tag: "Storefront inclus",
  },
  {
    icon: CreditCard,
    title: "Paiements sans intermédiaire",
    body: "Stripe natif et paiements manuels (virement, crypto, instructions personnalisées). Webhooks signés, zéro commission CloudWare.",
    tag: "0 % de frais",
  },
  {
    icon: Truck,
    title: "Livraison automatique",
    body: "Pools de clés, licences générées, fichiers protégés avec expiration et quotas, contenu statique ou fulfillment webhook dynamique.",
    tag: "5 modes",
  },
  {
    icon: KeyRound,
    title: "Licensing de niveau produit",
    body: "Applications, clés HWID, heartbeat kill-switch, essais, resets de device, OTA, variables distantes et certificats Ed25519.",
    tag: "Ed25519",
  },
  {
    icon: ShieldCheck,
    title: "Sécurité sérieuse",
    body: "Argon2id, chiffrement AES-256-GCM au repos, sessions HttpOnly, CSRF, rate limiting, scopes API et journal d'audit.",
    tag: "Self-hosted",
  },
  {
    icon: Code2,
    title: "API, MCP et SDK",
    body: "REST complet, clés API à portée limitée, 16 outils MCP pour vos agents et SDK Rust avec vérification hors ligne.",
    tag: "MCP natif",
  },
];

const PARITY = [
  ["Boutique & checkout", "SellAuth", "Komerza", "SellPop", "Inclus"],
  ["Licences logicielles", "PWFAuth", "KeyAuth", "—", "Inclus + Ed25519"],
  ["HWID & kill-switch", "PWFAuth", "KeyAuth", "—", "Inclus"],
  ["Paiements Stripe", "SellAuth", "Komerza", "SellPop", "Inclus"],
  ["Coupons & analytics", "SellAuth", "Komerza", "SellPop", "Inclus"],
  ["API REST scoped", "SellAuth", "Komerza", "PWFAuth", "Inclus"],
  ["Serveur MCP", "SellAuth", "—", "—", "Inclus"],
  ["Self-host & source", "—", "—", "—", "AGPL-3.0"],
];

const SECURITY = [
  { label: "Argon2id", detail: "Hachage des mots de passe" },
  { label: "AES-256-GCM", detail: "Secrets replayables chiffrés" },
  { label: "Ed25519", detail: "Licences vérifiables offline" },
  { label: "HMAC-SHA256", detail: "Webhooks signés + anti-replay" },
  { label: "Scopes", detail: "Clés API au moindre privilège" },
  { label: "Audit", detail: "Chaque action traçable" },
];

export function Landing() {
  const { session, setupNeeded } = useAuth();
  const consolePath = session ? "/app" : setupNeeded ? "/setup" : "/login";

  return (
    <div className="relative min-h-screen overflow-hidden">
      <div className="grid-bg pointer-events-none absolute inset-x-0 top-0 h-[860px] opacity-80" />
      <div className="hero-glow pointer-events-none absolute -right-40 top-24 h-[520px] w-[520px] rounded-full opacity-60" />
      <div className="pointer-events-none absolute left-[8%] top-[520px] h-[360px] w-[360px] rounded-full bg-violet/10 blur-[120px]" />

      <header className="sticky top-0 z-50 border-b border-line/50 bg-ink/70 backdrop-blur-xl">
        <nav className="mx-auto flex h-[72px] max-w-7xl items-center justify-between px-5 lg:px-8">
          <Link to="/" className="flex items-center gap-2.5">
            <LogoMark size={32} />
            <span className="text-[17px] font-bold tracking-tight">
              Cloud<span className="text-neon">Ware</span>
            </span>
            <span className="ml-1 hidden rounded-full border border-line bg-panel px-2 py-0.5 text-[9px] font-bold uppercase tracking-[0.16em] text-muted sm:inline">
              Open source
            </span>
          </Link>
          <div className="hidden items-center gap-7 text-[13px] font-medium text-muted md:flex">
            <a href="#features" className="transition hover:text-mist">
              Fonctionnalités
            </a>
            <a href="#architecture" className="transition hover:text-mist">
              Architecture
            </a>
            <a href="#parity" className="transition hover:text-mist">
              Comparatif
            </a>
            <a href="#security" className="transition hover:text-mist">
              Sécurité
            </a>
          </div>
          <div className="flex items-center gap-2">
            <Link to={consolePath} className="btn btn-secondary btn-sm hidden sm:inline-flex">
              Console
              <ArrowRight size={13} />
            </Link>
            <Link to={consolePath} className="btn btn-primary btn-sm">
              {session ? "Ouvrir la console" : setupNeeded ? "Initialiser" : "Se connecter"}
            </Link>
          </div>
        </nav>
      </header>

      <main>
        {/* Hero */}
        <section className="relative mx-auto grid max-w-7xl items-center gap-14 px-5 pb-20 pt-16 sm:pt-24 lg:grid-cols-[1.05fr_0.95fr] lg:px-8 lg:pb-28">
          <div className="animate-rise">
            <div className="eyebrow">
              <span className="relative flex h-1.5 w-1.5">
                <span className="absolute inline-flex h-full w-full animate-ping rounded-full bg-neon opacity-60" />
                <span className="relative inline-flex h-1.5 w-1.5 rounded-full bg-neon" />
              </span>
              Rust · AGPL-3.0 · self-hosted
            </div>
            <h1 className="mt-6 text-4xl font-bold leading-[1.06] tracking-[-0.035em] text-mist sm:text-6xl lg:text-[64px]">
              Vendez.
              <br />
              Licencez.
              <br />
              <span className="glow-text">Restez propriétaire.</span>
            </h1>
            <p className="mt-6 max-w-xl text-[15px] leading-relaxed text-muted sm:text-base">
              CloudWare réunit ce que SellAuth, Komerza, SellPop, PWFAuth et
              KeyAuth vendent séparément : une boutique numérique, un checkout,
              un système de licences et une API pour agents. Dans un seul
              serveur que vous hébergez.
            </p>
            <div className="mt-8 flex flex-col gap-3 sm:flex-row">
              <Link to={consolePath} className="btn btn-primary px-5 py-3 text-[15px]">
                {session ? "Entrer dans la console" : "Déployer CloudWare"}
                <ArrowRight size={17} />
              </Link>
              <a
                href="#architecture"
                className="btn btn-secondary px-5 py-3 text-[15px]"
              >
                <Terminal size={16} />
                Voir l'architecture
              </a>
            </div>
            <div className="mt-7 flex flex-wrap items-center gap-x-5 gap-y-2 text-[11px] text-faint">
              <span className="flex items-center gap-1.5">
                <Check size={12} className="text-lime" /> 0 % de commission
              </span>
              <span className="flex items-center gap-1.5">
                <Check size={12} className="text-lime" /> Un binaire Rust
              </span>
              <span className="flex items-center gap-1.5">
                <Check size={12} className="text-lime" /> Aucune télémétrie
              </span>
            </div>

            <div className="mt-10">
              <p className="text-[10px] font-bold uppercase tracking-[0.22em] text-faint">
                Remplace cinq abonnements
              </p>
              <div className="mt-3 flex flex-wrap gap-2">
                {["SellAuth", "Komerza", "SellPop", "PWFAuth", "KeyAuth"].map((name) => (
                  <span
                    key={name}
                    className="rounded-lg border border-line bg-panel/60 px-2.5 py-1.5 text-[11px] font-semibold text-muted"
                  >
                    {name}
                  </span>
                ))}
                <span className="rounded-lg border border-neon/25 bg-neon/10 px-2.5 py-1.5 text-[11px] font-bold text-neon">
                  CloudWare
                </span>
              </div>
            </div>
          </div>

          {/* Product mock */}
          <div className="relative animate-rise [animation-delay:120ms]">
            <div className="card overflow-hidden p-0 shadow-[0_40px_120px_-50px_rgba(34,211,238,0.35)]">
              <div className="flex items-center justify-between border-b border-line/70 bg-panel-2/70 px-4 py-3">
                <div className="flex items-center gap-1.5">
                  <span className="h-2 w-2 rounded-full bg-rose/70" />
                  <span className="h-2 w-2 rounded-full bg-amber/70" />
                  <span className="h-2 w-2 rounded-full bg-lime/70" />
                </div>
                <span className="font-mono text-[10px] text-faint">
                  cloud.example.com / license
                </span>
                <span className="flex items-center gap-1 text-[9px] font-bold uppercase tracking-widest text-lime">
                  <span className="h-1.5 w-1.5 rounded-full bg-lime" /> live
                </span>
              </div>
              <div className="space-y-4 p-5">
                <div className="rounded-xl border border-line bg-ink/75 p-4 font-mono text-[10.5px] leading-relaxed">
                  <p className="text-faint">
                    <span className="text-lime">POST</span> /api/v1/client/apps/app_nova/activate
                  </p>
                  <p className="mt-1 text-faint">
                    <span className="text-violet">X-App-Secret</span>: cwa_••••••••
                  </p>
                  <p className="mt-3 text-mist/90">{"{"}</p>
                  <p className="pl-3 text-cyan-200">
                    "license_key": <span className="text-amber">"NOVA7-K4M9P-..."</span>,
                  </p>
                  <p className="pl-3 text-cyan-200">
                    "hwid": <span className="text-amber">"b7d1...f93a"</span>
                  </p>
                  <p className="text-mist/90">{"}"}</p>
                  <div className="my-3 h-px bg-line" />
                  <p className="text-faint">
                    <span className="text-lime">200 OK</span> · cloudware/v1
                  </p>
                  <p className="mt-2 text-mist/90">{"{"}</p>
                  <p className="pl-3 text-cyan-200">
                    "status": <span className="text-amber">"active"</span>,
                  </p>
                  <p className="pl-3 text-cyan-200">
                    "expires_at": <span className="text-amber">"2027-12-05T..."</span>,
                  </p>
                  <p className="pl-3 text-cyan-200">
                    "signature": <span className="text-lime">"ed25519:9f2c..."</span>
                  </p>
                  <p className="text-mist/90">{"}"}</p>
                </div>

                <div className="rounded-xl border border-neon/20 bg-gradient-to-br from-neon/10 via-panel-2 to-violet/10 p-4">
                  <div className="flex items-start justify-between">
                    <div>
                      <p className="text-[9px] font-bold uppercase tracking-[0.2em] text-neon">
                        Nova Desktop · Pro
                      </p>
                      <p className="mt-1.5 font-mono text-[15px] font-semibold tracking-wider text-mist">
                        NOVA7-K4M9P-••••
                      </p>
                    </div>
                    <span className="badge border-lime/25 bg-lime/10 text-lime">Active</span>
                  </div>
                  <div className="mt-4 grid grid-cols-3 gap-2 text-center">
                    {[
                      ["Device", "1 / 1"],
                      ["Expire", "365 j"],
                      ["Plan", "Pro"],
                    ].map(([label, value]) => (
                      <div key={label} className="rounded-lg border border-line/70 bg-ink/30 py-2">
                        <p className="text-[8px] uppercase tracking-wider text-faint">{label}</p>
                        <p className="mt-0.5 text-[11px] font-semibold text-mist">{value}</p>
                      </div>
                    ))}
                  </div>
                </div>
              </div>
            </div>
            <div className="absolute -left-5 top-24 hidden rounded-xl border border-line bg-panel px-3 py-2 shadow-xl sm:flex sm:items-center sm:gap-2">
              <Fingerprint size={15} className="text-neon" />
              <div>
                <p className="text-[9px] font-bold uppercase tracking-wider text-faint">Signature</p>
                <p className="text-[11px] font-semibold text-mist">Ed25519 vérifiée</p>
              </div>
            </div>
            <div className="absolute -bottom-4 right-4 hidden rounded-xl border border-line bg-panel px-3.5 py-2.5 shadow-xl sm:flex sm:items-center sm:gap-2">
              <Sparkles size={15} className="text-violet" />
              <div>
                <p className="text-[9px] font-bold uppercase tracking-wider text-faint">Agent-ready</p>
                <p className="text-[11px] font-semibold text-mist">16 outils MCP</p>
              </div>
            </div>
          </div>
        </section>

        {/* Stats */}
        <section className="border-y border-line/60 bg-panel/25">
          <div className="mx-auto grid max-w-7xl grid-cols-2 divide-x divide-line/60 px-5 sm:grid-cols-4 lg:px-8">
            {[
              ["0 %", "commission plateforme"],
              ["5 → 1", "outils remplacés"],
              ["Ed25519", "licences inviolables"],
              ["∞", "boutiques & apps"],
            ].map(([value, label]) => (
              <div key={label} className="px-4 py-7 text-center first:pl-0 last:pr-0 sm:py-9">
                <p className="text-2xl font-bold tracking-tight text-mist sm:text-3xl">{value}</p>
                <p className="mt-1 text-[10px] uppercase tracking-[0.14em] text-faint">{label}</p>
              </div>
            ))}
          </div>
        </section>

        {/* Features */}
        <section id="features" className="mx-auto max-w-7xl px-5 py-20 lg:px-8 lg:py-28">
          <div className="max-w-2xl">
            <p className="eyebrow">
              <Boxes size={12} /> La plateforme complète
            </p>
            <h2 className="mt-5 text-3xl font-bold tracking-tight text-mist sm:text-4xl">
              Tout ce qu'il faut pour encaisser,
              <br className="hidden sm:block" /> livrer et protéger.
            </h2>
            <p className="mt-4 text-sm leading-relaxed text-muted">
              Pas un assemblage de plugins. Un produit cohérent, avec un modèle de
              données unique, une API unique et un journal d'audit unique.
            </p>
          </div>

          <div className="mt-12 grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
            {FEATURES.map(({ icon: Icon, title, body, tag }) => (
              <article key={title} className="card card-hover group p-6">
                <div className="flex items-start justify-between">
                  <div className="flex h-10 w-10 items-center justify-center rounded-xl border border-line bg-panel-2 text-neon transition group-hover:border-neon/30 group-hover:bg-neon/10">
                    <Icon size={19} strokeWidth={1.8} />
                  </div>
                  <span className="rounded-full border border-line bg-ink/40 px-2 py-1 text-[9px] font-bold uppercase tracking-wider text-faint">
                    {tag}
                  </span>
                </div>
                <h3 className="mt-5 text-[15px] font-bold text-mist">{title}</h3>
                <p className="mt-2 text-[13px] leading-relaxed text-muted">{body}</p>
              </article>
            ))}
          </div>
        </section>

        {/* Architecture */}
        <section id="architecture" className="relative border-y border-line/60 bg-panel/25">
          <div className="mx-auto grid max-w-7xl gap-14 px-5 py-20 lg:grid-cols-2 lg:px-8 lg:py-28">
            <div>
              <p className="eyebrow">
                <Layers size={12} /> Architecture
              </p>
              <h2 className="mt-5 text-3xl font-bold tracking-tight text-mist sm:text-4xl">
                Un serveur.
                <br />
                Zéro dépendance à un SaaS.
              </h2>
              <p className="mt-4 max-w-lg text-sm leading-relaxed text-muted">
                Le backend Rust expose le commerce, les licences et le MCP depuis
                le même processus. SQLite en WAL suffit pour des dizaines de
                milliers de commandes ; les secrets sensibles sont chiffrés avec
                votre clé maîtresse.
              </p>

              <div className="mt-8 space-y-3">
                {[
                  {
                    icon: Globe2,
                    title: "Console React 19",
                    body: "Vite 7, TanStack Query, Tailwind 4. Servie par le même binaire.",
                  },
                  {
                    icon: Server,
                    title: "API Axum / Tokio",
                    body: "REST, sessions, scopes, CSRF, rate limiting et webhooks signés.",
                  },
                  {
                    icon: Database,
                    title: "SQLite + coffre AES-256-GCM",
                    body: "Un fichier sauvegardable, des secrets chiffrés, zéro base externe.",
                  },
                  {
                    icon: Download,
                    title: "SDK clients",
                    body: "Rust prêt à l'emploi. REST documenté pour tous les autres langages.",
                  },
                ].map(({ icon: Icon, title, body }) => (
                  <div key={title} className="flex gap-3">
                    <div className="flex h-9 w-9 shrink-0 items-center justify-center rounded-lg border border-line bg-panel text-neon">
                      <Icon size={16} />
                    </div>
                    <div>
                      <p className="text-sm font-semibold text-mist">{title}</p>
                      <p className="mt-0.5 text-xs leading-relaxed text-muted">{body}</p>
                    </div>
                  </div>
                ))}
              </div>
            </div>

            <div className="space-y-4">
              <div className="card overflow-hidden">
                <div className="flex items-center gap-2 border-b border-line/70 px-4 py-3 text-[11px] text-muted">
                  <Terminal size={13} className="text-neon" />
                  <span>Déploiement</span>
                  <span className="ml-auto font-mono text-[10px] text-faint">docker compose</span>
                </div>
                <pre className="overflow-x-auto p-5 font-mono text-[11.5px] leading-[1.9] text-cyan-100/90">
                  <code>
                    <span className="text-faint"># 1. cloner et configurer</span>
                    {"\n"}
                    <span className="text-lime">git</span> clone https://github.com/cloudware-dev/cloudware
                    {"\n"}
                    <span className="text-lime">cp</span> .env.example .env
                    {"\n\n"}
                    <span className="text-faint"># 2. clé maîtresse (sauvegardez-la)</span>
                    {"\n"}
                    <span className="text-lime">openssl</span> rand -base64 32
                    {"\n\n"}
                    <span className="text-faint"># 3. lancer</span>
                    {"\n"}
                    <span className="text-lime">docker</span> compose up -d
                    {"\n\n"}
                    <span className="text-faint"># → http://localhost:8080</span>
                  </code>
                </pre>
              </div>

              <div className="card overflow-hidden">
                <div className="flex items-center gap-2 border-b border-line/70 px-4 py-3 text-[11px] text-muted">
                  <Code2 size={13} className="text-violet" />
                  <span>Vérification offline</span>
                  <span className="ml-auto font-mono text-[10px] text-faint">cloudware-sdk</span>
                </div>
                <pre className="overflow-x-auto p-5 font-mono text-[11.5px] leading-[1.9] text-cyan-100/90">
                  <code>
                    <span className="text-violet">let</span> client = CloudWareClient::new(
                    {"\n  "}
                    <span className="text-amber">"https://cloud.example.com"</span>,
                    {"\n  "}
                    <span className="text-amber">"app_id"</span>, <span className="text-amber">"cwa_secret"</span>);
                    {"\n\n"}
                    <span className="text-violet">let</span> activation = client
                    {"\n  "}.activate(key, hwid).<span className="text-violet">await</span>?;
                    {"\n\n"}
                    <span className="text-faint">// signature Ed25519, expiration incluse</span>
                    {"\n"}activation.verify(&client, Utc::now())?;
                  </code>
                </pre>
              </div>

              <div className="grid grid-cols-2 gap-4">
                <div className="card p-4">
                  <LockKeyhole size={17} className="text-lime" />
                  <p className="mt-3 text-sm font-bold text-mist">Vos clés</p>
                  <p className="mt-1 text-[11px] leading-relaxed text-muted">
                    Générées localement, chiffrées, jamais envoyées.
                  </p>
                </div>
                <div className="card p-4">
                  <Webhook size={17} className="text-neon" />
                  <p className="mt-3 text-sm font-bold text-mist">Vos événements</p>
                  <p className="mt-1 text-[11px] leading-relaxed text-muted">
                    HMAC, retries exponentiels, journal complet.
                  </p>
                </div>
              </div>
            </div>
          </div>
        </section>

        {/* Parity */}
        <section id="parity" className="mx-auto max-w-7xl px-5 py-20 lg:px-8 lg:py-28">
          <div className="flex flex-col justify-between gap-6 sm:flex-row sm:items-end">
            <div className="max-w-2xl">
              <p className="eyebrow">
                <Zap size={12} /> Sans compromis
              </p>
              <h2 className="mt-5 text-3xl font-bold tracking-tight text-mist sm:text-4xl">
                La parité, sans la dépendance.
              </h2>
              <p className="mt-4 text-sm leading-relaxed text-muted">
                Les plateformes fermées vous louent leurs fonctionnalités et
                gardent vos clients. CloudWare vous donne le même socle, en
                open source, sur votre infrastructure.
              </p>
            </div>
            <Link to={consolePath} className="btn btn-secondary shrink-0">
              Essayer la console <ArrowRight size={15} />
            </Link>
          </div>

          <div className="card mt-10 overflow-hidden p-0">
            <div className="table-wrap">
              <table className="table">
                <thead>
                  <tr>
                    <th>Capacité</th>
                    <th className="whitespace-nowrap">Références SaaS</th>
                    <th className="text-right">CloudWare</th>
                  </tr>
                </thead>
                <tbody>
                  {PARITY.map(([capability, a, b, c, cloud]) => (
                    <tr key={capability}>
                      <td className="font-medium text-mist">{capability}</td>
                      <td className="text-xs text-faint">
                        {[a, b, c].filter((entry) => entry !== "—").join(" · ")}
                      </td>
                      <td className="text-right">
                        <span className="inline-flex items-center gap-1.5 text-xs font-semibold text-lime">
                          <Check size={13} />
                          {cloud}
                        </span>
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </div>
        </section>

        {/* Security */}
        <section id="security" className="border-y border-line/60 bg-panel/25">
          <div className="mx-auto grid max-w-7xl gap-12 px-5 py-20 lg:grid-cols-[0.9fr_1.1fr] lg:px-8 lg:py-24">
            <div>
              <p className="eyebrow">
                <ShieldCheck size={12} /> Sécurité by design
              </p>
              <h2 className="mt-5 text-3xl font-bold tracking-tight text-mist">
                Une licence volée
                <br />
                ne vaut rien.
              </h2>
              <p className="mt-4 max-w-md text-sm leading-relaxed text-muted">
                Chaque activation produit un certificat signé par votre serveur.
                Le client vérifie la signature Ed25519 et l'expiration localement ;
                le heartbeat ferme l'application en quelques secondes après une
                révocation.
              </p>
              <div className="mt-7 flex flex-wrap gap-2">
                {["HWID binding", "Kill switch", "Offline verify", "Replay-proof"].map((tag) => (
                  <span key={tag} className="badge border-line bg-panel text-muted">
                    {tag}
                  </span>
                ))}
              </div>
            </div>
            <div className="grid gap-3 sm:grid-cols-2">
              {SECURITY.map(({ label, detail }) => (
                <div key={label} className="rounded-xl border border-line bg-panel/60 p-4">
                  <p className="font-mono text-xs font-semibold text-neon">{label}</p>
                  <p className="mt-1.5 text-xs text-muted">{detail}</p>
                </div>
              ))}
            </div>
          </div>
        </section>

        {/* CTA */}
        <section className="mx-auto max-w-7xl px-5 py-20 lg:px-8 lg:py-28">
          <div className="relative overflow-hidden rounded-[28px] border border-neon/20 bg-gradient-to-br from-panel-2 via-panel to-violet/10 px-6 py-14 text-center sm:px-12">
            <div className="hero-glow pointer-events-none absolute left-1/2 top-0 h-64 w-96 -translate-x-1/2 opacity-70" />
            <LogoMark size={44} className="relative mx-auto" />
            <h2 className="relative mt-6 text-3xl font-bold tracking-tight text-mist sm:text-4xl">
              Reprenez la main sur votre commerce.
            </h2>
            <p className="relative mx-auto mt-4 max-w-xl text-sm leading-relaxed text-muted">
              Installez CloudWare en quelques minutes. Importez vos clés,
              connectez Stripe, et servez vos clients depuis votre propre nom de domaine.
            </p>
            <div className="relative mt-8 flex flex-col justify-center gap-3 sm:flex-row">
              <Link to={consolePath} className="btn btn-primary px-6 py-3">
                {session ? "Ouvrir la console" : setupNeeded ? "Initialiser l'instance" : "Se connecter"}
                <ArrowRight size={16} />
              </Link>
              <a
                href="https://github.com/cloudware-dev/cloudware"
                target="_blank"
                rel="noreferrer"
                className="btn btn-secondary px-6 py-3"
              >
                <Code2 size={16} />
                Code source
              </a>
            </div>
          </div>
        </section>
      </main>

      <footer className="border-t border-line/60">
        <div className="mx-auto flex max-w-7xl flex-col justify-between gap-8 px-5 py-10 sm:flex-row lg:px-8">
          <div>
            <Logo />
            <p className="mt-3 max-w-xs text-xs leading-relaxed text-faint">
              Commerce numérique et licensing logiciel, open source, sans
              commission ni télémétrie.
            </p>
          </div>
          <div className="flex flex-wrap gap-12 text-xs">
            <div>
              <p className="mb-3 font-semibold text-mist">Produit</p>
              <div className="space-y-2 text-faint">
                <a href="#features" className="block hover:text-neon">Fonctionnalités</a>
                <a href="#architecture" className="block hover:text-neon">Architecture</a>
                <a href="#security" className="block hover:text-neon">Sécurité</a>
              </div>
            </div>
            <div>
              <p className="mb-3 font-semibold text-mist">Développeurs</p>
              <div className="space-y-2 text-faint">
                <Link to="/app/developers" className="block hover:text-neon">API & MCP</Link>
                <a href="/api/v1/public/signing-keys" className="block hover:text-neon">Clés de signature</a>
                <a href="/healthz" className="block hover:text-neon">Statut</a>
              </div>
            </div>
            <div>
              <p className="mb-3 font-semibold text-mist">Open source</p>
              <div className="space-y-2 text-faint">
                <a
                  href="https://github.com/cloudware-dev/cloudware"
                  target="_blank"
                  rel="noreferrer"
                  className="flex items-center gap-1 hover:text-neon"
                >
                  GitHub <ExternalLink size={10} />
                </a>
                <span className="block">AGPL-3.0-only</span>
                <span className="block">Rust · React</span>
              </div>
            </div>
          </div>
        </div>
        <div className="border-t border-line/50 px-5 py-5 lg:px-8">
          <div className="mx-auto flex max-w-7xl flex-col justify-between gap-2 text-[10px] text-faint sm:flex-row">
            <span>© {new Date().getFullYear()} CloudWare. Fait pour être hébergé chez vous.</span>
            <span className="flex items-center gap-1.5">
              <LockKeyhole size={10} /> Aucun tracker. Aucun cookie marketing.
            </span>
          </div>
        </div>
      </footer>
    </div>
  );
}

export const LandingIcons = {
  BarChart3,
  Fingerprint,
  KeyRound,
  Sparkles,
  Webhook,
  cn,
};
