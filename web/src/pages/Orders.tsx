import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  Banknote,
  CheckCircle2,
  Download,
  ExternalLink,
  KeyRound,
  ReceiptText,
  RefreshCcw,
  RotateCcw,
  Search,
  XCircle,
} from "lucide-react";
import { api, errorMessage } from "../lib/api";
import { money, date, relative } from "../lib/format";
import type { Order, OrderDetail, OrderStatus } from "../lib/types";
import { useWorkspace } from "../lib/workspace";
import {
  Button,
  ConfirmModal,
  CopyButton,
  Drawer,
  EmptyState,
  Input,
  PageHeader,
  StatusBadge,
} from "../components/ui";
import { useToast } from "../lib/toast";
import { cn } from "../lib/utils";

const FILTERS: { value: string; label: string }[] = [
  { value: "", label: "Toutes" },
  { value: "pending", label: "En attente" },
  { value: "fulfilled", label: "Livrées" },
  { value: "refunded", label: "Remboursées" },
  { value: "cancelled", label: "Annulées" },
];

type OrderAction = "mark-paid" | "refund" | "cancel";

export function Orders() {
  const { store } = useWorkspace();
  const toast = useToast();
  const queryClient = useQueryClient();
  const [status, setStatus] = useState("");
  const [query, setQuery] = useState("");
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [pendingAction, setPendingAction] = useState<{
    action: OrderAction;
    order: Order;
  } | null>(null);

  const ordersQuery = useQuery({
    queryKey: ["orders", store.id, status, query],
    queryFn: () => {
      const params = new URLSearchParams();
      if (status) params.set("status", status);
      if (query) params.set("q", query);
      params.set("limit", "100");
      return api<{ orders: Order[]; total: number }>(
        `/v1/stores/${store.id}/orders?${params.toString()}`,
      );
    },
  });

  const detailQuery = useQuery({
    queryKey: ["order", store.id, selectedId],
    queryFn: () => api<OrderDetail>(`/v1/stores/${store.id}/orders/${selectedId}`),
    enabled: Boolean(selectedId),
  });

  const actionMutation = useMutation({
    mutationFn: async ({ action, order }: { action: OrderAction; order: Order }) => {
      return api<OrderDetail>(`/v1/stores/${store.id}/orders/${order.id}/${action}`, {
        method: "POST",
        json: {},
      });
    },
    onSuccess: (_, variables) => {
      toast.success(
        variables.action === "mark-paid"
          ? "Commande livrée"
          : variables.action === "refund"
            ? "Commande remboursée"
            : "Commande annulée",
        "Les accès et licences associés ont été mis à jour.",
      );
      setPendingAction(null);
      queryClient.invalidateQueries({ queryKey: ["orders"] });
      queryClient.invalidateQueries({ queryKey: ["order"] });
      queryClient.invalidateQueries({ queryKey: ["analytics"] });
      queryClient.invalidateQueries({ queryKey: ["licenses"] });
    },
    onError: (cause) => {
      toast.error("Action impossible", errorMessage(cause));
    },
  });

  const orders = ordersQuery.data?.orders ?? [];
  const detail = detailQuery.data;
  const order = detail?.order;

  return (
    <div className="animate-fade">
      <PageHeader
        eyebrow="Commerce"
        title="Commandes"
        description="Chaque commande est idempotente, auditée et livrée atomiquement. Les remboursements révoquent les accès."
        actions={
          <Button
            variant="secondary"
            onClick={() => queryClient.invalidateQueries({ queryKey: ["orders"] })}
            loading={ordersQuery.isFetching}
          >
            <RefreshCcw size={14} /> Actualiser
          </Button>
        }
      />

      <div className="mb-5 flex flex-col justify-between gap-3 sm:flex-row sm:items-center">
        <div className="no-scrollbar flex gap-1 overflow-x-auto rounded-xl border border-line bg-panel/60 p-1">
          {FILTERS.map((filter) => (
            <button
              key={filter.value}
              onClick={() => setStatus(filter.value)}
              className={cn(
                "shrink-0 rounded-lg px-3 py-1.5 text-xs font-medium transition",
                status === filter.value
                  ? "bg-neon/10 text-neon"
                  : "text-muted hover:bg-panel-2 hover:text-mist",
              )}
            >
              {filter.label}
            </button>
          ))}
        </div>
        <div className="relative sm:w-72">
          <Search size={14} className="pointer-events-none absolute left-3.5 top-1/2 -translate-y-1/2 text-faint" />
          <Input
            className="pl-9"
            placeholder="Numéro, e-mail…"
            value={query}
            onChange={(event) => setQuery(event.target.value)}
          />
        </div>
      </div>

      <div className="card overflow-hidden p-0">
        {ordersQuery.isLoading ? (
          <div className="space-y-2 p-5">
            {[0, 1, 2, 3, 4].map((key) => (
              <div key={key} className="skeleton h-14 w-full" />
            ))}
          </div>
        ) : ordersQuery.isError ? (
          <div className="p-6 text-sm text-rose">{errorMessage(ordersQuery.error)}</div>
        ) : orders.length === 0 ? (
          <div className="p-5">
            <EmptyState
              title={query || status ? "Aucune commande correspondante" : "Aucune commande"}
              description={
                query || status
                  ? "Essayez un autre filtre ou une autre recherche."
                  : "Partagez votre storefront public pour recevoir votre première commande."
              }
              action={
                <a
                  href={`/s/${store.slug}`}
                  target="_blank"
                  rel="noreferrer"
                  className="btn btn-secondary btn-sm"
                >
                  Ouvrir la boutique <ExternalLink size={12} />
                </a>
              }
              icon={<ReceiptText size={19} />}
            />
          </div>
        ) : (
          <div className="table-wrap">
            <table className="table">
              <thead>
                <tr>
                  <th>Commande</th>
                  <th>Client</th>
                  <th>Statut</th>
                  <th>Paiement</th>
                  <th className="text-right">Total</th>
                  <th className="text-right">Créée</th>
                  <th />
                </tr>
              </thead>
              <tbody>
                {orders.map((entry) => (
                  <tr key={entry.id} className="cursor-pointer" onClick={() => setSelectedId(entry.id)}>
                    <td>
                      <p className="font-mono text-xs font-semibold text-mist">{entry.number}</p>
                      <p className="mt-0.5 text-[10px] text-faint">{date(entry.created_at, true)}</p>
                    </td>
                    <td>
                      <p className="text-xs font-medium text-mist">{entry.customer_name || "—"}</p>
                      <p className="text-[10px] text-faint">{entry.customer_email}</p>
                    </td>
                    <td>
                      <StatusBadge status={entry.status} />
                    </td>
                    <td className="capitalize text-xs text-muted">{entry.payment_method}</td>
                    <td className="text-right text-xs font-bold text-mist">
                      {money(entry.total_cents, entry.currency)}
                    </td>
                    <td className="text-right text-[11px] text-faint">{relative(entry.created_at)}</td>
                    <td className="w-8 text-right text-faint">›</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </div>
      {ordersQuery.data && (
        <p className="mt-3 text-[11px] text-faint">
          {orders.length} commande{orders.length > 1 ? "s" : ""} affichée
          {orders.length > 1 ? "s" : ""} · {ordersQuery.data.total} au total
        </p>
      )}

      <Drawer
        open={Boolean(selectedId)}
        onClose={() => setSelectedId(null)}
        title={order ? `Commande ${order.number}` : "Commande"}
        subtitle={order ? `${order.customer_email} · ${date(order.created_at, true)}` : undefined}
        wide
        footer={
          order ? (
            <div className="flex w-full flex-wrap items-center justify-between gap-2">
              <div className="flex flex-wrap gap-2">
                {order.status === "pending" && (
                  <>
                    <Button
                      size="sm"
                      onClick={() => setPendingAction({ action: "mark-paid", order })}
                    >
                      <CheckCircle2 size={14} /> Marquer payée
                    </Button>
                    <Button
                      size="sm"
                      variant="secondary"
                      onClick={() => setPendingAction({ action: "cancel", order })}
                    >
                      <XCircle size={14} /> Annuler
                    </Button>
                  </>
                )}
                {order.status === "fulfilled" && (
                  <Button
                    size="sm"
                    variant="danger"
                    onClick={() => setPendingAction({ action: "refund", order })}
                  >
                    <RotateCcw size={14} /> Rembourser
                  </Button>
                )}
              </div>
              <Button variant="ghost" size="sm" onClick={() => setSelectedId(null)}>
                Fermer
              </Button>
            </div>
          ) : undefined
        }
      >
        {detailQuery.isLoading ? (
          <div className="space-y-3">
            <div className="skeleton h-24 w-full" />
            <div className="skeleton h-32 w-full" />
          </div>
        ) : detailQuery.isError ? (
          <p className="text-sm text-rose">{errorMessage(detailQuery.error)}</p>
        ) : order && detail ? (
          <div className="space-y-6">
            <div className="flex flex-wrap items-center gap-2">
              <StatusBadge status={order.status} />
              <span className="badge border-line bg-panel-2 capitalize text-muted">
                {order.payment_method}
              </span>
              {order.coupon_code && (
                <span className="badge border-violet/25 bg-violet/10 text-violet">
                  {order.coupon_code}
                </span>
              )}
            </div>

            <div className="grid grid-cols-2 gap-3 sm:grid-cols-4">
              {[
                ["Sous-total", money(order.subtotal_cents ?? 0, order.currency)],
                ["Remise", `− ${money(order.discount_cents ?? 0, order.currency)}`],
                ["Total", money(order.total_cents, order.currency)],
                ["Payée le", order.paid_at ? date(order.paid_at, true) : "—"],
              ].map(([label, value]) => (
                <div key={label} className="rounded-xl border border-line bg-panel-2/50 p-3">
                  <p className="text-[9px] font-semibold uppercase tracking-wider text-faint">{label}</p>
                  <p className="mt-1 text-xs font-semibold text-mist">{value}</p>
                </div>
              ))}
            </div>

            <div>
              <h3 className="mb-2 text-[11px] font-bold uppercase tracking-[0.15em] text-faint">
                Articles
              </h3>
              <div className="space-y-2">
                {detail.items.map((item) => (
                  <div
                    key={item.id}
                    className="flex items-center justify-between gap-3 rounded-xl border border-line bg-panel-2/40 p-3"
                  >
                    <div>
                      <p className="text-xs font-semibold text-mist">{item.product_name}</p>
                      <p className="mt-0.5 text-[10px] text-faint">
                        {item.variant_name} · {item.quantity} ×{" "}
                        {money(item.unit_price_cents, order.currency)}
                      </p>
                    </div>
                    <p className="text-xs font-bold text-mist">
                      {money(item.total_cents, order.currency)}
                    </p>
                  </div>
                ))}
              </div>
            </div>

            <div>
              <h3 className="mb-2 flex items-center gap-2 text-[11px] font-bold uppercase tracking-[0.15em] text-faint">
                <KeyRound size={12} /> Livraisons
              </h3>
              {detail.deliveries.length === 0 ? (
                <p className="rounded-xl border border-dashed border-line p-4 text-xs text-faint">
                  La livraison apparaîtra ici dès que la commande sera marquée payée.
                </p>
              ) : (
                <div className="space-y-2">
                  {detail.deliveries.map((delivery) => (
                    <div key={delivery.id} className="rounded-xl border border-line bg-ink/40 p-3">
                      <div className="mb-2 flex items-center justify-between gap-2">
                        <StatusBadge status={delivery.status} />
                        <div className="flex items-center gap-2">
                          {delivery.download_url && (
                            <a
                              href={delivery.download_url}
                              target="_blank"
                              rel="noreferrer"
                              className="btn btn-ghost btn-sm"
                            >
                              <Download size={12} /> Télécharger
                            </a>
                          )}
                          {delivery.content && (
                            <CopyButton compact value={delivery.content} />
                          )}
                        </div>
                      </div>
                      {delivery.content ? (
                        <pre className="max-h-52 overflow-auto whitespace-pre-wrap break-words font-mono text-[11px] leading-relaxed text-cyan-100/90">
                          {delivery.content}
                        </pre>
                      ) : (
                        <p className="text-[11px] text-faint">
                          {delivery.download_url ? "Fichier disponible via le lien." : "Aucun contenu."}
                        </p>
                      )}
                      {delivery.max_downloads && (
                        <p className="mt-2 text-[10px] text-faint">
                          {delivery.download_count} / {delivery.max_downloads} téléchargements
                          {delivery.expires_at ? ` · expire ${date(delivery.expires_at)}` : ""}
                        </p>
                      )}
                    </div>
                  ))}
                </div>
              )}
            </div>

            {order.notes && (
              <div>
                <h3 className="mb-2 text-[11px] font-bold uppercase tracking-[0.15em] text-faint">
                  Note du client
                </h3>
                <p className="rounded-xl border border-line bg-panel-2/40 p-3 text-xs text-muted">
                  {order.notes}
                </p>
              </div>
            )}

            <div className="rounded-xl border border-line-soft bg-panel-2/30 p-3 text-[11px] text-faint">
              <p className="flex items-center gap-1.5">
                <Banknote size={12} /> Paiement {order.payment_method}
                {order.payment_url ? " · session externe" : " · confirmation manuelle"}
              </p>
              <p className="mt-1">ID interne : <span className="font-mono">{order.id}</span></p>
            </div>
          </div>
        ) : null}
      </Drawer>

      <ConfirmModal
        open={Boolean(pendingAction)}
        onClose={() => setPendingAction(null)}
        onConfirm={() => {
          if (pendingAction) {
            actionMutation.mutate({
              action: pendingAction.action,
              order: pendingAction.order,
            });
          }
        }}
        title={
          pendingAction?.action === "mark-paid"
            ? "Marquer comme payée et livrer ?"
            : pendingAction?.action === "refund"
              ? "Rembourser cette commande ?"
              : "Annuler cette commande ?"
        }
        description={
          pendingAction?.action === "mark-paid"
            ? "CloudWare va réserver définitivement les clés, générer les licences et révéler les téléchargements au client. Action irréversible."
            : pendingAction?.action === "refund"
              ? "Les livraisons seront révoquées et toutes les licences logicielles liées seront immédiatement révoquées. Le remboursement Stripe doit être émis séparément."
              : "Le stock réservé sera libéré et l'usage du coupon annulé. Le lien client ne montrera plus de livraison."
        }
        confirmLabel={
          pendingAction?.action === "mark-paid"
            ? "Confirmer et livrer"
            : pendingAction?.action === "refund"
              ? "Rembourser"
              : "Annuler la commande"
        }
        tone={pendingAction?.action === "mark-paid" ? "primary" : "danger"}
        loading={actionMutation.isPending}
      />
    </div>
  );
}

