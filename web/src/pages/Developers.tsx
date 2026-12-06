import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  Activity,
  Braces,
  Check,
  Code2,
  Copy,
  ExternalLink,
  Fingerprint,
  Globe2,
  KeyRound,
  Plus,
  RefreshCcw,
  Send,
  ShieldCheck,
  Terminal,
  Trash2,
  Webhook,
  Zap,
} from "lucide-react";
import { api, errorMessage } from "../lib/api";
import { date, relative } from "../lib/format";
import type { ApiKey, Application, WebhookDelivery, WebhookEndpoint } from "../lib/types";
import { useWorkspace } from "../lib/workspace";
import {
  Button,
  CodeBlock,
  ConfirmModal,
  CopyButton,
  Drawer,
  EmptyState,
  Field,
  Input,
  Modal,
  PageHeader,
  StatusBadge,
  Textarea,
} from "../components/ui";
import { useToast } from "../lib/toast";
import { cn } from "../lib/utils";

type Tab = "api" | "webhooks" | "mcp" | "embed";

const SCOPE_GROUPS = [
  { label: "Boutique", scopes: ["store:read", "store:write"] },
  { label: "Produits & coupons", scopes: ["products:read", "products:write"] },
  { label: "Commandes & clients", scopes: ["orders:read", "orders:write"] },
  { label: "Licences", scopes: ["licenses:read", "licenses:write"] },
  { label: "Observabilité", scopes: ["analytics:read", "webhooks:write"] },
];

const FALLBACK_EVENTS = [
  "order.created",
  "order.paid",
  "order.fulfilled",
  "order.cancelled",
  "order.refunded",
  "license.created",
  "license.activated",
  "license.revoked",
  "license.hwid_reset",
  "product.created",
  "coupon.created",
  "webhook.test",
];

const MCP_TOOLS = [
  ["cloudware_store_overview", "analytics:read"],
  ["cloudware_list_products", "products:read"],
  ["cloudware_get_product", "products:read"],
  ["cloudware_create_product", "products:write"],
  ["cloudware_list_orders", "orders:read"],
  ["cloudware_get_order", "orders:read"],
  ["cloudware_refund_order", "orders:write"],
  ["cloudware_list_licenses", "licenses:read"],
  ["cloudware_generate_licenses", "licenses:write"],
  ["cloudware_set_license_status", "licenses:write"],
  ["cloudware_reset_hwid", "licenses:write"],
  ["cloudware_verify_license", "licenses:read"],
  ["cloudware_list_applications", "licenses:read"],
  ["cloudware_list_coupons", "products:read"],
  ["cloudware_create_coupon", "products:write"],
  ["cloudware_analytics", "analytics:read"],
  ["cloudware_list_customers", "orders:read"],
];

export function Developers() {
  const { store } = useWorkspace();
  const toast = useToast();
  const queryClient = useQueryClient();
  const [tab, setTab] = useState<Tab>("api");
  const [keyOpen, setKeyOpen] = useState(false);
  const [keyForm, setKeyForm] = useState({
    name: "",
    scopes: ["store:read", "products:read", "orders:read"] as string[],
    expires_in_days: "",
  });
  const [webhookOpen, setWebhookOpen] = useState(false);
  const [webhookForm, setWebhookForm] = useState({
    url: "",
    description: "",
    events: ["order.paid"] as string[],
  });
  const [secretReveal, setSecretReveal] = useState<{
    title: string;
    secret: string;
    kind: "api" | "webhook";
  } | null>(null);
  const [revokeKey, setRevokeKey] = useState<ApiKey | null>(null);
  const [deleteWebhook, setDeleteWebhook] = useState<WebhookEndpoint | null>(null);
  const [rotateWebhook, setRotateWebhook] = useState<WebhookEndpoint | null>(null);
  const [deliveriesFor, setDeliveriesFor] = useState<WebhookEndpoint | null>(null);

  const keysQuery = useQuery({
    queryKey: ["api-keys", store.id],
    queryFn: () =>
      api<{ api_keys: ApiKey[]; available_scopes: string[] }>(
        `/v1/stores/${store.id}/api-keys`,
      ),
  });

  const webhooksQuery = useQuery({
    queryKey: ["webhooks", store.id],
    queryFn: () =>
      api<{ webhooks: WebhookEndpoint[]; events: string[] }>(
        `/v1/stores/${store.id}/webhooks`,
      ),
  });

  const appsQuery = useQuery({
    queryKey: ["applications", store.id],
    queryFn: () =>
      api<{ applications: Application[] }>(`/v1/stores/${store.id}/applications`),
  });

  const signingKeysQuery = useQuery({
    queryKey: ["signing-keys"],
    queryFn: () =>
      api<{
        keys: {
          kid: string;
          algorithm: string;
          public_key: string;
          format: string;
          usage: string;
        }[];
      }>("/public/signing-keys"),
  });

  const deliveriesQuery = useQuery({
    queryKey: ["deliveries", store.id, deliveriesFor?.id],
    queryFn: () =>
      api<{ deliveries: WebhookDelivery[] }>(
        `/v1/stores/${store.id}/webhooks/${deliveriesFor?.id}/deliveries`,
      ),
    enabled: Boolean(deliveriesFor),
  });

  const createKeyMutation = useMutation({
    mutationFn: () =>
      api<{ api_key: ApiKey; token: string }>(`/v1/stores/${store.id}/api-keys`, {
        method: "POST",
        json: {
          name: keyForm.name,
          scopes: keyForm.scopes,
          expires_in_days: keyForm.expires_in_days ? Number(keyForm.expires_in_days) : null,
        },
      }),
    onSuccess: (data) => {
      setKeyOpen(false);
      setKeyForm({ name: "", scopes: ["store:read", "products:read", "orders:read"], expires_in_days: "" });
      setSecretReveal({ title: `Clé API « ${data.api_key.name} »`, secret: data.token, kind: "api" });
      queryClient.invalidateQueries({ queryKey: ["api-keys", store.id] });
    },
    onError: (cause) => toast.error("Création impossible", errorMessage(cause)),
  });

  const revokeKeyMutation = useMutation({
    mutationFn: (keyId: string) =>
      api(`/v1/stores/${store.id}/api-keys/${keyId}`, { method: "DELETE" }),
    onSuccess: () => {
      toast.success("Clé révoquée", "Elle ne peut plus authentifier aucune requête.");
      setRevokeKey(null);
      queryClient.invalidateQueries({ queryKey: ["api-keys", store.id] });
    },
    onError: (cause) => toast.error("Révocation impossible", errorMessage(cause)),
  });

  const createWebhookMutation = useMutation({
    mutationFn: () =>
      api<{ webhook: WebhookEndpoint; secret: string }>(
        `/v1/stores/${store.id}/webhooks`,
        {
          method: "POST",
          json: {
            url: webhookForm.url,
            description: webhookForm.description,
            events: webhookForm.events,
          },
        },
      ),
    onSuccess: (data) => {
      setWebhookOpen(false);
      setWebhookForm({ url: "", description: "", events: ["order.paid"] });
      setSecretReveal({
        title: "Secret de signature webhook",
        secret: data.secret,
        kind: "webhook",
      });
      queryClient.invalidateQueries({ queryKey: ["webhooks", store.id] });
    },
    onError: (cause) => toast.error("Création impossible", errorMessage(cause)),
  });

  const toggleWebhookMutation = useMutation({
    mutationFn: (webhook: WebhookEndpoint) =>
      api(`/v1/stores/${store.id}/webhooks/${webhook.id}`, {
        method: "PATCH",
        json: { active: !webhook.active },
      }),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: ["webhooks", store.id] }),
    onError: (cause) => toast.error("Modification impossible", errorMessage(cause)),
  });

  const deleteWebhookMutation = useMutation({
    mutationFn: (webhookId: string) =>
      api(`/v1/stores/${store.id}/webhooks/${webhookId}`, { method: "DELETE" }),
    onSuccess: () => {
      toast.success("Webhook supprimé");
      setDeleteWebhook(null);
      queryClient.invalidateQueries({ queryKey: ["webhooks", store.id] });
    },
    onError: (cause) => toast.error("Suppression impossible", errorMessage(cause)),
  });

  const testWebhookMutation = useMutation({
    mutationFn: (webhookId: string) =>
      api<{ ok: boolean; status: number }>(
        `/v1/stores/${store.id}/webhooks/${webhookId}/test`,
        { method: "POST", json: {} },
      ),
    onSuccess: (result) => {
      toast.success(`Webhook test envoyé`, `Réponse HTTP ${result.status}.`);
      queryClient.invalidateQueries({ queryKey: ["deliveries", store.id] });
    },
    onError: (cause) => toast.error("Test échoué", errorMessage(cause)),
  });

  const rotateWebhookMutation = useMutation({
    mutationFn: (webhook: WebhookEndpoint) =>
      api<{ secret: string }>(
        `/v1/stores/${store.id}/webhooks/${webhook.id}/rotate-secret`,
        { method: "POST", json: {} },
      ),
    onSuccess: (data) => {
      setRotateWebhook(null);
      setSecretReveal({
        title: "Nouveau secret de signature",
        secret: data.secret,
        kind: "webhook",
      });
    },
    onError: (cause) => toast.error("Rotation impossible", errorMessage(cause)),
  });

  const keys = keysQuery.data?.api_keys ?? [];
  const webhooks = webhooksQuery.data?.webhooks ?? [];
  const events = webhooksQuery.data?.events ?? FALLBACK_EVENTS;
  const origin = window.location.origin;
  const signingKey = signingKeysQuery.data?.keys[0];

  function toggleScope(scope: string) {
    setKeyForm((current) => ({
      ...current,
      scopes: current.scopes.includes(scope)
        ? current.scopes.filter((entry) => entry !== scope)
        : [...current.scopes, scope],
    }));
  }

  function toggleEvent(event: string) {
    setWebhookForm((current) => ({
      ...current,
      events: current.events.includes(event)
        ? current.events.filter((entry) => entry !== event)
        : [...current.events, event],
    }));
  }

  return (
    <div className="animate-fade">
      <PageHeader
        eyebrow="Développeurs"
        title="API, webhooks & MCP"
        description="Automatisez votre boutique, connectez vos agents et vérifiez chaque licence de façon indépendante."
        actions={
          <Button variant="secondary" onClick={() => setTab("mcp")}>
            <Braces size={15} /> Serveur MCP
          </Button>
        }
      />

      <div className="mb-5 grid gap-4 sm:grid-cols-2 xl:grid-cols-4">
        {[
          ["Base API", "/api/v1", Terminal],
          ["Clés actives", String(keys.filter((key) => !key.revoked_at).length), KeyRound],
          ["Webhooks", String(webhooks.filter((hook) => hook.active).length), Webhook],
          ["Outils MCP", "17", Zap],
        ].map(([label, value, Icon]) => {
          const IconComponent = Icon as typeof Terminal;
          return (
            <div key={String(label)} className="card flex items-center gap-4 p-4">
              <div className="flex h-9 w-9 items-center justify-center rounded-lg border border-line bg-panel-2 text-neon">
                <IconComponent size={16} />
              </div>
              <div>
                <p className="text-[10px] font-semibold uppercase tracking-wider text-faint">{String(label)}</p>
                <p className="font-mono text-sm font-bold text-mist">{value as string}</p>
              </div>
            </div>
          );
        })}
      </div>

      <div className="mb-5 flex w-fit gap-1 rounded-xl border border-line bg-panel/60 p-1">
        {[
          ["api", "Clés API"],
          ["webhooks", "Webhooks"],
          ["embed", "Intégration"],
          ["mcp", "MCP & SDK"],
        ].map(([value, label]) => (
          <button
            key={value}
            onClick={() => setTab(value as Tab)}
            className={cn(
              "rounded-lg px-3.5 py-1.5 text-xs font-medium transition",
              tab === value ? "bg-neon/10 text-neon" : "text-muted hover:text-mist",
            )}
          >
            {label}
          </button>
        ))}
      </div>

      {tab === "api" && (
        <div className="grid gap-5 xl:grid-cols-[1.5fr_1fr]">
          <section className="card overflow-hidden p-0">
            <div className="flex flex-col justify-between gap-3 border-b border-line-soft p-5 sm:flex-row sm:items-center">
              <div>
                <h2 className="text-sm font-bold text-mist">Clés API</h2>
                <p className="mt-1 text-xs text-muted">
                  Scopées, hashées, révocables. Aucune clé n'est stockée en clair.
                </p>
              </div>
              <Button size="sm" onClick={() => setKeyOpen(true)}>
                <Plus size={14} /> Créer une clé
              </Button>
            </div>
            {keysQuery.isLoading ? (
              <div className="skeleton m-5 h-24" />
            ) : keys.length === 0 ? (
              <div className="p-5">
                <EmptyState
                  title="Aucune clé API"
                  description="Créez une clé pour intégrer votre backend, un script ou un agent MCP."
                  action={
                    <Button size="sm" onClick={() => setKeyOpen(true)}>
                      <Plus size={14} /> Créer une clé
                    </Button>
                  }
                  icon={<KeyRound size={19} />}
                />
              </div>
            ) : (
              <div className="divide-y divide-line-soft">
                {keys.map((key) => (
                  <div key={key.id} className="flex items-start justify-between gap-4 p-5">
                    <div className="min-w-0">
                      <div className="flex flex-wrap items-center gap-2">
                        <p className="text-xs font-bold text-mist">{key.name}</p>
                        <StatusBadge status={key.revoked_at ? "revoked" : "active"} />
                      </div>
                      <p className="mt-1 font-mono text-[11px] text-neon/90">{key.masked}</p>
                      <div className="mt-2 flex flex-wrap gap-1">
                        {key.scopes.map((scope) => (
                          <span
                            key={scope}
                            className="rounded border border-line bg-panel-2 px-1.5 py-0.5 font-mono text-[9px] text-muted"
                          >
                            {scope}
                          </span>
                        ))}
                      </div>
                      <p className="mt-2 text-[10px] text-faint">
                        créée {date(key.created_at)}
                        {key.last_used_at ? ` · utilisée ${relative(key.last_used_at)}` : " · jamais utilisée"}
                        {key.expires_at ? ` · expire ${date(key.expires_at)}` : " · sans expiration"}
                      </p>
                    </div>
                    {!key.revoked_at && (
                      <button
                        className="rounded-lg p-1.5 text-faint hover:bg-rose/10 hover:text-rose"
                        onClick={() => setRevokeKey(key)}
                        title="Révoquer"
                      >
                        <Trash2 size={14} />
                      </button>
                    )}
                  </div>
                ))}
              </div>
            )}
          </section>

          <div className="space-y-5">
            <section className="card p-5">
              <h2 className="flex items-center gap-2 text-sm font-bold text-mist">
                <Terminal size={15} className="text-neon" /> Démarrage rapide
              </h2>
              <CodeBlock className="mt-3">{`curl ${origin}/api/v1/stores/${store.id}/products \\
  -H "Authorization: Bearer cw_..."`}</CodeBlock>
              <div className="mt-4 space-y-2 text-[11px] leading-relaxed text-muted">
                <p>
                  <span className="font-semibold text-mist">Authentification :</span>{" "}
                  <code className="text-neon">Authorization: Bearer &lt;token&gt;</code>
                </p>
                <p>
                  <span className="font-semibold text-mist">Réponses :</span> JSON, erreurs{" "}
                  <code className="text-neon">{"{ error: { code, message } }"}</code>
                </p>
                <p>
                  <span className="font-semibold text-mist">Rate limit :</span> en-têtes{" "}
                  <code className="text-neon">X-RateLimit-*</code>.
                </p>
              </div>
              <a
                href="/api/v1/openapi.json"
                className="mt-4 inline-flex items-center gap-1 text-[11px] font-semibold text-neon hover:text-cyan-200"
              >
                Ouvrir OpenAPI <ExternalLink size={11} />
              </a>
            </section>

            <section className="card p-5">
              <h2 className="flex items-center gap-2 text-sm font-bold text-mist">
                <ShieldCheck size={15} className="text-lime" /> Clé publique de signature
              </h2>
              <p className="mt-1 text-xs leading-relaxed text-muted">
                Vérifiez les certificats de licence sans faire confiance à votre réseau.
              </p>
              {signingKey ? (
                <div className="mt-3 space-y-2">
                  <div className="flex items-center justify-between gap-2">
                    <span className="font-mono text-[10px] text-faint">kid</span>
                    <span className="truncate font-mono text-[10px] text-mist">{signingKey.kid}</span>
                  </div>
                  <div className="rounded-lg border border-line bg-ink/50 p-2.5">
                    <p className="break-all font-mono text-[9.5px] leading-relaxed text-cyan-100/80">
                      {signingKey.public_key}
                    </p>
                  </div>
                  <div className="flex justify-end">
                    <CopyButton compact value={signingKey.public_key} />
                  </div>
                </div>
              ) : (
                <div className="skeleton mt-3 h-16" />
              )}
            </section>
          </div>
        </div>
      )}

      {tab === "webhooks" && (
        <div className="space-y-5">
          <section className="card overflow-hidden p-0">
            <div className="flex flex-col justify-between gap-3 border-b border-line-soft p-5 sm:flex-row sm:items-center">
              <div>
                <h2 className="text-sm font-bold text-mist">Endpoints webhook</h2>
                <p className="mt-1 text-xs text-muted">
                  Livraison signée HMAC-SHA256, retries exponentiels, journal des tentatives.
                </p>
              </div>
              <Button size="sm" onClick={() => setWebhookOpen(true)}>
                <Plus size={14} /> Ajouter un endpoint
              </Button>
            </div>
            {webhooksQuery.isLoading ? (
              <div className="skeleton m-5 h-24" />
            ) : webhooks.length === 0 ? (
              <div className="p-5">
                <EmptyState
                  title="Aucun webhook"
                  description="Recevez commandes, licences et remboursements sur votre propre backend."
                  action={
                    <Button size="sm" onClick={() => setWebhookOpen(true)}>
                      <Plus size={14} /> Ajouter un endpoint
                    </Button>
                  }
                  icon={<Webhook size={19} />}
                />
              </div>
            ) : (
              <div className="divide-y divide-line-soft">
                {webhooks.map((webhook) => (
                  <div key={webhook.id} className="p-5">
                    <div className="flex flex-col justify-between gap-3 sm:flex-row sm:items-start">
                      <div className="min-w-0">
                        <div className="flex flex-wrap items-center gap-2">
                          <p className="break-all text-xs font-semibold text-mist">{webhook.url}</p>
                          <button onClick={() => toggleWebhookMutation.mutate(webhook)}>
                            <StatusBadge status={webhook.active ? "active" : "paused"} />
                          </button>
                        </div>
                        {webhook.description && (
                          <p className="mt-1 text-[11px] text-muted">{webhook.description}</p>
                        )}
                        <div className="mt-2 flex flex-wrap gap-1">
                          {webhook.events.map((event) => (
                            <span
                              key={event}
                              className="rounded border border-line bg-panel-2 px-1.5 py-0.5 font-mono text-[9px] text-muted"
                            >
                              {event}
                            </span>
                          ))}
                        </div>
                        <p className="mt-2 text-[10px] text-faint">
                          Signature <span className="font-mono">X-CloudWare-Signature</span> ·{" "}
                          {webhook.secret_masked} · créé {date(webhook.created_at)}
                        </p>
                      </div>
                      <div className="flex shrink-0 flex-wrap gap-1.5">
                        <Button
                          size="sm"
                          variant="secondary"
                          onClick={() => testWebhookMutation.mutate(webhook.id)}
                          loading={testWebhookMutation.isPending && testWebhookMutation.variables === webhook.id}
                        >
                          <Send size={12} /> Tester
                        </Button>
                        <Button
                          size="sm"
                          variant="ghost"
                          onClick={() => setDeliveriesFor(webhook)}
                        >
                          <Activity size={12} /> Livraisons
                        </Button>
                        <button
                          className="rounded-lg p-1.5 text-faint hover:bg-panel-2 hover:text-mist"
                          onClick={() => setRotateWebhook(webhook)}
                          title="Rotation du secret"
                        >
                          <RefreshCcw size={13} />
                        </button>
                        <button
                          className="rounded-lg p-1.5 text-faint hover:bg-rose/10 hover:text-rose"
                          onClick={() => setDeleteWebhook(webhook)}
                          title="Supprimer"
                        >
                          <Trash2 size={13} />
                        </button>
                      </div>
                    </div>
                  </div>
                ))}
              </div>
            )}
          </section>

          <div className="grid gap-5 lg:grid-cols-2">
            <section className="card p-5">
              <h2 className="text-sm font-bold text-mist">Vérifier une signature</h2>
              <p className="mt-1 text-xs leading-relaxed text-muted">
                Concaténez le timestamp, un point et le corps brut. Signez avec HMAC-SHA256.
                Refusez si <code className="text-neon">t</code> a plus de 5 minutes.
              </p>
              <CodeBlock className="mt-3">{`X-CloudWare-Signature: t=1730000000,v1=8f2c...

const signed = \`\${t}.\${rawBody}\`;
crypto.createHmac("sha256", secret)
  .update(signed).digest("hex") === v1;`}</CodeBlock>
            </section>
            <section className="card p-5">
              <h2 className="text-sm font-bold text-mist">Événements disponibles</h2>
              <div className="mt-3 grid grid-cols-2 gap-1.5">
                {events.map((event) => (
                  <span
                    key={event}
                    className="rounded-lg border border-line bg-panel-2/50 px-2 py-1.5 font-mono text-[9.5px] text-muted"
                  >
                    {event}
                  </span>
                ))}
                <span className="rounded-lg border border-violet/25 bg-violet/10 px-2 py-1.5 font-mono text-[9.5px] text-violet">
                  *
                </span>
              </div>
            </section>
          </div>
        </div>
      )}

      {tab === "embed" && (
        <div className="grid gap-5 xl:grid-cols-[1.25fr_1fr]">
          <div className="space-y-5">
            <section className="card p-5 sm:p-6">
              <h2 className="flex items-center gap-2 text-sm font-bold text-mist">
                <Globe2 size={16} className="text-neon" /> Checkout embarqué
              </h2>
              <p className="mt-1 text-xs leading-relaxed text-muted">
                Le catalogue et le paiement s'intègrent dans n'importe quel site. Activez l'option
                dans Domaine & widgets, puis collez l'un de ces extraits.
              </p>
              <p className="mt-4 text-[10px] font-bold uppercase tracking-wider text-faint">
                Script auto-dimensionné
              </p>
              <CodeBlock className="mt-2">{`<script src="${origin}/embed.js" data-store="${store.slug}" async></script>`}</CodeBlock>
              <p className="mt-4 text-[10px] font-bold uppercase tracking-wider text-faint">
                Iframe contrôlée
              </p>
              <CodeBlock className="mt-2">{`<iframe
  src="${origin}/embed/${store.slug}"
  width="100%"
  height="760"
  style="border:0;border-radius:16px"
  allow="payment *; clipboard-write"
></iframe>`}</CodeBlock>
              <p className="mt-4 text-[10px] font-bold uppercase tracking-wider text-faint">
                Événements postMessage
              </p>
              <CodeBlock className="mt-2">{`window.addEventListener("message", (event) => {
  if (event.origin !== "${origin}") return;
  if (event.data.type === "cloudware:resize") {
    iframe.style.height = event.data.height + "px";
  }
  if (event.data.type === "cloudware:redirect") {
    window.location.assign(event.data.url);
  }
});`}</CodeBlock>
            </section>

            <section className="card p-5 sm:p-6">
              <h2 className="flex items-center gap-2 text-sm font-bold text-mist">
                <Fingerprint size={16} className="text-violet" /> App ID & licences
              </h2>
              <p className="mt-1 text-xs leading-relaxed text-muted">
                Chaque application a un App ID public et un secret d'instance. L'App ID identifie
                l'application dans les activations, heartbeats et certificats Ed25519.
              </p>
              {appsQuery.isLoading ? (
                <div className="skeleton mt-4 h-24" />
              ) : (appsQuery.data?.applications.length ?? 0) === 0 ? (
                <p className="mt-4 rounded-xl border border-dashed border-line py-8 text-center text-xs text-faint">
                  Créez une application dans Licences pour obtenir un App ID.
                </p>
              ) : (
                <div className="mt-4 space-y-2">
                  {appsQuery.data?.applications.map((app) => (
                    <div
                      key={app.id}
                      className="flex items-center justify-between gap-3 rounded-xl border border-line bg-panel-2/30 p-3"
                    >
                      <div className="min-w-0">
                        <p className="text-xs font-semibold text-mist">{app.name}</p>
                        <p className="mt-0.5 truncate font-mono text-[9.5px] text-faint">
                          {app.id}
                        </p>
                      </div>
                      <div className="flex items-center gap-2">
                        <span className="badge border-line bg-panel-2 text-muted">v{app.version}</span>
                        <CopyButton compact value={app.id} />
                      </div>
                    </div>
                  ))}
                </div>
              )}
              <p className="mt-4 text-[10px] font-bold uppercase tracking-wider text-faint">
                Activation depuis votre logiciel
              </p>
              <CodeBlock className="mt-2">{`curl -X POST "${origin}/api/v1/client/apps/${appsQuery.data?.applications[0]?.id ?? "<app_id>"}/activate" \\
  -H "X-App-Secret: cwa_..." \\
  -H "Content-Type: application/json" \\
  -d '{"license_key":"XXXX-XXXX","hwid":"machine-fingerprint"}'`}</CodeBlock>
              <p className="mt-2 text-[10px] leading-relaxed text-faint">
                Conservez le secret côté serveur ou dans un binaire obfusqué. Le SDK Rust vérifie
                les certificats hors ligne avec la clé publique publiée.
              </p>
            </section>
          </div>

          <div className="space-y-5">
            <section className="card p-5">
              <h2 className="flex items-center gap-2 text-sm font-bold text-mist">
                <Code2 size={15} className="text-neon" /> Identifiants de la boutique
              </h2>
              <div className="mt-4 space-y-3">
                {[
                  ["Store ID", store.id],
                  ["Slug public", store.slug],
                  ["API base", `${origin}/api/v1`],
                  ["MCP", `${origin}/mcp`],
                  ["Signing keys", `${origin}/api/public/signing-keys`],
                ].map(([label, value]) => (
                  <div key={label}>
                    <div className="mb-1 flex items-center justify-between">
                      <p className="text-[9px] font-bold uppercase tracking-wider text-faint">{label}</p>
                      <CopyButton compact value={value} />
                    </div>
                    <div className="truncate rounded-lg border border-line bg-ink/60 px-2.5 py-2 font-mono text-[10px] text-cyan-100/80">
                      {value}
                    </div>
                  </div>
                ))}
              </div>
            </section>

            <section className="card p-5">
              <h2 className="flex items-center gap-2 text-sm font-bold text-mist">
                <ShieldCheck size={15} className="text-lime" /> Guide d'intégration
              </h2>
              <ol className="mt-3 space-y-3 text-[11px] leading-relaxed text-muted">
                {[
                  "Créez une clé API avec les scopes minimaux nécessaires.",
                  "Ajoutez un webhook signé et vérifiez t et v1 côté serveur.",
                  "Ajoutez le domaine custom ou utilisez le checkout embarqué.",
                  "Créez une application, copiez l'App ID et gardez le secret hors du client.",
                  "Activez une licence de test, vérifiez la signature Ed25519 et le heartbeat.",
                  "Surveillez les livraisons webhook et le journal d'audit.",
                ].map((step, index) => (
                  <li key={step} className="flex gap-3">
                    <span className="flex h-5 w-5 shrink-0 items-center justify-center rounded-full border border-neon/25 bg-neon/10 text-[9px] font-bold text-neon">
                      {index + 1}
                    </span>
                    {step}
                  </li>
                ))}
              </ol>
              <a
                href="/api/v1/openapi.json"
                className="mt-4 inline-flex items-center gap-1 text-[11px] font-semibold text-neon hover:text-cyan-200"
              >
                Référence OpenAPI <ExternalLink size={11} />
              </a>
            </section>
          </div>
        </div>
      )}

      {tab === "mcp" && (
        <div className="grid gap-5 xl:grid-cols-[1.2fr_1fr]">
          <div className="space-y-5">
            <section className="card p-5">
              <div className="flex items-center justify-between gap-3">
                <div>
                  <h2 className="flex items-center gap-2 text-sm font-bold text-mist">
                    <Braces size={16} className="text-violet" /> Serveur MCP natif
                  </h2>
                  <p className="mt-1 text-xs leading-relaxed text-muted">
                    JSON-RPC 2.0 sur HTTP. Authentification Bearer par clé API, scopes respectés.
                  </p>
                </div>
                <span className="badge border-lime/25 bg-lime/10 text-lime">actif</span>
              </div>
              <div className="mt-4 flex items-center gap-2 rounded-xl border border-line bg-ink/50 p-3">
                <code className="min-w-0 flex-1 break-all font-mono text-[11px] text-cyan-100">
                  {origin}/mcp
                </code>
                <CopyButton compact value={`${origin}/mcp`} />
              </div>
              <p className="mt-4 text-[10px] font-bold uppercase tracking-wider text-faint">
                Configuration client
              </p>
              <CodeBlock className="mt-2">{`{
  "mcpServers": {
    "cloudware": {
      "type": "http",
      "url": "${origin}/mcp",
      "headers": {
        "Authorization": "Bearer cw_..."
      }
    }
  }
}`}</CodeBlock>
              <p className="mt-3 text-[10px] leading-relaxed text-faint">
                Utilisez une clé dédiée avec uniquement les scopes nécessaires. Les actions
                destructives sont immédiates et auditées.
              </p>
            </section>

            <section className="card p-5">
              <h2 className="flex items-center gap-2 text-sm font-bold text-mist">
                <Code2 size={15} className="text-neon" /> SDK Rust
              </h2>
              <CodeBlock className="mt-3">{`use cloudware_sdk::CloudWareClient;

let client = CloudWareClient::new(
    "${origin}",
    "app_id",
    "cwa_secret",
);

let activation = client
    .activate("LICENSE-KEY", hwid)
    .await?;
activation.verify(&client, Utc::now())?;

let beat = client.heartbeat(&activation.session_token, hwid).await?;
if !beat.valid {
    app.shutdown();
}`}</CodeBlock>
              <p className="mt-3 text-[10px] leading-relaxed text-faint">
                Le SDK vérifie la signature Ed25519 et l'expiration sans appel réseau. Le
                heartbeat contrôle la révocation et les mises à jour OTA.
              </p>
            </section>
          </div>

          <div className="space-y-5">
            <section className="card p-5">
              <div className="flex items-center justify-between">
                <h2 className="text-sm font-bold text-mist">Outils exposés</h2>
                <span className="badge border-line bg-panel-2 text-muted">{MCP_TOOLS.length}</span>
              </div>
              <p className="mt-1 text-xs text-muted">
                Chaque outil hérite du scope de la clé qui l'appelle.
              </p>
              <div className="mt-4 space-y-1">
                {MCP_TOOLS.map(([name, scope]) => (
                  <div
                    key={name}
                    className="flex items-center justify-between gap-2 rounded-lg px-2 py-1.5 hover:bg-panel-2/50"
                  >
                    <span className="font-mono text-[10px] text-mist">{name}</span>
                    <span className="shrink-0 font-mono text-[8.5px] text-faint">{scope}</span>
                  </div>
                ))}
              </div>
            </section>

            <section className="card p-5">
              <h2 className="flex items-center gap-2 text-sm font-bold text-mist">
                <Fingerprint size={15} className="text-lime" /> Vérification Ed25519
              </h2>
              <p className="mt-1 text-xs leading-relaxed text-muted">
                Les certificats incluent kid, licence, app, HWID, plan, expiration et features.
                Vérifiez-les avec la clé publique publiée sur{" "}
                <code className="text-neon">/api/public/signing-keys</code>.
              </p>
              <div className="mt-3 flex items-center gap-2 rounded-xl border border-line bg-panel-2/40 p-3">
                <Check size={14} className="text-lime" />
                <p className="text-[11px] text-muted">Aucun secret nécessaire côté client.</p>
              </div>
            </section>
          </div>
        </div>
      )}

      {/* Create API key */}
      <Modal
        open={keyOpen}
        onClose={() => setKeyOpen(false)}
        title="Nouvelle clé API"
        description="Le token complet est affiché une seule fois. CloudWare n'en stocke que le hash."
        size="lg"
        footer={
          <>
            <Button variant="ghost" onClick={() => setKeyOpen(false)}>
              Annuler
            </Button>
            <Button
              onClick={() => createKeyMutation.mutate()}
              loading={createKeyMutation.isPending}
              disabled={!keyForm.name.trim() || keyForm.scopes.length === 0}
            >
              <KeyRound size={14} /> Créer la clé
            </Button>
          </>
        }
      >
        <div className="space-y-4">
          <div className="grid gap-4 sm:grid-cols-2">
            <Field label="Nom">
              <Input
                autoFocus
                value={keyForm.name}
                onChange={(event) => setKeyForm((current) => ({ ...current, name: event.target.value }))}
                placeholder="Backend production"
              />
            </Field>
            <Field label="Expiration (jours)" hint="Vide = sans expiration.">
              <Input
                type="number"
                min="1"
                value={keyForm.expires_in_days}
                onChange={(event) =>
                  setKeyForm((current) => ({ ...current, expires_in_days: event.target.value }))
                }
                placeholder="∞"
              />
            </Field>
          </div>
          <div>
            <div className="mb-2 flex items-center justify-between">
              <p className="label mb-0">Scopes</p>
              <button
                className="text-[10px] font-semibold text-neon hover:text-cyan-200"
                onClick={() =>
                  setKeyForm((current) => ({
                    ...current,
                    scopes: SCOPE_GROUPS.flatMap((group) => group.scopes),
                  }))
                }
              >
                Tout sélectionner
              </button>
            </div>
            <div className="grid gap-2 sm:grid-cols-2">
              {SCOPE_GROUPS.map((group) => (
                <div key={group.label} className="rounded-xl border border-line bg-panel-2/40 p-3">
                  <p className="mb-2 text-[9px] font-bold uppercase tracking-wider text-faint">
                    {group.label}
                  </p>
                  <div className="space-y-1.5">
                    {group.scopes.map((scope) => (
                      <label key={scope} className="flex items-center gap-2 text-[11px] text-muted">
                        <input
                          type="checkbox"
                          checked={keyForm.scopes.includes(scope)}
                          onChange={() => toggleScope(scope)}
                          className="accent-cyan-400"
                        />
                        <code>{scope}</code>
                      </label>
                    ))}
                  </div>
                </div>
              ))}
            </div>
          </div>
        </div>
      </Modal>

      {/* Create webhook */}
      <Modal
        open={webhookOpen}
        onClose={() => setWebhookOpen(false)}
        title="Nouvel endpoint webhook"
        description="CloudWare signe chaque corps avec un secret dédié et retente les échecs."
        size="lg"
        footer={
          <>
            <Button variant="ghost" onClick={() => setWebhookOpen(false)}>
              Annuler
            </Button>
            <Button
              onClick={() => createWebhookMutation.mutate()}
              loading={createWebhookMutation.isPending}
              disabled={!webhookForm.url.trim() || webhookForm.events.length === 0}
            >
              <Plus size={14} /> Ajouter
            </Button>
          </>
        }
      >
        <div className="space-y-4">
          <Field label="URL" hint="HTTPS recommandé en production.">
            <Input
              autoFocus
              value={webhookForm.url}
              onChange={(event) => setWebhookForm((current) => ({ ...current, url: event.target.value }))}
              placeholder="https://api.exemple.com/cloudware/webhook"
            />
          </Field>
          <Field label="Description">
            <Input
              value={webhookForm.description}
              onChange={(event) =>
                setWebhookForm((current) => ({ ...current, description: event.target.value }))
              }
              placeholder="Sync commandes vers mon ERP"
            />
          </Field>
          <div>
            <p className="label">Événements</p>
            <div className="grid grid-cols-2 gap-1.5">
              {events.map((event) => (
                <label
                  key={event}
                  className="flex items-center gap-2 rounded-lg border border-line bg-panel-2/40 px-2.5 py-2 font-mono text-[10px] text-muted"
                >
                  <input
                    type="checkbox"
                    checked={webhookForm.events.includes(event)}
                    onChange={() => toggleEvent(event)}
                    className="accent-cyan-400"
                  />
                  {event}
                </label>
              ))}
            </div>
          </div>
        </div>
      </Modal>

      {/* Secret reveal */}
      <Modal
        open={Boolean(secretReveal)}
        onClose={() => setSecretReveal(null)}
        title={secretReveal?.title ?? "Secret"}
        description="Copiez-le maintenant. Il ne sera plus affiché en clair."
        size="md"
        footer={<Button onClick={() => setSecretReveal(null)}>J'ai enregistré</Button>}
      >
        <div className="rounded-xl border border-amber/25 bg-amber/5 p-4">
          <p className="text-[10px] font-bold uppercase tracking-wider text-amber">
            {secretReveal?.kind === "webhook" ? "Secret HMAC" : "Token API"}
          </p>
          <div className="mt-2 flex items-start gap-2">
            <code className="min-w-0 flex-1 break-all font-mono text-xs text-mist">
              {secretReveal?.secret}
            </code>
            {secretReveal && <CopyButton value={secretReveal.secret} compact />}
          </div>
        </div>
        {secretReveal?.kind === "webhook" && (
          <p className="mt-3 text-[11px] leading-relaxed text-muted">
            En-tête attendu : <code className="text-neon">X-CloudWare-Signature: t=…,v1=…</code>{" "}
            sur <code className="text-neon">timestamp.body</code>.
          </p>
        )}
      </Modal>

      {/* Deliveries */}
      <Drawer
        open={Boolean(deliveriesFor)}
        onClose={() => setDeliveriesFor(null)}
        title="Livraisons webhook"
        subtitle={deliveriesFor?.url}
        wide
        footer={
          <Button variant="ghost" onClick={() => setDeliveriesFor(null)}>
            Fermer
          </Button>
        }
      >
        {deliveriesQuery.isLoading ? (
          <div className="skeleton h-28 w-full" />
        ) : deliveriesQuery.data?.deliveries.length ? (
          <div className="space-y-2">
            {deliveriesQuery.data.deliveries.map((delivery) => (
              <div key={delivery.id} className="rounded-xl border border-line bg-panel-2/40 p-3">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div className="flex items-center gap-2">
                    <StatusBadge
                      status={delivery.status === "delivered" ? "delivered" : delivery.status === "failed" ? "failed" : "pending"}
                    />
                    <span className="font-mono text-[10px] text-muted">{delivery.event}</span>
                  </div>
                  <span className="text-[10px] text-faint">
                    {delivery.response_status ? `HTTP ${delivery.response_status}` : "—"} ·{" "}
                    {delivery.attempts} tentative{delivery.attempts > 1 ? "s" : ""}
                  </span>
                </div>
                <p className="mt-1.5 text-[10px] text-faint">
                  {date(delivery.created_at, true)}
                  {delivery.delivered_at ? ` · livré ${date(delivery.delivered_at)}` : ""}
                </p>
                {delivery.last_error && (
                  <p className="mt-1.5 rounded-lg bg-rose/5 p-2 font-mono text-[10px] text-rose">
                    {delivery.last_error}
                  </p>
                )}
                <details className="mt-2">
                  <summary className="cursor-pointer text-[10px] text-faint hover:text-muted">
                    Payload
                  </summary>
                  <pre className="mt-1.5 max-h-48 overflow-auto whitespace-pre-wrap break-all rounded-lg bg-ink/60 p-2 font-mono text-[9.5px] text-cyan-100/80">
                    {JSON.stringify(delivery.payload, null, 2)}
                  </pre>
                </details>
              </div>
            ))}
          </div>
        ) : (
          <EmptyState
            title="Aucune livraison"
            description="Testez l'endpoint ou attendez le prochain événement."
            icon={<Activity size={19} />}
          />
        )}
      </Drawer>

      <ConfirmModal
        open={Boolean(revokeKey)}
        onClose={() => setRevokeKey(null)}
        onConfirm={() => revokeKey && revokeKeyMutation.mutate(revokeKey.id)}
        title="Révoquer cette clé API ?"
        description={`${revokeKey?.name ?? ""} cessera immédiatement de fonctionner. Cette action est irréversible.`}
        confirmLabel="Révoquer"
        loading={revokeKeyMutation.isPending}
      />

      <ConfirmModal
        open={Boolean(deleteWebhook)}
        onClose={() => setDeleteWebhook(null)}
        onConfirm={() => deleteWebhook && deleteWebhookMutation.mutate(deleteWebhook.id)}
        title="Supprimer ce webhook ?"
        description={`${deleteWebhook?.url ?? ""} ne recevra plus aucun événement. L'historique de livraison est supprimé.`}
        confirmLabel="Supprimer"
        loading={deleteWebhookMutation.isPending}
      />

      <ConfirmModal
        open={Boolean(rotateWebhook)}
        onClose={() => setRotateWebhook(null)}
        onConfirm={() => rotateWebhook && rotateWebhookMutation.mutate(rotateWebhook)}
        title="Faire tourner le secret ?"
        description="L'ancien secret sera immédiatement invalide. Votre endpoint doit être mis à jour avant le prochain événement."
        confirmLabel="Faire tourner"
        tone="primary"
        loading={rotateWebhookMutation.isPending}
      />
    </div>
  );
}

export const DeveloperIcons = { Copy };
