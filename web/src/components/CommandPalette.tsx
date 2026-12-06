import { useEffect, useMemo, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { useNavigate } from "react-router-dom";
import {
  ArrowRight,
  ArrowUpRight,
  Bot,
  Command,
  CornerDownLeft,
  LayoutDashboard,
  Package,
  Palette,
  Search,
  Sparkles,
  Store,
  Upload,
  X,
} from "lucide-react";
import { useWorkspace } from "../lib/workspace";
import { cn } from "../lib/utils";

interface CommandItem {
  id: string;
  label: string;
  hint: string;
  group: "Pages" | "Actions" | "Boutiques";
  icon: typeof LayoutDashboard;
  keywords?: string;
  run: () => void;
}

const PAGES: { to: string; label: string; hint: string; icon: typeof LayoutDashboard }[] = [
  { to: "/app", label: "Vue d'ensemble", hint: "Pilotage · revenus, commandes, licences", icon: LayoutDashboard },
  { to: "/app/orders", label: "Commandes", hint: "Pilotage · livraison et paiements", icon: Package },
  { to: "/app/products", label: "Produits", hint: "Catalogue · variantes, prix, stock", icon: Package },
  { to: "/app/theme", label: "Studio de thème", hint: "0.1.2 · identité du storefront", icon: Palette },
  { to: "/app/import", label: "Importer un catalogue", hint: "0.1.2 · SellAuth, Sellix, JSON, CSV", icon: Upload },
  { to: "/app/licensing", label: "Licences", hint: "Catalogue · applications, HWID", icon: Sparkles },
  { to: "/app/developers", label: "API · MCP · Webhooks", hint: "Développeurs · agents et clés", icon: Bot },
  { to: "/app/security", label: "Sécurité & audit", hint: "Développeurs · sessions et journal", icon: Sparkles },
  { to: "/app/settings", label: "Identité & Stripe", hint: "Configuration de la boutique", icon: Store },
  { to: "/app/patchnotes", label: "Nouveautés 0.1.2", hint: "100+ features · changelog", icon: Sparkles },
];

export function CommandPalette({ open, onClose }: { open: boolean; onClose: () => void }) {
  const { store, stores, selectStore } = useWorkspace();
  const navigate = useNavigate();
  const [query, setQuery] = useState("");
  const [active, setActive] = useState(0);
  const inputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    if (!open) return;
    setQuery("");
    setActive(0);
    const timer = window.setTimeout(() => inputRef.current?.focus(), 40);
    return () => window.clearTimeout(timer);
  }, [open]);

  const items = useMemo<CommandItem[]>(() => {
    const pages: CommandItem[] = PAGES.map((page) => ({
      id: page.to,
      label: page.label,
      hint: page.hint,
      group: "Pages",
      icon: page.icon,
      keywords: `${page.label} ${page.hint}`.toLowerCase(),
      run: () => navigate(page.to),
    }));
    const actions: CommandItem[] = [
      {
        id: "action-storefront",
        label: "Ouvrir le storefront",
        hint: `Voir /s/${store.slug} dans un nouvel onglet`,
        group: "Actions",
        icon: ArrowUpRight,
        keywords: "voir boutique site public storefront",
        run: () => window.open(`/s/${store.slug}`, "_blank", "noopener,noreferrer"),
      },
      {
        id: "action-product",
        label: "Créer un produit",
        hint: "Ouvrir le catalogue et ajouter une variante",
        group: "Actions",
        icon: Package,
        keywords: "nouveau produit ajouter catalogue",
        run: () => navigate("/app/products"),
      },
      {
        id: "action-theme",
        label: "Personnaliser le thème",
        hint: "Couleurs, typographie, hero et CSS",
        group: "Actions",
        icon: Palette,
        keywords: "theme studio design couleur css",
        run: () => navigate("/app/theme"),
      },
      {
        id: "action-import",
        label: "Importer depuis SellAuth",
        hint: "Clé API, aperçu puis application",
        group: "Actions",
        icon: Upload,
        keywords: "sellauth sellix import shop catalogue",
        run: () => navigate("/app/import"),
      },
    ];
    const storeItems: CommandItem[] = stores.map((entry) => ({
      id: `store-${entry.id}`,
      label: entry.name,
      hint: `/s/${entry.slug} · ${entry.currency}`,
      group: "Boutiques",
      icon: Store,
      keywords: `${entry.name} ${entry.slug} boutique store`.toLowerCase(),
      run: () => selectStore(entry.id),
    }));
    return [...pages, ...actions, ...storeItems];
  }, [navigate, selectStore, store.slug, stores]);

  const results = useMemo(() => {
    const needle = query.trim().toLowerCase();
    if (!needle) return items;
    return items.filter((item) => item.keywords?.includes(needle) || item.label.toLowerCase().includes(needle));
  }, [items, query]);

  useEffect(() => {
    setActive((value) => Math.min(value, Math.max(results.length - 1, 0)));
  }, [results.length]);

  useEffect(() => {
    if (!open) return;
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        onClose();
      }
      if (event.key === "ArrowDown") {
        event.preventDefault();
        setActive((value) => (results.length ? (value + 1) % results.length : 0));
      }
      if (event.key === "ArrowUp") {
        event.preventDefault();
        setActive((value) => (results.length ? (value - 1 + results.length) % results.length : 0));
      }
      if (event.key === "Enter" && results[active]) {
        event.preventDefault();
        results[active].run();
        onClose();
      }
    };
    document.addEventListener("keydown", onKey);
    return () => document.removeEventListener("keydown", onKey);
  }, [active, onClose, open, results]);

  if (!open) return null;

  let lastGroup = "";

  return createPortal(
    <div
      className="fixed inset-0 z-[90] flex animate-fade items-start justify-center bg-black/70 px-4 pt-[12vh] backdrop-blur-sm"
      onMouseDown={(event) => {
        if (event.target === event.currentTarget) onClose();
      }}
    >
      <div className="w-full max-w-xl animate-pop overflow-hidden rounded-2xl border border-line bg-panel shadow-[0_40px_120px_-20px_rgba(0,0,0,0.9)]">
        <div className="flex items-center gap-3 border-b border-line px-4 py-3">
          <Search size={16} className="shrink-0 text-faint" />
          <input
            ref={inputRef}
            value={query}
            onChange={(event) => {
              setQuery(event.target.value);
              setActive(0);
            }}
            placeholder="Rechercher une page, une action, une boutique…"
            className="h-7 flex-1 bg-transparent text-sm text-mist outline-none placeholder:text-faint"
          />
          <kbd className="hidden rounded border border-line bg-panel-2 px-1.5 py-0.5 font-mono text-[9px] text-faint sm:block">
            esc
          </kbd>
          <button onClick={onClose} className="rounded p-1 text-faint hover:text-mist sm:hidden">
            <X size={15} />
          </button>
        </div>

        <div className="no-scrollbar max-h-[min(52vh,420px)] overflow-y-auto p-2">
          {results.length === 0 ? (
            <div className="px-4 py-10 text-center">
              <p className="text-sm font-semibold text-mist">Aucune commande</p>
              <p className="mt-1 text-xs text-muted">Essayez « thème », « commandes » ou « import ».</p>
            </div>
          ) : (
            results.map((item, index) => {
              const Icon = item.icon;
              const showGroup = item.group !== lastGroup;
              lastGroup = item.group;
              return (
                <div key={item.id}>
                  {showGroup && (
                    <p className="px-3 pb-1 pt-3 text-[9px] font-bold uppercase tracking-[0.16em] text-faint first:pt-1">
                      {item.group}
                    </p>
                  )}
                  <button
                    onMouseMove={() => setActive(index)}
                    onClick={() => {
                      item.run();
                      onClose();
                    }}
                    className={cn(
                      "flex w-full items-center gap-3 rounded-lg px-3 py-2.5 text-left transition",
                      active === index ? "bg-neon/10 text-mist" : "text-muted hover:bg-panel-2",
                    )}
                  >
                    <span
                      className={cn(
                        "flex h-7 w-7 shrink-0 items-center justify-center rounded-md border",
                        active === index
                          ? "border-neon/30 bg-neon/10 text-neon"
                          : "border-line bg-panel-2 text-faint",
                      )}
                    >
                      <Icon size={13} />
                    </span>
                    <span className="min-w-0 flex-1">
                      <span className="block truncate text-xs font-semibold text-mist">
                        {item.label}
                      </span>
                      <span className="block truncate text-[10px] text-faint">{item.hint}</span>
                    </span>
                    {active === index ? (
                      <CornerDownLeft size={12} className="shrink-0 text-neon" />
                    ) : (
                      <ArrowRight size={12} className="shrink-0 text-faint/40" />
                    )}
                  </button>
                </div>
              );
            })
          )}
        </div>

        <div className="flex items-center justify-between border-t border-line bg-panel-2/30 px-4 py-2 text-[9px] text-faint">
          <span className="flex items-center gap-2">
            <span className="flex items-center gap-1">
              <kbd className="rounded border border-line bg-panel px-1 py-0.5 font-mono">↑</kbd>
              <kbd className="rounded border border-line bg-panel px-1 py-0.5 font-mono">↓</kbd>
              naviguer
            </span>
            <span className="flex items-center gap-1">
              <kbd className="rounded border border-line bg-panel px-1 py-0.5 font-mono">↵</kbd>
              ouvrir
            </span>
          </span>
          <span className="flex items-center gap-1">
            <Command size={10} /> CloudWare 0.1.2
          </span>
        </div>
      </div>
    </div>,
    document.body,
  );
}
