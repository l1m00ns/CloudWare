import { useEffect, useMemo, useState, type CSSProperties, type ReactNode } from "react";
import { Link } from "react-router-dom";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  ArrowUpRight,
  Check,
  Contrast,
  Eye,
  LayoutGrid,
  Monitor,
  Palette,
  Plus,
  RotateCcw,
  Save,
  Search,
  Smartphone,
  Sparkles,
  Trash2,
  Type,
  Wand2,
} from "lucide-react";
import { api, errorMessage } from "../lib/api";
import type { StoreTheme, ThemePreset, ThemeResponse } from "../lib/types";
import { useWorkspace } from "../lib/workspace";
import { useToast } from "../lib/toast";
import {
  Button,
  ConfirmModal,
  Field,
  Input,
  PageHeader,
  Select,
  Spinner,
  Textarea,
} from "../components/ui";
import { cn } from "../lib/utils";

const FONT_STACKS: Record<string, string> = {
  manrope: "'Manrope Variable', 'Avenir Next', ui-sans-serif, system-ui, sans-serif",
  inter: "Inter, 'Segoe UI', ui-sans-serif, system-ui, sans-serif",
  "space-grotesk": "'Space Grotesk', 'Avenir Next', ui-sans-serif, sans-serif",
  "dm-sans": "'DM Sans', 'Avenir Next', ui-sans-serif, sans-serif",
  playfair: "Playfair Display, Georgia, 'Times New Roman', serif",
  "jetbrains-mono": "'JetBrains Mono', ui-monospace, monospace",
  system: "ui-sans-serif, system-ui, -apple-system, sans-serif",
};

const FONT_OPTIONS = [
  ["manrope", "Manrope"],
  ["inter", "Inter"],
  ["space-grotesk", "Space Grotesk"],
  ["dm-sans", "DM Sans"],
  ["playfair", "Playfair Display"],
  ["jetbrains-mono", "JetBrains Mono"],
  ["system", "Système"],
];

function Panel({
  title,
  description,
  icon: Icon,
  children,
  action,
}: {
  title: string;
  description: string;
  icon: typeof Palette;
  children: ReactNode;
  action?: ReactNode;
}) {
  return (
    <section className="card p-5 sm:p-6">
      <div className="mb-5 flex items-start gap-3">
        <span className="flex h-9 w-9 shrink-0 items-center justify-center rounded-xl border border-line bg-panel-2 text-neon">
          <Icon size={16} />
        </span>
        <div className="min-w-0 flex-1">
          <h2 className="text-sm font-bold text-mist">{title}</h2>
          <p className="mt-0.5 text-[11px] leading-relaxed text-muted">{description}</p>
        </div>
        {action}
      </div>
      {children}
    </section>
  );
}

function ColorField({
  label,
  value,
  onChange,
}: {
  label: string;
  value: string;
  onChange: (value: string) => void;
}) {
  return (
    <label className="flex items-center gap-3 rounded-xl border border-line bg-panel-2/50 p-2.5">
      <span
        className="relative h-9 w-9 shrink-0 overflow-hidden rounded-lg border border-white/10"
        style={{ background: value }}
      >
        <input
          type="color"
          value={value}
          onChange={(event) => onChange(event.target.value)}
          className="absolute inset-0 h-full w-full cursor-pointer opacity-0"
          aria-label={label}
        />
      </span>
      <span className="min-w-0 flex-1">
        <span className="block text-[11px] font-semibold text-mist">{label}</span>
        <input
          value={value}
          onChange={(event) => onChange(event.target.value)}
          className="mt-0.5 w-full bg-transparent font-mono text-[10px] uppercase text-faint outline-none focus:text-muted"
          spellCheck={false}
        />
      </span>
    </label>
  );
}

function Toggle({
  label,
  hint,
  checked,
  onChange,
}: {
  label: string;
  hint?: string;
  checked: boolean;
  onChange: (value: boolean) => void;
}) {
  return (
    <button
      type="button"
      onClick={() => onChange(!checked)}
      className="flex w-full items-center justify-between gap-4 rounded-xl border border-line bg-panel-2/40 px-3.5 py-3 text-left transition hover:border-line"
    >
      <span>
        <span className="block text-xs font-semibold text-mist">{label}</span>
        {hint && <span className="mt-0.5 block text-[10px] leading-relaxed text-faint">{hint}</span>}
      </span>
      <span
        className={cn(
          "relative h-5 w-9 shrink-0 rounded-full border transition",
          checked ? "border-neon/40 bg-neon/25" : "border-line bg-panel-3",
        )}
      >
        <span
          className={cn(
            "absolute top-0.5 h-3.5 w-3.5 rounded-full bg-mist transition-all",
            checked ? "left-[18px] bg-neon" : "left-0.5 bg-faint",
          )}
        />
      </span>
    </button>
  );
}

function ThemePreview({
  theme,
  name,
  device,
}: {
  theme: StoreTheme;
  name: string;
  device: "desktop" | "mobile";
}) {
  const vars = {
    "--cw-bg": theme.background,
    "--cw-surface": theme.surface,
    "--cw-text": theme.text,
    "--cw-muted": theme.muted,
    "--cw-accent": theme.accent,
    "--cw-accent-2": theme.accent_2,
    "--cw-border": theme.border,
    "--cw-radius": `${theme.radius}px`,
  } as CSSProperties;
  const font = FONT_STACKS[theme.heading_font] ?? FONT_STACKS.manrope;
  const body = FONT_STACKS[theme.body_font] ?? FONT_STACKS.manrope;
  const cardBackground =
    theme.card_style === "glass"
      ? "color-mix(in srgb, var(--cw-surface) 72%, transparent)"
      : theme.card_style === "outline"
        ? "transparent"
        : theme.surface;
  const backgroundImage =
    theme.background_style === "aurora"
      ? `radial-gradient(circle at 18% 0%, ${theme.accent}44, transparent 42%), radial-gradient(circle at 85% 12%, ${theme.accent_2}33, transparent 38%)`
      : theme.background_style === "mesh"
        ? `radial-gradient(at 10% 10%, ${theme.accent}30, transparent 50%), radial-gradient(at 90% 80%, ${theme.accent_2}28, transparent 45%)`
        : theme.background_style === "grid"
          ? `linear-gradient(${theme.border}55 1px, transparent 1px), linear-gradient(90deg, ${theme.border}55 1px, transparent 1px)`
          : "none";
  const backgroundSize = theme.background_style === "grid" ? "26px 26px" : "auto";

  return (
    <div
      className={cn(
        "overflow-hidden rounded-2xl border shadow-2xl transition-all duration-300",
        device === "mobile" ? "mx-auto w-[300px]" : "w-full",
      )}
      style={{
        ...vars,
        background: theme.background,
        borderColor: theme.border,
        color: theme.text,
        fontFamily: body,
        backgroundImage,
        backgroundSize,
      }}
    >
      {theme.announcement && (
        <div
          className="flex items-center justify-center gap-1.5 px-3 py-1.5 text-[9px] font-semibold"
          style={{
            background:
              theme.announcement_tone === "accent"
                ? theme.accent
                : theme.announcement_tone === "light"
                  ? "#f4f4f5"
                  : "#09090b",
            color:
              theme.announcement_tone === "accent"
                ? theme.mode === "light"
                  ? "#ffffff"
                  : "#05070d"
                : theme.announcement_tone === "light"
                  ? "#18181b"
                  : "#fafafa",
          }}
        >
          {theme.announcement}
          <ArrowUpRight size={9} />
        </div>
      )}
      <div
        className="flex items-center justify-between border-b px-4 py-3"
        style={{ borderColor: theme.border, background: `${theme.surface}dd` }}
      >
        <div className="flex items-center gap-2">
          {theme.logo_url ? (
            <img
              src={theme.logo_url}
              alt=""
              referrerPolicy="no-referrer"
              className="h-6 w-6 rounded-md object-cover"
            />
          ) : (
            <span
              className="flex h-6 w-6 items-center justify-center rounded-md text-[9px] font-bold"
              style={{ background: theme.accent, color: theme.mode === "light" ? "#fff" : "#05070d" }}
            >
              {name.slice(0, 2).toUpperCase()}
            </span>
          )}
          <span className="text-[11px] font-bold" style={{ color: theme.text }}>
            {name}
          </span>
        </div>
        <div className="flex items-center gap-2 text-[8px]" style={{ color: theme.muted }}>
          {theme.nav_links.slice(0, 2).map((link) => (
            <span key={link.url}>{link.label}</span>
          ))}
          {theme.show_search && <Search size={10} />}
        </div>
      </div>
      <div
        className={cn("relative px-5 text-center", theme.density === "compact" ? "py-7" : "py-10")}
        style={
          theme.hero_image_url
            ? {
                backgroundImage: `linear-gradient(${theme.background}e6, ${theme.background}f2), url(${theme.hero_image_url})`,
                backgroundSize: "cover",
                backgroundPosition: "center",
              }
            : undefined
        }
      >
        <p
          className="mx-auto inline-flex rounded-full border px-2.5 py-1 text-[7px] font-bold uppercase tracking-[0.16em]"
          style={{ borderColor: theme.border, color: theme.muted }}
        >
          {theme.hero_eyebrow || "Boutique vérifiée"}
        </p>
        <h3
          className="mx-auto mt-3 max-w-[260px] text-[22px] font-bold leading-tight tracking-tight"
          style={{ color: theme.text, fontFamily: font }}
        >
          {theme.hero_title || name}
        </h3>
        <p
          className="mx-auto mt-2 max-w-[240px] text-[9px] leading-relaxed"
          style={{ color: theme.muted }}
        >
          {theme.hero_subtitle ||
            "Des produits numériques livrés instantanément, sans friction et sans compte."}
        </p>
        <span
          className="mt-4 inline-flex items-center gap-1 px-3 py-1.5 text-[8px] font-bold"
          style={{
            background: theme.button_style === "solid" ? theme.accent : "transparent",
            color:
              theme.button_style === "solid"
                ? theme.mode === "light"
                  ? "#fff"
                  : "#05070d"
                : theme.accent,
            border: `1px solid ${theme.accent}`,
            borderRadius: theme.button_style === "soft" ? "999px" : `${Math.max(4, theme.radius / 2)}px`,
          }}
        >
          {theme.hero_cta_label || "Découvrir"} <ArrowUpRight size={8} />
        </span>
      </div>
      <div className="px-4 pb-5">
        <div className="mb-2 flex items-center justify-between">
          <span className="text-[8px] font-bold uppercase tracking-[0.15em]" style={{ color: theme.muted }}>
            Catalogue
          </span>
          {theme.show_stock && (
            <span className="text-[7px]" style={{ color: theme.muted }}>
              3 produits
            </span>
          )}
        </div>
        <div
          className="grid gap-2"
          style={{ gridTemplateColumns: `repeat(${Math.min(theme.grid_columns, 3)}, minmax(0, 1fr))` }}
        >
          {[0, 1, 2].map((index) => (
            <div
              key={index}
              className="overflow-hidden border p-2.5"
              style={{
                background: cardBackground,
                borderColor: theme.card_style === "outline" ? theme.border : `${theme.border}aa`,
                borderRadius: `${Math.max(4, theme.radius * 0.7)}px`,
              }}
            >
              <div
                className="mb-2 flex h-10 items-center justify-center rounded"
                style={{
                  background: index === 0 ? `${theme.accent}26` : `${theme.accent_2}1a`,
                  color: index === 0 ? theme.accent : theme.accent_2,
                }}
              >
                <Sparkles size={13} />
              </div>
              <p className="text-[8px] font-bold" style={{ color: theme.text }}>
                {index === 0 ? "Pack complet" : index === 1 ? "Licence Pro" : "Template"}
              </p>
              <div className="mt-1.5 flex items-center justify-between">
                <span className="text-[8px] font-bold" style={{ color: theme.text }}>
                  {index === 0 ? "49 €" : index === 1 ? "19 €" : "9 €"}
                </span>
                <span
                  className="flex h-4 w-4 items-center justify-center rounded-full"
                  style={{ background: `${theme.accent}20`, color: theme.accent }}
                >
                  <Plus size={8} />
                </span>
              </div>
            </div>
          ))}
        </div>
      </div>
      {theme.socials.length > 0 && (
        <div
          className="flex flex-wrap items-center justify-between gap-2 border-t px-4 py-3 text-[7px]"
          style={{ borderColor: theme.border, color: theme.muted }}
        >
          <span>{theme.footer_text || `© ${new Date().getFullYear()} ${name}`}</span>
          <span className="flex gap-2">
            {theme.socials.slice(0, 3).map((social) => (
              <span key={social.url}>{social.label}</span>
            ))}
          </span>
        </div>
      )}
      {theme.show_powered_by && (
        <div
          className="border-t px-4 py-1.5 text-center text-[6px]"
          style={{ borderColor: theme.border, color: theme.muted }}
        >
          Propulsé par CloudWare
        </div>
      )}
    </div>
  );
}

export function ThemeStudio() {
  const { store } = useWorkspace();
  const toast = useToast();
  const queryClient = useQueryClient();
  const [theme, setTheme] = useState<StoreTheme | null>(null);
  const [css, setCss] = useState("");
  const [presets, setPresets] = useState<ThemePreset[]>([]);
  const [cssLimit, setCssLimit] = useState(20000);
  const [baseline, setBaseline] = useState("");
  const [device, setDevice] = useState<"desktop" | "mobile">("desktop");
  const [resetOpen, setResetOpen] = useState(false);

  const query = useQuery<ThemeResponse>({
    queryKey: ["theme", store.id],
    queryFn: () => api<ThemeResponse>(`/v1/stores/${store.id}/theme`),
  });

  useEffect(() => {
    if (!query.data) return;
    setTheme(query.data.theme);
    setCss(query.data.custom_css);
    setPresets(query.data.presets ?? []);
    setCssLimit(query.data.custom_css_limit ?? 20000);
    setBaseline(JSON.stringify({ theme: query.data.theme, css: query.data.custom_css }));
  }, [query.data]);

  const dirty = useMemo(
    () => Boolean(theme) && JSON.stringify({ theme, css }) !== baseline,
    [theme, css, baseline],
  );

  const save = useMutation({
    mutationFn: () =>
      api<ThemeResponse>(`/v1/stores/${store.id}/theme`, {
        method: "PUT",
        json: { theme, custom_css: css },
      }),
    onSuccess: (data) => {
      setTheme(data.theme);
      setCss(data.custom_css);
      setBaseline(JSON.stringify({ theme: data.theme, css: data.custom_css }));
      queryClient.setQueryData(["storefront", store.slug], undefined);
      toast.success("Thème publié", "Le storefront utilise immédiatement la nouvelle identité.");
    },
    onError: (error) => toast.error("Enregistrement impossible", errorMessage(error)),
  });

  const reset = useMutation({
    mutationFn: (preset: string) =>
      api<ThemeResponse>(`/v1/stores/${store.id}/theme/reset`, {
        method: "POST",
        json: { preset },
      }),
    onSuccess: (data) => {
      setTheme(data.theme);
      setCss(data.custom_css);
      setBaseline(JSON.stringify({ theme: data.theme, css: data.custom_css }));
      setResetOpen(false);
      toast.success("Thème réinitialisé", "Le preset redevient la source de vérité.");
    },
    onError: (error) => toast.error("Réinitialisation impossible", errorMessage(error)),
  });

  function update(patch: Partial<StoreTheme>) {
    setTheme((current) => (current ? { ...current, ...patch } : current));
  }

  function applyPreset(preset: ThemePreset) {
    setTheme((current) => {
      if (!current) return preset.theme;
      return {
        ...preset.theme,
        preset: preset.id,
        hero_eyebrow: current.hero_eyebrow,
        hero_title: current.hero_title,
        hero_subtitle: current.hero_subtitle,
        hero_image_url: current.hero_image_url,
        hero_cta_label: current.hero_cta_label,
        hero_cta_url: current.hero_cta_url,
        logo_url: current.logo_url,
        nav_links: current.nav_links,
        show_featured: current.show_featured,
        announcement: current.announcement,
        announcement_link: current.announcement_link,
        announcement_tone: current.announcement_tone,
        footer_text: current.footer_text,
        seo_title: current.seo_title,
        seo_description: current.seo_description,
        socials: current.socials,
      };
    });
  }

  if (query.isLoading || !theme) {
    return (
      <div className="flex min-h-[50vh] items-center justify-center gap-3 text-muted">
        <Spinner className="h-5 w-5" />
        <span className="text-[10px] uppercase tracking-[0.2em]">Chargement du studio</span>
      </div>
    );
  }

  if (query.isError) {
    return (
      <div className="card p-6 text-sm text-rose">
        Impossible de charger le thème : {errorMessage(query.error)}
      </div>
    );
  }

  return (
    <div className="animate-fade">
      <PageHeader
        eyebrow="0.1.3 · Theme Studio"
        title="Sculptez chaque pixel."
        description="Couleurs, typographie, logo, hero, navigation et contenu : chaque changement est validé côté serveur puis publié instantanément."
        actions={
          <>
            <Link to={`/s/${store.slug}`} target="_blank" className="btn btn-secondary">
              <Eye size={15} /> Storefront
            </Link>
            <Button variant="ghost" onClick={() => setResetOpen(true)} disabled={reset.isPending}>
              <RotateCcw size={15} /> Reset
            </Button>
            <Button onClick={() => save.mutate()} loading={save.isPending} disabled={!dirty}>
              <Save size={15} /> {dirty ? "Publier" : "À jour"}
            </Button>
          </>
        }
      />

      <div className="mb-5 flex flex-col justify-between gap-3 rounded-xl border border-line bg-panel/60 px-4 py-3 sm:flex-row sm:items-center">
        <div className="flex items-center gap-2 text-xs text-muted">
          <span
            className={cn(
              "h-1.5 w-1.5 rounded-full",
              dirty ? "bg-amber shadow-[0_0_8px_rgba(251,191,36,0.7)]" : "bg-lime",
            )}
          />
          {dirty ? "Modifications non publiées" : "Thème synchronisé"}
          <span className="hidden text-faint sm:inline">· preset {theme.preset}</span>
        </div>
        <div className="flex items-center gap-2">
          <div className="flex rounded-lg border border-line bg-ink/50 p-0.5">
            <button
              onClick={() => setDevice("desktop")}
              className={cn(
                "rounded-md p-1.5 transition",
                device === "desktop" ? "bg-panel-3 text-mist" : "text-faint hover:text-muted",
              )}
              aria-label="Aperçu desktop"
            >
              <Monitor size={14} />
            </button>
            <button
              onClick={() => setDevice("mobile")}
              className={cn(
                "rounded-md p-1.5 transition",
                device === "mobile" ? "bg-panel-3 text-mist" : "text-faint hover:text-muted",
              )}
              aria-label="Aperçu mobile"
            >
              <Smartphone size={14} />
            </button>
          </div>
          <span className="flex items-center gap-1 text-[10px] text-faint">
            <Contrast size={12} /> Contraste vérifié
          </span>
        </div>
      </div>

      <div className="grid gap-5 xl:grid-cols-[minmax(0,1fr)_440px]">
        <div className="space-y-5">
          <Panel
            title="Presets"
            description="Une base solide en un clic. Vos textes, annonces et liens sont conservés."
            icon={Wand2}
          >
            <div className="grid gap-2.5 sm:grid-cols-2 lg:grid-cols-4">
              {presets.map((preset) => {
                const active = theme.preset === preset.id;
                return (
                  <button
                    key={preset.id}
                    onClick={() => applyPreset(preset)}
                    className={cn(
                      "group overflow-hidden rounded-xl border p-2.5 text-left transition",
                      active
                        ? "border-neon/50 bg-neon/[0.06] shadow-[0_0_0_1px_rgba(34,211,238,0.12)]"
                        : "border-line bg-panel-2/40 hover:border-line hover:bg-panel-2",
                    )}
                  >
                    <div
                      className="mb-2.5 flex h-14 items-end gap-1 rounded-lg border border-white/5 p-2"
                      style={{ background: preset.colors[0] }}
                    >
                      {preset.colors.slice(1, 5).map((color, index) => (
                        <span
                          key={`${preset.id}-${index}`}
                          className="h-full flex-1 rounded"
                          style={{ background: color, opacity: 1 - index * 0.12 }}
                        />
                      ))}
                    </div>
                    <div className="flex items-center justify-between gap-1">
                      <span className="text-xs font-bold text-mist">{preset.name}</span>
                      {active ? (
                        <Check size={12} className="text-neon" />
                      ) : (
                        <span className="text-[8px] uppercase tracking-wide text-faint">
                          {preset.mode}
                        </span>
                      )}
                    </div>
                    <p className="mt-0.5 line-clamp-2 text-[9px] leading-relaxed text-faint">
                      {preset.tagline}
                    </p>
                  </button>
                );
              })}
            </div>
          </Panel>

          <Panel title="Palette" description="Sept tokens hex. Le serveur rejette toute valeur invalide." icon={Palette}>
            <div className="grid gap-2.5 sm:grid-cols-2">
              <ColorField label="Fond" value={theme.background} onChange={(background) => update({ background })} />
              <ColorField label="Surface" value={theme.surface} onChange={(surface) => update({ surface })} />
              <ColorField label="Texte" value={theme.text} onChange={(text) => update({ text })} />
              <ColorField label="Texte secondaire" value={theme.muted} onChange={(muted) => update({ muted })} />
              <ColorField label="Accent principal" value={theme.accent} onChange={(accent) => update({ accent })} />
              <ColorField label="Accent secondaire" value={theme.accent_2} onChange={(accent_2) => update({ accent_2 })} />
              <ColorField label="Bordures" value={theme.border} onChange={(border) => update({ border })} />
              <div className="flex items-center gap-2 rounded-xl border border-dashed border-line px-3 py-2.5 text-[10px] leading-relaxed text-faint">
                <Sparkles size={13} className="text-violet" />
                Astuce : gardez le texte à fort contraste et réservez l'accent aux actions.
              </div>
            </div>
          </Panel>

          <Panel title="Typographie & formes" description="Polices locales, rayons et styles de composants." icon={Type}>
            <div className="grid gap-3 sm:grid-cols-2">
              <Field label="Police des titres">
                <Select value={theme.heading_font} onChange={(event) => update({ heading_font: event.target.value })}>
                  {FONT_OPTIONS.map(([value, label]) => (
                    <option key={value} value={value}>
                      {label}
                    </option>
                  ))}
                </Select>
              </Field>
              <Field label="Police du corps">
                <Select value={theme.body_font} onChange={(event) => update({ body_font: event.target.value })}>
                  {FONT_OPTIONS.map(([value, label]) => (
                    <option key={value} value={value}>
                      {label}
                    </option>
                  ))}
                </Select>
              </Field>
              <Field label="Boutons">
                <Select
                  value={theme.button_style}
                  onChange={(event) => update({ button_style: event.target.value as StoreTheme["button_style"] })}
                >
                  <option value="solid">Plein</option>
                  <option value="outline">Contour</option>
                  <option value="soft">Doux</option>
                </Select>
              </Field>
              <Field label="Cartes">
                <Select
                  value={theme.card_style}
                  onChange={(event) => update({ card_style: event.target.value as StoreTheme["card_style"] })}
                >
                  <option value="glass">Verre</option>
                  <option value="solid">Solide</option>
                  <option value="outline">Contour</option>
                </Select>
              </Field>
              <Field label="Fond décoratif">
                <Select
                  value={theme.background_style}
                  onChange={(event) =>
                    update({ background_style: event.target.value as StoreTheme["background_style"] })
                  }
                >
                  <option value="aurora">Aurora</option>
                  <option value="mesh">Mesh</option>
                  <option value="grid">Grille</option>
                  <option value="plain">Simple</option>
                </Select>
              </Field>
              <Field label="Mode">
                <Select
                  value={theme.mode}
                  onChange={(event) => update({ mode: event.target.value as StoreTheme["mode"] })}
                >
                  <option value="dark">Sombre</option>
                  <option value="light">Clair</option>
                </Select>
              </Field>
              <Field label={`Rayon · ${theme.radius}px`}>
                <input
                  type="range"
                  min={0}
                  max={32}
                  value={theme.radius}
                  onChange={(event) => update({ radius: Number(event.target.value) })}
                  className="w-full accent-cyan-400"
                />
              </Field>
              <Field label={`Colonnes · ${theme.grid_columns}`}>
                <input
                  type="range"
                  min={1}
                  max={4}
                  value={theme.grid_columns}
                  onChange={(event) => update({ grid_columns: Number(event.target.value) })}
                  className="w-full accent-cyan-400"
                />
              </Field>
            </div>
            <div className="mt-3 grid gap-2.5 sm:grid-cols-2">
              <Toggle
                label="Densité compacte"
                hint="Réduit les espacements verticaux du storefront."
                checked={theme.density === "compact"}
                onChange={(value) => update({ density: value ? "compact" : "comfortable" })}
              />
              <Toggle
                label="Recherche catalogue"
                hint="Ajoute un champ de filtre au-dessus des produits."
                checked={theme.show_search}
                onChange={(show_search) => update({ show_search })}
              />
            </div>
          </Panel>

          <Panel title="Hero & annonce" description="Le premier écran, sans toucher au HTML." icon={LayoutGrid}>
            <div className="space-y-3">
              <Field label="Eyebrow du hero">
                <Input
                  value={theme.hero_eyebrow}
                  onChange={(event) => update({ hero_eyebrow: event.target.value })}
                  placeholder="Boutique vérifiée · livraison instantanée"
                />
              </Field>
              <div className="grid gap-3 sm:grid-cols-2">
                <Field label="Titre du hero" hint="Vide = nom de la boutique.">
                  <Input
                    value={theme.hero_title}
                    onChange={(event) => update({ hero_title: event.target.value })}
                    placeholder={store.name}
                  />
                </Field>
                <Field label="Sous-titre" hint="Vide = description de la boutique.">
                  <Input
                    value={theme.hero_subtitle}
                    onChange={(event) => update({ hero_subtitle: event.target.value })}
                    placeholder="Livraison automatique après paiement."
                  />
                </Field>
              </div>
              <div className="grid gap-3 sm:grid-cols-[1fr_180px]">
                <Field label="Bandeau d'annonce" hint="Laissez vide pour le masquer.">
                  <Input
                    value={theme.announcement}
                    onChange={(event) => update({ announcement: event.target.value })}
                    placeholder="Nouveau : -20 % avec le code STUDIO"
                  />
                </Field>
                <Field label="Tonalité">
                  <Select
                    value={theme.announcement_tone}
                    onChange={(event) =>
                      update({ announcement_tone: event.target.value as StoreTheme["announcement_tone"] })
                    }
                  >
                    <option value="accent">Accent</option>
                    <option value="dark">Sombre</option>
                    <option value="light">Clair</option>
                  </Select>
                </Field>
              </div>
              <Field label="Lien du bandeau" hint="URL http(s), ouverte dans un nouvel onglet.">
                <Input
                  value={theme.announcement_link}
                  onChange={(event) => update({ announcement_link: event.target.value })}
                  placeholder="https://exemple.com/nouveautes"
                />
              </Field>
              <div className="grid gap-3 sm:grid-cols-2">
                <Field label="Logo (URL)" hint="Carré ou paysage, servi en HTTPS.">
                  <Input
                    value={theme.logo_url}
                    onChange={(event) => update({ logo_url: event.target.value })}
                    placeholder="https://cdn.exemple.com/logo.png"
                  />
                </Field>
                <Field label="Image du hero (URL)" hint="Utilisée comme fond derrière le titre.">
                  <Input
                    value={theme.hero_image_url}
                    onChange={(event) => update({ hero_image_url: event.target.value })}
                    placeholder="https://cdn.exemple.com/hero.webp"
                  />
                </Field>
                <Field label="Libellé du CTA" hint="40 caractères maximum.">
                  <Input
                    value={theme.hero_cta_label}
                    maxLength={40}
                    onChange={(event) => update({ hero_cta_label: event.target.value })}
                    placeholder="Découvrir le catalogue"
                  />
                </Field>
                <Field label="Cible du CTA" hint="Ancre (#catalogue) ou URL https.">
                  <Input
                    value={theme.hero_cta_url}
                    onChange={(event) => update({ hero_cta_url: event.target.value })}
                    placeholder="#catalogue"
                  />
                </Field>
              </div>
              <Field label="Texte du footer">
                <Input
                  value={theme.footer_text}
                  onChange={(event) => update({ footer_text: event.target.value })}
                  placeholder="© 2026 Nova Studio. Tous droits réservés."
                />
              </Field>
            </div>
          </Panel>

          <Panel title="SEO & confiance" description="Ce que les moteurs et les acheteurs voient." icon={Search}>
            <div className="grid gap-3 sm:grid-cols-2">
              <Field label="Titre SEO" hint={`${theme.seo_title.length}/70`}>
                <Input
                  value={theme.seo_title}
                  maxLength={70}
                  onChange={(event) => update({ seo_title: event.target.value })}
                  placeholder={store.name}
                />
              </Field>
              <Field label="Favicon emoji" hint="Un seul emoji, sans image externe.">
                <Input
                  value={theme.favicon_emoji}
                  maxLength={8}
                  onChange={(event) => update({ favicon_emoji: event.target.value })}
                  placeholder="✦"
                />
              </Field>
              <Field label="Description SEO" className="sm:col-span-2" hint={`${theme.seo_description.length}/200`}>
                <Textarea
                  value={theme.seo_description}
                  maxLength={200}
                  onChange={(event) => update({ seo_description: event.target.value })}
                  placeholder="Produits numériques premium, livrés instantanément."
                  className="min-h-20"
                />
              </Field>
            </div>
            <div className="mt-3 grid gap-2.5 sm:grid-cols-2">
              <Toggle
                label="Afficher le stock"
                hint="Les quantités restantes apparaissent sur les variantes."
                checked={theme.show_stock}
                onChange={(show_stock) => update({ show_stock })}
              />
              <Toggle
                label="Signature CloudWare"
                hint="Affiche « Propulsé par CloudWare » dans le footer."
                checked={theme.show_powered_by}
                onChange={(show_powered_by) => update({ show_powered_by })}
              />
              <Toggle
                label="Mise en avant éditoriale"
                hint="Affiche une sélection de produits en tête de catalogue."
                checked={theme.show_featured}
                onChange={(show_featured) => update({ show_featured })}
              />
            </div>
          </Panel>

          <Panel
            title="Navigation du storefront"
            description="Cinq liens maximum. Les ancres (#catalogue) restent dans la page, les URLs s'ouvrent ailleurs."
            icon={LayoutGrid}
            action={
              theme.nav_links.length < 5 ? (
                <Button
                  variant="secondary"
                  size="sm"
                  onClick={() => update({ nav_links: [...theme.nav_links, { label: "", url: "" }] })}
                >
                  <Plus size={13} /> Ajouter
                </Button>
              ) : undefined
            }
          >
            {theme.nav_links.length === 0 ? (
              <p className="rounded-xl border border-dashed border-line px-4 py-6 text-center text-xs text-faint">
                Navigation automatique : Catalogue et Support. Ajoutez des liens pour la personnaliser.
              </p>
            ) : (
              <div className="space-y-2.5">
                {theme.nav_links.map((link, index) => (
                  <div key={index} className="grid gap-2 sm:grid-cols-[150px_1fr_auto]">
                    <Input
                      value={link.label}
                      placeholder="FAQ"
                      maxLength={24}
                      onChange={(event) => {
                        const nav_links = [...theme.nav_links];
                        nav_links[index] = { ...link, label: event.target.value };
                        update({ nav_links });
                      }}
                    />
                    <Input
                      value={link.url}
                      placeholder="#faq"
                      onChange={(event) => {
                        const nav_links = [...theme.nav_links];
                        nav_links[index] = { ...link, url: event.target.value };
                        update({ nav_links });
                      }}
                    />
                    <Button
                      variant="ghost"
                      size="icon"
                      aria-label="Supprimer le lien"
                      onClick={() => update({ nav_links: theme.nav_links.filter((_, i) => i !== index) })}
                    >
                      <Trash2 size={14} />
                    </Button>
                  </div>
                ))}
              </div>
            )}
          </Panel>

          <Panel
            title="Réseaux sociaux"
            description="Six liens maximum, validés côté serveur."
            icon={Sparkles}
            action={
              theme.socials.length < 6 ? (
                <Button
                  variant="secondary"
                  size="sm"
                  onClick={() =>
                    update({ socials: [...theme.socials, { label: "", url: "" }] })
                  }
                >
                  <Plus size={13} /> Ajouter
                </Button>
              ) : undefined
            }
          >
            {theme.socials.length === 0 ? (
              <p className="rounded-xl border border-dashed border-line px-4 py-6 text-center text-xs text-faint">
                Aucun lien social. Ajoutez Discord, X, Instagram ou votre site.
              </p>
            ) : (
              <div className="space-y-2.5">
                {theme.socials.map((social, index) => (
                  <div key={index} className="grid gap-2 sm:grid-cols-[150px_1fr_auto]">
                    <Input
                      value={social.label}
                      placeholder="Discord"
                      onChange={(event) => {
                        const socials = [...theme.socials];
                        socials[index] = { ...social, label: event.target.value };
                        update({ socials });
                      }}
                    />
                    <Input
                      value={social.url}
                      placeholder="https://discord.gg/..."
                      onChange={(event) => {
                        const socials = [...theme.socials];
                        socials[index] = { ...social, url: event.target.value };
                        update({ socials });
                      }}
                    />
                    <Button
                      variant="ghost"
                      size="icon"
                      aria-label="Supprimer le lien"
                      onClick={() => update({ socials: theme.socials.filter((_, i) => i !== index) })}
                    >
                      <Trash2 size={14} />
                    </Button>
                  </div>
                ))}
              </div>
            )}
          </Panel>

          <Panel
            title="CSS personnalisé"
            description="Additif, 20 Ko maximum. Les imports distants, url(), expression() et position:fixed sont bloqués."
            icon={Type}
          >
            <Textarea
              value={css}
              onChange={(event) => setCss(event.target.value)}
              maxLength={cssLimit}
              spellCheck={false}
              placeholder={`.cw-product-card {\n  box-shadow: 0 20px 60px -30px var(--cw-accent);\n}`}
              className="min-h-44 font-mono text-[11px] leading-relaxed"
            />
            <div className="mt-2 flex items-center justify-between text-[10px] text-faint">
              <span>Variables : --cw-bg, --cw-surface, --cw-text, --cw-muted, --cw-accent, --cw-radius</span>
              <span className={css.length > cssLimit * 0.9 ? "text-amber" : ""}>
                {css.length.toLocaleString("fr-FR")} / {cssLimit.toLocaleString("fr-FR")}
              </span>
            </div>
          </Panel>
        </div>

        <div className="xl:sticky xl:top-[92px] xl:self-start">
          <div className="card p-4">
            <div className="mb-3 flex items-center justify-between px-1">
              <div>
                <p className="text-[10px] font-bold uppercase tracking-[0.16em] text-faint">Aperçu live</p>
                <p className="mt-0.5 text-xs font-semibold text-mist">{store.name}</p>
              </div>
              <span className="badge border-lime/20 bg-lime/5 text-lime">
                <span className="h-1.5 w-1.5 rounded-full bg-lime" /> temps réel
              </span>
            </div>
            <ThemePreview theme={theme} name={store.name} device={device} />
            <p className="mt-3 px-1 text-[10px] leading-relaxed text-faint">
              Le CSS personnalisé s'applique uniquement au storefront public. L'aperçu ne
              l'injecte pas dans la console.
            </p>
          </div>
        </div>
      </div>

      <ConfirmModal
        open={resetOpen}
        onClose={() => setResetOpen(false)}
        onConfirm={() => reset.mutate("midnight")}
        title="Revenir au preset Midnight ?"
        description="Le thème complet et le CSS personnalisé seront remplacés. Le nom, la description et les produits de la boutique restent intacts."
        confirmLabel="Réinitialiser"
        loading={reset.isPending}
      />
    </div>
  );
}

export const ThemeStudioIcons = { Palette, Type, Sparkles };
