import { Link } from "react-router-dom";
import { useQuery } from "@tanstack/react-query";
import {
  ArrowUpRight,
  BarChart3,
  Globe2,
  KeyRound,
  LifeBuoy,
  Mail,
  Package,
  Plus,
  ReceiptText,
  ShoppingBag,
  Target,
  TrendingUp,
  Wallet,
} from "lucide-react";
import { api, errorMessage } from "../lib/api";
import { money, date, relative } from "../lib/format";
import type { Analytics, Order } from "../lib/types";
import { useWorkspace } from "../lib/workspace";
import { Button, EmptyState, PageHeader, SectionTitle, StatusBadge } from "../components/ui";
import { RevenueChart } from "../components/charts";

function StatCard({
  label,
  value,
  hint,
  icon: Icon,
  accent = "neon",
}: {
  label: string;
  value: string;
  hint?: string;
  icon: typeof TrendingUp;
  accent?: "neon" | "violet" | "lime" | "amber";
}) {
  const colors = {
    neon: "text-neon bg-neon/10 border-neon/20",
    violet: "text-violet bg-violet/10 border-violet/20",
    lime: "text-lime bg-lime/10 border-lime/20",
    amber: "text-amber bg-amber/10 border-amber/20",
  };
  return (
    <div className="card p-5">
      <div className="flex items-start justify-between">
        <p className="text-[11px] font-semibold uppercase tracking-[0.14em] text-faint">{label}</p>
        <div className={`flex h-8 w-8 items-center justify-center rounded-lg border ${colors[accent]}`}>
          <Icon size={15} />
        </div>
      </div>
      <p className="mt-4 text-[26px] font-bold tracking-tight text-mist">{value}</p>
      {hint && <p className="mt-1 text-[11px] text-muted">{hint}</p>}
    </div>
  );
}

export function Overview() {
  const { store } = useWorkspace();

  const analyticsQuery = useQuery({
    queryKey: ["analytics", store.id, 30],
    queryFn: () => api<Analytics>(`/v1/stores/${store.id}/analytics?days=30`),
  });

  const ordersQuery = useQuery({
    queryKey: ["orders", store.id, "overview"],
    queryFn: () =>
      api<{ orders: Order[]; total: number }>(
        `/v1/stores/${store.id}/orders?limit=6`,
      ),
  });

  const analytics = analyticsQuery.data;
  const orders = ordersQuery.data?.orders ?? [];

  return (
    <div className="animate-fade">
      <PageHeader
        eyebrow="Pilotage"
        title={`Bonjour, ${store.name}.`}
        description="Votre activité sur les 30 derniers jours, calculée en direct depuis votre base SQLite."
        actions={
          <>
            <Link to="/app/products" className="btn btn-secondary">
              <Package size={15} /> Catalogue
            </Link>
            <Link to="/app/products" className="btn btn-primary">
              <Plus size={15} /> Nouveau produit
            </Link>
          </>
        }
      />

      {analyticsQuery.isError && (
        <div className="mb-5 rounded-xl border border-rose/25 bg-rose/5 p-4 text-sm text-rose">
          Impossible de charger les analytics : {errorMessage(analyticsQuery.error)}
        </div>
      )}

      <div className="grid gap-4 sm:grid-cols-2 xl:grid-cols-4">
        <StatCard
          label="Revenu · 30 j"
          value={analytics ? money(analytics.revenue_cents, store.currency) : "—"}
          hint={
            analytics
              ? `${analytics.orders} commandes · ${analytics.refunded_cents ? `${money(analytics.refunded_cents, store.currency)} remboursés` : "aucun remboursement"}`
              : "Chargement…"
          }
          icon={TrendingUp}
        />
        <StatCard
          label="Panier moyen"
          value={analytics ? money(analytics.average_order_cents, store.currency) : "—"}
          hint="Sur les commandes prises en compte"
          icon={ShoppingBag}
          accent="violet"
        />
        <StatCard
          label="Conversion"
          value={analytics ? `${analytics.conversion_rate.toFixed(1)} %` : "—"}
          hint={analytics ? `${analytics.views.toLocaleString("fr-FR")} vues boutique` : "Visiteurs → commandes"}
          icon={Target}
          accent="lime"
        />
        <StatCard
          label="Licences actives"
          value={analytics ? analytics.active_licenses.toLocaleString("fr-FR") : "—"}
          hint={analytics ? `${analytics.activations} activations sur 30 j` : "Applications logicielles"}
          icon={KeyRound}
          accent="amber"
        />
      </div>

      <div className="mt-5 grid gap-3 sm:grid-cols-2 xl:grid-cols-4">
        {[
          {
            to: "/app/payments",
            icon: Wallet,
            title: "Paiements",
            detail: `${store.payment_methods?.length ?? 1} moyen${(store.payment_methods?.length ?? 1) > 1 ? "s" : ""} actif${(store.payment_methods?.length ?? 1) > 1 ? "s" : ""}`,
            ok: (store.payment_methods?.length ?? 1) > 1,
          },
          {
            to: "/app/email",
            icon: Mail,
            title: "SMTP",
            detail: store.smtp_configured ? store.smtp_from_email || "configuré" : "Non configuré",
            ok: Boolean(store.smtp_configured),
          },
          {
            to: "/app/domain",
            icon: Globe2,
            title: "Domaine & embed",
            detail: store.embed_enabled ? "Checkout embarqué prêt" : "À activer",
            ok: Boolean(store.embed_enabled),
          },
          {
            to: "/app/support",
            icon: LifeBuoy,
            title: "Support",
            detail: store.support_widget_enabled ? "Widget en direct" : "Désactivé",
            ok: Boolean(store.support_widget_enabled),
          },
        ].map(({ to, icon: Icon, title, detail, ok }) => (
          <Link
            key={to}
            to={to}
            className="group flex items-center gap-3 rounded-xl border border-line bg-panel/60 p-3.5 transition hover:border-neon/25 hover:bg-panel"
          >
            <span
              className={`flex h-9 w-9 shrink-0 items-center justify-center rounded-lg border ${ok ? "border-lime/20 bg-lime/5 text-lime" : "border-line bg-panel-2 text-faint"}`}
            >
              <Icon size={16} />
            </span>
            <span className="min-w-0 flex-1">
              <span className="block text-xs font-semibold text-mist">{title}</span>
              <span className="block truncate text-[10px] text-faint">{detail}</span>
            </span>
            <ArrowUpRight size={13} className="text-faint transition group-hover:text-neon" />
          </Link>
        ))}
      </div>

      <div className="mt-5 grid gap-5 xl:grid-cols-[1.55fr_1fr]">
        <section className="card p-5 sm:p-6">
          <SectionTitle
            title="Revenus"
            description="Commandes livrées, 30 derniers jours"
            action={
              <span className="badge border-line bg-panel-2 text-muted">
                <BarChart3 size={11} /> {store.currency}
              </span>
            }
          />
          {analyticsQuery.isLoading ? (
            <div className="skeleton h-[220px] w-full" />
          ) : (
            <RevenueChart data={analytics?.series ?? []} currency={store.currency} />
          )}
          <div className="mt-4 flex flex-wrap items-center gap-x-6 gap-y-2 border-t border-line-soft pt-4 text-[11px] text-muted">
            <span className="flex items-center gap-1.5">
              <span className="h-2 w-2 rounded-full bg-neon" /> Revenus encaissés
            </span>
            <span className="flex items-center gap-1.5">
              <span className="h-2 w-2 rounded-full bg-violet" /> Livraison automatique
            </span>
            <Link to="/app/growth" className="ml-auto flex items-center gap-1 text-neon hover:text-cyan-200">
              Voir l'analyse complète <ArrowUpRight size={12} />
            </Link>
          </div>
        </section>

        <section className="card p-5 sm:p-6">
          <SectionTitle
            title="Top produits"
            description="Par revenu sur 30 jours"
            action={
              <Link to="/app/growth" className="text-[11px] font-semibold text-neon hover:text-cyan-200">
                Détails
              </Link>
            }
          />
          {analytics && analytics.top_products.length > 0 ? (
            <div className="space-y-4">
              {analytics.top_products.map((product, index) => (
                <div key={product.product_id} className="flex items-center gap-3">
                  <span className="w-5 font-mono text-xs text-faint">{String(index + 1).padStart(2, "0")}</span>
                  <div className="flex h-9 w-9 shrink-0 items-center justify-center rounded-lg border border-line bg-panel-2 text-neon">
                    <Package size={15} />
                  </div>
                  <div className="min-w-0 flex-1">
                    <p className="truncate text-xs font-semibold text-mist">{product.name}</p>
                    <p className="mt-0.5 text-[10px] text-faint">
                      {product.units} unité{product.units > 1 ? "s" : ""}
                    </p>
                    <div className="mt-1.5 h-1 overflow-hidden rounded-full bg-panel-3">
                      <div
                        className="h-full rounded-full bg-gradient-to-r from-neon to-violet"
                        style={{
                          width: `${Math.max(
                            4,
                            (product.revenue_cents / Math.max(1, analytics.top_products[0].revenue_cents)) * 100,
                          )}%`,
                        }}
                      />
                    </div>
                  </div>
                  <p className="shrink-0 text-xs font-bold text-mist">
                    {money(product.revenue_cents, store.currency)}
                  </p>
                </div>
              ))}
            </div>
          ) : (
            <EmptyState
              title="Pas encore de ventes"
              description="Publiez un produit et partagez votre storefront pour voir vos premiers revenus ici."
              action={
                <Link to="/app/products" className="btn btn-secondary btn-sm">
                  Créer un produit
                </Link>
              }
              icon={<Package size={19} />}
            />
          )}
          <div className="mt-5 grid grid-cols-2 gap-3 border-t border-line-soft pt-5">
            <Link
              to="/app/orders"
              className="rounded-xl border border-line bg-panel-2/60 p-3.5 transition hover:border-neon/25"
            >
              <ReceiptText size={16} className="text-neon" />
              <p className="mt-2 text-xs font-semibold text-mist">Commandes</p>
              <p className="mt-0.5 text-[10px] text-faint">
                {ordersQuery.data?.total ?? "—"} au total
              </p>
            </Link>
            <Link
              to="/app/developers"
              className="rounded-xl border border-line bg-panel-2/60 p-3.5 transition hover:border-violet/25"
            >
              <KeyRound size={16} className="text-violet" />
              <p className="mt-2 text-xs font-semibold text-mist">API & MCP</p>
              <p className="mt-0.5 text-[10px] text-faint">Automatisez tout</p>
            </Link>
          </div>
        </section>
      </div>

      <section className="card mt-5 p-5 sm:p-6">
        <SectionTitle
          title="Dernières commandes"
          description="Les six plus récentes"
          action={
            <Link to="/app/orders" className="text-[11px] font-semibold text-neon hover:text-cyan-200">
              Tout voir
            </Link>
          }
        />
        {ordersQuery.isLoading ? (
          <div className="space-y-2">
            {[0, 1, 2].map((key) => (
              <div key={key} className="skeleton h-12 w-full" />
            ))}
          </div>
        ) : orders.length === 0 ? (
          <EmptyState
            title="Aucune commande pour l'instant"
            description="Votre checkout est prêt. Partagez le lien de votre boutique pour commencer."
            action={
              <Link to={`/s/${store.slug}`} target="_blank" className="btn btn-secondary btn-sm">
                Voir le storefront
              </Link>
            }
            icon={<ShoppingBag size={19} />}
          />
        ) : (
          <div className="table-wrap">
            <table className="table">
              <thead>
                <tr>
                  <th>Commande</th>
                  <th>Client</th>
                  <th>Statut</th>
                  <th>Paiement</th>
                  <th className="text-right">Montant</th>
                  <th className="text-right">Date</th>
                </tr>
              </thead>
              <tbody>
                {orders.map((order) => (
                  <tr key={order.id}>
                    <td>
                      <Link
                        to="/app/orders"
                        className="font-mono text-xs font-semibold text-neon hover:text-cyan-200"
                      >
                        {order.number}
                      </Link>
                    </td>
                    <td>
                      <p className="text-xs font-medium text-mist">{order.customer_name || "Client"}</p>
                      <p className="text-[10px] text-faint">{order.customer_email}</p>
                    </td>
                    <td>
                      <StatusBadge status={order.status} />
                    </td>
                    <td className="text-xs capitalize text-muted">{order.payment_method}</td>
                    <td className="text-right text-xs font-semibold text-mist">
                      {money(order.total_cents, order.currency)}
                    </td>
                    <td className="text-right text-[11px] text-faint" title={date(order.created_at, true)}>
                      {relative(order.created_at)}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </section>
    </div>
  );
}
