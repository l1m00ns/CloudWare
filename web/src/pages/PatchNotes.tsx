import { useMemo, useState } from "react";
import { Link } from "react-router-dom";
import {
  ArrowRight,
  ArrowUpRight,
  Bot,
  CheckCircle2,
  Filter,
  Layers,
  Palette,
  Rocket,
  Search,
  ShieldCheck,
  Sparkles,
  Store,
  Wand2,
  X,
} from "lucide-react";
import {
  RELEASE_DATE,
  RELEASE_GROUPS,
  RELEASE_NAME,
  RELEASE_TAGS,
  RELEASE_VERSION,
  TOTAL_FEATURES,
} from "../lib/changelog";
import { PageHeader } from "../components/ui";
import { cn } from "../lib/utils";

const GROUP_ICONS: Record<string, typeof Sparkles> = {
  launch: Rocket,
  console: Layers,
  theme: Palette,
  import: Store,
  mcp: Bot,
  commerce: Rocket,
  licensing: ShieldCheck,
  privacy: ShieldCheck,
  infra: Layers,
};

const TAG_LABELS: Record<string, { label: string; className: string }> = {
  new: { label: "Nouveau", className: "border-neon/25 bg-neon/10 text-neon" },
  improved: { label: "Amélioré", className: "border-violet/25 bg-violet/10 text-violet" },
  fixed: { label: "Corrigé", className: "border-amber/25 bg-amber/10 text-amber" },
  security: { label: "Sécurité", className: "border-lime/25 bg-lime/10 text-lime" },
  agent: { label: "Agents", className: "border-fuchsia-400/25 bg-fuchsia-400/10 text-fuchsia-300" },
};

export function PatchNotes() {
  const [query, setQuery] = useState("");
  const [tag, setTag] = useState<(typeof RELEASE_TAGS)[number]["id"]>("all");

  const filtered = useMemo(() => {
    const needle = query.trim().toLowerCase();
    return RELEASE_GROUPS.map((group) => {
      const features = group.features.filter((feature) => {
        const tagOk =
          tag === "all" ||
          feature.tag === tag ||
          (tag === "improved" && !feature.tag);
        if (!tagOk) return false;
        if (!needle) return true;
        return (
          feature.title.toLowerCase().includes(needle) ||
          feature.detail.toLowerCase().includes(needle) ||
          group.title.toLowerCase().includes(needle)
        );
      });
      return { ...group, features };
    }).filter((group) => group.features.length > 0);
  }, [query, tag]);

  const visibleCount = filtered.reduce((total, group) => total + group.features.length, 0);

  return (
    <div className="animate-fade">
      <PageHeader
        eyebrow="Nouveautés"
        title="CloudWare 0.1.3 — Launch."
        description="La console est désormais embarquée dans le binaire, le Launch Center audite chaque boutique et le MCP passe à 25 outils."
        actions={
          <>
            <Link to={`/app/theme`} className="btn btn-secondary">
              <Palette size={15} /> Studio
            </Link>
            <Link to="/app/import" className="btn btn-primary">
              <Store size={15} /> Importer
            </Link>
          </>
        }
      />

      <section className="relative overflow-hidden rounded-2xl border border-line bg-panel p-6 sm:p-8">
        <div className="pointer-events-none absolute -right-20 -top-24 h-64 w-64 rounded-full bg-violet/20 blur-3xl" />
        <div className="pointer-events-none absolute -bottom-24 left-1/3 h-56 w-56 rounded-full bg-neon/10 blur-3xl" />
        <div className="relative grid gap-6 lg:grid-cols-[1fr_auto] lg:items-end">
          <div>
            <div className="flex flex-wrap items-center gap-2">
              <span className="badge border-neon/25 bg-neon/10 text-neon">
                v{RELEASE_VERSION}
              </span>
              <span className="badge border-violet/25 bg-violet/10 text-violet">
                <Sparkles size={10} /> {RELEASE_NAME}
              </span>
              <span className="text-[10px] uppercase tracking-[0.16em] text-faint">
                {RELEASE_DATE}
              </span>
            </div>
            <h2 className="mt-4 max-w-2xl text-2xl font-bold tracking-tight text-mist sm:text-[34px] sm:leading-[1.15]">
              Un binaire. <span className="text-neon">Toute la plateforme.</span> Un lancement{" "}
              <span className="text-violet">sans angle mort</span>.
            </h2>
            <p className="mt-3 max-w-xl text-sm leading-relaxed text-muted">
              SPA embarquée, Launch Center, personnalisation du logo au CTA, MCP à 25 outils,
              durcissement CSP/CORS et landing reconstruite. Toujours local et sans télémétrie.
            </p>
          </div>
          <div className="grid grid-cols-3 gap-2.5 lg:min-w-[300px]">
            {[
              [`${TOTAL_FEATURES}+`, "features"],
              [String(RELEASE_GROUPS.length), "chantiers"],
              ["0", "télémétrie"],
            ].map(([value, label]) => (
              <div
                key={label}
                className="rounded-xl border border-line bg-ink/40 px-3 py-3 text-center"
              >
                <p className="text-xl font-bold tracking-tight text-mist">{value}</p>
                <p className="mt-0.5 text-[9px] font-semibold uppercase tracking-[0.14em] text-faint">
                  {label}
                </p>
              </div>
            ))}
          </div>
        </div>
      </section>

      <div className="mt-5 grid gap-5 xl:grid-cols-[220px_minmax(0,1fr)]">
        <aside className="hidden xl:block">
          <div className="sticky top-[92px]">
            <p className="mb-2 px-2 text-[9px] font-bold uppercase tracking-[0.18em] text-faint">
              Sommaire
            </p>
            <nav className="space-y-0.5">
              {RELEASE_GROUPS.map((group, index) => {
                const Icon = GROUP_ICONS[group.id] ?? Sparkles;
                return (
                  <a
                    key={group.id}
                    href={`#release-${group.id}`}
                    className="group flex items-center gap-2 rounded-lg px-2.5 py-2 text-[11px] text-muted transition hover:bg-panel-2 hover:text-mist"
                  >
                    <span className="w-4 font-mono text-[9px] text-faint">
                      {String(index + 1).padStart(2, "0")}
                    </span>
                    <Icon size={13} className="text-faint group-hover:text-neon" />
                    <span className="min-w-0 flex-1 truncate">{group.title}</span>
                    <span className="text-[9px] text-faint">{group.features.length}</span>
                  </a>
                );
              })}
            </nav>
            <div className="mt-4 rounded-xl border border-line bg-panel-2/50 p-3.5">
              <p className="flex items-center gap-1.5 text-[10px] font-bold text-mist">
                <Wand2 size={12} className="text-violet" /> À essayer
              </p>
              <p className="mt-1.5 text-[10px] leading-relaxed text-faint">
                                  Ouvrez la palette avec ⌘K puis tapez « launch », « thème » ou « import ».
              </p>
            </div>
          </div>
        </aside>

        <div>
          <div className="sticky top-[72px] z-20 -mx-1 mb-5 rounded-xl border border-line bg-ink/85 px-3 py-2.5 backdrop-blur-xl">
            <div className="flex flex-col gap-2 sm:flex-row sm:items-center">
              <div className="relative flex-1">
                <Search
                  size={14}
                  className="pointer-events-none absolute left-3 top-1/2 -translate-y-1/2 text-faint"
                />
                <input
                  value={query}
                  onChange={(event) => setQuery(event.target.value)}
                  placeholder="Rechercher dans les 100+ nouveautés…"
                  className="h-9 w-full rounded-lg border border-line bg-panel-2/50 pl-9 pr-8 text-xs text-mist outline-none placeholder:text-faint focus:border-neon/40"
                />
                {query && (
                  <button
                    onClick={() => setQuery("")}
                    className="absolute right-2 top-1/2 -translate-y-1/2 rounded p-1 text-faint hover:text-mist"
                    aria-label="Effacer"
                  >
                    <X size={12} />
                  </button>
                )}
              </div>
              <div className="no-scrollbar flex items-center gap-1 overflow-x-auto">
                <Filter size={12} className="mr-1 hidden shrink-0 text-faint sm:block" />
                {RELEASE_TAGS.map((entry) => (
                  <button
                    key={entry.id}
                    onClick={() => setTag(entry.id)}
                    className={cn(
                      "shrink-0 rounded-full border px-2.5 py-1 text-[10px] font-semibold transition",
                      tag === entry.id
                        ? "border-neon/40 bg-neon/10 text-neon"
                        : "border-line bg-panel-2/40 text-faint hover:text-muted",
                    )}
                  >
                    {entry.label}
                  </button>
                ))}
              </div>
              <span className="hidden shrink-0 text-[10px] text-faint sm:block">
                {visibleCount} / {TOTAL_FEATURES}
              </span>
            </div>
          </div>

          {filtered.length === 0 ? (
            <div className="card flex flex-col items-center px-6 py-16 text-center">
              <Search size={22} className="text-faint" />
              <p className="mt-3 text-sm font-semibold text-mist">Aucun résultat</p>
              <p className="mt-1 text-xs text-muted">
                Essayez « thème », « import », « sécurité » ou effacez les filtres.
              </p>
              <button
                onClick={() => {
                  setQuery("");
                  setTag("all");
                }}
                className="btn btn-secondary btn-sm mt-4"
              >
                Tout afficher
              </button>
            </div>
          ) : (
            <div className="space-y-5">
              {filtered.map((group) => {
                const Icon = GROUP_ICONS[group.id] ?? Sparkles;
                return (
                  <section
                    key={group.id}
                    id={`release-${group.id}`}
                    className="card scroll-mt-36 overflow-hidden"
                  >
                    <div className="flex items-start gap-3 border-b border-line-soft bg-panel-2/30 px-5 py-4">
                      <span className="flex h-9 w-9 shrink-0 items-center justify-center rounded-xl border border-line bg-panel text-neon">
                        <Icon size={16} />
                      </span>
                      <div className="min-w-0 flex-1">
                        <div className="flex items-center gap-2">
                          <h3 className="text-sm font-bold text-mist">{group.title}</h3>
                          <span className="rounded-full border border-line bg-panel-2 px-1.5 py-0.5 text-[9px] font-semibold text-faint">
                            {group.features.length}
                          </span>
                        </div>
                        <p className="mt-0.5 text-[11px] leading-relaxed text-muted">{group.blurb}</p>
                      </div>
                    </div>
                    <div className="grid gap-px bg-line-soft sm:grid-cols-2">
                      {group.features.map((feature) => {
                        const tagInfo = feature.tag ? TAG_LABELS[feature.tag] : null;
                        return (
                          <article
                            key={feature.title}
                            className="group bg-panel px-5 py-4 transition hover:bg-panel-2/40"
                          >
                            <div className="flex items-start justify-between gap-2">
                              <h4 className="text-xs font-bold leading-snug text-mist">
                                {feature.title}
                              </h4>
                              {tagInfo && (
                                <span
                                  className={cn(
                                    "shrink-0 rounded-full border px-1.5 py-0.5 text-[8px] font-bold uppercase tracking-wide",
                                    tagInfo.className,
                                  )}
                                >
                                  {tagInfo.label}
                                </span>
                              )}
                            </div>
                            <p className="mt-1.5 text-[10.5px] leading-relaxed text-muted">
                              {feature.detail}
                            </p>
                          </article>
                        );
                      })}
                    </div>
                  </section>
                );
              })}
            </div>
          )}

          <section className="card mt-5 p-5 sm:p-6">
            <div className="flex flex-col justify-between gap-4 sm:flex-row sm:items-center">
              <div>
                <p className="text-[10px] font-bold uppercase tracking-[0.16em] text-faint">
                  Ensuite
                </p>
                <h3 className="mt-1 text-sm font-bold text-mist">
                  0.1.4 — collaboration, thèmes partagés, import planifié.
                </h3>
                <p className="mt-1 max-w-lg text-[11px] leading-relaxed text-muted">
                  Les prochains chantiers arrivent sans télémétrie : rôles multiples, export de
                  thème, synchronisation planifiée des catalogues et diff d'import.
                </p>
              </div>
              <Link to="/app/developers" className="btn btn-secondary shrink-0">
                <Bot size={14} /> API & MCP <ArrowUpRight size={13} />
              </Link>
            </div>
            <div className="mt-5 flex flex-wrap gap-2 border-t border-line-soft pt-4">
              {["Thèmes partagés", "Import planifié", "Rôles & permissions", "Diff de catalogue", "Webhooks d'import"].map(
                (item) => (
                  <span
                    key={item}
                    className="inline-flex items-center gap-1 rounded-full border border-line bg-panel-2/50 px-2.5 py-1 text-[9px] text-faint"
                  >
                    <CheckCircle2 size={9} /> {item}
                  </span>
                ),
              )}
            </div>
          </section>

          <div className="mt-5 flex items-center justify-between rounded-xl border border-line bg-panel/60 px-4 py-3 text-[10px] text-faint">
            <span>CloudWare · self-hosted · aucune donnée collectée</span>
            <Link to="/app" className="flex items-center gap-1 text-neon hover:text-cyan-200">
              Retour à la console <ArrowRight size={11} />
            </Link>
          </div>
        </div>
      </div>
    </div>
  );
}

export const PatchNotesIcons = { Sparkles, Palette };
