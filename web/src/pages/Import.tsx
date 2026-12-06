import { useEffect, useRef, useState } from "react";
import { Link } from "react-router-dom";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  AlertTriangle,
  ArrowRight,
  CheckCircle2,
  CloudDownload,
  FileJson,
  FileSpreadsheet,
  KeyRound,
  Link2,
  Loader2,
  Package,
  PlugZap,
  RefreshCw,
  Rocket,
  ShieldCheck,
  Sparkles,
  Store,
  Upload,
  XCircle,
} from "lucide-react";
import { api, errorMessage } from "../lib/api";
import { date, money } from "../lib/format";
import type {
  ImportApplyResponse,
  ImportIntegration,
  ImportJob,
  ImportPreviewResponse,
  ImportProduct,
  ImportProviderInfo,
} from "../lib/types";
import { useWorkspace } from "../lib/workspace";
import { useToast } from "../lib/toast";
import {
  Alert,
  Badge,
  Button,
  Field,
  Input,
  PageHeader,
  Select,
  Spinner,
  StatusBadge,
  Textarea,
} from "../components/ui";
import { cn } from "../lib/utils";

const PROVIDERS: {
  id: "sellauth" | "sellix" | "json" | "csv";
  name: string;
  tagline: string;
  icon: typeof Store;
  tone: string;
}[] = [
  {
    id: "sellauth",
    name: "SellAuth",
    tagline: "Clé API + shop ID. Pagination complète.",
    icon: Store,
    tone: "text-neon border-neon/20 bg-neon/5",
  },
  {
    id: "sellix",
    name: "Sellix",
    tagline: "Clé API v1. Produits et variantes.",
    icon: PlugZap,
    tone: "text-violet border-violet/20 bg-violet/5",
  },
  {
    id: "json",
    name: "JSON",
    tagline: "Collez un export ou un payload normalisé.",
    icon: FileJson,
    tone: "text-amber border-amber/20 bg-amber/5",
  },
  {
    id: "csv",
    name: "CSV",
    tagline: "name, price, stock, sku, image…",
    icon: FileSpreadsheet,
    tone: "text-lime border-lime/20 bg-lime/5",
  },
];

const SAMPLE_JSON = `[
  {
    "name": "Pack Créateur",
    "description": "150 templates, mises à jour à vie.",
    "price": 49,
    "stock": null,
    "image_url": "https://images.unsplash.com/photo-1618005182384-a83a8bd57fbe?w=800",
    "variants": [
      { "name": "Standard", "price": 49, "stock": null, "sku": "PACK-STD" },
      { "name": "Studio", "price": 99, "stock": 25, "sku": "PACK-STUDIO" }
    ]
  }
]`;

const SAMPLE_CSV = `name,price,description,stock,sku,image
Pack Créateur,49,150 templates premium,,PACK-STD,https://images.unsplash.com/photo-1618005182384-a83a8bd57fbe?w=800
Licence Pro,99,Licence commerciale illimitée,25,LIC-PRO,`;

function Stat({
  label,
  value,
  hint,
  tone = "text-mist",
}: {
  label: string;
  value: string;
  hint?: string;
  tone?: string;
}) {
  return (
    <div className="rounded-xl border border-line bg-panel-2/50 p-3.5">
      <p className="text-[9px] font-bold uppercase tracking-[0.16em] text-faint">{label}</p>
      <p className={cn("mt-1.5 text-lg font-bold tracking-tight", tone)}>{value}</p>
      {hint && <p className="mt-0.5 text-[10px] text-faint">{hint}</p>}
    </div>
  );
}

function ProductRow({ product, currency }: { product: ImportProduct; currency: string }) {
  const prices = product.variants.map((variant) => variant.price_cents);
  const min = prices.length ? Math.min(...prices) : 0;
  const max = prices.length ? Math.max(...prices) : 0;
  const stock = product.variants.reduce<number | null>((total, variant) => {
    if (variant.stock === null) return null;
    return (total ?? 0) + variant.stock;
  }, 0);
  return (
    <div className="flex items-start gap-3 border-b border-line-soft px-4 py-3 last:border-0">
      <div className="flex h-10 w-10 shrink-0 items-center justify-center overflow-hidden rounded-lg border border-line bg-panel-2 text-faint">
        {product.image_url ? (
          <img src={product.image_url} alt="" className="h-full w-full object-cover" />
        ) : (
          <Package size={16} />
        )}
      </div>
      <div className="min-w-0 flex-1">
        <div className="flex flex-wrap items-center gap-2">
          <p className="truncate text-xs font-semibold text-mist">{product.name}</p>
          {product.warning && (
            <Badge tone="warning">
              <AlertTriangle size={9} /> {product.warning}
            </Badge>
          )}
        </div>
        <p className="mt-0.5 line-clamp-1 text-[10px] text-faint">
          {product.description || "Sans description"} · {product.external_id}
        </p>
      </div>
      <div className="shrink-0 text-right">
        <p className="text-xs font-bold text-mist">
          {min === max ? money(min, currency) : `${money(min, currency)} – ${money(max, currency)}`}
        </p>
        <p className="mt-0.5 text-[10px] text-faint">
          {product.variants.length} variante{product.variants.length > 1 ? "s" : ""} ·{" "}
          {stock === null ? "∞" : stock}
        </p>
      </div>
    </div>
  );
}

export function Import() {
  const { store } = useWorkspace();
  const toast = useToast();
  const queryClient = useQueryClient();
  const fileInput = useRef<HTMLInputElement>(null);
  const [provider, setProvider] = useState<"sellauth" | "sellix" | "json" | "csv">("sellauth");
  const [apiKey, setApiKey] = useState("");
  const [shopId, setShopId] = useState("");
  const [payloadText, setPayloadText] = useState("");
  const [csvText, setCsvText] = useState("");
  const [policy, setPolicy] = useState<"skip" | "update">("skip");
  const [preview, setPreview] = useState<ImportPreviewResponse | null>(null);
  const [applied, setApplied] = useState<ImportApplyResponse | null>(null);
  const [jsonError, setJsonError] = useState("");
  const [showKey, setShowKey] = useState(false);

  const integrationsQuery = useQuery<{
    integrations: ImportIntegration[];
    providers: ImportProviderInfo[];
  }>({
    queryKey: ["integrations", store.id],
    queryFn: () => api(`/v1/stores/${store.id}/integrations`),
  });

  const jobsQuery = useQuery<{ jobs: ImportJob[] }>({
    queryKey: ["import-jobs", store.id],
    queryFn: () => api(`/v1/stores/${store.id}/imports?limit=20`),
  });

  const integration = integrationsQuery.data?.integrations.find(
    (entry) => entry.provider === provider,
  );
  const meta = integrationsQuery.data?.providers.find((entry) => entry.id === provider);

  useEffect(() => {
    setPreview(null);
    setApplied(null);
    setApiKey("");
    setJsonError("");
    if (integration?.shop_id) setShopId(integration.shop_id);
  }, [provider, integration?.shop_id]);

  const saveIntegration = useMutation({
    mutationFn: () =>
      api(`/v1/stores/${store.id}/integrations/${provider}`, {
        method: "PUT",
        json: { api_key: apiKey || undefined, shop_id: shopId || undefined },
      }),
    onSuccess: () => {
      setApiKey("");
      toast.success("Intégration enregistrée", "La clé est chiffrée et ne sera plus jamais affichée.");
      queryClient.invalidateQueries({ queryKey: ["integrations", store.id] });
    },
    onError: (error) => toast.error("Enregistrement impossible", errorMessage(error)),
  });

  const testIntegration = useMutation({
    mutationFn: () =>
      api<{ ok: boolean; products: number; message: string }>(
        `/v1/stores/${store.id}/integrations/${provider}/test`,
        {
          method: "POST",
          json: { api_key: apiKey || undefined, shop_id: shopId || undefined },
        },
      ),
    onSuccess: (result) => {
      toast.success("Connexion établie", result.message);
      queryClient.invalidateQueries({ queryKey: ["integrations", store.id] });
    },
    onError: (error) => toast.error("Connexion refusée", errorMessage(error)),
  });

  const previewMutation = useMutation({
    mutationFn: () => {
      const body: Record<string, unknown> = {
        provider: provider === "csv" ? "json" : provider,
        conflict_policy: policy,
      };
      if (provider === "sellauth" || provider === "sellix") {
        body.api_key = apiKey || undefined;
        body.shop_id = shopId || undefined;
      } else if (provider === "json") {
        let parsed: unknown;
        try {
          parsed = JSON.parse(payloadText);
        } catch {
          throw new Error("Le JSON est invalide. Vérifiez les virgules et les guillemets.");
        }
        body.payload = parsed;
      } else {
        if (!csvText.trim()) throw new Error("Collez ou importez un CSV avant de prévisualiser.");
        body.csv = csvText;
      }
      return api<ImportPreviewResponse>(`/v1/stores/${store.id}/imports/preview`, {
        method: "POST",
        json: body,
      });
    },
    onSuccess: (data) => {
      setPreview(data);
      setApplied(null);
      setJsonError("");
      queryClient.invalidateQueries({ queryKey: ["import-jobs", store.id] });
      toast.success(
        "Aperçu prêt",
        `${data.stats.products} produit(s) et ${data.stats.variants} variante(s) normalisés.`,
      );
    },
    onError: (error) => {
      const message = errorMessage(error);
      setJsonError(message);
      toast.error("Aperçu impossible", message);
    },
  });

  const applyMutation = useMutation({
    mutationFn: () =>
      api<ImportApplyResponse>(`/v1/stores/${store.id}/imports`, {
        method: "POST",
        json: {
          provider: provider === "csv" ? "json" : provider,
          products: preview?.products,
          conflict_policy: policy,
        },
      }),
    onSuccess: (data) => {
      setApplied(data);
      queryClient.invalidateQueries({ queryKey: ["import-jobs", store.id] });
      queryClient.invalidateQueries({ queryKey: ["products", store.id] });
      toast.success(
        "Import terminé",
        `${data.created} créé(s), ${data.updated} mis à jour, ${data.skipped} ignoré(s).`,
      );
    },
    onError: (error) => toast.error("Import impossible", errorMessage(error)),
  });

  function readFile(file: File) {
    const reader = new FileReader();
    reader.onload = () => {
      const text = String(reader.result ?? "");
      if (file.name.endsWith(".json")) {
        setProvider("json");
        setPayloadText(text);
      } else {
        setProvider("csv");
        setCsvText(text);
      }
      setPreview(null);
      toast.success("Fichier chargé", file.name);
    };
    reader.onerror = () => toast.error("Lecture impossible", "Ce fichier n'a pas pu être lu.");
    reader.readAsText(file);
  }

  return (
    <div className="animate-fade">
      <PageHeader
        eyebrow="0.1.3 · Catalogue"
        title="Importez votre boutique en quelques secondes."
        description="SellAuth, Sellix, JSON ou CSV : un seul aperçu, une seule validation, des brouillons prêts à configurer."
        actions={
          <>
            <input
              ref={fileInput}
              type="file"
              accept=".json,.csv,text/csv,application/json"
              className="hidden"
              onChange={(event) => {
                const file = event.target.files?.[0];
                if (file) readFile(file);
                event.target.value = "";
              }}
            />
            <Button variant="secondary" onClick={() => fileInput.current?.click()}>
              <Upload size={15} /> Importer un fichier
            </Button>
            <Link to="/app/products" className="btn btn-primary">
              <Package size={15} /> Catalogue
            </Link>
          </>
        }
      />

      <div className="grid gap-5 xl:grid-cols-[minmax(0,1fr)_360px]">
        <div className="space-y-5">
          <section className="card p-5 sm:p-6">
            <div className="mb-4 flex items-center justify-between">
              <div>
                <p className="text-[10px] font-bold uppercase tracking-[0.16em] text-faint">
                  Étape 01
                </p>
                <h2 className="mt-1 text-sm font-bold text-mist">Choisissez la source</h2>
              </div>
              <span className="badge border-line bg-panel-2 text-muted">
                <ShieldCheck size={11} /> clés chiffrées
              </span>
            </div>
            <div className="grid gap-2.5 sm:grid-cols-2">
              {PROVIDERS.map((entry) => {
                const Icon = entry.icon;
                const active = provider === entry.id;
                return (
                  <button
                    key={entry.id}
                    onClick={() => setProvider(entry.id)}
                    className={cn(
                      "flex items-start gap-3 rounded-xl border p-3.5 text-left transition",
                      active
                        ? "border-neon/45 bg-neon/[0.05] shadow-[0_0_0_1px_rgba(34,211,238,0.1)]"
                        : "border-line bg-panel-2/40 hover:border-line hover:bg-panel-2",
                    )}
                  >
                    <span
                      className={cn(
                        "flex h-9 w-9 shrink-0 items-center justify-center rounded-lg border",
                        entry.tone,
                      )}
                    >
                      <Icon size={16} />
                    </span>
                    <span className="min-w-0 flex-1">
                      <span className="flex items-center gap-2 text-xs font-bold text-mist">
                        {entry.name}
                        {integrationsQuery.data?.integrations.some(
                          (item) => item.provider === entry.id,
                        ) && (
                          <span className="h-1.5 w-1.5 rounded-full bg-lime" title="Connecté" />
                        )}
                      </span>
                      <span className="mt-0.5 block text-[10px] leading-relaxed text-faint">
                        {entry.tagline}
                      </span>
                    </span>
                    {active && <CheckCircle2 size={14} className="mt-0.5 shrink-0 text-neon" />}
                  </button>
                );
              })}
            </div>
          </section>

          {(provider === "sellauth" || provider === "sellix") && (
            <section className="card p-5 sm:p-6">
              <div className="mb-4">
                <p className="text-[10px] font-bold uppercase tracking-[0.16em] text-faint">
                  Étape 02 · Connexion
                </p>
                <h2 className="mt-1 text-sm font-bold text-mist">
                  Reliez {provider === "sellauth" ? "SellAuth" : "Sellix"}
                </h2>
                <p className="mt-1 text-[11px] leading-relaxed text-muted">
                  {meta?.key_hint ?? "Créez une clé API en lecture dans votre dashboard."} La clé
                  est chiffrée avec AES-256-GCM et n'est jamais renvoyée.
                </p>
              </div>
              {integration && (
                <div className="mb-4 flex flex-wrap items-center gap-2 rounded-xl border border-line bg-panel-2/40 px-3.5 py-2.5">
                  <span className="flex items-center gap-1.5 text-[11px] font-semibold text-lime">
                    <span className="h-1.5 w-1.5 rounded-full bg-lime" /> Intégration configurée
                  </span>
                  <span className="text-[10px] text-faint">
                    {integration.shop_id ? `shop ${integration.shop_id} · ` : ""}
                    vérifiée {integration.last_checked_at ? date(integration.last_checked_at, true) : "jamais"}
                  </span>
                  {integration.status === "error" && (
                    <Badge tone="danger">{integration.last_error || "Erreur"}</Badge>
                  )}
                </div>
              )}
              <div className="grid gap-3 sm:grid-cols-2">
                <Field
                  label="Clé API"
                  hint={
                    integration
                      ? "Laissez vide pour conserver la clé enregistrée."
                      : "Stockée chiffrée, jamais réaffichée."
                  }
                >
                  <div className="relative">
                    <Input
                      type={showKey ? "text" : "password"}
                      value={apiKey}
                      onChange={(event) => setApiKey(event.target.value)}
                      placeholder={integration ? "•••••••••••• (inchangée)" : "sk_live_..."}
                      autoComplete="off"
                      spellCheck={false}
                    />
                    <button
                      type="button"
                      onClick={() => setShowKey((value) => !value)}
                      className="absolute right-2 top-1/2 -translate-y-1/2 rounded px-1.5 py-1 text-[9px] font-semibold uppercase text-faint hover:text-mist"
                    >
                      {showKey ? "cacher" : "voir"}
                    </button>
                  </div>
                </Field>
                {provider === "sellauth" && (
                  <Field label="Shop ID" hint="Identifiant numérique visible dans l'URL de votre dashboard.">
                    <Input
                      value={shopId}
                      onChange={(event) => setShopId(event.target.value)}
                      placeholder="12345"
                      inputMode="numeric"
                    />
                  </Field>
                )}
              </div>
              <div className="mt-3 flex flex-wrap gap-2">
                <Button
                  variant="secondary"
                  onClick={() => testIntegration.mutate()}
                  loading={testIntegration.isPending}
                  disabled={!apiKey && !integration}
                >
                  <RefreshCw size={14} /> Tester la connexion
                </Button>
                <Button
                  onClick={() => saveIntegration.mutate()}
                  loading={saveIntegration.isPending}
                  disabled={!apiKey && !integration}
                >
                  <KeyRound size={14} /> Enregistrer la clé
                </Button>
                {meta?.docs && (
                  <a
                    href={meta.docs}
                    target="_blank"
                    rel="noreferrer"
                    className="btn btn-ghost btn-sm ml-auto"
                  >
                    <Link2 size={13} /> Documentation
                  </a>
                )}
              </div>
            </section>
          )}

          {(provider === "json" || provider === "csv") && (
            <section className="card p-5 sm:p-6">
              <div className="mb-4 flex items-center justify-between">
                <div>
                  <p className="text-[10px] font-bold uppercase tracking-[0.16em] text-faint">
                    Étape 02 · Données
                  </p>
                  <h2 className="mt-1 text-sm font-bold text-mist">
                    {provider === "json" ? "Payload JSON" : "Fichier CSV"}
                  </h2>
                </div>
                <Button
                  variant="ghost"
                  size="sm"
                  onClick={() => {
                    if (provider === "json") setPayloadText(SAMPLE_JSON);
                    else setCsvText(SAMPLE_CSV);
                  }}
                >
                  <Sparkles size={13} /> Exemple
                </Button>
              </div>
              {provider === "json" ? (
                <>
                  <Textarea
                    value={payloadText}
                    onChange={(event) => {
                      setPayloadText(event.target.value);
                      setJsonError("");
                    }}
                    placeholder={SAMPLE_JSON}
                    spellCheck={false}
                    className="min-h-64 font-mono text-[11px] leading-relaxed"
                  />
                  <p className="mt-2 text-[10px] leading-relaxed text-faint">
                    Accepte un tableau, <code>{"{ products: [...] }"}</code> ou la réponse brute
                    SellAuth/Sellix. Les prix décimaux sont convertis en centimes.
                  </p>
                </>
              ) : (
                <>
                  <Textarea
                    value={csvText}
                    onChange={(event) => setCsvText(event.target.value)}
                    placeholder={SAMPLE_CSV}
                    spellCheck={false}
                    className="min-h-64 font-mono text-[11px] leading-relaxed"
                  />
                  <p className="mt-2 text-[10px] leading-relaxed text-faint">
                    Colonnes reconnues : name, price, description, stock, sku, image,
                    compare_at. Une ligne = un produit, variante Default.
                  </p>
                </>
              )}
              {jsonError && <Alert tone="danger">{jsonError}</Alert>}
            </section>
          )}

          <section className="card p-5 sm:p-6">
            <div className="flex flex-col justify-between gap-4 sm:flex-row sm:items-center">
              <div>
                <p className="text-[10px] font-bold uppercase tracking-[0.16em] text-faint">
                  Étape 03 · Aperçu
                </p>
                <h2 className="mt-1 text-sm font-bold text-mist">Rien n'est écrit avant validation.</h2>
                <p className="mt-1 text-[11px] leading-relaxed text-muted">
                  {provider === "csv"
                    ? "Le CSV est analysé localement par le serveur, sans fichier temporaire."
                    : provider === "json"
                      ? "Le payload est validé produit par produit, les invalides sont ignorés."
                      : "Les produits sont lus depuis l'API puis normalisés dans un format commun."}
                </p>
              </div>
              <Button
                onClick={() => previewMutation.mutate()}
                loading={previewMutation.isPending}
                disabled={
                  (provider === "json" && !payloadText.trim()) ||
                  (provider === "csv" && !csvText.trim()) ||
                  (provider === "sellauth" && !apiKey && !integration)
                }
                className="shrink-0"
              >
                <CloudDownload size={15} /> Prévisualiser
              </Button>
            </div>

            {preview && (
              <div className="mt-5 animate-fade">
                <div className="grid gap-2.5 sm:grid-cols-2 lg:grid-cols-4">
                  <Stat label="Produits" value={String(preview.stats.products)} hint="normalisés" />
                  <Stat label="Variantes" value={String(preview.stats.variants)} hint="au total" />
                  <Stat
                    label="Prix"
                    value={`${money(preview.stats.min_price_cents, store.currency)} – ${money(preview.stats.max_price_cents, store.currency)}`}
                    hint="fourchette"
                  />
                  <Stat
                    label="Stock"
                    value={
                      preview.stats.unlimited_variants > 0
                        ? `${preview.stats.unlimited_variants} ∞`
                        : String(preview.stats.total_stock)
                    }
                    hint={
                      preview.stats.warnings > 0
                        ? `${preview.stats.warnings} avertissement(s)`
                        : "aucun avertissement"
                    }
                    tone={preview.stats.warnings > 0 ? "text-amber" : "text-lime"}
                  />
                </div>

                <div className="mt-4 overflow-hidden rounded-xl border border-line">
                  <div className="flex items-center justify-between border-b border-line bg-panel-2/50 px-4 py-2.5">
                    <span className="text-[10px] font-bold uppercase tracking-[0.14em] text-faint">
                      Aperçu du catalogue
                    </span>
                    <span className="text-[10px] text-faint">job {preview.job_id.slice(0, 8)}</span>
                  </div>
                  <div className="max-h-[380px] overflow-y-auto">
                    {preview.products.map((product) => (
                      <ProductRow
                        key={product.external_id}
                        product={product}
                        currency={store.currency}
                      />
                    ))}
                  </div>
                </div>

                <div className="mt-4 flex flex-col gap-3 rounded-xl border border-neon/20 bg-neon/[0.04] p-4 sm:flex-row sm:items-center">
                  <div className="min-w-0 flex-1">
                    <p className="text-xs font-bold text-mist">Prêt à créer des brouillons</p>
                    <p className="mt-1 text-[10px] leading-relaxed text-muted">
                      Livraison statique par défaut. Configurez le contenu ou une licence avant
                      publication. Réimporter ne crée pas de doublon.
                    </p>
                  </div>
                  <Select
                    value={policy}
                    onChange={(event) => setPolicy(event.target.value as "skip" | "update")}
                    className="sm:w-44"
                  >
                    <option value="skip">Ignorer les doublons</option>
                    <option value="update">Mettre à jour</option>
                  </Select>
                  <Button
                    onClick={() => applyMutation.mutate()}
                    loading={applyMutation.isPending}
                    className="shrink-0"
                  >
                    <Rocket size={14} /> Importer {preview.stats.products}
                  </Button>
                </div>
              </div>
            )}
          </section>

          {applied && (
            <section className="card animate-pop p-5 sm:p-6">
              <div className="flex items-start gap-3">
                <span className="flex h-9 w-9 shrink-0 items-center justify-center rounded-xl border border-lime/25 bg-lime/10 text-lime">
                  <CheckCircle2 size={17} />
                </span>
                <div className="min-w-0 flex-1">
                  <h2 className="text-sm font-bold text-mist">
                    {applied.status === "partial" ? "Import partiel" : "Import terminé"}
                  </h2>
                  <p className="mt-1 text-[11px] leading-relaxed text-muted">{applied.note}</p>
                </div>
                <Link to="/app/products" className="btn btn-secondary btn-sm shrink-0">
                  Voir le catalogue <ArrowRight size={13} />
                </Link>
              </div>
              <div className="mt-4 grid grid-cols-2 gap-2.5 sm:grid-cols-4">
                <Stat label="Créés" value={String(applied.created)} tone="text-lime" />
                <Stat label="Mis à jour" value={String(applied.updated)} tone="text-neon" />
                <Stat label="Ignorés" value={String(applied.skipped)} tone="text-amber" />
                <Stat label="Échecs" value={String(applied.failed)} tone={applied.failed ? "text-rose" : "text-muted"} />
              </div>
              {applied.items.length > 0 && (
                <div className="mt-4 max-h-64 space-y-1.5 overflow-y-auto">
                  {applied.items.map((item) => (
                    <div
                      key={item.external_id}
                      className="flex items-center gap-2 rounded-lg border border-line bg-panel-2/40 px-3 py-2 text-[11px]"
                    >
                      {item.status === "created" || item.status === "updated" ? (
                        <CheckCircle2 size={12} className="shrink-0 text-lime" />
                      ) : item.status === "skipped" ? (
                        <AlertTriangle size={12} className="shrink-0 text-amber" />
                      ) : (
                        <XCircle size={12} className="shrink-0 text-rose" />
                      )}
                      <span className="min-w-0 flex-1 truncate text-mist">{item.name}</span>
                      <span className="shrink-0 text-[9px] uppercase tracking-wide text-faint">
                        {item.status}
                      </span>
                      {item.error && <span className="text-[9px] text-rose">{item.error}</span>}
                    </div>
                  ))}
                </div>
              )}
            </section>
          )}
        </div>

        <aside className="space-y-5 xl:sticky xl:top-[92px] xl:self-start">
          <section className="card p-5">
            <div className="flex items-center gap-2">
              <ShieldCheck size={15} className="text-lime" />
              <h2 className="text-xs font-bold text-mist">Import sûr par défaut</h2>
            </div>
            <ul className="mt-3 space-y-2.5 text-[10.5px] leading-relaxed text-muted">
              {[
                "Aucune publication automatique : tout arrive en brouillon.",
                "Prix convertis en centimes entiers, jamais en flottants.",
                "Clés API chiffrées avec le vault, zéro log.",
                "Réimports idempotents par identifiant externe.",
                "Un produit en erreur n'annule pas le lot.",
              ].map((line) => (
                <li key={line} className="flex gap-2">
                  <CheckCircle2 size={12} className="mt-0.5 shrink-0 text-lime" />
                  {line}
                </li>
              ))}
            </ul>
          </section>

          <section className="card p-5">
            <div className="flex items-center justify-between">
              <div>
                <h2 className="text-xs font-bold text-mist">Historique</h2>
                <p className="mt-0.5 text-[10px] text-faint">20 derniers jobs</p>
              </div>
              <Loader2
                size={13}
                className={cn("text-faint", jobsQuery.isFetching && "animate-spin text-neon")}
              />
            </div>
            <div className="mt-3 space-y-2">
              {jobsQuery.data?.jobs.length ? (
                jobsQuery.data.jobs.map((job) => (
                  <div
                    key={job.id}
                    className="rounded-lg border border-line bg-panel-2/40 px-3 py-2.5"
                  >
                    <div className="flex items-center justify-between gap-2">
                      <span className="flex items-center gap-1.5 text-[10px] font-bold uppercase tracking-wide text-muted">
                        {job.provider}
                        <span className="text-faint">·</span>
                        {job.mode}
                      </span>
                      <StatusBadge status={job.status} />
                    </div>
                    <div className="mt-1.5 flex items-center justify-between text-[9.5px] text-faint">
                      <span>
                        {job.products_seen} produit(s)
                        {job.mode === "apply"
                          ? ` · ${job.created} créés · ${job.skipped} ignorés`
                          : ""}
                      </span>
                      <span>{date(job.created_at, true)}</span>
                    </div>
                  </div>
                ))
              ) : (
                <p className="rounded-lg border border-dashed border-line px-3 py-6 text-center text-[10px] text-faint">
                  Aucun import pour l'instant.
                </p>
              )}
            </div>
          </section>

          <section className="card border-violet/20 bg-violet/[0.03] p-5">
            <div className="flex items-center gap-2 text-xs font-bold text-mist">
              <Sparkles size={14} className="text-violet" /> Via MCP
            </div>
            <p className="mt-2 text-[10.5px] leading-relaxed text-muted">
              Les agents peuvent prévisualiser puis appliquer un import avec les mêmes garde-fous.
              Essayez « prépare un import JSON puis applique-le ».
            </p>
            <Link
              to="/app/developers"
              className="mt-3 inline-flex items-center gap-1 text-[10px] font-semibold text-violet hover:text-fuchsia-300"
            >
              Configurer le MCP <ArrowRight size={11} />
            </Link>
          </section>
        </aside>
      </div>
    </div>
  );
}

export const ImportIcons = { FileJson, FileSpreadsheet, PlugZap };
