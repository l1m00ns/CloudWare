import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  BadgePercent,
  Copy,
  Eye,
  Plus,
  ShoppingCart,
  TicketPercent,
  TrendingUp,
  Trash2,
  Users,
} from "lucide-react";
import { api, errorMessage } from "../lib/api";
import { date, money } from "../lib/format";
import type { Analytics, Coupon } from "../lib/types";
import { useWorkspace } from "../lib/workspace";
import {
  Button,
  ConfirmModal,
  CopyButton,
  EmptyState,
  Field,
  Input,
  Modal,
  PageHeader,
  Select,
  StatusBadge,
} from "../components/ui";
import { RevenueChart, FunnelBar } from "../components/charts";
import { useToast } from "../lib/toast";
import { cn } from "../lib/utils";

export function Growth() {
  const { store } = useWorkspace();
  const toast = useToast();
  const queryClient = useQueryClient();
  const [days, setDays] = useState(30);
  const [couponOpen, setCouponOpen] = useState(false);
  const [deleteCoupon, setDeleteCoupon] = useState<Coupon | null>(null);
  const [form, setForm] = useState({
    code: "",
    discount_type: "percent",
    amount: "20",
    min_order_cents: "0",
    max_uses: "",
    expires_at: "",
  });

  const analyticsQuery = useQuery({
    queryKey: ["analytics", store.id, days],
    queryFn: () => api<Analytics>(`/v1/stores/${store.id}/analytics?days=${days}`),
  });

  const couponsQuery = useQuery({
    queryKey: ["coupons", store.id],
    queryFn: () => api<{ coupons: Coupon[] }>(`/v1/stores/${store.id}/coupons`),
  });

  const createMutation = useMutation({
    mutationFn: () =>
      api(`/v1/stores/${store.id}/coupons`, {
        method: "POST",
        json: {
          code: form.code.toUpperCase(),
          discount_type: form.discount_type,
          amount:
            form.discount_type === "percent"
              ? Number(form.amount)
              : Math.round(Number(form.amount) * 100),
          min_order_cents: Math.round(Number(form.min_order_cents || 0) * 100),
          max_uses: form.max_uses ? Number(form.max_uses) : null,
          expires_at: form.expires_at ? new Date(form.expires_at).toISOString() : null,
        },
      }),
    onSuccess: () => {
      toast.success("Coupon créé", `${form.code.toUpperCase()} est utilisable au checkout.`);
      setCouponOpen(false);
      setForm({
        code: "",
        discount_type: "percent",
        amount: "20",
        min_order_cents: "0",
        max_uses: "",
        expires_at: "",
      });
      queryClient.invalidateQueries({ queryKey: ["coupons", store.id] });
    },
    onError: (cause) => toast.error("Création impossible", errorMessage(cause)),
  });

  const toggleMutation = useMutation({
    mutationFn: (coupon: Coupon) =>
      api(`/v1/stores/${store.id}/coupons/${coupon.id}`, {
        method: "PATCH",
        json: { active: !coupon.active },
      }),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: ["coupons", store.id] }),
    onError: (cause) => toast.error("Modification impossible", errorMessage(cause)),
  });

  const deleteMutation = useMutation({
    mutationFn: (id: string) =>
      api(`/v1/stores/${store.id}/coupons/${id}`, { method: "DELETE" }),
    onSuccess: () => {
      toast.success("Coupon supprimé");
      setDeleteCoupon(null);
      queryClient.invalidateQueries({ queryKey: ["coupons", store.id] });
    },
    onError: (cause) => toast.error("Suppression impossible", errorMessage(cause)),
  });

  const analytics = analyticsQuery.data;
  const coupons = couponsQuery.data?.coupons ?? [];
  const totalViews = analytics?.views ?? 0;
  const maxFunnel = Math.max(totalViews, analytics?.orders ?? 0, 1);

  return (
    <div className="animate-fade">
      <PageHeader
        eyebrow="Croissance"
        title="Analytics & coupons"
        description="Comprenez le tunnel, suivez les revenus et lancez des promotions sans dépendre d'un outil externe."
        actions={
          <>
            <Select
              value={String(days)}
              onChange={(event) => setDays(Number(event.target.value))}
              className="w-auto"
            >
              <option value="7">7 jours</option>
              <option value="30">30 jours</option>
              <option value="90">90 jours</option>
              <option value="365">12 mois</option>
            </Select>
            <Button onClick={() => setCouponOpen(true)}>
              <Plus size={15} /> Nouveau coupon
            </Button>
          </>
        }
      />

      <div className="grid gap-4 sm:grid-cols-2 xl:grid-cols-4">
        {[
          ["Revenus", analytics ? money(analytics.revenue_cents, store.currency) : "—", TrendingUp],
          ["Commandes", analytics ? String(analytics.orders) : "—", ShoppingCart],
          ["Clients", analytics ? String(analytics.customers) : "—", Users],
          ["Conversion", analytics ? `${analytics.conversion_rate.toFixed(1)} %` : "—", Eye],
        ].map(([label, value, Icon]) => {
          const IconComponent = Icon as typeof TrendingUp;
          return (
            <div key={String(label)} className="card p-5">
              <div className="flex items-center justify-between">
                <p className="text-[10px] font-semibold uppercase tracking-[0.15em] text-faint">{String(label)}</p>
                <IconComponent size={15} className="text-neon" />
              </div>
              <p className="mt-3 text-2xl font-bold text-mist">{value as string}</p>
            </div>
          );
        })}
      </div>

      <div className="mt-5 grid gap-5 xl:grid-cols-[1.55fr_1fr]">
        <section className="card p-5 sm:p-6">
          <div className="mb-4 flex items-center justify-between">
            <div>
              <h2 className="text-sm font-bold text-mist">Courbe de revenus</h2>
              <p className="mt-1 text-xs text-muted">{days} derniers jours</p>
            </div>
            <span className="badge border-line bg-panel-2 text-muted">{store.currency}</span>
          </div>
          {analyticsQuery.isLoading ? (
            <div className="skeleton h-[220px] w-full" />
          ) : (
            <RevenueChart data={analytics?.series ?? []} currency={store.currency} height={240} />
          )}
        </section>

        <section className="card p-5">
          <h2 className="text-sm font-bold text-mist">Tunnel de conversion</h2>
          <p className="mt-1 text-xs text-muted">Visiteurs storefront → commandes</p>
          <div className="mt-5 space-y-4">
            <FunnelBar label="Vues produits" value={totalViews} total={maxFunnel} />
            <FunnelBar
              label="Checkouts initiés"
              value={Math.max(analytics?.orders ?? 0, 0)}
              total={maxFunnel}
              tone="violet"
            />
            <FunnelBar
              label="Commandes payées"
              value={analytics?.orders ?? 0}
              total={maxFunnel}
              tone="lime"
            />
          </div>
          <div className="mt-6 rounded-xl border border-line bg-panel-2/40 p-4">
            <p className="text-[10px] font-semibold uppercase tracking-wider text-faint">
              Top produit
            </p>
            <p className="mt-2 text-sm font-semibold text-mist">
              {analytics?.top_products[0]?.name ?? "Pas encore de vente"}
            </p>
            <p className="mt-1 text-[11px] text-muted">
              {analytics?.top_products[0]
                ? `${analytics.top_products[0].units} unités · ${money(
                    analytics.top_products[0].revenue_cents,
                    store.currency,
                  )}`
                : "Publiez et partagez votre catalogue."}
            </p>
          </div>
          <p className="mt-4 text-[10px] leading-relaxed text-faint">
            Les vues sont enregistrées par la storefront sans cookie ni fingerprint.
            Le taux inclut les commandes en attente.
          </p>
        </section>
      </div>

      <section className="card mt-5 overflow-hidden p-0">
        <div className="flex flex-col justify-between gap-3 border-b border-line-soft p-5 sm:flex-row sm:items-center">
          <div>
            <h2 className="flex items-center gap-2 text-sm font-bold text-mist">
              <TicketPercent size={16} className="text-violet" /> Coupons
            </h2>
            <p className="mt-1 text-xs text-muted">
              Pourcentages ou montants fixes, limites d'usage et expiration.
            </p>
          </div>
          <Button size="sm" variant="secondary" onClick={() => setCouponOpen(true)}>
            <Plus size={14} /> Créer
          </Button>
        </div>
        {couponsQuery.isLoading ? (
          <div className="space-y-2 p-5">
            {[0, 1].map((key) => (
              <div key={key} className="skeleton h-12 w-full" />
            ))}
          </div>
        ) : coupons.length === 0 ? (
          <div className="p-5">
            <EmptyState
              title="Aucun coupon"
              description="Créez un code promo pour vos lancements, votre communauté ou vos partenaires."
              action={
                <Button size="sm" onClick={() => setCouponOpen(true)}>
                  <Plus size={14} /> Créer un coupon
                </Button>
              }
              icon={<BadgePercent size={19} />}
            />
          </div>
        ) : (
          <div className="table-wrap">
            <table className="table">
              <thead>
                <tr>
                  <th>Code</th>
                  <th>Remise</th>
                  <th>Utilisations</th>
                  <th>Expiration</th>
                  <th>Statut</th>
                  <th />
                </tr>
              </thead>
              <tbody>
                {coupons.map((coupon) => (
                  <tr key={coupon.id}>
                    <td>
                      <div className="flex items-center gap-2">
                        <span className="rounded-md border border-violet/25 bg-violet/10 px-2 py-1 font-mono text-[11px] font-bold text-violet">
                          {coupon.code}
                        </span>
                        <CopyButton compact value={coupon.code} />
                      </div>
                    </td>
                    <td className="text-xs font-semibold text-mist">
                      {coupon.discount_type === "percent"
                        ? `${coupon.amount} %`
                        : money(coupon.amount, store.currency)}
                    </td>
                    <td className="text-xs text-muted">
                      {coupon.times_used}
                      {coupon.max_uses ? ` / ${coupon.max_uses}` : ""}
                    </td>
                    <td className="text-[11px] text-faint">
                      {coupon.expires_at ? date(coupon.expires_at) : "Jamais"}
                    </td>
                    <td>
                      <button onClick={() => toggleMutation.mutate(coupon)} title="Basculer le statut">
                        <StatusBadge status={coupon.active ? "active" : "paused"} />
                      </button>
                    </td>
                    <td className="text-right">
                      <button
                        className="rounded p-1.5 text-faint hover:bg-rose/10 hover:text-rose"
                        onClick={() => setDeleteCoupon(coupon)}
                      >
                        <Trash2 size={14} />
                      </button>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </section>

      <Modal
        open={couponOpen}
        onClose={() => setCouponOpen(false)}
        title="Nouveau coupon"
        description="La réduction est calculée côté serveur au moment du checkout."
        footer={
          <>
            <Button variant="ghost" onClick={() => setCouponOpen(false)}>
              Annuler
            </Button>
            <Button
              onClick={() => createMutation.mutate()}
              loading={createMutation.isPending}
              disabled={form.code.trim().length < 3}
            >
              <Plus size={14} /> Créer le coupon
            </Button>
          </>
        }
      >
        <div className="grid gap-4 sm:grid-cols-2">
          <Field label="Code" className="sm:col-span-2">
            <Input
              value={form.code}
              onChange={(event) => setForm((current) => ({ ...current, code: event.target.value.toUpperCase() }))}
              placeholder="LAUNCH20"
              className="font-mono uppercase tracking-wider"
            />
          </Field>
          <Field label="Type">
            <Select
              value={form.discount_type}
              onChange={(event) => setForm((current) => ({ ...current, discount_type: event.target.value }))}
            >
              <option value="percent">Pourcentage</option>
              <option value="fixed">Montant fixe ({store.currency})</option>
            </Select>
          </Field>
          <Field label={form.discount_type === "percent" ? "Pourcentage" : `Montant (${store.currency})`}>
            <Input
              type="number"
              min="1"
              value={form.amount}
              onChange={(event) => setForm((current) => ({ ...current, amount: event.target.value }))}
            />
          </Field>
          <Field label={`Panier minimum (${store.currency})`}>
            <Input
              type="number"
              min="0"
              value={form.min_order_cents}
              onChange={(event) => setForm((current) => ({ ...current, min_order_cents: event.target.value }))}
            />
          </Field>
          <Field label="Utilisations max" hint="Vide = illimité.">
            <Input
              type="number"
              min="1"
              value={form.max_uses}
              onChange={(event) => setForm((current) => ({ ...current, max_uses: event.target.value }))}
              placeholder="∞"
            />
          </Field>
          <Field label="Expiration" className="sm:col-span-2">
            <Input
              type="datetime-local"
              value={form.expires_at}
              onChange={(event) => setForm((current) => ({ ...current, expires_at: event.target.value }))}
            />
          </Field>
        </div>
      </Modal>

      <ConfirmModal
        open={Boolean(deleteCoupon)}
        onClose={() => setDeleteCoupon(null)}
        onConfirm={() => deleteCoupon && deleteMutation.mutate(deleteCoupon.id)}
        title="Supprimer ce coupon ?"
        description={`Le code ${deleteCoupon?.code ?? ""} ne pourra plus être utilisé. Les commandes existantes ne changent pas.`}
        confirmLabel="Supprimer"
        loading={deleteMutation.isPending}
      />
    </div>
  );
}

export const GrowthIcons = { Copy, cn };
