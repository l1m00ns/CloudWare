import { useMemo } from "react";
import { Link } from "react-router-dom";
import { useQuery } from "@tanstack/react-query";
import {
  AlertTriangle,
  ArrowRight,
  CheckCircle2,
  Copy,
  FileWarning,
  Globe2,
  Mail,
  Package,
  Palette,
  RefreshCw,
  Rocket,
  ShieldCheck,
  Store,
  Wallet,
  XCircle,
} from "lucide-react";
import { api, errorMessage } from "../lib/api";
import type { LaunchAudit, LaunchCheck } from "../lib/types";
import { useWorkspace } from "../lib/workspace";
import { useToast } from "../lib/toast";
import { Badge, Button, PageHeader, Spinner } from "../components/ui";
import { downloadText } from "../lib/utils";

const CHECK_ICONS: Record<string, typeof Rocket> = {
  store: Store,
  catalog: Package,
  delivery: FileWarning,
  payments: Wallet,
  email: Mail,
  theme: Palette,
  domain: Globe2,
  security: ShieldCheck,
};

function statusMeta(status: LaunchCheck["status"]) {
  if (status === "pass") {
    return {
      label: "Validé",
      icon: CheckCircle2,
      className: "border-lime/25 bg-lime/10 text-lime",
      dot: "bg-lime",
    };
  }
  if (status === "warn") {
    return {
      label: "À améliorer",
      icon: AlertTriangle,
      className: "border-amber/25 bg-amber/10 text-amber",
      dot: "bg-amber",
    };
  }
  return {
    label: "Bloquant",
    icon: XCircle,
    className: "border-rose/25 bg-rose/10 text-rose",
    dot: "bg-rose",
  };
}

function ScoreRing({ score, ready }: { score: number; ready: boolean }) {
  const color = ready ? "#a3e635" : score >= 55 ? "#fbbf24" : "#fb7185";
  return (
    <div className="relative flex h-40 w-40 shrink-0 items-center justify-center">
      <div
        className="absolute inset-0 rounded-full"
        style={{ background: `conic-gradient(${color} ${score * 3.6}deg, #1b2433 0deg)` }}
      />
      <div className="absolute inset-[10px] rounded-full border border-line bg-panel" />
      <div className="relative text-center">
        <p className="text-[38px] font-bold leading-none tracking-tight text-mist">{score}</p>
        <p className="mt-1 text-[9px] font-bold uppercase tracking-[0.18em] text-faint">score / 100</p>
      </div>
    </div>
  );
}

export function LaunchCenter() {
  const { store } = useWorkspace();
  const toast = useToast();
  const query = useQuery<LaunchAudit>({
    queryKey: ["launch-audit", store.id],
    queryFn: () => api<LaunchAudit>(`/v1/stores/${store.id}/launch-audit`),
    refetchOnWindowFocus: true,
  });

  const grouped = useMemo(() => {
    const checks = query.data?.checks ?? [];
    return {
      required: checks.filter((check) => check.required),
      recommended: checks.filter((check) => !check.required),
    };
  }, [query.data]);

  function copyReport() {
    if (!query.data) return;
    const lines = [
      `CloudWare — Audit de lancement: ${store.name}`,
      `Prêt: ${query.data.ready ? "oui" : "non"} · Score: ${query.data.score}/100 (${query.data.grade})`,
      "",
      ...query.data.checks.map(
        (check) => `${check.status.toUpperCase()} · ${check.label} — ${check.detail}`,
      ),
    ];
    navigator.clipboard
      .writeText(lines.join("\n"))
      .then(() => toast.success("Rapport copié", "Le diagnostic peut être partagé tel quel."))
      .catch(() => toast.error("Copie impossible", "Votre navigateur a refusé l'accès au presse-papiers."));
  }

  if (query.isLoading) {
    return (
      <div className="flex min-h-[55vh] items-center justify-center">
        <div className="flex flex-col items-center gap-3 text-muted">
          <Spinner className="h-5 w-5" />
          <span className="text-[10px] uppercase tracking-[0.2em]">Audit de la boutique</span>
        </div>
      </div>
    );
  }

  if (query.isError || !query.data) {
    return (
      <div className="card p-6">
        <p className="text-sm font-semibold text-rose">Audit indisponible</p>
        <p className="mt-1 text-sm text-muted">{errorMessage(query.error)}</p>
        <Button className="mt-4" variant="secondary" onClick={() => query.refetch()}>
          <RefreshCw size={14} /> Réessayer
        </Button>
      </div>
    );
  }

  const audit = query.data;
  return (
    <div className="animate-fade">
      <PageHeader
        eyebrow="0.1.3 · Launch Center"
        title="Tout vérifier avant d'ouvrir."
        description="Un diagnostic déterministe de votre boutique : catalogue, livraison, paiements, e-mails, domaine et protection du checkout."
        actions={
          <>
            <Button variant="ghost" onClick={copyReport}>
              <Copy size={15} /> Copier le rapport
            </Button>
            <Button variant="secondary" onClick={() => query.refetch()} loading={query.isFetching}>
              <RefreshCw size={15} /> Réauditer
            </Button>
            <Link to={`/s/${store.slug}`} target="_blank" className="btn btn-primary">
              <Rocket size={15} /> Voir la boutique
            </Link>
          </>
        }
      />

      <section className="relative overflow-hidden rounded-2xl border border-line bg-panel p-6 sm:p-8">
        <div
          className="pointer-events-none absolute -right-20 -top-28 h-72 w-72 rounded-full blur-3xl"
          style={{ background: audit.ready ? "rgba(163,230,53,0.12)" : "rgba(251,191,36,0.12)" }}
        />
        <div className="relative flex flex-col gap-7 lg:flex-row lg:items-center">
          <ScoreRing score={audit.score} ready={audit.ready} />
          <div className="min-w-0 flex-1">
            <div className="flex flex-wrap items-center gap-2">
              <Badge tone={audit.ready ? "success" : "warning"}>
                {audit.ready ? "Prêt pour le lancement" : "Lancement bloqué"}
              </Badge>
              <span className="rounded-full border border-line bg-panel-2 px-2 py-0.5 text-[10px] font-semibold text-faint">
                Grade {audit.grade}
              </span>
              <span className="text-[10px] uppercase tracking-[0.14em] text-faint">
                {audit.goals_remaining} action{audit.goals_remaining > 1 ? "s" : ""} restante
                {audit.goals_remaining > 1 ? "s" : ""}
              </span>
            </div>
            <h2 className="mt-3 max-w-2xl text-xl font-bold tracking-tight text-mist sm:text-2xl">
              {audit.headline}
            </h2>
            <p className="mt-2 max-w-2xl text-sm leading-relaxed text-muted">
              {audit.summary.publishable_products}/{audit.summary.active_products} produits actifs
              sont complets, {audit.summary.verified_domains} domaine validé,{" "}
              {audit.summary.open_orders} commande(s) en cours. Les quatre contrôles obligatoires
              conditionnent le statut « prêt ».
            </p>
            <div className="mt-5 grid grid-cols-2 gap-2 sm:grid-cols-4">
              {[
                [audit.summary.publishable_products, "produits prêts"],
                [audit.summary.active_products, "produits actifs"],
                [audit.summary.webhooks, "webhooks"],
                [audit.summary.api_keys, "clés API"],
              ].map(([value, label]) => (
                <div key={String(label)} className="rounded-xl border border-line bg-ink/35 px-3 py-2.5">
                  <p className="text-lg font-bold leading-none text-mist">{value}</p>
                  <p className="mt-1 text-[9px] font-semibold uppercase tracking-[0.12em] text-faint">
                    {label}
                  </p>
                </div>
              ))}
            </div>
          </div>
        </div>
      </section>

      <div className="mt-5 grid gap-5 xl:grid-cols-[minmax(0,1fr)_340px]">
        <div className="space-y-5">
          <section className="card overflow-hidden">
            <div className="border-b border-line-soft bg-panel-2/30 px-5 py-4">
              <h2 className="text-sm font-bold text-mist">Contrôles obligatoires</h2>
              <p className="mt-0.5 text-[11px] text-muted">
                Une seule croix rouge suffit à bloquer le lancement.
              </p>
            </div>
            <div className="divide-y divide-line-soft">
              {grouped.required.map((check) => (
                <CheckRow key={check.id} check={check} />
              ))}
            </div>
          </section>

          <section className="card overflow-hidden">
            <div className="border-b border-line-soft bg-panel-2/30 px-5 py-4">
              <h2 className="text-sm font-bold text-mist">Recommandations de lancement</h2>
              <p className="mt-0.5 text-[11px] text-muted">
                Ces points améliorent la confiance et la conversion, sans bloquer la vente.
              </p>
            </div>
            <div className="divide-y divide-line-soft">
              {grouped.recommended.map((check) => (
                <CheckRow key={check.id} check={check} />
              ))}
            </div>
          </section>
        </div>

        <aside className="space-y-4">
          <div className="card p-5">
            <p className="text-[10px] font-bold uppercase tracking-[0.16em] text-faint">
              Prochaine meilleure action
            </p>
            {(() => {
              const next =
                audit.checks.find((check) => check.status === "fail" && check.required) ??
                audit.checks.find((check) => check.status === "fail") ??
                audit.checks.find((check) => check.status === "warn");
              if (!next) {
                return (
                  <div className="mt-3 rounded-xl border border-lime/20 bg-lime/5 p-4">
                    <CheckCircle2 size={18} className="text-lime" />
                    <p className="mt-2 text-sm font-semibold text-mist">Tout est prêt.</p>
                    <p className="mt-1 text-xs leading-relaxed text-muted">
                      Lancez votre campagne et surveillez les commandes depuis le tableau de bord.
                    </p>
                  </div>
                );
              }
              const Icon = CHECK_ICONS[next.id] ?? Rocket;
              return (
                <div className="mt-3">
                  <div className="flex items-center gap-2 text-sm font-semibold text-mist">
                    <Icon size={15} className="text-neon" /> {next.label}
                  </div>
                  <p className="mt-1.5 text-xs leading-relaxed text-muted">{next.detail}</p>
                  <Link to={next.action} className="btn btn-primary btn-sm mt-3 w-full">
                    {next.action_label} <ArrowRight size={13} />
                  </Link>
                </div>
              );
            })()}
          </div>

          <div className="card p-5">
            <p className="text-[10px] font-bold uppercase tracking-[0.16em] text-faint">
              Automatisation MCP
            </p>
            <p className="mt-2 text-xs leading-relaxed text-muted">
              Les agents peuvent exécuter le même audit et corriger la boutique avec les scopes
              appropriés.
            </p>
            <pre className="mt-3 overflow-x-auto rounded-lg border border-line bg-ink/70 p-3 font-mono text-[10px] leading-relaxed text-cyan-100/90">
{`tools/call
{"name":"cloudware_launch_audit"}
{"name":"cloudware_get_store"}`}
            </pre>
            <Link
              to="/app/developers"
              className="mt-3 inline-flex items-center gap-1 text-[11px] font-semibold text-neon hover:text-cyan-200"
            >
              Configurer une clé MCP <ArrowRight size={11} />
            </Link>
          </div>

          <div className="card p-5">
            <div className="flex items-start gap-2">
              <ShieldCheck size={15} className="mt-0.5 shrink-0 text-lime" />
              <div>
                <p className="text-xs font-semibold text-mist">Audit en lecture seule</p>
                <p className="mt-1 text-[11px] leading-relaxed text-muted">
                  Aucun produit, paiement ou réglage n'est modifié. Rechargez l'audit après chaque
                  correction.
                </p>
              </div>
            </div>
            <Button
              variant="ghost"
              size="sm"
              className="mt-3 w-full"
              onClick={() => {
                downloadText(
                  `cloudware-audit-${store.slug}.json`,
                  JSON.stringify(audit, null, 2),
                  "application/json",
                );
              }}
            >
              <Copy size={13} /> Exporter en JSON
            </Button>
          </div>
        </aside>
      </div>
    </div>
  );
}

function CheckRow({ check }: { check: LaunchCheck }) {
  const meta = statusMeta(check.status);
  const Icon = CHECK_ICONS[check.id] ?? Rocket;
  const StatusIcon = meta.icon;
  return (
    <article className="flex flex-col gap-3 px-5 py-4 sm:flex-row sm:items-start">
      <span className="flex h-9 w-9 shrink-0 items-center justify-center rounded-xl border border-line bg-panel-2 text-muted">
        <Icon size={15} />
      </span>
      <div className="min-w-0 flex-1">
        <div className="flex flex-wrap items-center gap-2">
          <h3 className="text-xs font-bold text-mist">{check.label}</h3>
          <span
            className={`inline-flex items-center gap-1 rounded-full border px-1.5 py-0.5 text-[8px] font-bold uppercase tracking-wide ${meta.className}`}
          >
            <StatusIcon size={9} /> {meta.label}
          </span>
          {check.required && (
            <span className="text-[8px] font-bold uppercase tracking-wide text-faint">requis</span>
          )}
        </div>
        <p className="mt-1 text-[11px] leading-relaxed text-muted">{check.detail}</p>
      </div>
      {check.status !== "pass" && (
        <Link to={check.action} className="btn btn-secondary btn-sm shrink-0 self-start">
          {check.action_label} <ArrowRight size={11} />
        </Link>
      )}
    </article>
  );
}

export const LaunchCenterIcons = { Rocket, ShieldCheck };
