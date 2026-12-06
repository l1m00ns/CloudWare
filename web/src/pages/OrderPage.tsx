import { Link, useParams, useSearchParams } from "react-router-dom";
import { useQuery } from "@tanstack/react-query";
import {
  ArrowLeft,
  CheckCircle2,
  Clock,
  Copy,
  CreditCard,
  Download,
  ExternalLink,
  Loader2,
  Lock,
  Mail,
  Package,
  RefreshCcw,
  ShieldAlert,
  ShoppingBag,
  XCircle,
} from "lucide-react";
import { api, errorMessage } from "../lib/api";
import { money, date } from "../lib/format";
import type { Delivery, PublicOrder } from "../lib/types";
import { Button, CopyButton, StatusBadge } from "../components/ui";

const STATUS_COPY: Record<
  string,
  { title: string; body: string; tone: string; icon: typeof CheckCircle2 }
> = {
  pending: {
    title: "Commande enregistrée",
    body: "Votre commande est en attente de confirmation du paiement. Cette page se met à jour automatiquement.",
    tone: "text-amber",
    icon: Clock,
  },
  fulfilling: {
    title: "Livraison en cours",
    body: "Le paiement est confirmé. Nous préparons votre contenu, cette page se rafraîchit automatiquement.",
    tone: "text-neon",
    icon: Loader2,
  },
  fulfilled: {
    title: "Commande livrée",
    body: "Merci pour votre achat. Votre contenu est disponible ci-dessous et restera accessible via ce lien privé.",
    tone: "text-lime",
    icon: CheckCircle2,
  },
  refunded: {
    title: "Commande remboursée",
    body: "Cette commande a été remboursée. Les accès et licences associés ont été révoqués.",
    tone: "text-violet",
    icon: ShieldAlert,
  },
  cancelled: {
    title: "Commande annulée",
    body: "Cette commande a été annulée et ne sera pas livrée.",
    tone: "text-muted",
    icon: XCircle,
  },
  failed: {
    title: "Paiement échoué",
    body: "Le paiement n'a pas abouti. Aucun contenu n'a été livré.",
    tone: "text-rose",
    icon: XCircle,
  },
};

export function OrderPage() {
  const { slug = "", token = "" } = useParams();
  const [params] = useSearchParams();
  const justPaid = params.get("paid") === "1";

  const orderQuery = useQuery({
    queryKey: ["public-order", token],
    queryFn: () => api<PublicOrder>(`/public/orders/${token}`),
    retry: false,
    refetchInterval: (query) => {
      const status = query.state.data?.order.status;
      return status === "pending" || status === "fulfilling" ? 4000 : false;
    },
  });

  if (orderQuery.isLoading) {
    return (
      <div className="flex min-h-screen items-center justify-center">
        <div className="flex flex-col items-center gap-3 text-muted">
          <Loader2 className="h-6 w-6 animate-spin text-neon" />
          <span className="text-xs uppercase tracking-[0.2em]">Chargement de la commande</span>
        </div>
      </div>
    );
  }

  if (orderQuery.isError || !orderQuery.data) {
    return (
      <div className="flex min-h-screen items-center justify-center px-4">
        <div className="card w-full max-w-md p-8 text-center">
          <Lock size={28} className="mx-auto text-faint" />
          <h1 className="mt-4 text-lg font-bold text-mist">Lien privé invalide</h1>
          <p className="mt-2 text-sm leading-relaxed text-muted">
            {orderQuery.error
              ? errorMessage(orderQuery.error)
              : "Ce lien de commande n'existe pas ou a été révoqué. Contactez le vendeur avec votre e-mail d'achat."}
          </p>
          <Link to={`/s/${slug}`} className="btn btn-secondary mt-5">
            <ArrowLeft size={14} /> Retour à la boutique
          </Link>
        </div>
      </div>
    );
  }

  const data = orderQuery.data;
  const order = data.order;
  const store = data.store;
  const status = STATUS_COPY[order.status] ?? STATUS_COPY.pending;
  const StatusIcon = status.icon;
  const paid = order.status === "fulfilled";
  const waiting = order.status === "pending" || order.status === "fulfilling";
  const hasDeliveries = data.deliveries.length > 0;

  return (
    <div className="min-h-screen">
      <div
        className="pointer-events-none fixed inset-x-0 top-0 h-[480px] opacity-25"
        style={{
          background: `radial-gradient(ellipse at 50% 0%, ${store.brand_color}, transparent 65%)`,
        }}
      />

      <header className="relative border-b border-white/10 bg-ink/60 backdrop-blur-xl">
        <div className="mx-auto flex h-16 max-w-4xl items-center justify-between px-4 sm:px-6">
          <Link to={`/s/${slug}`} className="flex items-center gap-3">
            <div
              className="flex h-8 w-8 items-center justify-center rounded-lg text-[10px] font-bold text-ink"
              style={{ background: store.brand_color }}
            >
              {store.name.slice(0, 2).toUpperCase()}
            </div>
            <div>
              <p className="text-sm font-bold text-mist">{store.name}</p>
              <p className="text-[9px] text-faint">Espace commande</p>
            </div>
          </Link>
          <Button
            size="sm"
            variant="secondary"
            onClick={() => orderQuery.refetch()}
            loading={orderQuery.isFetching}
          >
            <RefreshCcw size={13} /> Actualiser
          </Button>
        </div>
      </header>

      <main className="relative mx-auto max-w-4xl px-4 py-10 sm:px-6 sm:py-14">
        <div className="text-center">
          <div
            className={`mx-auto flex h-16 w-16 items-center justify-center rounded-full border border-current/20 bg-current/5 ${status.tone}`}
          >
            <StatusIcon
              size={28}
              className={order.status === "fulfilling" ? "animate-spin" : undefined}
            />
          </div>
          <h1 className="mt-5 text-2xl font-bold tracking-tight text-mist sm:text-3xl">
            {status.title}
          </h1>
          <p className="mx-auto mt-2 max-w-xl text-sm leading-relaxed text-muted">{status.body}</p>
          <div className="mt-4 flex flex-wrap items-center justify-center gap-2">
            <span className="badge border-line bg-panel-2 font-mono text-muted">{order.number}</span>
            <StatusBadge status={order.status} />
            <span className="badge border-line bg-panel-2 text-muted">
              {order.payment_method === "stripe" ? "Stripe" : "Paiement manuel"}
            </span>
          </div>
          {justPaid && waiting && (
            <div className="mx-auto mt-5 flex max-w-md items-center justify-center gap-2 rounded-xl border border-neon/20 bg-neon/5 px-4 py-2.5 text-xs text-neon">
              <Loader2 size={13} className="animate-spin" />
              Paiement reçu, synchronisation Stripe en cours…
            </div>
          )}
        </div>

        {paid && hasDeliveries ? (
          <section className="mt-10 space-y-4">
            <div className="flex items-center justify-between">
              <h2 className="flex items-center gap-2 text-sm font-bold text-mist">
                <Package size={16} style={{ color: store.brand_color }} />
                Votre livraison
              </h2>
              <span className="text-[10px] text-lime">Accès permanent via ce lien</span>
            </div>
            {data.deliveries.map((delivery: Delivery) => (
              <article key={delivery.id} className="card overflow-hidden p-0">
                <div className="flex items-center justify-between gap-2 border-b border-line-soft bg-panel-2/30 px-4 py-2.5">
                  <div className="flex items-center gap-2">
                    <CheckCircle2 size={13} className="text-lime" />
                    <span className="text-[10px] font-semibold uppercase tracking-wider text-muted">
                      {delivery.kind === "license_key" || delivery.kind === "license"
                        ? "Licence"
                        : delivery.kind === "file"
                          ? "Fichier protégé"
                          : "Contenu"}
                    </span>
                  </div>
                  {delivery.expires_at && (
                    <span className="text-[9px] text-faint">expire {date(delivery.expires_at)}</span>
                  )}
                </div>
                <div className="p-4">
                  {delivery.content && (
                    <>
                      <pre className="max-h-80 overflow-auto whitespace-pre-wrap break-words rounded-xl border border-line bg-ink/60 p-4 font-mono text-[11.5px] leading-relaxed text-cyan-100/90">
                        {delivery.content}
                      </pre>
                      <div className="mt-2 flex justify-end">
                        <CopyButton value={delivery.content} label="Copier le contenu" />
                      </div>
                    </>
                  )}
                  {delivery.download_url && (
                    <a
                      href={delivery.download_url}
                      target="_blank"
                      rel="noreferrer"
                      className="btn btn-primary w-full"
                    >
                      <Download size={15} /> Télécharger le fichier
                    </a>
                  )}
                  {!delivery.content && !delivery.download_url && (
                    <p className="text-xs text-faint">
                      Le vendeur prépare votre contenu. Revenez dans quelques instants.
                    </p>
                  )}
                  {delivery.max_downloads !== null && (
                    <p className="mt-2 text-center text-[10px] text-faint">
                      {delivery.download_count} / {delivery.max_downloads} téléchargements utilisés
                    </p>
                  )}
                </div>
              </article>
            ))}
            <p className="text-center text-[10px] leading-relaxed text-faint">
              Conservez ce lien privé. Toute personne qui le possède peut voir votre livraison.
            </p>
          </section>
        ) : waiting ? (
          <section className="mt-10 grid gap-4 md:grid-cols-[1.1fr_0.9fr]">
            <article className="card p-5">
              <h2 className="flex items-center gap-2 text-sm font-bold text-mist">
                <Clock size={15} className="text-amber" /> Prochaine étape
              </h2>
              {order.payment_method === "stripe" ? (
                <>
                  <p className="mt-2 text-xs leading-relaxed text-muted">
                    Votre paiement Stripe est en cours de confirmation. La livraison sera
                    déclenchée automatiquement par le webhook signé.
                  </p>
                  {data.payment.checkout_url && (
                    <a
                      href={data.payment.checkout_url}
                      className="btn btn-primary mt-4 w-full"
                    >
                      <CreditCard size={14} /> Compléter le paiement
                      <ExternalLink size={12} />
                    </a>
                  )}
                </>
              ) : (
                <>
                  <p className="mt-2 text-xs leading-relaxed text-muted">
                    Suivez les instructions ci-dessous. Le vendeur marquera la commande payée
                    dès réception, ce qui déclenchera la livraison.
                  </p>
                  <div className="mt-4 rounded-xl border border-amber/20 bg-amber/5 p-4">
                    <p className="whitespace-pre-wrap text-[11px] leading-relaxed text-amber/90">
                      {data.payment.instructions ||
                        "Le vendeur n'a pas encore renseigné d'instructions de paiement. Contactez le support."}
                    </p>
                  </div>
                  <p className="mt-3 text-[10px] leading-relaxed text-faint">
                    Indiquez le numéro <span className="font-mono text-muted">{order.number}</span>{" "}
                    en référence du paiement.
                  </p>
                </>
              )}
              <div className="mt-4 flex items-center justify-center gap-1.5 rounded-lg border border-line bg-panel-2/40 py-2 text-[10px] text-faint">
                <Loader2 size={11} className="animate-spin" />
                Mise à jour automatique toutes les 4 secondes
              </div>
            </article>

            <div className="space-y-4">
              <SummaryCard data={data} />
              {store.support_email && (
                <a
                  href={`mailto:${store.support_email}?subject=${encodeURIComponent(`Commande ${order.number}`)}`}
                  className="card flex items-center gap-3 p-4 transition hover:border-neon/25"
                >
                  <Mail size={17} className="text-neon" />
                  <div>
                    <p className="text-xs font-semibold text-mist">Un problème ?</p>
                    <p className="text-[10px] text-faint">{store.support_email}</p>
                  </div>
                </a>
              )}
            </div>
          </section>
        ) : (
          <section className="mx-auto mt-10 max-w-xl">
            <SummaryCard data={data} />
            {store.support_email && (
              <a
                href={`mailto:${store.support_email}?subject=${encodeURIComponent(`Commande ${order.number}`)}`}
                className="mt-4 flex items-center justify-center gap-2 text-xs text-muted hover:text-mist"
              >
                <Mail size={13} /> Contacter le support
              </a>
            )}
          </section>
        )}

        <section className="mt-8 flex flex-col items-center justify-between gap-3 border-t border-line-soft pt-6 sm:flex-row">
          <Link
            to={`/s/${slug}`}
            className="flex items-center gap-1.5 text-[11px] font-medium text-muted hover:text-mist"
          >
            <ArrowLeft size={13} /> Retour à {store.name}
          </Link>
          <div className="flex items-center gap-2">
            <CopyButton value={window.location.href} label="Copier le lien" compact />
            <span className="flex items-center gap-1 text-[10px] text-faint">
              <Lock size={10} /> Lien privé chiffré
            </span>
          </div>
        </section>
      </main>
    </div>
  );
}

function SummaryCard({ data }: { data: PublicOrder }) {
  const { order, items } = data;
  return (
    <article className="card overflow-hidden p-0">
      <div className="flex items-center justify-between border-b border-line-soft px-4 py-3">
        <h2 className="flex items-center gap-2 text-xs font-bold text-mist">
          <ShoppingBag size={14} /> Récapitulatif
        </h2>
        <span className="text-[10px] text-faint">{date(order.created_at, true)}</span>
      </div>
      <div className="divide-y divide-line-soft">
        {items.map((item) => (
          <div key={item.id} className="flex items-start justify-between gap-3 px-4 py-3">
            <div>
              <p className="text-xs font-medium text-mist">{item.product_name}</p>
              <p className="mt-0.5 text-[10px] text-faint">
                {item.variant_name} · × {item.quantity}
              </p>
            </div>
            <p className="text-xs font-semibold text-mist">
              {money(item.total_cents, order.currency)}
            </p>
          </div>
        ))}
      </div>
      <div className="space-y-1.5 border-t border-line-soft bg-panel-2/25 px-4 py-3 text-xs">
        <div className="flex justify-between text-faint">
          <span>Sous-total</span>
          <span>{money(order.subtotal_cents ?? order.total_cents, order.currency)}</span>
        </div>
        {(order.discount_cents ?? 0) > 0 && (
          <div className="flex justify-between text-violet">
            <span>Remise{order.coupon_code ? ` · ${order.coupon_code}` : ""}</span>
            <span>− {money(order.discount_cents ?? 0, order.currency)}</span>
          </div>
        )}
        <div className="flex justify-between border-t border-line-soft pt-2 text-sm font-bold text-mist">
          <span>Total</span>
          <span>{money(order.total_cents, order.currency)}</span>
        </div>
      </div>
      <div className="border-t border-line-soft px-4 py-2.5">
        <div className="flex items-center gap-1.5 text-[9px] text-faint">
          <Copy size={9} />
          <span className="truncate font-mono">{order.customer_email}</span>
        </div>
      </div>
    </article>
  );
}

export const OrderIcons = { Download };
