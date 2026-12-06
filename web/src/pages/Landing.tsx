import { useState, type ReactNode } from "react";
import { Link } from "react-router-dom";
import { motion, useReducedMotion } from "motion/react";
import {
  ArrowRight,
  ArrowUpRight,
  BarChart3,
  Check,
  ChevronRight,
  CircleDollarSign,
  Code2,
  Command,
  CreditCard,
  Database,
  Download,
  Fingerprint,
  Globe2,
  KeyRound,
  Layers,
  LockKeyhole,
  Package,
  Palette,
  Rocket,
  Server,
  ShieldCheck,
  Sparkles,
  Terminal,
  Truck,
  Webhook,
  Zap,
} from "lucide-react";
import { LogoMark } from "../components/Logo";
import { useAuth } from "../lib/auth";
import { cn } from "../lib/utils";

const MCP_TOOLS = 25;

const NAV = [
  ["#produit", "Produit"],
  ["#lancement", "Launch Center"],
  ["#personnalisation", "Personnalisation"],
  ["#comparatif", "Comparatif"],
  ["#mcp", "MCP"],
  ["#securite", "Sécurité"],
];

const FEATURES = [
  {
    icon: Package,
    title: "Commerce numérique complet",
    body: "Produits, variantes, stocks, coupons, clients, remboursements et checkout idempotent. Conçu pour les fichiers, clés et accès instantanés.",
    tag: "Storefront inclus",
  },
  {
    icon: CreditCard,
    title: "Paiements en direct",
    body: "Stripe natif, PayPal, Mollie, Coinbase ou instructions manuelles. Les fonds vont chez vous, jamais chez CloudWare.",
    tag: "0 % de commission",
  },
  {
    icon: Truck,
    title: "Livraison automatique",
    body: "Pools de clés, licences générées, fichiers protégés avec expiration et quotas, contenu statique ou fulfillment dynamique.",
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
    body: "Argon2id, AES-256-GCM au repos, sessions HttpOnly, CSRF, rate limiting, scopes API et journal d'audit complet.",
    tag: "Privacy-first",
  },
  {
    icon: Code2,
    title: "API, MCP et SDK",
    body: `REST complet, clés API à portée limitée, ${MCP_TOOLS} outils MCP pour vos agents et SDK Rust avec vérification hors ligne.`,
    tag: "Agents natifs",
  },
];

const SECURITY = [
  {
    icon: Fingerprint,
    title: "Identité & sessions",
    body: "Argon2id, cookies HttpOnly/SameSite/Secure, rotation CSRF et révocation de session immédiate.",
  },
  {
    icon: LockKeyhole,
    title: "Secrets chiffrés",
    body: "Clés de paiement, SMTP, intégrations et secrets d'application chiffrés avec AES-256-GCM.",
  },
  {
    icon: ShieldCheck,
    title: "Surface API verrouillée",
    body: "Scopes granulaires, rate limiting par IP, CORS explicite et réponses authentifiées en no-store.",
  },
  {
    icon: Database,
    title: "Données chez vous",
    body: "Une base SQLite, des exports, aucune télémétrie CloudWare. Votre infra reste votre infra.",
  },
];

const DEMO_THEMES = [
  {
    name: "Midnight",
    bg: "#060a12",
    surface: "#0d1524",
    text: "#f7fbff",
    muted: "#8ea0b8",
    accent: "#22d3ee",
    accent2: "#a78bfa",
  },
  {
    name: "Solar",
    bg: "#fffaf1",
    surface: "#ffffff",
    text: "#18130b",
    muted: "#756d5f",
    accent: "#f59e0b",
    accent2: "#ea580c",
  },
  {
    name: "Sakura",
    bg: "#170d14",
    surface: "#24111f",
    text: "#fff5fa",
    muted: "#c9a0b8",
    accent: "#fb7185",
    accent2: "#f0abfc",
  },
  {
    name: "Forest",
    bg: "#07120d",
    surface: "#0d2016",
    text: "#f3fff8",
    muted: "#93b8a4",
    accent: "#34d399",
    accent2: "#a3e635",
  },
];

const CUSTOMIZATION_POINTS = [
  { icon: Palette, title: "8 presets", body: "Midnight à Cyber" },
  { icon: Globe2, title: "Domaine", body: "CNAME et SSL" },
  { icon: Layers, title: "Composants", body: "Boutons & cartes" },
  { icon: Zap, title: "Aperçu live", body: "Sans rechargement" },
];

const COMPARISON: { feature: string; cloudware: string; saas: string; note?: string }[] = [
  { feature: "Hébergement", cloudware: "Chez vous, un binaire", saas: "Infrastructure du fournisseur" },
  { feature: "Code source", cloudware: "AGPL-3.0", saas: "Propriétaire" },
  { feature: "Commission par vente", cloudware: "0 %", saas: "Selon l'offre et le plan" },
  { feature: "Console dans le binaire", cloudware: "Incluse", saas: "Non applicable" },
  { feature: "Serveur MCP natif", cloudware: `${MCP_TOOLS} outils`, saas: "Rarement inclus" },
  { feature: "Licences, HWID, OTA", cloudware: "Inclus", saas: "Souvent une brique séparée" },
  { feature: "Personnalisation", cloudware: "Thème, logo, hero, CSS, domaine", saas: "Options du plan" },
  { feature: "Données clients", cloudware: "Votre SQLite", saas: "Hébergées chez le fournisseur" },
];

const FAQ = [
  {
    q: "CloudWare est-il vraiment gratuit ?",
    a: "Le logiciel est publié sous AGPL-3.0. Vous ne payez aucune commission à CloudWare : seuls comptent votre hébergement et les frais de votre processeur de paiement.",
  },
  {
    q: "Où vont les paiements ?",
    a: "Directement sur votre compte Stripe, PayPal, Mollie ou Coinbase. CloudWare orchestre le checkout et les webhooks, mais ne détient jamais les fonds.",
  },
  {
    q: "Le panel web est-il inclus dans l'exécutable ?",
    a: "Oui. Depuis la 0.1.3, le bundle React/Vite est compilé dans le binaire Rust avec rust-embed. Un seul fichier suffit à servir l'API, le MCP, la console et les storefronts.",
  },
  {
    q: "Puis-je migrer depuis SellAuth ou Sellix ?",
    a: "Oui. L'import normalise les catalogues SellAuth, Sellix, JSON et CSV avec aperçu, gestion des conflits et ré-import idempotent.",
  },
  {
    q: "Comment mes agents pilotent-ils la boutique ?",
    a: `Le serveur MCP expose ${MCP_TOOLS} outils scopés : catalogue, commandes, licences, thème, imports, analytics et audit de lancement. Une clé API est limitée à une boutique et à des permissions explicites.`,
  },
  {
    q: "Est-ce adapté à de gros volumes ?",
    a: "CloudWare est optimisé pour le self-hosting sérieux : SQLite en WAL, index ciblés, binaire natif et zéro dépendance à Redis. Pour des volumes extrêmes, une architecture Postgres peut être envisagée.",
  },
];

function Reveal({
  children,
  delay = 0,
  className,
}: {
  children: ReactNode;
  delay?: number;
  className?: string;
}) {
  const reduce = useReducedMotion();
  return (
    <motion.div
      className={className}
      initial={reduce ? false : { opacity: 0, y: 22 }}
      whileInView={{ opacity: 1, y: 0 }}
      viewport={{ once: true, margin: "-70px" }}
      transition={{ duration: 0.55, delay, ease: [0.22, 1, 0.36, 1] }}
    >
      {children}
    </motion.div>
  );
}

function SectionLabel({ children }: { children: ReactNode }) {
  return (
    <span className="inline-flex items-center gap-2 rounded-full border border-neon/20 bg-neon/[0.06] px-3 py-1 text-[10px] font-bold uppercase tracking-[0.18em] text-neon">
      <span className="h-1.5 w-1.5 rounded-full bg-neon shadow-[0_0_8px_rgba(34,211,238,0.8)]" />
      {children}
    </span>
  );
}

function DashboardMock() {
  const reduce = useReducedMotion();
  return (
    <div className="relative">
      <div className="absolute -inset-6 rounded-[36px] bg-gradient-to-br from-neon/15 via-violet/10 to-transparent blur-2xl" />
      <motion.div
        animate={reduce ? undefined : { y: [0, -8, 0] }}
        transition={{ duration: 7, repeat: Infinity, ease: "easeInOut" }}
        className="relative overflow-hidden rounded-2xl border border-line bg-panel/90 shadow-[0_40px_120px_-35px_rgba(0,0,0,0.9)] backdrop-blur"
      >
        <div className="flex items-center justify-between border-b border-line-soft px-4 py-3">
          <div className="flex items-center gap-2">
            <LogoMark size={22} />
            <span className="text-[11px] font-bold text-mist">Nova Studio</span>
            <span className="rounded border border-line bg-panel-2 px-1.5 py-0.5 font-mono text-[8px] text-faint">
              /nova
            </span>
          </div>
          <span className="flex items-center gap-1 text-[8px] font-semibold text-lime">
            <span className="h-1 w-1 rounded-full bg-lime" /> en ligne
          </span>
        </div>
        <div className="grid gap-3 p-4">
          <div className="grid grid-cols-3 gap-2">
            {[
              ["12 840 €", "revenus 30j"],
              ["184", "commandes"],
              ["+31 %", "conversion"],
            ].map(([value, label], index) => (
              <div key={label} className="rounded-xl border border-line bg-ink/40 p-2.5">
                <p className={cn("text-sm font-bold", index === 2 ? "text-lime" : "text-mist")}>
                  {value}
                </p>
                <p className="mt-0.5 text-[8px] uppercase tracking-wide text-faint">{label}</p>
              </div>
            ))}
          </div>
          <div className="rounded-xl border border-line bg-ink/40 p-3">
            <div className="flex items-center justify-between">
              <div className="flex items-center gap-2">
                <span className="flex h-7 w-7 items-center justify-center rounded-lg bg-lime/10 text-lime">
                  <Rocket size={13} />
                </span>
                <div>
                  <p className="text-[10px] font-bold text-mist">Launch readiness</p>
                  <p className="text-[8px] text-faint">8 contrôles · 4 obligatoires</p>
                </div>
              </div>
              <span className="text-lg font-bold text-lime">92</span>
            </div>
            <div className="mt-2 h-1.5 overflow-hidden rounded-full bg-panel-3">
              <div className="h-full w-[92%] rounded-full bg-gradient-to-r from-lime to-emerald-400" />
            </div>
          </div>
          <div className="grid grid-cols-[1fr_auto] items-center gap-2 rounded-xl border border-line bg-ink/40 p-3">
            <div className="min-w-0">
              <p className="truncate text-[10px] font-bold text-mist">Pack Design Pro</p>
              <p className="mt-0.5 text-[8px] text-faint">Licence · livraison instantanée</p>
            </div>
            <span className="rounded-full border border-lime/25 bg-lime/10 px-2 py-0.5 text-[8px] font-bold text-lime">
              Livré
            </span>
          </div>
        </div>
      </motion.div>
      <motion.div
        animate={reduce ? undefined : { y: [0, -5, 0] }}
        transition={{ duration: 5, repeat: Infinity, ease: "easeInOut", delay: 0.7 }}
        className="absolute -right-3 top-24 hidden rounded-xl border border-line bg-panel p-3 shadow-xl sm:block"
      >
        <p className="text-[8px] uppercase tracking-wide text-faint">MCP</p>
        <p className="mt-1 flex items-center gap-1 font-mono text-[9px] text-neon">
          <span className="h-1.5 w-1.5 rounded-full bg-lime" /> 25 outils prêts
        </p>
      </motion.div>
      <motion.div
        animate={reduce ? undefined : { y: [0, 6, 0] }}
        transition={{ duration: 6, repeat: Infinity, ease: "easeInOut", delay: 0.3 }}
        className="absolute -bottom-5 -left-4 hidden rounded-xl border border-line bg-panel p-3 shadow-xl sm:block"
      >
        <p className="text-[8px] uppercase tracking-wide text-faint">Commission</p>
        <p className="mt-1 text-sm font-bold text-mist">
          0 € <span className="text-[8px] font-normal text-faint">sur cette vente</span>
        </p>
      </motion.div>
    </div>
  );
}

function MiniStore({
  theme,
  onTheme,
}: {
  theme: (typeof DEMO_THEMES)[number];
  onTheme: (index: number) => void;
}) {
  return (
    <div className="overflow-hidden rounded-2xl border border-line bg-panel p-2.5 shadow-2xl">
      <div className="mb-2.5 flex items-center justify-between px-1">
        <div className="flex gap-1">
          <span className="h-2 w-2 rounded-full bg-rose/70" />
          <span className="h-2 w-2 rounded-full bg-amber/70" />
          <span className="h-2 w-2 rounded-full bg-lime/70" />
        </div>
        <span className="font-mono text-[8px] text-faint">nova-studio.store</span>
        <span className="text-[8px] text-faint">↗</span>
      </div>
      <div
        className="overflow-hidden rounded-xl border p-4 transition-colors duration-500"
        style={{ background: theme.bg, borderColor: `${theme.text}18`, color: theme.text }}
      >
        <div className="flex items-center justify-between">
          <div className="flex items-center gap-1.5">
            <span
              className="flex h-5 w-5 items-center justify-center rounded text-[7px] font-bold"
              style={{ background: theme.accent, color: theme.bg }}
            >
              NS
            </span>
            <span className="text-[9px] font-bold">Nova Studio</span>
          </div>
          <span className="rounded-full border px-2 py-0.5 text-[6px]" style={{ borderColor: `${theme.text}20`, color: theme.muted }}>
            Catalogue
          </span>
        </div>
        <div className="py-8 text-center">
          <span className="text-[6px] font-bold uppercase tracking-[0.2em]" style={{ color: theme.muted }}>
            Livraison instantanée
          </span>
          <p className="mx-auto mt-2 max-w-[220px] text-lg font-bold leading-tight">
            Des créations qui font <span style={{ color: theme.accent }}>la différence.</span>
          </p>
          <p className="mx-auto mt-1.5 max-w-[190px] text-[7px] leading-relaxed" style={{ color: theme.muted }}>
            Templates, licences et ressources premium, livrés immédiatement après paiement.
          </p>
          <span
            className="mt-3 inline-flex rounded-full px-3 py-1.5 text-[7px] font-bold"
            style={{ background: theme.accent, color: theme.bg }}
          >
            Explorer le catalogue →
          </span>
        </div>
        <div className="grid grid-cols-3 gap-2">
          {["Pack complet", "Licence Pro", "Template"].map((name, index) => (
            <div
              key={name}
              className="rounded-lg border p-2"
              style={{ background: theme.surface, borderColor: `${theme.text}14` }}
            >
              <div
                className="mb-1.5 flex h-8 items-center justify-center rounded"
                style={{ background: `${index === 1 ? theme.accent2 : theme.accent}20`, color: index === 1 ? theme.accent2 : theme.accent }}
              >
                <Sparkles size={10} />
              </div>
              <p className="text-[6.5px] font-bold">{name}</p>
              <p className="mt-0.5 text-[6px]" style={{ color: theme.muted }}>
                {index === 0 ? "49 €" : index === 1 ? "19 €" : "9 €"}
              </p>
            </div>
          ))}
        </div>
      </div>
      <div className="mt-2.5 flex justify-center gap-1.5">
        {DEMO_THEMES.map((entry, index) => (
          <button
            key={entry.name}
            onClick={() => onTheme(index)}
            className={cn(
              "rounded-full border px-2.5 py-1 text-[9px] font-semibold transition",
              entry.name === theme.name
                ? "border-neon/40 bg-neon/10 text-neon"
                : "border-line bg-panel-2 text-faint hover:text-mist",
            )}
          >
            {entry.name}
          </button>
        ))}
      </div>
    </div>
  );
}

export function Landing() {
  const { session } = useAuth();
  const [themeIndex, setThemeIndex] = useState(0);
  const theme = DEMO_THEMES[themeIndex];
  const reduce = useReducedMotion();

  return (
    <div className="relative min-h-screen overflow-x-hidden bg-ink text-mist">
      <div className="pointer-events-none fixed inset-0 grid-bg opacity-40" />
      <div className="pointer-events-none absolute left-1/2 top-[-18rem] h-[36rem] w-[52rem] -translate-x-1/2 rounded-full bg-neon/[0.08] blur-[120px]" />
      <div className="pointer-events-none absolute right-[-14rem] top-[40rem] h-[30rem] w-[30rem] rounded-full bg-violet/[0.08] blur-[110px]" />

      <div className="relative z-10">
        <div className="border-b border-line/60 bg-panel/70 backdrop-blur-xl">
          <div className="mx-auto flex max-w-7xl items-center justify-center gap-2 px-4 py-2 text-center text-[10px] text-muted sm:text-[11px]">
            <span className="rounded-full border border-neon/25 bg-neon/10 px-1.5 py-0.5 font-mono text-[9px] font-bold text-neon">
              0.1.3
            </span>
            <span className="font-medium text-mist">Launch Center</span>
            <span className="hidden text-faint sm:inline">·</span>
            <span className="hidden sm:inline">console React embarquée dans le binaire</span>
            <Link to="/app/patchnotes" className="inline-flex items-center gap-0.5 font-semibold text-neon hover:text-cyan-200">
              Découvrir <ArrowUpRight size={10} />
            </Link>
          </div>
        </div>

        <header className="sticky top-0 z-50 border-b border-line/50 bg-ink/75 backdrop-blur-2xl">
          <div className="mx-auto flex h-[68px] max-w-7xl items-center justify-between gap-4 px-4 sm:px-6 lg:px-8">
            <Link to="/" className="flex shrink-0 items-center gap-2.5">
              <LogoMark size={30} />
              <span className="text-[17px] font-bold tracking-tight text-mist">
                Cloud<span className="text-neon">Ware</span>
              </span>
              <span className="hidden rounded-full border border-line bg-panel-2 px-1.5 py-0.5 font-mono text-[8px] text-faint sm:inline">
                0.1.3
              </span>
            </Link>
            <nav className="hidden items-center gap-6 lg:flex">
              {NAV.map(([href, label]) => (
                <a
                  key={href}
                  href={href}
                  className="text-[12px] font-medium text-muted transition hover:text-mist"
                >
                  {label}
                </a>
              ))}
            </nav>
            <div className="flex items-center gap-2">
              <Link
                to={session ? "/app" : "/login"}
                className="hidden rounded-lg px-3 py-2 text-[12px] font-semibold text-muted transition hover:text-mist sm:block"
              >
                {session ? "Console" : "Se connecter"}
              </Link>
              <Link
                to={session ? "/app" : "/setup"}
                className="inline-flex items-center gap-1.5 rounded-lg bg-neon px-3.5 py-2 text-[12px] font-bold text-ink shadow-[0_0_24px_-6px_rgba(34,211,238,0.7)] transition hover:brightness-110"
              >
                {session ? "Ouvrir la console" : "Démarrer"} <ArrowRight size={13} />
              </Link>
            </div>
          </div>
        </header>

        <main>
          <section className="mx-auto grid max-w-7xl items-center gap-14 px-4 pb-16 pt-14 sm:px-6 sm:pt-20 lg:grid-cols-[1.05fr_0.95fr] lg:px-8 lg:pb-24 lg:pt-24">
            <div>
              <motion.div
                initial={reduce ? false : { opacity: 0, y: 16 }}
                animate={{ opacity: 1, y: 0 }}
                transition={{ duration: 0.5 }}
                className="inline-flex items-center gap-2 rounded-full border border-line bg-panel/70 px-3 py-1.5 text-[10px] text-muted backdrop-blur"
              >
                <span className="flex h-5 w-5 items-center justify-center rounded-full bg-lime/10 text-lime">
                  <Rocket size={11} />
                </span>
                La plateforme qui ne prend <span className="font-bold text-mist">aucune commission</span>
                <span className="h-1 w-1 rounded-full bg-lime" />
              </motion.div>
              <motion.h1
                initial={reduce ? false : { opacity: 0, y: 20 }}
                animate={{ opacity: 1, y: 0 }}
                transition={{ duration: 0.65, delay: 0.08, ease: [0.22, 1, 0.36, 1] }}
                className="mt-6 max-w-3xl text-[42px] font-bold leading-[1.03] tracking-[-0.045em] text-mist sm:text-[58px] lg:text-[64px]"
              >
                Vendez sans intermédiaire.
                <br />
                <span className="bg-gradient-to-r from-neon via-cyan-300 to-violet bg-clip-text text-transparent">
                  Gardez tout.
                </span>
              </motion.h1>
              <motion.p
                initial={reduce ? false : { opacity: 0, y: 20 }}
                animate={{ opacity: 1, y: 0 }}
                transition={{ duration: 0.65, delay: 0.16 }}
                className="mt-6 max-w-xl text-[15px] leading-relaxed text-muted sm:text-base"
              >
                CloudWare réunit storefront, paiements, licences logicielles et agents MCP dans{" "}
                <span className="font-semibold text-mist">un seul binaire Rust</span>. Vos produits,
                vos clients et vos revenus restent chez vous — pour de vrai.
              </motion.p>
              <motion.div
                initial={reduce ? false : { opacity: 0, y: 20 }}
                animate={{ opacity: 1, y: 0 }}
                transition={{ duration: 0.65, delay: 0.24 }}
                className="mt-8 flex flex-col gap-3 sm:flex-row"
              >
                <Link
                  to={session ? "/app" : "/setup"}
                  className="inline-flex items-center justify-center gap-2 rounded-xl bg-neon px-5 py-3 text-[13px] font-bold text-ink shadow-[0_0_40px_-10px_rgba(34,211,238,0.9)] transition hover:brightness-110"
                >
                  Créer ma boutique <ArrowRight size={15} />
                </Link>
                <a
                  href="#produit"
                  className="inline-flex items-center justify-center gap-2 rounded-xl border border-line bg-panel/60 px-5 py-3 text-[13px] font-semibold text-mist backdrop-blur transition hover:border-neon/30"
                >
                  Explorer le produit <ChevronRight size={15} />
                </a>
              </motion.div>
              <motion.div
                initial={reduce ? false : { opacity: 0 }}
                animate={{ opacity: 1 }}
                transition={{ delay: 0.4 }}
                className="mt-7 flex flex-wrap items-center gap-x-5 gap-y-2 text-[10px] text-faint"
              >
                <span className="flex items-center gap-1.5">
                  <Check size={11} className="text-lime" /> Self-hosted
                </span>
                <span className="flex items-center gap-1.5">
                  <Check size={11} className="text-lime" /> AGPL-3.0
                </span>
                <span className="flex items-center gap-1.5">
                  <Check size={11} className="text-lime" /> Sans télémétrie
                </span>
                <span className="flex items-center gap-1.5">
                  <Check size={11} className="text-lime" /> {MCP_TOOLS} outils MCP
                </span>
              </motion.div>
              <motion.div
                initial={reduce ? false : { opacity: 0 }}
                animate={{ opacity: 1 }}
                transition={{ delay: 0.5 }}
                className="mt-8 flex max-w-md items-center gap-2 rounded-xl border border-line bg-ink/60 p-2 pl-3"
              >
                <Terminal size={13} className="shrink-0 text-neon" />
                <code className="min-w-0 flex-1 truncate font-mono text-[10.5px] text-muted">
                  git clone https://github.com/l1m00ns/CloudWare
                </code>
                <span className="rounded-md border border-line bg-panel-2 px-2 py-1 font-mono text-[8px] text-faint">
                  v0.1.3
                </span>
              </motion.div>
            </div>
            <motion.div
              initial={reduce ? false : { opacity: 0, scale: 0.96, y: 20 }}
              animate={{ opacity: 1, scale: 1, y: 0 }}
              transition={{ duration: 0.7, delay: 0.2, ease: [0.22, 1, 0.36, 1] }}
            >
              <DashboardMock />
            </motion.div>
          </section>

          <div className="border-y border-line/50 bg-panel/30">
            <div className="mx-auto grid max-w-7xl grid-cols-2 divide-x divide-line/40 px-4 sm:grid-cols-4 sm:px-6 lg:px-8">
              {[
                ["0 %", "commission CloudWare"],
                [`${MCP_TOOLS}`, "outils MCP natifs"],
                ["1", "binaire à déployer"],
                ["AGPL", "code source ouvert"],
              ].map(([value, label]) => (
                <div key={label} className="px-4 py-6 text-center sm:py-7">
                  <p className="text-2xl font-bold tracking-tight text-mist sm:text-3xl">{value}</p>
                  <p className="mt-1 text-[9px] font-semibold uppercase tracking-[0.16em] text-faint">
                    {label}
                  </p>
                </div>
              ))}
            </div>
          </div>

          <section id="produit" className="mx-auto max-w-7xl scroll-mt-24 px-4 py-20 sm:px-6 lg:px-8 lg:py-28">
            <Reveal className="max-w-2xl">
              <SectionLabel>Une plateforme, pas un patchwork</SectionLabel>
              <h2 className="mt-4 text-3xl font-bold tracking-[-0.03em] text-mist sm:text-[42px] sm:leading-[1.08]">
                Tout ce qu'il faut pour vendre du numérique.{" "}
                <span className="text-faint">Rien de superflu.</span>
              </h2>
              <p className="mt-4 text-sm leading-relaxed text-muted sm:text-[15px]">
                CloudWare remplace la pile de tools : boutique, checkout, livraison, licences,
                analytics, support, API et agents. Le tout cohérent, local et auditable.
              </p>
            </Reveal>

            <div className="mt-10 grid gap-3 lg:grid-cols-3">
              {FEATURES.map((feature, index) => {
                const Icon = feature.icon;
                return (
                  <Reveal
                    key={feature.title}
                    delay={index * 0.05}
                    className={index === 0 ? "lg:col-span-2" : ""}
                  >
                    <article className="group relative h-full overflow-hidden rounded-2xl border border-line bg-panel/60 p-5 transition hover:border-neon/25 hover:bg-panel sm:p-6">
                      <div className="pointer-events-none absolute -right-10 -top-12 h-32 w-32 rounded-full bg-neon/[0.05] blur-2xl transition group-hover:bg-neon/10" />
                      <div className="relative flex items-start justify-between gap-4">
                        <span className="flex h-10 w-10 items-center justify-center rounded-xl border border-line bg-panel-2 text-neon">
                          <Icon size={18} />
                        </span>
                        <span className="rounded-full border border-line bg-ink/40 px-2 py-0.5 text-[8px] font-bold uppercase tracking-wide text-faint">
                          {feature.tag}
                        </span>
                      </div>
                      <h3 className="relative mt-4 text-[15px] font-bold text-mist">{feature.title}</h3>
                      <p className="relative mt-2 max-w-lg text-[12px] leading-relaxed text-muted">
                        {feature.body}
                      </p>
                    </article>
                  </Reveal>
                );
              })}
            </div>
          </section>

          <section id="lancement" className="border-y border-line/50 bg-panel/25 scroll-mt-20">
            <div className="mx-auto grid max-w-7xl gap-12 px-4 py-20 sm:px-6 lg:grid-cols-2 lg:items-center lg:px-8 lg:py-24">
              <Reveal>
                <SectionLabel>Nouveau · 0.1.3</SectionLabel>
                <h2 className="mt-4 text-3xl font-bold tracking-[-0.03em] text-mist sm:text-[40px] sm:leading-[1.1]">
                  Ouvrez seulement quand tout est prêt.
                </h2>
                <p className="mt-4 max-w-lg text-sm leading-relaxed text-muted">
                  Le Launch Center audite votre boutique comme un lancement produit : catalogue
                  vendable, livraison configurée, paiements, e-mails, domaine et protection du
                  checkout. Un score clair, des blocages explicites, une prochaine action.
                </p>
                <div className="mt-7 space-y-2.5">
                  {[
                    ["Catalogue & prix", "Produits actifs, variantes complètes, images"],
                    ["Livraison", "Clés, licences, fichiers ou URLs prêtes"],
                    ["Encaissement", "Au moins un moyen de paiement actif"],
                    ["Confiance", "SMTP, domaine, thème et captcha"],
                  ].map(([title, body]) => (
                    <div key={title} className="flex items-start gap-3 rounded-xl border border-line bg-ink/30 px-3.5 py-3">
                      <span className="mt-0.5 flex h-5 w-5 shrink-0 items-center justify-center rounded-full bg-lime/10 text-lime">
                        <Check size={11} />
                      </span>
                      <div>
                        <p className="text-xs font-semibold text-mist">{title}</p>
                        <p className="mt-0.5 text-[10.5px] text-faint">{body}</p>
                      </div>
                    </div>
                  ))}
                </div>
                <Link to={session ? "/app/launch" : "/login"} className="mt-6 inline-flex items-center gap-1.5 text-xs font-bold text-neon hover:text-cyan-200">
                  Lancer mon audit <ArrowRight size={13} />
                </Link>
              </Reveal>
              <Reveal delay={0.08}>
                <div className="relative rounded-2xl border border-line bg-panel p-5 shadow-2xl sm:p-7">
                  <div className="pointer-events-none absolute -right-8 -top-10 h-40 w-40 rounded-full bg-lime/10 blur-3xl" />
                  <div className="relative flex items-center justify-between">
                    <div>
                      <p className="text-[9px] font-bold uppercase tracking-[0.18em] text-faint">
                        Audit de lancement
                      </p>
                      <p className="mt-1 text-sm font-bold text-mist">Nova Studio</p>
                    </div>
                    <span className="rounded-full border border-lime/25 bg-lime/10 px-2.5 py-1 text-[9px] font-bold text-lime">
                      Prêt à 92 %
                    </span>
                  </div>
                  <div className="relative mt-5 flex items-center gap-5 rounded-xl border border-line bg-ink/40 p-4">
                    <div className="relative flex h-20 w-20 shrink-0 items-center justify-center">
                      <div className="absolute inset-0 rounded-full" style={{ background: "conic-gradient(#a3e635 331deg, #1b2433 0deg)" }} />
                      <div className="absolute inset-[7px] rounded-full bg-panel" />
                      <span className="relative text-xl font-bold text-mist">92</span>
                    </div>
                    <div>
                      <p className="text-xs font-bold text-mist">4 contrôles obligatoires validés</p>
                      <p className="mt-1 text-[10px] leading-relaxed text-muted">
                        Une recommandation restante : votre domaine personnalisé.
                      </p>
                      <p className="mt-1.5 text-[9px] font-semibold text-amber">1 action non bloquante</p>
                    </div>
                  </div>
                  <div className="relative mt-4 space-y-1.5">
                    {[
                      ["Boutique en ligne", "Validé"],
                      ["Catalogue prêt à vendre", "Validé"],
                      ["Livraison configurée", "Validé"],
                      ["Encaissement", "Validé"],
                      ["Domaine personnalisé", "À ajouter"],
                    ].map(([label, status]) => (
                      <div key={label} className="flex items-center justify-between rounded-lg border border-line/70 px-3 py-2">
                        <span className="text-[10px] font-medium text-mist">{label}</span>
                        <span className={cn("text-[8px] font-bold uppercase tracking-wide", status === "Validé" ? "text-lime" : "text-amber")}>
                          {status}
                        </span>
                      </div>
                    ))}
                  </div>
                </div>
              </Reveal>
            </div>
          </section>

          <section id="personnalisation" className="mx-auto max-w-7xl scroll-mt-24 px-4 py-20 sm:px-6 lg:px-8 lg:py-28">
            <div className="grid gap-12 lg:grid-cols-[1fr_0.95fr] lg:items-center">
              <Reveal>
                <SectionLabel>Theme Studio 0.1.3</SectionLabel>
                <h2 className="mt-4 text-3xl font-bold tracking-[-0.03em] text-mist sm:text-[40px] sm:leading-[1.1]">
                  Votre marque, jusqu'au dernier pixel.
                </h2>
                <p className="mt-4 max-w-lg text-sm leading-relaxed text-muted">
                  Couleurs, typographies, logo, image de hero, CTA, navigation, densité, colonnes,
                  SEO et CSS. Chaque valeur est validée côté serveur — pas de thème cassé, pas de CSS
                  surprise.
                </p>
                <div className="mt-6 grid grid-cols-2 gap-2">
                  {CUSTOMIZATION_POINTS.map(({ icon: Component, title, body }) => (
                    <div key={title} className="rounded-xl border border-line bg-panel/50 p-3.5">
                      <Component size={15} className="text-violet" />
                      <p className="mt-2 text-[11px] font-bold text-mist">{title}</p>
                      <p className="mt-0.5 text-[9.5px] text-faint">{body}</p>
                    </div>
                  ))}
                </div>
                <Link to={session ? "/app/theme" : "/login"} className="mt-6 inline-flex items-center gap-1.5 text-xs font-bold text-violet hover:text-fuchsia-300">
                  Ouvrir le Theme Studio <ArrowRight size={13} />
                </Link>
              </Reveal>
              <Reveal delay={0.08}>
                <MiniStore theme={theme} onTheme={setThemeIndex} />
              </Reveal>
            </div>
          </section>

          <section id="comparatif" className="border-y border-line/50 bg-panel/25 scroll-mt-20">
            <div className="mx-auto max-w-7xl px-4 py-20 sm:px-6 lg:px-8 lg:py-24">
              <Reveal className="mx-auto max-w-2xl text-center">
                <SectionLabel>Le comparatif honnête</SectionLabel>
                <h2 className="mt-4 text-3xl font-bold tracking-[-0.03em] text-mist sm:text-[40px]">
                  SaaS confortable. CloudWare souverain.
                </h2>
                <p className="mt-3 text-sm leading-relaxed text-muted">
                  Les plateformes hébergées sont simples. CloudWare ajoute ce qu'elles ne peuvent
                  pas offrir : le contrôle total du code, des données et des marges.
                </p>
              </Reveal>
              <Reveal delay={0.06} className="mt-10 overflow-hidden rounded-2xl border border-line bg-panel/70">
                <div className="overflow-x-auto">
                  <table className="w-full min-w-[680px] border-collapse text-left">
                    <thead>
                      <tr className="border-b border-line bg-ink/40">
                        <th className="px-4 py-3 text-[10px] font-bold uppercase tracking-[0.14em] text-faint">Capacité</th>
                        <th className="px-4 py-3 text-[10px] font-bold uppercase tracking-[0.14em] text-neon">CloudWare</th>
                        <th className="px-4 py-3 text-[10px] font-bold uppercase tracking-[0.14em] text-faint">Plateformes SaaS</th>
                      </tr>
                    </thead>
                    <tbody>
                      {COMPARISON.map((row) => (
                        <tr key={row.feature} className="border-b border-line/60 last:border-0">
                          <td className="px-4 py-3.5 text-xs font-medium text-mist">{row.feature}</td>
                          <td className="px-4 py-3.5">
                            <span className="inline-flex items-center gap-1.5 text-[11px] font-semibold text-mist">
                              <Check size={12} className="text-lime" /> {row.cloudware}
                            </span>
                          </td>
                          <td className="px-4 py-3.5 text-[11px] text-faint">{row.saas}</td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
                <p className="border-t border-line/60 px-4 py-3 text-[9px] leading-relaxed text-faint">
                  Comparaison des capacités publiques à la date de publication. Les offres SaaS
                  évoluent : vérifiez les plans et conditions du fournisseur avant de choisir.
                </p>
              </Reveal>
            </div>
          </section>

          <section id="mcp" className="mx-auto max-w-7xl scroll-mt-24 px-4 py-20 sm:px-6 lg:px-8 lg:py-28">
            <div className="grid gap-12 lg:grid-cols-2 lg:items-center">
              <Reveal>
                <div className="inline-flex items-center gap-2 rounded-full border border-violet/25 bg-violet/10 px-3 py-1 text-[10px] font-bold uppercase tracking-[0.16em] text-violet">
                  <Command size={11} /> Agents
                </div>
                <h2 className="mt-4 text-3xl font-bold tracking-[-0.03em] text-mist sm:text-[40px] sm:leading-[1.1]">
                  Un MCP qui pilote vraiment la boutique.
                </h2>
                <p className="mt-4 max-w-lg text-sm leading-relaxed text-muted">
                  Pas un chatbot décoratif. {MCP_TOOLS} outils scopés, des prompts de lancement, des
                  ressources documentaires et un audit partagé avec la console. Vos agents lisent,
                  créent, corrigent et publient — chaque action étant auditée.
                </p>
                <div className="mt-6 grid grid-cols-2 gap-2 sm:grid-cols-3">
                  {["Catalogue", "Commandes", "Licences", "Thème", "Imports", "Launch"].map((tool) => (
                    <span key={tool} className="flex items-center gap-1.5 rounded-lg border border-line bg-panel/50 px-2.5 py-2 text-[10px] font-semibold text-muted">
                      <span className="h-1 w-1 rounded-full bg-violet" /> {tool}
                    </span>
                  ))}
                </div>
                <Link to={session ? "/app/developers" : "/login"} className="mt-6 inline-flex items-center gap-1.5 text-xs font-bold text-violet hover:text-fuchsia-300">
                  Connecter un agent <ArrowRight size={13} />
                </Link>
              </Reveal>
              <Reveal delay={0.08}>
                <div className="overflow-hidden rounded-2xl border border-line bg-[#05070d] shadow-2xl">
                  <div className="flex items-center justify-between border-b border-line/60 px-4 py-3">
                    <span className="flex items-center gap-2 text-[10px] text-faint">
                      <Terminal size={12} className="text-neon" /> mcp · cloudware
                    </span>
                    <span className="rounded border border-lime/20 bg-lime/5 px-1.5 py-0.5 text-[8px] font-bold text-lime">
                      authenticated
                    </span>
                  </div>
                  <pre className="overflow-x-auto p-4 font-mono text-[10.5px] leading-[1.8] text-cyan-100/85">
{`POST /mcp
Authorization: Bearer cw_••••••••

{
  "jsonrpc": "2.0",
  "method": "tools/call",
  "params": {
    "name": "cloudware_launch_audit",
    "arguments": {}
  }
}

→ {
  "ready": false,
  "score": 78,
  "required": [
    "catalog",
    "delivery",
    "payments"
  ],
  "next": "Corriger 1 variante"
}`}
                  </pre>
                  <div className="flex items-center justify-between border-t border-line/60 px-4 py-2.5 text-[9px] text-faint">
                    <span>{MCP_TOOLS} outils · 4 prompts · 4 ressources</span>
                    <span className="text-lime">scope: store:read</span>
                  </div>
                </div>
              </Reveal>
            </div>
          </section>

          <section id="securite" className="border-y border-line/50 bg-panel/25 scroll-mt-20">
            <div className="mx-auto max-w-7xl px-4 py-20 sm:px-6 lg:px-8 lg:py-24">
              <Reveal className="max-w-2xl">
                <SectionLabel>Sécurité & souveraineté</SectionLabel>
                <h2 className="mt-4 text-3xl font-bold tracking-[-0.03em] text-mist sm:text-[40px]">
                  La confiance se construit dans l'architecture.
                </h2>
                <p className="mt-3 text-sm leading-relaxed text-muted">
                  Pas une promesse marketing : des primitives vérifiables, un code source lisible et
                  des secrets qui restent sur votre serveur.
                </p>
              </Reveal>
              <div className="mt-9 grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
                {SECURITY.map((item, index) => {
                  const Icon = item.icon;
                  return (
                    <Reveal key={item.title} delay={index * 0.04}>
                      <div className="h-full rounded-2xl border border-line bg-panel/60 p-5">
                        <span className="flex h-9 w-9 items-center justify-center rounded-xl bg-lime/10 text-lime">
                          <Icon size={16} />
                        </span>
                        <h3 className="mt-4 text-[12px] font-bold text-mist">{item.title}</h3>
                        <p className="mt-1.5 text-[10.5px] leading-relaxed text-muted">{item.body}</p>
                      </div>
                    </Reveal>
                  );
                })}
              </div>
              <Reveal className="mt-6 flex flex-wrap items-center gap-x-5 gap-y-2 rounded-xl border border-line bg-ink/30 px-4 py-3 text-[10px] text-faint">
                <span className="flex items-center gap-1.5"><ShieldCheck size={11} className="text-lime" /> CSP stricte en release</span>
                <span className="flex items-center gap-1.5"><LockKeyhole size={11} className="text-lime" /> CORS explicite</span>
                <span className="flex items-center gap-1.5"><Fingerprint size={11} className="text-lime" /> Argon2id</span>
                <span className="flex items-center gap-1.5"><Server size={11} className="text-lime" /> Aucune télémétrie</span>
              </Reveal>
            </div>
          </section>

          <section className="mx-auto max-w-7xl px-4 py-20 sm:px-6 lg:px-8 lg:py-24">
            <div className="grid gap-8 lg:grid-cols-[0.9fr_1.1fr] lg:items-start">
              <Reveal>
                <SectionLabel>En production en minutes</SectionLabel>
                <h2 className="mt-4 text-3xl font-bold tracking-[-0.03em] text-mist sm:text-[38px] sm:leading-[1.1]">
                  Un binaire. Une base. Vos règles.
                </h2>
                <p className="mt-3 max-w-md text-sm leading-relaxed text-muted">
                  Pas de Redis obligatoire, pas de queue externe, pas de compte CloudWare. Démarrez
                  avec Docker Compose, un volume persistant et votre reverse proxy.
                </p>
                <div className="mt-6 flex flex-wrap gap-2">
                  {[Database, Server, Globe2, LockKeyhole].map((Icon, index) => (
                    <span key={index} className="flex h-9 w-9 items-center justify-center rounded-lg border border-line bg-panel text-faint">
                      <Icon size={14} />
                    </span>
                  ))}
                </div>
              </Reveal>
              <Reveal delay={0.06}>
                <div className="overflow-hidden rounded-2xl border border-line bg-panel">
                  <div className="flex items-center gap-2 border-b border-line px-4 py-2.5">
                    <span className="h-2 w-2 rounded-full bg-lime" />
                    <span className="font-mono text-[9px] text-faint">terminal</span>
                  </div>
                  <div className="space-y-3 p-4 font-mono text-[10.5px] leading-relaxed">
                    <p className="text-faint"><span className="text-lime">$</span> git clone https://github.com/l1m00ns/CloudWare</p>
                    <p className="text-faint"><span className="text-lime">$</span> cd CloudWare && cp .env.example .env</p>
                    <p className="text-faint"><span className="text-lime">$</span> docker compose up -d --build</p>
                    <p className="text-cyan-200/80">✓ API · MCP · console embarquée</p>
                    <p className="text-cyan-200/80">✓ migrations SQLite appliquées</p>
                    <p className="text-cyan-200/80">✓ http://localhost:8080</p>
                  </div>
                  <div className="flex items-center justify-between border-t border-line px-4 py-2.5">
                    <span className="text-[9px] text-faint">Rust 1.85+ · SQLite · React 19</span>
                    <a href="https://github.com/l1m00ns/CloudWare#quick-start" target="_blank" rel="noreferrer" className="inline-flex items-center gap-1 text-[9px] font-bold text-neon hover:text-cyan-200">
                      Guide <ArrowUpRight size={10} />
                    </a>
                  </div>
                </div>
              </Reveal>
            </div>
          </section>

          <section className="mx-auto max-w-4xl px-4 pb-20 sm:px-6 lg:pb-28">
            <Reveal className="text-center">
              <SectionLabel>Questions fréquentes</SectionLabel>
              <h2 className="mt-4 text-3xl font-bold tracking-[-0.03em] text-mist sm:text-[36px]">
                Ce que les fondateurs demandent.
              </h2>
            </Reveal>
            <div className="mt-8 divide-y divide-line rounded-2xl border border-line bg-panel/50">
              {FAQ.map((item) => (
                <details key={item.q} className="group px-5 py-4 open:bg-panel-2/20">
                  <summary className="flex cursor-pointer list-none items-center justify-between gap-4 text-xs font-semibold text-mist marker:hidden">
                    {item.q}
                    <ChevronRight size={14} className="shrink-0 text-faint transition group-open:rotate-90" />
                  </summary>
                  <p className="mt-2.5 max-w-3xl text-[11.5px] leading-relaxed text-muted">{item.a}</p>
                </details>
              ))}
            </div>
          </section>

          <section className="mx-auto max-w-7xl px-4 pb-20 sm:px-6 lg:px-8 lg:pb-24">
            <Reveal>
              <div className="relative overflow-hidden rounded-[28px] border border-neon/20 bg-gradient-to-br from-panel via-panel to-neon/[0.04] px-6 py-12 text-center sm:px-10 sm:py-16">
                <div className="pointer-events-none absolute left-1/2 top-[-8rem] h-64 w-[30rem] -translate-x-1/2 rounded-full bg-neon/15 blur-[90px]" />
                <div className="relative">
                  <span className="inline-flex items-center gap-1.5 rounded-full border border-neon/20 bg-neon/10 px-3 py-1 text-[9px] font-bold uppercase tracking-[0.16em] text-neon">
                    <Rocket size={11} /> 0.1.3 est là
                  </span>
                  <h2 className="mx-auto mt-5 max-w-2xl text-3xl font-bold tracking-[-0.035em] text-mist sm:text-[44px] sm:leading-[1.06]">
                    Votre boutique mérite mieux qu'une commission.
                  </h2>
                  <p className="mx-auto mt-4 max-w-xl text-sm leading-relaxed text-muted">
                    Installez CloudWare, importez votre catalogue et lancez votre audit. Le reste
                    vous appartient.
                  </p>
                  <div className="mt-7 flex flex-col justify-center gap-3 sm:flex-row">
                    <Link to={session ? "/app" : "/setup"} className="inline-flex items-center justify-center gap-2 rounded-xl bg-neon px-6 py-3 text-[13px] font-bold text-ink shadow-[0_0_40px_-10px_rgba(34,211,238,0.8)] transition hover:brightness-110">
                      Démarrer maintenant <ArrowRight size={15} />
                    </Link>
                    <a href="https://github.com/l1m00ns/CloudWare" target="_blank" rel="noreferrer" className="inline-flex items-center justify-center gap-2 rounded-xl border border-line bg-panel/60 px-6 py-3 text-[13px] font-semibold text-mist transition hover:border-neon/30">
                      <Code2 size={15} /> Voir le code source
                    </a>
                  </div>
                  <p className="mt-4 text-[9px] text-faint">AGPL-3.0 · self-hosted · aucune carte bancaire pour CloudWare</p>
                </div>
              </div>
            </Reveal>
          </section>
        </main>

        <footer className="border-t border-line/60 bg-panel/30">
          <div className="mx-auto max-w-7xl px-4 py-12 sm:px-6 lg:px-8">
            <div className="grid gap-10 sm:grid-cols-2 lg:grid-cols-[1.4fr_1fr_1fr_1fr]">
              <div>
                <Link to="/" className="flex items-center gap-2.5">
                  <LogoMark size={28} />
                  <span className="text-[16px] font-bold tracking-tight text-mist">Cloud<span className="text-neon">Ware</span></span>
                </Link>
                <p className="mt-3 max-w-xs text-[11px] leading-relaxed text-muted">
                  Le commerce numérique souverain. Storefront, paiements, licences et agents dans un
                  seul binaire.
                </p>
                <div className="mt-4 flex items-center gap-2">
                  {[Code2, Download, Globe2].map((Icon, index) => (
                    <span key={index} className="flex h-8 w-8 items-center justify-center rounded-lg border border-line bg-panel text-faint">
                      <Icon size={13} />
                    </span>
                  ))}
                </div>
              </div>
              <div>
                <p className="mb-3 text-[10px] font-bold uppercase tracking-[0.16em] text-mist">Produit</p>
                <div className="space-y-2 text-[11px] text-faint">
                  <a href="#produit" className="block hover:text-neon">Fonctionnalités</a>
                  <a href="#lancement" className="block hover:text-neon">Launch Center</a>
                  <a href="#personnalisation" className="block hover:text-neon">Theme Studio</a>
                  <a href="#comparatif" className="block hover:text-neon">Comparatif</a>
                </div>
              </div>
              <div>
                <p className="mb-3 text-[10px] font-bold uppercase tracking-[0.16em] text-mist">Développeurs</p>
                <div className="space-y-2 text-[11px] text-faint">
                  <a href="https://github.com/l1m00ns/CloudWare" target="_blank" rel="noreferrer" className="flex items-center gap-1 hover:text-neon">GitHub <ArrowUpRight size={9} /></a>
                  <Link to="/app/developers" className="block hover:text-neon">API & MCP</Link>
                  <Link to="/app/patchnotes" className="block hover:text-neon">Changelog</Link>
                  <a href="https://github.com/l1m00ns/CloudWare/blob/main/docs/ARCHITECTURE.md" target="_blank" rel="noreferrer" className="flex items-center gap-1 hover:text-neon">Architecture <ArrowUpRight size={9} /></a>
                </div>
              </div>
              <div>
                <p className="mb-3 text-[10px] font-bold uppercase tracking-[0.16em] text-mist">CloudWare</p>
                <div className="space-y-2 text-[11px] text-faint">
                  <Link to={session ? "/app" : "/login"} className="block hover:text-neon">{session ? "Console" : "Se connecter"}</Link>
                  <Link to="/setup" className="block hover:text-neon">Installation</Link>
                  <a href="#securite" className="block hover:text-neon">Sécurité</a>
                  <span className="block">v0.1.3 · AGPL-3.0</span>
                </div>
              </div>
            </div>
            <div className="mt-10 flex flex-col justify-between gap-2 border-t border-line/50 pt-5 text-[9px] text-faint sm:flex-row">
              <span>© {new Date().getFullYear()} CloudWare. Fait pour être hébergé chez vous.</span>
              <span className="flex items-center gap-1.5">
                <LockKeyhole size={9} /> Aucun tracker. Aucun cookie marketing.
              </span>
            </div>
          </div>
        </footer>
      </div>
    </div>
  );
}

export const LandingIcons = { BarChart3, CircleDollarSign, Webhook, cn };
