import { useEffect, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  CheckCircle2,
  Code2,
  Copy,
  ExternalLink,
  Globe2,
  Loader2,
  Lock,
  RefreshCcw,
  Save,
  ShieldCheck,
  Trash2,
} from "lucide-react";
import { api, errorMessage } from "../lib/api";
import type { Store } from "../lib/types";
import { useWorkspace } from "../lib/workspace";
import {
  Alert,
  Button,
  CodeBlock,
  ConfirmModal,
  CopyButton,
  Field,
  Input,
  PageHeader,
} from "../components/ui";
import { useToast } from "../lib/toast";
import { date } from "../lib/format";
import { cn } from "../lib/utils";

type DomainInfo = {
  domain: string;
  status: "pending" | "active" | "error" | "failed";
  verification_token: string;
  record_type: string;
  record_name: string;
  record_value: string;
  record_proxied: boolean;
  well_known_url: string;
  last_error: string | null;
  last_checked_at: string | null;
  created_at: string;
};

export function Domain() {
  const { store, refreshStores } = useWorkspace();
  const toast = useToast();
  const queryClient = useQueryClient();
  const [domain, setDomain] = useState("");
  const [confirmDelete, setConfirmDelete] = useState(false);
  const [flags, setFlags] = useState({
    embed_enabled: store.embed_enabled ?? false,
    support_widget_enabled: store.support_widget_enabled ?? true,
  });

  const domainQuery = useQuery({
    queryKey: ["store-domain", store.id],
    queryFn: () => api<{ domain: DomainInfo | null }>(`/v1/stores/${store.id}/domain`),
  });

  useEffect(() => {
    setDomain(domainQuery.data?.domain?.domain ?? "");
  }, [domainQuery.data?.domain?.domain]);

  useEffect(() => {
    setFlags({
      embed_enabled: store.embed_enabled ?? false,
      support_widget_enabled: store.support_widget_enabled ?? true,
    });
  }, [store.embed_enabled, store.support_widget_enabled]);

  const saveDomain = useMutation({
    mutationFn: () =>
      api<{ domain: DomainInfo; dns: Record<string, string> }>(
        `/v1/stores/${store.id}/domain`,
        { method: "PUT", json: { domain } },
      ),
    onSuccess: (data) => {
      setDomain(data.domain.domain);
      queryClient.invalidateQueries({ queryKey: ["store-domain", store.id] });
      toast.success("Domaine enregistré", "Ajoutez le CNAME puis lancez la vérification.");
    },
    onError: (cause) => toast.error("Domaine invalide", errorMessage(cause)),
  });

  const verifyDomain = useMutation({
    mutationFn: () =>
      api<{ domain: DomainInfo; ok: boolean; message: string }>(
        `/v1/stores/${store.id}/domain/verify`,
        { method: "POST", json: {} },
      ),
    onSuccess: (data) => {
      queryClient.invalidateQueries({ queryKey: ["store-domain", store.id] });
      if (data.ok) toast.success("Domaine vérifié", "Votre boutique est servie à la racine du domaine.");
      else toast.error("Vérification échouée", data.message);
    },
    onError: (cause) => toast.error("Vérification impossible", errorMessage(cause)),
  });

  const deleteDomain = useMutation({
    mutationFn: () =>
      api(`/v1/stores/${store.id}/domain`, { method: "DELETE" }),
    onSuccess: () => {
      setConfirmDelete(false);
      setDomain("");
      queryClient.invalidateQueries({ queryKey: ["store-domain", store.id] });
      toast.success("Domaine détaché");
    },
    onError: (cause) => toast.error("Suppression impossible", errorMessage(cause)),
  });

  const saveFlags = useMutation({
    mutationFn: () =>
      api<Store>(`/v1/stores/${store.id}`, { method: "PATCH", json: flags }),
    onSuccess: async () => {
      await refreshStores();
      toast.success("Widgets mis à jour");
    },
    onError: (cause) => toast.error("Enregistrement impossible", errorMessage(cause)),
  });

  const info = domainQuery.data?.domain;
  const origin = window.location.origin;
  const storefrontUrl = `${origin}/s/${store.slug}`;

  return (
    <div className="animate-fade">
      <PageHeader
        eyebrow="Domaine & widgets"
        title="Votre marque, votre adresse"
        description="Branchez un domaine custom en CNAME, activez le checkout embarqué et le support flottant."
        actions={
          <Button
            onClick={() => saveFlags.mutate()}
            loading={saveFlags.isPending}
          >
            <Save size={15} /> Enregistrer les widgets
          </Button>
        }
      />

      <div className="grid gap-5 xl:grid-cols-[1.4fr_1fr]">
        <div className="space-y-5">
          <section className="card p-5 sm:p-6">
            <div className="flex items-start justify-between gap-3">
              <div>
                <h2 className="flex items-center gap-2 text-sm font-bold text-mist">
                  <Globe2 size={16} className="text-neon" /> Domaine personnalisé
                </h2>
                <p className="mt-1 text-xs leading-relaxed text-muted">
                  Le domaine sert directement le storefront, sans redirection visible. Certificat HTTPS géré par votre reverse proxy.
                </p>
              </div>
              <span
                className={cn(
                  "badge",
                  info?.status === "active"
                    ? "border-lime/20 bg-lime/5 text-lime"
                    : info
                      ? "border-amber/20 bg-amber/5 text-amber"
                      : "border-line bg-panel-2 text-faint",
                )}
              >
                {info ? (info.status === "active" ? "actif" : "en attente") : "aucun"}
              </span>
            </div>

            <div className="mt-5 flex flex-col gap-3 sm:flex-row">
              <Input
                value={domain}
                onChange={(event) => setDomain(event.target.value)}
                placeholder="shop.example.com"
                className="flex-1 font-mono"
              />
              <Button
                onClick={() => saveDomain.mutate()}
                loading={saveDomain.isPending}
                disabled={!domain.trim()}
              >
                <Globe2 size={14} /> Attacher
              </Button>
            </div>

            {info && (
              <div className="mt-5 space-y-4">
                <div className="rounded-xl border border-line bg-ink/50 p-4">
                  <p className="text-[10px] font-bold uppercase tracking-wider text-faint">
                    Enregistrement DNS à créer
                  </p>
                  <div className="mt-3 grid gap-3 sm:grid-cols-3">
                    <DnsCell label="Type" value={info.record_type} />
                    <DnsCell label="Nom" value={info.record_name} />
                    <DnsCell label="Valeur" value={info.record_value} />
                  </div>
                  <div className="mt-3 flex flex-wrap items-center gap-2">
                    <CopyButton
                      compact
                      value={`${info.record_type} ${info.record_name} ${info.record_value}`}
                      label="Copier le record"
                    />
                    <span className="text-[10px] text-faint">
                      Apex sans CNAME : utilisez ALIAS/ANAME.
                    </span>
                  </div>
                </div>

                <div
                  className={cn(
                    "rounded-xl border p-4",
                    info.record_proxied
                      ? "border-lime/20 bg-lime/5"
                      : "border-amber/20 bg-amber/5",
                  )}
                >
                  <p className="flex items-center gap-2 text-xs font-semibold text-mist">
                    <ShieldCheck size={14} className={info.record_proxied ? "text-lime" : "text-amber"} />
                    Origine réseau
                  </p>
                  <p className="mt-1.5 text-[10px] leading-relaxed text-muted">
                    {info.record_proxied
                      ? "Le CNAME pointe vers la cible proxy configurée. L'IP réelle du serveur n'est pas publiée dans le DNS du domaine."
                      : "Ce CNAME pointe directement vers votre origine : un enregistrement DNS public peut révéler son IP. Placez Cloudflare en proxy (orange cloud) ou configurez CW_DOMAIN_CNAME_TARGET vers un reverse proxy privé."}
                  </p>
                </div>

                <div className="rounded-xl border border-line bg-panel-2/30 p-4">
                  <div className="flex items-center justify-between gap-3">
                    <div>
                      <p className="text-xs font-semibold text-mist">Fichier de vérification</p>
                      <p className="mt-0.5 text-[10px] text-faint">
                        CloudWare le sert automatiquement dès que le DNS pointe ici.
                      </p>
                    </div>
                    <CopyButton compact value={info.verification_token} />
                  </div>
                  <div className="mt-2 overflow-hidden rounded-lg border border-line bg-ink/60 px-3 py-2">
                    <p className="truncate font-mono text-[10px] text-cyan-100/80">
                      {info.well_known_url}
                    </p>
                  </div>
                  <div className="mt-2 flex items-center gap-2 text-[10px] text-muted">
                    <Lock size={10} /> jeton :{" "}
                    <span className="truncate font-mono text-[9px]">{info.verification_token}</span>
                  </div>
                </div>

                {info.last_error && (
                  <Alert tone="warning">
                    <strong>Dernière vérification :</strong> {info.last_error}
                  </Alert>
                )}

                <div className="flex flex-wrap items-center gap-2">
                  <Button
                    variant="secondary"
                    onClick={() => verifyDomain.mutate()}
                    loading={verifyDomain.isPending}
                  >
                    <RefreshCcw size={14} /> Vérifier maintenant
                  </Button>
                  {info.status === "active" && (
                    <a
                      href={`https://${info.domain}`}
                      target="_blank"
                      rel="noreferrer"
                      className="btn btn-ghost btn-sm"
                    >
                      Ouvrir <ExternalLink size={11} />
                    </a>
                  )}
                  <button
                    onClick={() => setConfirmDelete(true)}
                    className="ml-auto flex items-center gap-1.5 rounded-lg px-2.5 py-1.5 text-[11px] text-faint hover:bg-rose/10 hover:text-rose"
                  >
                    <Trash2 size={12} /> Détacher
                  </button>
                </div>
                {info.last_checked_at && (
                  <p className="text-[9px] text-faint">
                    Dernière vérification {date(info.last_checked_at, true)}
                  </p>
                )}
              </div>
            )}
          </section>

          <section className="card p-5 sm:p-6">
            <h2 className="flex items-center gap-2 text-sm font-bold text-mist">
              <Code2 size={16} className="text-violet" /> Checkout embarqué
            </h2>
            <p className="mt-1 text-xs leading-relaxed text-muted">
              Intégrez le catalogue et le checkout dans n'importe quel site. La hauteur s'adapte et les redirections de paiement remontent au parent.
            </p>

            <div className="mt-4 flex items-center justify-between gap-3 rounded-xl border border-line bg-panel-2/30 p-3.5">
              <div>
                <p className="text-xs font-semibold text-mist">Activer le checkout embarqué</p>
                <p className="mt-0.5 text-[10px] text-muted">
                  Autorise l'intégration iframe et le script `/embed.js`.
                </p>
              </div>
              <Toggle
                checked={flags.embed_enabled}
                onChange={(value) => setFlags((current) => ({ ...current, embed_enabled: value }))}
              />
            </div>

            <div className="mt-4 space-y-4">
              <Snippet
                title="Script auto-dimensionné"
                code={`<script src="${origin}/embed.js" data-store="${store.slug}" async></script>`}
              />
              <Snippet
                title="Iframe manuelle"
                code={`<iframe\n  src="${origin}/embed/${store.slug}"\n  style="width:100%;border:0;border-radius:16px"\n  height="760"\n  title="${store.name}"\n></iframe>`}
              />
              <Snippet title="Lien direct du storefront" code={storefrontUrl} />
            </div>
          </section>
        </div>

        <div className="space-y-5">
          <section className="card p-5">
            <h2 className="flex items-center gap-2 text-sm font-bold text-mist">
              <ShieldCheck size={16} className="text-lime" /> Support flottant
            </h2>
            <p className="mt-1 text-xs leading-relaxed text-muted">
              Un bouton de support en direct sur le storefront : tickets, réponses et suivi sans compte.
            </p>
            <div className="mt-4 flex items-center justify-between gap-3 rounded-xl border border-line bg-panel-2/30 p-3.5">
              <div>
                <p className="text-xs font-semibold text-mist">Afficher sur le storefront</p>
                <p className="mt-0.5 text-[10px] text-muted">
                  Les clients suivent leur ticket via un lien privé.
                </p>
              </div>
              <Toggle
                checked={flags.support_widget_enabled}
                onChange={(value) =>
                  setFlags((current) => ({ ...current, support_widget_enabled: value }))
                }
              />
            </div>
            <div className="mt-3 flex items-center gap-1.5 text-[10px] text-faint">
              <CheckCircle2 size={11} className="text-lime" />
              Temps réel par polling 4 s, sans WebSocket supplémentaire.
            </div>
          </section>

          <section className="card p-5">
            <h2 className="flex items-center gap-2 text-sm font-bold text-mist">
              <Globe2 size={16} className="text-neon" /> Reverse proxy
            </h2>
            <p className="mt-1 text-xs leading-relaxed text-muted">
              Un seul serveur, plusieurs domaines. Exemple Caddy :
            </p>
            <CodeBlock className="mt-3">{`shop.example.com {\n  reverse_proxy 127.0.0.1:8080\n}`}</CodeBlock>
            <p className="mt-2 text-[10px] leading-relaxed text-faint">
              Le Host est transmis à CloudWare, qui résout la boutique automatiquement.
              Pour Nginx, ajoutez <code className="text-muted">proxy_set_header Host $host;</code>.
            </p>
          </section>

          <Alert tone="info">
            <strong>Vérification sans downtime.</strong> Ajoutez le CNAME, attendez la propagation
            DNS, puis cliquez sur Vérifier. Le domaine n'est activé qu'après réception du jeton exact.
          </Alert>
        </div>
      </div>

      <ConfirmModal
        open={confirmDelete}
        onClose={() => setConfirmDelete(false)}
        onConfirm={() => deleteDomain.mutate()}
        loading={deleteDomain.isPending}
        title="Détacher ce domaine ?"
        description="Le domaine cessera immédiatement de servir la boutique. Le storefront reste accessible via son adresse CloudWare."
        confirmLabel="Détacher"
        tone="danger"
      />
    </div>
  );
}

function DnsCell({ label, value }: { label: string; value: string }) {
  return (
    <div className="min-w-0 rounded-lg border border-line bg-panel-2/30 px-2.5 py-2">
      <p className="text-[8px] font-bold uppercase tracking-wider text-faint">{label}</p>
      <p className="mt-0.5 truncate font-mono text-[10px] text-mist">{value}</p>
    </div>
  );
}

function Snippet({ title, code }: { title: string; code: string }) {
  return (
    <div>
      <div className="mb-1.5 flex items-center justify-between">
        <p className="text-[10px] font-semibold uppercase tracking-wider text-faint">{title}</p>
        <CopyButton compact value={code} />
      </div>
      <pre className="max-h-48 overflow-auto whitespace-pre-wrap break-all rounded-xl border border-line bg-ink/60 p-3 font-mono text-[10px] leading-relaxed text-cyan-100/80">
        {code}
      </pre>
    </div>
  );
}

function Toggle({ checked, onChange }: { checked: boolean; onChange: (value: boolean) => void }) {
  return (
    <button
      type="button"
      onClick={() => onChange(!checked)}
      className={cn(
        "relative h-6 w-11 shrink-0 rounded-full border transition",
        checked ? "border-lime/40 bg-lime/20" : "border-line bg-panel-2",
      )}
      aria-pressed={checked}
    >
      <span
        className={cn(
          "absolute top-0.5 h-4 w-4 rounded-full transition",
          checked ? "left-[22px] bg-lime" : "left-0.5 bg-faint",
        )}
      />
    </button>
  );
}

export const DomainIcons = { Copy, Loader2 };
