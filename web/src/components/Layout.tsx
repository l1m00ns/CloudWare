import { Suspense, useEffect, useMemo, useState } from "react";
import { Link, NavLink, Outlet, useLocation, useNavigate } from "react-router-dom";
import {
  BarChart3,
  Boxes,
  ChevronDown,
  Code2,
  Command,
  ExternalLink,
  Globe2,
  LayoutDashboard,
  LifeBuoy,
  LockKeyhole,
  LogOut,
  Mail,
  Menu,
  Package,
  Palette,
  Plus,
  ReceiptText,
  Rocket,
  Search,
  Settings,
  ShieldCheck,
  Sparkles,
  Store as StoreIcon,
  TicketPercent,
  Upload,
  Users,
  Wallet,
  X,
  Zap,
} from "lucide-react";
import { api, errorMessage } from "../lib/api";
import { useAuth } from "../lib/auth";
import { useToast } from "../lib/toast";
import type { Store } from "../lib/types";
import { initials } from "../lib/format";
import { WorkspaceContext, type WorkspaceValue } from "../lib/workspace";
import { usePalette } from "../lib/palette";
import { cn } from "../lib/utils";
import { Button, Field, Input, Modal, Select, Spinner } from "./ui";
import { Logo, LogoMark } from "./Logo";
import { CommandPalette } from "./CommandPalette";

const NAV: {
  section: string;
  items: { to: string; label: string; icon: typeof LayoutDashboard; end?: boolean }[];
}[] = [
  {
    section: "Pilotage",
    items: [
      { to: "/app", label: "Vue d'ensemble", icon: LayoutDashboard, end: true },
      { to: "/app/launch", label: "Launch Center", icon: Rocket },
      { to: "/app/orders", label: "Commandes", icon: ReceiptText },
      { to: "/app/support", label: "Support", icon: LifeBuoy },
      { to: "/app/customers", label: "Clients", icon: Users },
      { to: "/app/growth", label: "Croissance", icon: BarChart3 },
    ],
  },
  {
    section: "Catalogue",
    items: [
      { to: "/app/products", label: "Produits", icon: Package },
      { to: "/app/theme", label: "Studio de thème", icon: Palette },
      { to: "/app/import", label: "Importer", icon: Upload },
      { to: "/app/licensing", label: "Licences", icon: ShieldCheck },
    ],
  },
  {
    section: "Encaissement",
    items: [
      { to: "/app/payments", label: "Paiements & alertes", icon: Wallet },
      { to: "/app/email", label: "E-mail · SMTP", icon: Mail },
      { to: "/app/domain", label: "Domaine & widgets", icon: Globe2 },
    ],
  },
  {
    section: "Développeurs",
    items: [
      { to: "/app/developers", label: "API · MCP · Webhooks", icon: Code2 },
      { to: "/app/security", label: "Sécurité & audit", icon: LockKeyhole },
      { to: "/app/settings", label: "Identité & Stripe", icon: Settings },
    ],
  },
  {
    section: "Nouveautés",
    items: [{ to: "/app/patchnotes", label: "Changelog 0.1.3", icon: Sparkles }],
  },
];

const PAGE_TITLES: Record<string, string> = {
  "/app": "Vue d'ensemble",
  "/app/launch": "Launch Center",
  "/app/orders": "Commandes",
  "/app/support": "Support",
  "/app/customers": "Clients",
  "/app/growth": "Croissance",
  "/app/products": "Produits",
  "/app/theme": "Studio de thème",
  "/app/import": "Importer un catalogue",
  "/app/patchnotes": "Nouveautés 0.1.3",
  "/app/licensing": "Licences",
  "/app/payments": "Paiements & alertes",
  "/app/email": "E-mail & SMTP",
  "/app/domain": "Domaine & widgets",
  "/app/developers": "Développeurs",
  "/app/security": "Sécurité & audit",
  "/app/settings": "Identité & Stripe",
};

function CreateStoreModal({
  open,
  onClose,
  onCreated,
}: {
  open: boolean;
  onClose: () => void;
  onCreated: (store: Store) => void;
}) {
  const [name, setName] = useState("");
  const [currency, setCurrency] = useState("EUR");
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState("");
  const { setStores, session } = useAuth();
  const toast = useToast();

  async function submit() {
    if (name.trim().length < 2) {
      setError("Le nom doit contenir au moins 2 caractères.");
      return;
    }
    setLoading(true);
    setError("");
    try {
      const store = await api<Store>("/v1/stores", {
        method: "POST",
        json: { name: name.trim(), currency },
      });
      const next = [...(session?.stores ?? []), store];
      setStores(next);
      toast.success("Boutique créée", `${store.name} est prête à vendre.`);
      setName("");
      onCreated(store);
      onClose();
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      setLoading(false);
    }
  }

  return (
    <Modal
      open={open}
      onClose={onClose}
      title="Nouvelle boutique"
      description="Un storefront public, un catalogue et des licences, isolés des autres boutiques."
      size="sm"
      footer={
        <>
          <Button variant="ghost" onClick={onClose} disabled={loading}>
            Annuler
          </Button>
          <Button onClick={submit} loading={loading}>
            Créer la boutique
          </Button>
        </>
      }
    >
      <div className="space-y-4">
        <Field label="Nom de la boutique">
          <Input
            autoFocus
            value={name}
            onChange={(event) => setName(event.target.value)}
            placeholder="Nova Studio"
            onKeyDown={(event) => event.key === "Enter" && submit()}
          />
        </Field>
        <Field label="Devise" hint="La devise par défaut du catalogue et du checkout.">
          <Select value={currency} onChange={(event) => setCurrency(event.target.value)}>
            {["EUR", "USD", "GBP", "CHF", "CAD", "AUD"].map((code) => (
              <option key={code} value={code}>
                {code}
              </option>
            ))}
          </Select>
        </Field>
        {error && <p className="text-xs text-rose">{error}</p>}
      </div>
    </Modal>
  );
}

function NoStore({ onCreate }: { onCreate: () => void }) {
  return (
    <div className="relative flex min-h-[70vh] items-center justify-center">
      <div className="hero-glow pointer-events-none absolute h-64 w-64 rounded-full opacity-40" />
      <div className="card relative w-full max-w-lg p-8 text-center">
        <div className="mx-auto flex h-14 w-14 items-center justify-center rounded-2xl border border-neon/20 bg-neon/10 text-neon">
          <StoreIcon size={24} />
        </div>
        <h1 className="mt-5 text-xl font-bold text-mist">Créez votre première boutique</h1>
        <p className="mx-auto mt-2 max-w-sm text-sm leading-relaxed text-muted">
          Une boutique CloudWare contient votre catalogue, vos commandes et vos
          applications licenciées. Vous pouvez en gérer plusieurs depuis ce compte.
        </p>
        <Button className="mt-6" onClick={onCreate}>
          <Plus size={16} />
          Créer une boutique
        </Button>
      </div>
    </div>
  );
}

export function DashboardLayout() {
  const { session, logout, refresh } = useAuth();
  const navigate = useNavigate();
  const location = useLocation();
  const toast = useToast();
  const stores = useMemo(() => session?.stores ?? [], [session?.stores]);

  const [selectedId, setSelectedId] = useState(() => {
    const saved = localStorage.getItem("cw_store");
    return saved && stores.some((store) => store.id === saved) ? saved : (stores[0]?.id ?? "");
  });
  const [mobileOpen, setMobileOpen] = useState(false);
  const [createOpen, setCreateOpen] = useState(false);
  const [userOpen, setUserOpen] = useState(false);
  const setPaletteOpen = usePalette((state) => state.setOpen);
  const togglePalette = usePalette((state) => state.toggle);

  useEffect(() => {
    if (stores.length === 0) return;
    if (!stores.some((store) => store.id === selectedId)) {
      setSelectedId(stores[0].id);
      localStorage.setItem("cw_store", stores[0].id);
    }
  }, [stores, selectedId]);

  useEffect(() => {
    setMobileOpen(false);
    setUserOpen(false);
    setPaletteOpen(false);
  }, [location.pathname]);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "k") {
        event.preventDefault();
        togglePalette();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [togglePalette]);

  const store = stores.find((entry) => entry.id === selectedId) ?? null;
  const pageTitle = PAGE_TITLES[location.pathname] ?? "CloudWare";

  function selectStore(id: string) {
    setSelectedId(id);
    localStorage.setItem("cw_store", id);
  }

  async function refreshStores() {
    await refresh();
  }

  async function signOut() {
    try {
      await logout();
      navigate("/login", { replace: true });
    } catch (cause) {
      toast.error("Déconnexion impossible", errorMessage(cause));
    }
  }

  const workspace: WorkspaceValue | null = store
    ? { store, stores, selectStore, refreshStores }
    : null;

  return (
    <div className="min-h-screen">
      <div className="grid-bg pointer-events-none fixed inset-0 opacity-40" />

      {/* Mobile overlay */}
      {mobileOpen && (
        <div
          className="fixed inset-0 z-40 bg-black/70 backdrop-blur-sm lg:hidden"
          onClick={() => setMobileOpen(false)}
        />
      )}

      <aside
        className={cn(
          "fixed inset-y-0 left-0 z-50 flex w-[268px] flex-col border-r border-line/80 bg-panel/85 backdrop-blur-2xl transition-transform duration-300 lg:translate-x-0",
          mobileOpen ? "translate-x-0" : "-translate-x-full",
        )}
      >
        <div className="flex h-[72px] items-center justify-between border-b border-line/60 px-5">
          <Link to="/app" className="flex items-center gap-2.5">
            <LogoMark size={30} />
            <span className="text-[16px] font-bold tracking-tight text-mist">
              Cloud<span className="text-neon">Ware</span>
            </span>
          </Link>
          <button
            className="rounded-lg p-1.5 text-faint hover:bg-panel-2 hover:text-mist lg:hidden"
            onClick={() => setMobileOpen(false)}
            aria-label="Fermer le menu"
          >
            <X size={18} />
          </button>
        </div>

        <div className="px-4 pt-4">
          {store ? (
            <div className="relative">
              <div className="flex items-center gap-2.5 rounded-xl border border-line bg-ink/40 p-2.5 pr-8">
                <div
                  className="flex h-9 w-9 shrink-0 items-center justify-center rounded-lg text-xs font-bold text-ink"
                  style={{ background: store.brand_color }}
                >
                  {initials(store.name)}
                </div>
                <div className="min-w-0">
                  <p className="truncate text-xs font-semibold text-mist">{store.name}</p>
                  <p className="truncate font-mono text-[10px] text-faint">/{store.slug}</p>
                </div>
                <ChevronDown
                  size={14}
                  className="pointer-events-none absolute right-3 top-1/2 -translate-y-1/2 text-faint"
                />
              </div>
              {stores.length > 1 && (
                <select
                  className="absolute inset-0 cursor-pointer opacity-0"
                  value={selectedId}
                  onChange={(event) => selectStore(event.target.value)}
                  aria-label="Changer de boutique"
                >
                  {stores.map((entry) => (
                    <option key={entry.id} value={entry.id}>
                      {entry.name}
                    </option>
                  ))}
                </select>
              )}
            </div>
          ) : (
            <button
              onClick={() => setCreateOpen(true)}
              className="flex w-full items-center gap-2 rounded-xl border border-dashed border-line p-3 text-xs text-muted hover:border-neon/30 hover:text-mist"
            >
              <Plus size={14} /> Créer une boutique
            </button>
          )}
        </div>

        <nav className="no-scrollbar flex-1 overflow-y-auto px-3 py-5">
          {NAV.map((group) => (
            <div key={group.section} className="mb-5">
              <p className="px-3 pb-2 text-[10px] font-bold uppercase tracking-[0.18em] text-faint/80">
                {group.section}
              </p>
              <div className="space-y-0.5">
                {group.items.map(({ to, label, icon: Icon, end }) => (
                  <NavLink
                    key={to}
                    to={to}
                    end={end}
                    className={({ isActive }) =>
                      cn(
                        "group flex items-center gap-2.5 rounded-lg px-3 py-2 text-[13px] font-medium transition",
                        isActive
                          ? "bg-neon/10 text-neon shadow-[inset_0_0_0_1px_rgba(34,211,238,0.12)]"
                          : "text-muted hover:bg-panel-2 hover:text-mist",
                      )
                    }
                  >
                    <Icon size={16} strokeWidth={1.8} />
                    {label}
                    {to === "/app/licensing" && (
                      <span className="ml-auto rounded bg-violet/10 px-1.5 py-0.5 text-[9px] font-bold uppercase tracking-wide text-violet">
                        Core
                      </span>
                    )}
                    {to === "/app/support" && (
                      <span className="ml-auto flex items-center gap-1 rounded bg-lime/10 px-1.5 py-0.5 text-[9px] font-bold uppercase tracking-wide text-lime">
                        <span className="h-1 w-1 rounded-full bg-lime" /> Live
                      </span>
                    )}
                    {to === "/app/domain" && (
                      <span className="ml-auto rounded bg-neon/10 px-1.5 py-0.5 text-[9px] font-bold uppercase tracking-wide text-neon">
                        Pro
                      </span>
                    )}
                    {(to === "/app/theme" || to === "/app/import") && (
                      <span className="ml-auto rounded bg-violet/10 px-1.5 py-0.5 text-[9px] font-bold uppercase tracking-wide text-violet">
                        New
                      </span>
                    )}
                    {to === "/app/launch" && (
                      <span className="ml-auto rounded bg-lime/10 px-1.5 py-0.5 text-[9px] font-bold uppercase tracking-wide text-lime">
                        New
                      </span>
                    )}
                    {to === "/app/patchnotes" && (
                      <span className="ml-auto rounded bg-amber/10 px-1.5 py-0.5 text-[9px] font-bold uppercase tracking-wide text-amber">
                        0.1.3
                      </span>
                    )}
                  </NavLink>
                ))}
              </div>
            </div>
          ))}

          <div className="mx-1 mt-2 rounded-xl border border-line bg-panel-2/60 p-3.5">
            <div className="flex items-center gap-2 text-xs font-semibold text-mist">
              <Sparkles size={14} className="text-violet" />
              Prêt pour vos agents
            </div>
            <p className="mt-1.5 text-[11px] leading-relaxed text-muted">
              Connectez Claude ou Cursor au MCP CloudWare pour piloter la boutique en langage naturel.
            </p>
            <Link
              to="/app/developers"
              className="mt-2.5 inline-flex items-center gap-1 text-[11px] font-semibold text-neon hover:text-cyan-200"
            >
              Configurer le MCP <ExternalLink size={11} />
            </Link>
          </div>
        </nav>

        <div className="border-t border-line/60 p-4">
          <div className="mb-3 flex items-center justify-between px-1 text-[10px] text-faint">
            <span className="flex items-center gap-1.5">
              <span className="h-1.5 w-1.5 rounded-full bg-lime shadow-[0_0_8px_rgba(163,230,53,0.6)]" />
              Self-hosted
            </span>
            <span className="font-mono">v0.1.3</span>
          </div>
          <button
            onClick={signOut}
            className="flex w-full items-center gap-2.5 rounded-lg px-3 py-2 text-xs font-medium text-muted transition hover:bg-rose/10 hover:text-rose"
          >
            <LogOut size={15} />
            Se déconnecter
          </button>
        </div>
      </aside>

      <div className="relative lg:pl-[268px]">
        <header className="sticky top-0 z-30 flex h-[72px] items-center justify-between gap-4 border-b border-line/60 bg-ink/70 px-4 backdrop-blur-xl sm:px-6 lg:px-8">
          <div className="flex min-w-0 items-center gap-3">
            <button
              className="rounded-lg border border-line p-2 text-muted hover:text-mist lg:hidden"
              onClick={() => setMobileOpen(true)}
              aria-label="Ouvrir le menu"
            >
              <Menu size={18} />
            </button>
            <div className="min-w-0">
              <p className="truncate text-[10px] font-semibold uppercase tracking-[0.16em] text-faint">
                {store?.name ?? "CloudWare"}
              </p>
              <h2 className="truncate text-sm font-bold text-mist">{pageTitle}</h2>
            </div>
          </div>

          <div className="flex items-center gap-2">
            <button
              onClick={() => setPaletteOpen(true)}
              className="hidden items-center gap-2 rounded-lg border border-line bg-panel-2/60 py-1.5 pl-2.5 pr-2 text-[11px] text-faint transition hover:border-neon/30 hover:text-muted sm:flex"
              aria-label="Ouvrir la palette de commandes"
            >
              <Search size={13} />
              Rechercher
              <kbd className="ml-2 flex items-center gap-0.5 rounded border border-line bg-ink/60 px-1.5 py-0.5 font-mono text-[9px]">
                <Command size={8} /> K
              </kbd>
            </button>
            {store && (
              <>
                <span className="hidden items-center gap-1.5 rounded-full border border-lime/20 bg-lime/5 px-2.5 py-1 text-[10px] font-semibold text-lime sm:flex">
                  <span className="h-1.5 w-1.5 rounded-full bg-lime" />
                  En ligne
                </span>
                <Link
                  to={`/s/${store.slug}`}
                  target="_blank"
                  className="btn btn-secondary btn-sm hidden sm:inline-flex"
                >
                  <StoreIcon size={13} />
                  Voir la boutique
                  <ExternalLink size={11} />
                </Link>
              </>
            )}
            <div className="relative">
              <button
                onClick={() => setUserOpen((value) => !value)}
                className="flex h-9 w-9 items-center justify-center rounded-full border border-line bg-gradient-to-br from-panel-3 to-panel text-xs font-bold text-mist transition hover:border-neon/40"
                aria-label="Compte"
              >
                {session ? initials(session.user.name) : "CW"}
              </button>
              {userOpen && (
                <>
                  <div className="fixed inset-0 z-20" onClick={() => setUserOpen(false)} />
                  <div className="absolute right-0 z-30 mt-2 w-60 animate-pop rounded-xl border border-line bg-panel p-2 shadow-2xl">
                    <div className="border-b border-line-soft px-3 py-2.5">
                      <p className="truncate text-sm font-semibold text-mist">{session?.user.name}</p>
                      <p className="truncate text-xs text-muted">{session?.user.email}</p>
                      <span className="mt-2 inline-flex rounded border border-line bg-panel-2 px-1.5 py-0.5 text-[9px] font-bold uppercase tracking-wider text-faint">
                        {session?.user.role} · owner
                      </span>
                    </div>
                    <button
                      onClick={() => {
                        setUserOpen(false);
                        setCreateOpen(true);
                      }}
                      className="mt-1 flex w-full items-center gap-2 rounded-lg px-3 py-2 text-xs text-muted hover:bg-panel-2 hover:text-mist"
                    >
                      <Plus size={14} /> Nouvelle boutique
                    </button>
                    <button
                      onClick={() => {
                        setUserOpen(false);
                        navigate("/app/developers");
                      }}
                      className="flex w-full items-center gap-2 rounded-lg px-3 py-2 text-xs text-muted hover:bg-panel-2 hover:text-mist"
                    >
                      <Code2 size={14} /> Clés API & MCP
                    </button>
                    <button
                      onClick={signOut}
                      className="flex w-full items-center gap-2 rounded-lg px-3 py-2 text-xs text-muted hover:bg-rose/10 hover:text-rose"
                    >
                      <LogOut size={14} /> Se déconnecter
                    </button>
                  </div>
                </>
              )}
            </div>
          </div>
        </header>

        <main className="mx-auto w-full max-w-[1400px] px-4 py-7 sm:px-6 lg:px-8">
          {workspace ? (
            <WorkspaceContext.Provider value={workspace}>
              <Suspense
                fallback={
                  <div className="flex min-h-[50vh] flex-col items-center justify-center gap-3 text-muted">
                    <Spinner className="h-5 w-5" />
                    <span className="text-[10px] uppercase tracking-[0.2em]">
                      Chargement de la page
                    </span>
                  </div>
                }
              >
                <Outlet />
              </Suspense>
            </WorkspaceContext.Provider>
          ) : (
            <NoStore onCreate={() => setCreateOpen(true)} />
          )}
        </main>
      </div>

      <CreateStoreModal
        open={createOpen}
        onClose={() => setCreateOpen(false)}
        onCreated={(created) => selectStore(created.id)}
      />

      {workspace && <CommandPalette />}
    </div>
  );
}

export function DashboardLoading() {
  return (
    <div className="flex min-h-screen items-center justify-center">
      <div className="flex flex-col items-center gap-3 text-muted">
        <Spinner className="h-6 w-6" />
        <span className="text-xs uppercase tracking-[0.2em]">Chargement de CloudWare</span>
      </div>
    </div>
  );
}

export function StorePill({ store }: { store: Store }) {
  return (
    <span className="inline-flex items-center gap-2 rounded-full border border-line bg-panel px-3 py-1.5 text-xs font-medium text-mist">
      <span className="h-2 w-2 rounded-full" style={{ background: store.brand_color }} />
      {store.name}
    </span>
  );
}

export const LayoutIcons = { Boxes, TicketPercent, Zap };
