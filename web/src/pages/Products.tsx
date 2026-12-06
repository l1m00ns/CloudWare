import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  Archive,
  Boxes,
  ChevronDown,
  Download,
  FileArchive,
  FileText,
  KeyRound,
  Link2,
  Package,
  Plus,
  RefreshCcw,
  ShieldCheck,
  Sparkles,
  Upload,
  Webhook,
  X,
} from "lucide-react";
import { api, apiUpload, errorMessage } from "../lib/api";
import { date, money } from "../lib/format";
import type {
  Application,
  DeliveryType,
  Product,
  ProductFile,
  Variant,
} from "../lib/types";
import { useWorkspace } from "../lib/workspace";
import {
  Button,
  ConfirmModal,
  CopyButton,
  Drawer,
  EmptyState,
  Field,
  Input,
  Modal,
  PageHeader,
  Select,
  StatusBadge,
  Textarea,
} from "../components/ui";
import { useToast } from "../lib/toast";
import { cn } from "../lib/utils";

const DELIVERY_LABELS: Record<DeliveryType, string> = {
  license_keys: "Clés en stock",
  generated_license: "Licence générée",
  file: "Fichier protégé",
  static: "Contenu statique",
  dynamic: "Webhook dynamique",
};

const DELIVERY_ICONS: Record<DeliveryType, typeof KeyRound> = {
  license_keys: KeyRound,
  generated_license: ShieldCheck,
  file: FileArchive,
  static: FileText,
  dynamic: Webhook,
};

interface InventoryItem {
  id: string;
  masked: string;
  status: string;
  order_id: string | null;
  created_at: string;
  delivered_at: string | null;
}

const INITIAL_FORM = {
  name: "",
  description: "",
  status: "active",
  variantName: "Standard",
  price: "",
  deliveryType: "static" as DeliveryType,
  stock: "",
  licenseAppId: "",
  licenseDurationDays: "",
  licenseMaxDevices: "1",
  licenseFeatures: "",
  staticContent: "",
  dynamicUrl: "",
  fileId: "",
  maxDownloads: "5",
  downloadExpiryHours: "72",
};

export function Products() {
  const { store } = useWorkspace();
  const toast = useToast();
  const queryClient = useQueryClient();
  const [filter, setFilter] = useState("all");
  const [createOpen, setCreateOpen] = useState(false);
  const [form, setForm] = useState(INITIAL_FORM);
  const [uploading, setUploading] = useState(false);
  const [stockVariant, setStockVariant] = useState<Variant | null>(null);
  const [stockProduct, setStockProduct] = useState<Product | null>(null);
  const [keysText, setKeysText] = useState("");
  const [editVariant, setEditVariant] = useState<{ product: Product; variant: Variant } | null>(null);
  const [editForm, setEditForm] = useState({
    price: "",
    stock: "",
    limited: true,
    active: true,
    maxDownloads: "5",
    downloadExpiryHours: "72",
  });
  const [archiveProduct, setArchiveProduct] = useState<Product | null>(null);

  const productsQuery = useQuery({
    queryKey: ["products", store.id],
    queryFn: () => api<{ products: Product[] }>(`/v1/stores/${store.id}/products`),
  });

  const appsQuery = useQuery({
    queryKey: ["applications", store.id],
    queryFn: () => api<{ applications: Application[] }>(`/v1/stores/${store.id}/applications`),
  });

  const filesQuery = useQuery({
    queryKey: ["files", store.id],
    queryFn: () => api<{ files: ProductFile[] }>(`/v1/stores/${store.id}/files`),
  });

  const inventoryQuery = useQuery({
    queryKey: ["inventory", store.id, stockVariant?.id],
    queryFn: () =>
      api<{ items: InventoryItem[]; available: number }>(
        `/v1/stores/${store.id}/variants/${stockVariant?.id}/inventory`,
      ),
    enabled: Boolean(stockVariant),
  });

  const createMutation = useMutation({
    mutationFn: () =>
      api<Product>(`/v1/stores/${store.id}/products`, {
        method: "POST",
        json: {
          name: form.name,
          description: form.description,
          status: form.status,
          variants: [
            {
              name: form.variantName,
              price_cents: Math.round(Number(form.price) * 100),
              stock:
                form.deliveryType === "license_keys" || form.stock === ""
                  ? null
                  : Number(form.stock),
              delivery_type: form.deliveryType,
              static_content: form.deliveryType === "static" ? form.staticContent : null,
              file_id: form.deliveryType === "file" ? form.fileId : null,
              license_app_id:
                form.deliveryType === "generated_license" ? form.licenseAppId : null,
              license_duration_hours:
                form.deliveryType === "generated_license" && form.licenseDurationDays
                  ? Number(form.licenseDurationDays) * 24
                  : null,
              license_max_devices:
                form.deliveryType === "generated_license"
                  ? Number(form.licenseMaxDevices || 1)
                  : 1,
              license_features:
                form.deliveryType === "generated_license"
                  ? form.licenseFeatures
                      .split(",")
                      .map((feature) => feature.trim())
                      .filter(Boolean)
                  : [],
              dynamic_url: form.deliveryType === "dynamic" ? form.dynamicUrl : null,
              max_downloads: Number(form.maxDownloads || 5),
              download_expiry_hours: Number(form.downloadExpiryHours || 72),
            },
          ],
        },
      }),
    onSuccess: (product) => {
      toast.success("Produit créé", `${product.name} est en ligne dans votre catalogue.`);
      queryClient.invalidateQueries({ queryKey: ["products", store.id] });
      const firstVariant = product.variants[0];
      setCreateOpen(false);
      setForm(INITIAL_FORM);
      if (firstVariant?.delivery_type === "license_keys") {
        setStockProduct(product);
        setStockVariant(firstVariant);
        setKeysText("");
      }
    },
    onError: (cause) => toast.error("Création impossible", errorMessage(cause)),
  });

  const inventoryMutation = useMutation({
    mutationFn: () =>
      api<{ inserted: number; duplicates: number; available: number }>(
        `/v1/stores/${store.id}/variants/${stockVariant?.id}/inventory`,
        { method: "POST", json: { keys_text: keysText } },
      ),
    onSuccess: (result) => {
      toast.success(
        `${result.inserted} clé${result.inserted > 1 ? "s" : ""} importée${result.inserted > 1 ? "s" : ""}`,
        result.duplicates
          ? `${result.duplicates} doublon${result.duplicates > 1 ? "s" : ""} ignoré${result.duplicates > 1 ? "s" : ""}.`
          : "Le stock est disponible au checkout.",
      );
      setKeysText("");
      queryClient.invalidateQueries({ queryKey: ["inventory", store.id, stockVariant?.id] });
      queryClient.invalidateQueries({ queryKey: ["products", store.id] });
    },
    onError: (cause) => toast.error("Import impossible", errorMessage(cause)),
  });

  const deleteInventoryMutation = useMutation({
    mutationFn: (itemId: string) =>
      api(`/v1/stores/${store.id}/variants/${stockVariant?.id}/inventory/${itemId}`, {
        method: "DELETE",
      }),
    onSuccess: () => {
      toast.success("Clé retirée du stock");
      queryClient.invalidateQueries({ queryKey: ["inventory", store.id, stockVariant?.id] });
      queryClient.invalidateQueries({ queryKey: ["products", store.id] });
    },
    onError: (cause) => toast.error("Suppression impossible", errorMessage(cause)),
  });

  const updateProductMutation = useMutation({
    mutationFn: ({ product, status }: { product: Product; status: string }) =>
      api(`/v1/stores/${store.id}/products/${product.id}`, {
        method: "PATCH",
        json: { status },
      }),
    onSuccess: () => {
      toast.success("Produit mis à jour");
      setArchiveProduct(null);
      queryClient.invalidateQueries({ queryKey: ["products", store.id] });
    },
    onError: (cause) => toast.error("Mise à jour impossible", errorMessage(cause)),
  });

  const updateVariantMutation = useMutation({
    mutationFn: () => {
      if (!editVariant) throw new Error("No variant");
      return api(`/v1/stores/${store.id}/products/${editVariant.product.id}/variants/${editVariant.variant.id}`, {
        method: "PATCH",
        json: {
          price_cents: Math.round(Number(editForm.price) * 100),
          stock: editForm.limited ? Number(editForm.stock) : null,
          active: editForm.active,
          max_downloads: Number(editForm.maxDownloads || 1),
          download_expiry_hours: Number(editForm.downloadExpiryHours || 1),
        },
      });
    },
    onSuccess: () => {
      toast.success("Variante mise à jour");
      setEditVariant(null);
      queryClient.invalidateQueries({ queryKey: ["products", store.id] });
    },
    onError: (cause) => toast.error("Mise à jour impossible", errorMessage(cause)),
  });

  async function uploadFile(file: File) {
    setUploading(true);
    const body = new FormData();
    body.append("file", file);
    try {
      const uploaded = await apiUpload<ProductFile>(`/v1/stores/${store.id}/files`, body);
      setForm((current) => ({ ...current, fileId: uploaded.id }));
      queryClient.invalidateQueries({ queryKey: ["files", store.id] });
      toast.success("Fichier uploadé", `${uploaded.original_name} · ${formatBytes(uploaded.size_bytes)}`);
    } catch (cause) {
      toast.error("Upload impossible", errorMessage(cause));
    } finally {
      setUploading(false);
    }
  }

  function openStock(product: Product, variant: Variant) {
    setStockProduct(product);
    setStockVariant(variant);
    setKeysText("");
  }

  function openEdit(product: Product, variant: Variant) {
    setEditVariant({ product, variant });
    setEditForm({
      price: (variant.price_cents / 100).toFixed(2),
      stock: variant.stock === null ? "" : String(variant.stock),
      limited: variant.stock !== null,
      active: variant.active,
      maxDownloads: String(variant.max_downloads),
      downloadExpiryHours: String(variant.download_expiry_hours),
    });
  }

  const allProducts = productsQuery.data?.products ?? [];
  const products =
    filter === "all" ? allProducts : allProducts.filter((product) => product.status === filter);
  const activeCount = allProducts.filter((product) => product.status === "active").length;
  const totalSales = allProducts.reduce((sum, product) => sum + product.sales, 0);
  const lowStock = allProducts.reduce(
    (count, product) =>
      count +
      product.variants.filter(
        (variant) =>
          variant.stock_available !== null && variant.stock_available <= 3 && variant.active,
      ).length,
    0,
  );
  const apps = appsQuery.data?.applications ?? [];
  const files = filesQuery.data?.files ?? [];

  return (
    <div className="animate-fade">
      <PageHeader
        eyebrow="Catalogue"
        title="Produits"
        description="Cinq modes de livraison, des stocks protégés, des licences générées à la commande."
        actions={
          <>
            <Button
              variant="secondary"
              onClick={() => queryClient.invalidateQueries({ queryKey: ["products", store.id] })}
              loading={productsQuery.isFetching}
            >
              <RefreshCcw size={14} />
            </Button>
            <Button onClick={() => setCreateOpen(true)}>
              <Plus size={15} /> Nouveau produit
            </Button>
          </>
        }
      />

      <div className="mb-5 grid gap-4 sm:grid-cols-4">
        {[
          ["Produits", String(allProducts.length), Package],
          ["En ligne", String(activeCount), Sparkles],
          ["Ventes", String(totalSales), Boxes],
          ["Stock faible", String(lowStock), Download],
        ].map(([label, value, Icon]) => {
          const IconComponent = Icon as typeof Package;
          return (
            <div key={String(label)} className="card flex items-center gap-4 p-4">
              <div className="flex h-9 w-9 items-center justify-center rounded-lg border border-line bg-panel-2 text-neon">
                <IconComponent size={16} />
              </div>
              <div>
                <p className="text-[10px] font-semibold uppercase tracking-wider text-faint">{String(label)}</p>
                <p className="text-lg font-bold text-mist">{String(value)}</p>
              </div>
            </div>
          );
        })}
      </div>

      <div className="mb-5 flex gap-1 overflow-x-auto rounded-xl border border-line bg-panel/60 p-1 no-scrollbar sm:w-fit">
        {[
          ["all", "Tous"],
          ["active", "En ligne"],
          ["draft", "Brouillons"],
          ["archived", "Archivés"],
        ].map(([value, label]) => (
          <button
            key={value}
            onClick={() => setFilter(value)}
            className={cn(
              "shrink-0 rounded-lg px-3.5 py-1.5 text-xs font-medium transition",
              filter === value ? "bg-neon/10 text-neon" : "text-muted hover:text-mist",
            )}
          >
            {label}
          </button>
        ))}
      </div>

      {productsQuery.isError ? (
        <div className="card p-6 text-sm text-rose">{errorMessage(productsQuery.error)}</div>
      ) : productsQuery.isLoading ? (
        <div className="grid gap-4 lg:grid-cols-2">
          {[0, 1].map((key) => (
            <div key={key} className="skeleton h-64 w-full" />
          ))}
        </div>
      ) : products.length === 0 ? (
        <EmptyState
          title={filter === "all" ? "Votre catalogue est vide" : "Aucun produit dans ce filtre"}
          description="Créez votre premier produit : fichier protégé, licence, clé en stock ou livraison webhook."
          action={
            <Button onClick={() => setCreateOpen(true)}>
              <Plus size={15} /> Créer un produit
            </Button>
          }
          icon={<Package size={20} />}
        />
      ) : (
        <div className="grid gap-4 lg:grid-cols-2">
          {products.map((product) => (
            <article key={product.id} className="card overflow-hidden p-0">
              <div className="flex items-start justify-between gap-4 border-b border-line-soft p-5">
                <div className="flex min-w-0 gap-3">
                  <div className="flex h-11 w-11 shrink-0 items-center justify-center rounded-xl border border-line bg-gradient-to-br from-panel-2 to-ink text-neon">
                    <Package size={19} />
                  </div>
                  <div className="min-w-0">
                    <div className="flex flex-wrap items-center gap-2">
                      <h2 className="truncate text-sm font-bold text-mist">{product.name}</h2>
                      <StatusBadge status={product.status} />
                    </div>
                    <p className="mt-1 line-clamp-2 text-xs leading-relaxed text-muted">
                      {product.description || "Aucune description."}
                    </p>
                    <p className="mt-1.5 text-[10px] text-faint">
                      /s/{store.slug} · {product.sales} vente{product.sales > 1 ? "s" : ""} · créé le{" "}
                      {date(product.created_at)}
                    </p>
                  </div>
                </div>
                <div className="flex shrink-0 items-center gap-1">
                  <button
                    className="rounded-lg p-1.5 text-faint transition hover:bg-panel-2 hover:text-mist"
                    title={product.status === "active" ? "Mettre en brouillon" : "Publier"}
                    onClick={() =>
                      updateProductMutation.mutate({
                        product,
                        status: product.status === "active" ? "draft" : "active",
                      })
                    }
                  >
                    <Sparkles size={15} />
                  </button>
                  {product.status !== "archived" && (
                    <button
                      className="rounded-lg p-1.5 text-faint transition hover:bg-rose/10 hover:text-rose"
                      title="Archiver"
                      onClick={() => setArchiveProduct(product)}
                    >
                      <Archive size={15} />
                    </button>
                  )}
                </div>
              </div>

              <div className="divide-y divide-line-soft">
                {product.variants.map((variant) => {
                  const Icon = DELIVERY_ICONS[variant.delivery_type];
                  const outOfStock =
                    variant.stock_available !== null && variant.stock_available <= 0;
                  return (
                    <div key={variant.id} className="flex items-center gap-3 px-5 py-3">
                      <div
                        className={cn(
                          "flex h-8 w-8 shrink-0 items-center justify-center rounded-lg border",
                          outOfStock
                            ? "border-rose/20 bg-rose/5 text-rose"
                            : "border-line bg-panel-2 text-muted",
                        )}
                      >
                        <Icon size={14} />
                      </div>
                      <div className="min-w-0 flex-1">
                        <div className="flex items-center gap-2">
                          <p className="truncate text-xs font-semibold text-mist">{variant.name}</p>
                          {!variant.active && (
                            <span className="text-[9px] uppercase tracking-wider text-faint">inactif</span>
                          )}
                        </div>
                        <p className="mt-0.5 text-[10px] text-faint">
                          {DELIVERY_LABELS[variant.delivery_type]}
                          {variant.delivery_type === "generated_license" &&
                            variant.license_app_name &&
                            ` · ${variant.license_app_name}`}
                          {variant.delivery_type === "file" &&
                            variant.file_name &&
                            ` · ${variant.file_name}`}
                        </p>
                      </div>
                      <div className="shrink-0 text-right">
                        <p className="text-xs font-bold text-mist">
                          {money(variant.price_cents, store.currency)}
                        </p>
                        <p
                          className={cn(
                            "mt-0.5 text-[10px]",
                            outOfStock ? "text-rose" : "text-faint",
                          )}
                        >
                          {variant.stock_available === null
                            ? "Illimité"
                            : `${variant.stock_available} en stock`}
                        </p>
                      </div>
                      <div className="flex shrink-0 gap-1">
                        {variant.delivery_type === "license_keys" && (
                          <button
                            className="rounded-lg border border-line px-2 py-1 text-[10px] font-semibold text-muted hover:border-neon/30 hover:text-neon"
                            onClick={() => openStock(product, variant)}
                          >
                            Stock
                          </button>
                        )}
                        <button
                          className="rounded-lg border border-line px-2 py-1 text-[10px] font-semibold text-muted hover:border-neon/30 hover:text-neon"
                          onClick={() => openEdit(product, variant)}
                        >
                          Modifier
                        </button>
                      </div>
                    </div>
                  );
                })}
              </div>
              <div className="flex items-center justify-between border-t border-line-soft bg-panel-2/25 px-5 py-2.5">
                <a
                  href={`/s/${store.slug}`}
                  target="_blank"
                  rel="noreferrer"
                  className="text-[10px] text-faint hover:text-neon"
                >
                  Voir dans la boutique ↗
                </a>
                <CopyButton
                  compact
                  value={`${window.location.origin}/s/${store.slug}`}
                />
              </div>
            </article>
          ))}
        </div>
      )}

      {/* Create product */}
      <Modal
        open={createOpen}
        onClose={() => setCreateOpen(false)}
        title="Nouveau produit"
        description="Chaque produit démarre avec une variante. Vous pourrez en ajouter via l'API."
        size="xl"
        footer={
          <>
            <Button variant="ghost" onClick={() => setCreateOpen(false)}>
              Annuler
            </Button>
            <Button
              onClick={() => createMutation.mutate()}
              loading={createMutation.isPending}
              disabled={
                form.name.trim().length < 2 ||
                !form.price ||
                (form.deliveryType === "static" && !form.staticContent.trim()) ||
                (form.deliveryType === "file" && !form.fileId) ||
                (form.deliveryType === "dynamic" && !form.dynamicUrl) ||
                (form.deliveryType === "generated_license" && !form.licenseAppId)
              }
            >
              <Plus size={14} /> Créer le produit
            </Button>
          </>
        }
      >
        <div className="space-y-5">
          <div className="grid gap-4 sm:grid-cols-2">
            <Field label="Nom du produit">
              <Input
                autoFocus
                value={form.name}
                onChange={(event) => setForm((current) => ({ ...current, name: event.target.value }))}
                placeholder="Nova Desktop"
              />
            </Field>
            <Field label="Statut">
              <Select
                value={form.status}
                onChange={(event) => setForm((current) => ({ ...current, status: event.target.value }))}
              >
                <option value="active">En ligne</option>
                <option value="draft">Brouillon</option>
              </Select>
            </Field>
            <Field label="Description" className="sm:col-span-2">
              <Textarea
                value={form.description}
                onChange={(event) =>
                  setForm((current) => ({ ...current, description: event.target.value }))
                }
                placeholder="Ce que le client reçoit, les prérequis, la politique de support…"
                className="min-h-20"
              />
            </Field>
          </div>

          <div className="rounded-xl border border-line bg-panel-2/40 p-4">
            <p className="mb-3 text-[10px] font-bold uppercase tracking-[0.16em] text-faint">
              Variante initiale
            </p>
            <div className="grid gap-4 sm:grid-cols-3">
              <Field label="Nom">
                <Input
                  value={form.variantName}
                  onChange={(event) =>
                    setForm((current) => ({ ...current, variantName: event.target.value }))
                  }
                />
              </Field>
              <Field label={`Prix (${store.currency})`}>
                <Input
                  type="number"
                  min="0"
                  step="0.01"
                  value={form.price}
                  onChange={(event) => setForm((current) => ({ ...current, price: event.target.value }))}
                  placeholder="49.00"
                />
              </Field>
              <Field label="Livraison">
                <Select
                  value={form.deliveryType}
                  onChange={(event) =>
                    setForm((current) => ({
                      ...current,
                      deliveryType: event.target.value as DeliveryType,
                    }))
                  }
                >
                  <option value="static">Contenu statique</option>
                  <option value="file">Fichier protégé</option>
                  <option value="license_keys">Clés en stock</option>
                  <option value="generated_license">Licence générée</option>
                  <option value="dynamic">Webhook dynamique</option>
                </Select>
              </Field>
            </div>

            {form.deliveryType === "static" && (
              <Field
                label="Contenu livré"
                className="mt-4"
                hint="Texte libre, identifiants, instructions. Stocké chiffré."
              >
                <Textarea
                  value={form.staticContent}
                  onChange={(event) =>
                    setForm((current) => ({ ...current, staticContent: event.target.value }))
                  }
                  placeholder="Merci pour votre achat. Vos identifiants : …"
                />
              </Field>
            )}

            {(form.deliveryType === "file" || form.deliveryType === "license_keys") && (
              <div className="mt-4">
                <Field
                  label="Fichier protégé (optionnel pour les clés)"
                  hint="Liens signés, quota de téléchargements et expiration. 50 MB max."
                >
                  <div className="flex gap-2">
                    <Select
                      value={form.fileId}
                      onChange={(event) =>
                        setForm((current) => ({ ...current, fileId: event.target.value }))
                      }
                    >
                      <option value="">Aucun fichier</option>
                      {files.map((file) => (
                        <option key={file.id} value={file.id}>
                          {file.original_name} · {formatBytes(file.size_bytes)}
                        </option>
                      ))}
                    </Select>
                    <label className="btn btn-secondary shrink-0 cursor-pointer">
                      {uploading ? <RefreshCcw size={14} className="animate-spin" /> : <Upload size={14} />}
                      Uploader
                      <input
                        type="file"
                        className="hidden"
                        onChange={(event) => {
                          const file = event.target.files?.[0];
                          if (file) uploadFile(file);
                        }}
                      />
                    </label>
                  </div>
                </Field>
              </div>
            )}

            {form.deliveryType === "generated_license" && (
              <div className="mt-4 grid gap-4 sm:grid-cols-2">
                <Field label="Application de licensing" className="sm:col-span-2">
                  {apps.length === 0 ? (
                    <div className="rounded-xl border border-amber/25 bg-amber/5 p-3 text-xs text-amber">
                      Créez d'abord une application dans{" "}
                      <a href="/app/licensing" className="font-semibold underline">
                        Licensing
                      </a>
                      .
                    </div>
                  ) : (
                    <Select
                      value={form.licenseAppId}
                      onChange={(event) =>
                        setForm((current) => ({ ...current, licenseAppId: event.target.value }))
                      }
                    >
                      <option value="">Choisir une application…</option>
                      {apps.map((app) => (
                        <option key={app.id} value={app.id}>
                          {app.name} · {app.version}
                        </option>
                      ))}
                    </Select>
                  )}
                </Field>
                <Field label="Durée (jours)" hint="Vide = licence à vie.">
                  <Input
                    type="number"
                    min="1"
                    value={form.licenseDurationDays}
                    onChange={(event) =>
                      setForm((current) => ({ ...current, licenseDurationDays: event.target.value }))
                    }
                    placeholder="∞"
                  />
                </Field>
                <Field label="Appareils max">
                  <Input
                    type="number"
                    min="1"
                    value={form.licenseMaxDevices}
                    onChange={(event) =>
                      setForm((current) => ({ ...current, licenseMaxDevices: event.target.value }))
                    }
                  />
                </Field>
                <Field label="Fonctionnalités" className="sm:col-span-2" hint="Séparées par des virgules.">
                  <Input
                    value={form.licenseFeatures}
                    onChange={(event) =>
                      setForm((current) => ({ ...current, licenseFeatures: event.target.value }))
                    }
                    placeholder="pro, export, api"
                  />
                </Field>
              </div>
            )}

            {form.deliveryType === "dynamic" && (
              <Field
                label="URL de fulfillment"
                className="mt-4"
                hint="CloudWare envoie quantité, app, produit, client et commande. Timeout 10 s."
              >
                <Input
                  value={form.dynamicUrl}
                  onChange={(event) =>
                    setForm((current) => ({ ...current, dynamicUrl: event.target.value }))
                  }
                  placeholder="https://api.exemple.com/fulfill"
                />
              </Field>
            )}

            {form.deliveryType === "license_keys" ? (
              <p className="mt-4 rounded-xl border border-neon/20 bg-neon/5 p-3 text-xs leading-relaxed text-neon/90">
                Après création, importez vos clés. Elles sont chiffrées et livrées une seule fois.
              </p>
            ) : (
              <div className="mt-4 grid gap-4 sm:grid-cols-2">
                <Field label="Stock" hint="Vide = illimité.">
                  <Input
                    type="number"
                    min="0"
                    value={form.stock}
                    onChange={(event) =>
                      setForm((current) => ({ ...current, stock: event.target.value }))
                    }
                    placeholder="∞"
                  />
                </Field>
                <div className="grid grid-cols-2 gap-4">
                  <Field label="Téléchargements">
                    <Input
                      type="number"
                      min="1"
                      value={form.maxDownloads}
                      onChange={(event) =>
                        setForm((current) => ({ ...current, maxDownloads: event.target.value }))
                      }
                    />
                  </Field>
                  <Field label="Expiration (h)">
                    <Input
                      type="number"
                      min="1"
                      value={form.downloadExpiryHours}
                      onChange={(event) =>
                        setForm((current) => ({
                          ...current,
                          downloadExpiryHours: event.target.value,
                        }))
                      }
                    />
                  </Field>
                </div>
              </div>
            )}
          </div>
        </div>
      </Modal>

      {/* Inventory drawer */}
      <Drawer
        open={Boolean(stockVariant)}
        onClose={() => {
          setStockVariant(null);
          setStockProduct(null);
        }}
        title="Stock de clés"
        subtitle={stockProduct ? `${stockProduct.name} · ${stockVariant?.name ?? ""}` : undefined}
        footer={
          <Button
            variant="ghost"
            onClick={() => {
              setStockVariant(null);
              setStockProduct(null);
            }}
          >
            Fermer
          </Button>
        }
      >
        <div className="space-y-5">
          <div className="grid grid-cols-2 gap-3">
            <div className="rounded-xl border border-line bg-panel-2/50 p-3">
              <p className="text-[9px] uppercase tracking-wider text-faint">Disponibles</p>
              <p className="mt-1 text-lg font-bold text-lime">{inventoryQuery.data?.available ?? "—"}</p>
            </div>
            <div className="rounded-xl border border-line bg-panel-2/50 p-3">
              <p className="text-[9px] uppercase tracking-wider text-faint">Total affiché</p>
              <p className="mt-1 text-lg font-bold text-mist">{inventoryQuery.data?.items.length ?? "—"}</p>
            </div>
          </div>

          <div>
            <Field
              label="Importer des clés"
              hint="Une clé par ligne. Les doublons sont ignorés. 5 000 max par import."
            >
              <Textarea
                value={keysText}
                onChange={(event) => setKeysText(event.target.value)}
                className="min-h-32 font-mono text-[11px]"
                placeholder={"NOVA-AAAA-BBBB-CCCC\nNOVA-DDDD-EEEE-FFFF"}
              />
            </Field>
            <Button
              className="mt-3"
              size="sm"
              onClick={() => inventoryMutation.mutate()}
              loading={inventoryMutation.isPending}
              disabled={!keysText.trim()}
            >
              <Upload size={13} /> Importer
            </Button>
          </div>

          <div>
            <h3 className="mb-2 text-[10px] font-bold uppercase tracking-[0.15em] text-faint">
              Clés récentes
            </h3>
            {inventoryQuery.isLoading ? (
              <div className="skeleton h-24 w-full" />
            ) : inventoryQuery.data?.items.length ? (
              <div className="space-y-1.5">
                {inventoryQuery.data.items.map((item) => (
                  <div
                    key={item.id}
                    className="flex items-center justify-between gap-2 rounded-lg border border-line bg-panel-2/40 px-3 py-2"
                  >
                    <div>
                      <p className="font-mono text-[11px] text-mist">{item.masked}</p>
                      <p className="mt-0.5 text-[9px] text-faint">
                        {item.status === "available"
                          ? "Disponible"
                          : item.status === "reserved"
                            ? "Réservée"
                            : `Livrée ${item.delivered_at ? date(item.delivered_at) : ""}`}
                      </p>
                    </div>
                    {item.status === "available" ? (
                      <button
                        className="rounded p-1.5 text-faint hover:bg-rose/10 hover:text-rose"
                        onClick={() => deleteInventoryMutation.mutate(item.id)}
                      >
                        <X size={13} />
                      </button>
                    ) : (
                      <StatusBadge status={item.status} />
                    )}
                  </div>
                ))}
              </div>
            ) : (
              <p className="rounded-xl border border-dashed border-line p-4 text-xs text-faint">
                Aucune clé. Le vrai contenu n'est jamais réaffiché : seule une empreinte masquée est conservée.
              </p>
            )}
          </div>
        </div>
      </Drawer>

      {/* Edit variant */}
      <Modal
        open={Boolean(editVariant)}
        onClose={() => setEditVariant(null)}
        title="Modifier la variante"
        description={
          editVariant ? `${editVariant.product.name} · ${editVariant.variant.name}` : undefined
        }
        size="md"
        footer={
          <>
            <Button variant="ghost" onClick={() => setEditVariant(null)}>
              Annuler
            </Button>
            <Button onClick={() => updateVariantMutation.mutate()} loading={updateVariantMutation.isPending}>
              Enregistrer
            </Button>
          </>
        }
      >
        <div className="grid gap-4 sm:grid-cols-2">
          <Field label={`Prix (${store.currency})`}>
            <Input
              type="number"
              min="0"
              step="0.01"
              value={editForm.price}
              onChange={(event) => setEditForm((current) => ({ ...current, price: event.target.value }))}
            />
          </Field>
          <Field label="Statut">
            <Select
              value={editForm.active ? "active" : "paused"}
              onChange={(event) =>
                setEditForm((current) => ({ ...current, active: event.target.value === "active" }))
              }
            >
              <option value="active">Active</option>
              <option value="paused">Inactive</option>
            </Select>
          </Field>
          <Field label="Stock" hint="Illimité si décoché." className="sm:col-span-2">
            <div className="flex gap-2">
              <Input
                type="number"
                min="0"
                value={editForm.stock}
                disabled={!editForm.limited}
                onChange={(event) => setEditForm((current) => ({ ...current, stock: event.target.value }))}
              />
              <label className="flex shrink-0 items-center gap-2 rounded-xl border border-line bg-panel-2 px-3 text-xs text-muted">
                <input
                  type="checkbox"
                  checked={!editForm.limited}
                  onChange={(event) =>
                    setEditForm((current) => ({ ...current, limited: !event.target.checked }))
                  }
                  className="accent-cyan-400"
                />
                Illimité
              </label>
            </div>
          </Field>
          <Field label="Téléchargements max">
            <Input
              type="number"
              min="1"
              value={editForm.maxDownloads}
              onChange={(event) =>
                setEditForm((current) => ({ ...current, maxDownloads: event.target.value }))
              }
            />
          </Field>
          <Field label="Expiration lien (h)">
            <Input
              type="number"
              min="1"
              value={editForm.downloadExpiryHours}
              onChange={(event) =>
                setEditForm((current) => ({ ...current, downloadExpiryHours: event.target.value }))
              }
            />
          </Field>
        </div>
      </Modal>

      <ConfirmModal
        open={Boolean(archiveProduct)}
        onClose={() => setArchiveProduct(null)}
        onConfirm={() =>
          archiveProduct &&
          updateProductMutation.mutate({ product: archiveProduct, status: "archived" })
        }
        title="Archiver ce produit ?"
        description={`${archiveProduct?.name ?? ""} disparaîtra du storefront et ne pourra plus être acheté. Les commandes et licences existantes restent intactes.`}
        confirmLabel="Archiver"
        loading={updateProductMutation.isPending}
      />
    </div>
  );
}

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} o`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} Ko`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} Mo`;
}

export const ProductIcons = { ChevronDown, Link2 };
