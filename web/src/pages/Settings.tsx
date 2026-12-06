import { useEffect, useState } from "react";
import { Link } from "react-router-dom";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import {
  AlertTriangle,
  CheckCircle2,
  CreditCard,
  ExternalLink,
  Globe2,
  LockKeyhole,
  Palette,
  Save,
  ShieldCheck,
  Store as StoreIcon,
  Webhook,
} from "lucide-react";
import { api, errorMessage } from "../lib/api";
import type { Store } from "../lib/types";
import { useWorkspace } from "../lib/workspace";
import { useAuth } from "../lib/auth";
import {
  Alert,
  Button,
  CopyButton,
  Field,
  Input,
  PageHeader,
  Select,
  Textarea,
} from "../components/ui";
import { useToast } from "../lib/toast";
import { cn } from "../lib/utils";

const CURRENCIES = ["EUR", "USD", "GBP", "CHF", "CAD", "AUD"];

export function Settings() {
  const { store, refreshStores } = useWorkspace();
  const { session } = useAuth();
  const toast = useToast();
  const queryClient = useQueryClient();
  const [general, setGeneral] = useState({
    name: "",
    description: "",
    currency: "EUR",
    support_email: "",
    logo_url: "",
    brand_color: "#22d3ee",
    status: "active",
    manual_instructions: "",
  });
  const [payments, setPayments] = useState({
    stripe_publishable_key: "",
    stripe_secret_key: "",
    stripe_webhook_secret: "",
  });

  useEffect(() => {
    setGeneral({
      name: store.name,
      description: store.description,
      currency: store.currency,
      support_email: store.support_email ?? "",
      logo_url: store.logo_url ?? "",
      brand_color: store.brand_color,
      status: store.status,
      manual_instructions: store.manual_instructions ?? "",
    });
    setPayments({
      stripe_publishable_key: store.stripe_publishable_key ?? "",
      stripe_secret_key: "",
      stripe_webhook_secret: "",
    });
  }, [store]);

  const saveGeneralMutation = useMutation({
    mutationFn: () =>
      api<Store>(`/v1/stores/${store.id}`, {
        method: "PATCH",
        json: general,
      }),
    onSuccess: async () => {
      toast.success("Boutique enregistrée", "Le storefront reflète les changements immédiatement.");
      await refreshStores();
      queryClient.invalidateQueries({ queryKey: ["analytics", store.id] });
    },
    onError: (cause) => toast.error("Enregistrement impossible", errorMessage(cause)),
  });

  const savePaymentsMutation = useMutation({
    mutationFn: () =>
      api<Store>(`/v1/stores/${store.id}`, {
        method: "PATCH",
        json: {
          stripe_publishable_key: payments.stripe_publishable_key,
          ...(payments.stripe_secret_key
            ? { stripe_secret_key: payments.stripe_secret_key }
            : {}),
          ...(payments.stripe_webhook_secret
            ? { stripe_webhook_secret: payments.stripe_webhook_secret }
            : {}),
        },
      }),
    onSuccess: async () => {
      toast.success(
        "Paiements enregistrés",
        "Le mode Stripe est disponible au checkout si la clé secrète est valide.",
      );
      setPayments((current) => ({
        ...current,
        stripe_secret_key: "",
        stripe_webhook_secret: "",
      }));
      await refreshStores();
    },
    onError: (cause) => toast.error("Enregistrement impossible", errorMessage(cause)),
  });

  const pauseMutation = useMutation({
    mutationFn: () =>
      api<Store>(`/v1/stores/${store.id}`, {
        method: "PATCH",
        json: { status: store.status === "active" ? "paused" : "active" },
      }),
    onSuccess: async () => {
      toast.success(
        store.status === "active" ? "Boutique en pause" : "Boutique réactivée",
        store.status === "active"
          ? "Le checkout refusera les nouvelles commandes."
          : "Le checkout est de nouveau ouvert.",
      );
      await refreshStores();
    },
    onError: (cause) => toast.error("Action impossible", errorMessage(cause)),
  });

  const webhookUrl = `${window.location.origin}/api/public/payments/stripe/${store.id}`;
  const storefrontUrl = `${window.location.origin}/s/${store.slug}`;

  return (
    <div className="animate-fade">
      <PageHeader
        eyebrow="Configuration"
        title="Boutique & paiements"
        description="Identité publique, marque, Stripe et contrôle d'accès au storefront. Les autres passerelles sont centralisées dans Paiements."
        actions={
          <Button onClick={() => saveGeneralMutation.mutate()} loading={saveGeneralMutation.isPending}>
            <Save size={15} /> Enregistrer
          </Button>
        }
      />

      <div className="grid gap-5 xl:grid-cols-[1.4fr_1fr]">
        <div className="space-y-5">
          <section className="card p-5 sm:p-6">
            <h2 className="flex items-center gap-2 text-sm font-bold text-mist">
              <StoreIcon size={16} className="text-neon" /> Identité publique
            </h2>
            <p className="mt-1 text-xs text-muted">
              Ce que vos clients voient sur le storefront et dans leurs e-mails.
            </p>
            <div className="mt-5 grid gap-4 sm:grid-cols-2">
              <Field label="Nom de la boutique">
                <Input
                  value={general.name}
                  onChange={(event) =>
                    setGeneral((current) => ({ ...current, name: event.target.value }))
                  }
                />
              </Field>
              <Field label="Lien public">
                <div className="flex gap-2">
                  <Input value={`/s/${store.slug}`} readOnly className="font-mono text-xs" />
                  <CopyButton compact value={storefrontUrl} />
                </div>
              </Field>
              <Field label="Description" className="sm:col-span-2">
                <Textarea
                  value={general.description}
                  onChange={(event) =>
                    setGeneral((current) => ({ ...current, description: event.target.value }))
                  }
                  className="min-h-20"
                  placeholder="Studio indépendant de logiciels macOS…"
                />
              </Field>
              <Field label="E-mail de support">
                <Input
                  type="email"
                  value={general.support_email}
                  onChange={(event) =>
                    setGeneral((current) => ({ ...current, support_email: event.target.value }))
                  }
                  placeholder="support@exemple.com"
                />
              </Field>
              <Field label="Logo (URL)" hint="Carré ou large, HTTPS recommandé.">
                <Input
                  value={general.logo_url}
                  onChange={(event) =>
                    setGeneral((current) => ({ ...current, logo_url: event.target.value }))
                  }
                  placeholder="https://…/logo.png"
                />
              </Field>
              <Field label="Devise">
                <Select
                  value={general.currency}
                  onChange={(event) =>
                    setGeneral((current) => ({ ...current, currency: event.target.value }))
                  }
                >
                  {CURRENCIES.map((currency) => (
                    <option key={currency} value={currency}>
                      {currency}
                    </option>
                  ))}
                </Select>
              </Field>
              <Field label="Couleur de marque">
                <div className="flex gap-2">
                  <input
                    type="color"
                    value={general.brand_color}
                    onChange={(event) =>
                      setGeneral((current) => ({ ...current, brand_color: event.target.value }))
                    }
                    className="h-10 w-12 cursor-pointer rounded-lg border border-line bg-ink p-1"
                  />
                  <Input
                    value={general.brand_color}
                    onChange={(event) =>
                      setGeneral((current) => ({ ...current, brand_color: event.target.value }))
                    }
                    className="font-mono"
                  />
                </div>
              </Field>
            </div>
            <div className="mt-4 flex justify-end">
              <Button
                onClick={() => saveGeneralMutation.mutate()}
                loading={saveGeneralMutation.isPending}
              >
                <Save size={14} /> Enregistrer les modifications
              </Button>
            </div>
          </section>

          <section className="card p-5 sm:p-6">
            <h2 className="flex items-center gap-2 text-sm font-bold text-mist">
              <CreditCard size={16} className="text-violet" /> Stripe
            </h2>
            <p className="mt-1 text-xs leading-relaxed text-muted">
              Les clés secrètes sont chiffrées en AES-256-GCM avec la clé maîtresse de
              l'instance. Elles ne sont jamais renvoyées par l'API.
            </p>

            <div className="mt-4 flex items-center gap-2 rounded-xl border border-line bg-panel-2/50 p-3 text-xs">
              {store.stripe_configured ? (
                <>
                  <CheckCircle2 size={15} className="text-lime" />
                  <span className="text-lime">Stripe configuré</span>
                  <span className="text-faint">· disponible au checkout</span>
                </>
              ) : (
                <>
                  <AlertTriangle size={15} className="text-amber" />
                  <span className="text-amber">Stripe non configuré</span>
                  <span className="text-faint">· paiement manuel uniquement</span>
                </>
              )}
            </div>

            <div className="mt-4 grid gap-4 sm:grid-cols-2">
              <Field label="Clé publique" hint="Utilisée pour les sessions Checkout.">
                <Input
                  value={payments.stripe_publishable_key}
                  onChange={(event) =>
                    setPayments((current) => ({
                      ...current,
                      stripe_publishable_key: event.target.value,
                    }))
                  }
                  placeholder="pk_live_…"
                  className="font-mono text-xs"
                />
              </Field>
              <Field label="Clé secrète" hint="Laissez vide pour conserver l'actuelle.">
                <Input
                  type="password"
                  autoComplete="new-password"
                  value={payments.stripe_secret_key}
                  onChange={(event) =>
                    setPayments((current) => ({
                      ...current,
                      stripe_secret_key: event.target.value,
                    }))
                  }
                  placeholder="sk_live_…"
                  className="font-mono text-xs"
                />
              </Field>
              <Field
                label="Secret du webhook Stripe"
                hint="Laissez vide pour conserver l'actuel."
                className="sm:col-span-2"
              >
                <Input
                  type="password"
                  autoComplete="new-password"
                  value={payments.stripe_webhook_secret}
                  onChange={(event) =>
                    setPayments((current) => ({
                      ...current,
                      stripe_webhook_secret: event.target.value,
                    }))
                  }
                  placeholder="whsec_…"
                  className="font-mono text-xs"
                />
              </Field>
            </div>

            <div className="mt-4 rounded-xl border border-line bg-ink/40 p-3">
              <div className="flex items-center justify-between gap-2">
                <p className="flex items-center gap-1.5 text-[10px] font-bold uppercase tracking-wider text-faint">
                  <Webhook size={11} /> URL webhook Stripe
                </p>
                <CopyButton compact value={webhookUrl} />
              </div>
              <p className="mt-2 break-all font-mono text-[10.5px] text-cyan-100/80">
                {webhookUrl}
              </p>
              <p className="mt-2 text-[10px] leading-relaxed text-faint">
                Événement requis : <code>checkout.session.completed</code>. Créez l'endpoint
                dans le dashboard Stripe, puis collez le secret de signature ci-dessus.
              </p>
            </div>

            <div className="mt-4 flex items-center justify-between gap-3">
              <a
                href="https://dashboard.stripe.com/apikeys"
                target="_blank"
                rel="noreferrer"
                className="inline-flex items-center gap-1 text-[11px] font-semibold text-neon hover:text-cyan-200"
              >
                Ouvrir Stripe <ExternalLink size={11} />
              </a>
              <Button
                onClick={() => savePaymentsMutation.mutate()}
                loading={savePaymentsMutation.isPending}
              >
                <LockKeyhole size={14} /> Enregistrer Stripe
              </Button>
            </div>
          </section>

          <section className="card flex flex-col justify-between gap-4 p-5 sm:flex-row sm:items-center sm:p-6">
            <div>
              <h2 className="flex items-center gap-2 text-sm font-bold text-mist">
                <Palette size={16} className="text-amber" /> Paiement manuel & alertes
              </h2>
              <p className="mt-1 max-w-xl text-xs leading-relaxed text-muted">
                Les instructions de virement/crypto, Discord, Telegram, PayPal, Mollie et Coinbase
                sont désormais réunis dans un espace dédié.
              </p>
            </div>
            <Link to="/app/payments" className="btn btn-secondary shrink-0">
              Ouvrir Paiements <ExternalLink size={12} />
            </Link>
          </section>
        </div>

        <div className="space-y-5">
          <section className="card p-5">
            <h2 className="flex items-center gap-2 text-sm font-bold text-mist">
              <Globe2 size={15} className="text-neon" /> Storefront
            </h2>
            <div className="mt-4 overflow-hidden rounded-xl border border-line">
              <div className="flex items-center gap-2 border-b border-line bg-panel-2/60 px-3 py-2">
                <span className="h-2 w-2 rounded-full bg-rose/60" />
                <span className="h-2 w-2 rounded-full bg-amber/60" />
                <span className="h-2 w-2 rounded-full bg-lime/60" />
                <span className="ml-1 flex-1 truncate rounded bg-ink/50 px-2 py-1 font-mono text-[9px] text-faint">
                  {storefrontUrl}
                </span>
              </div>
              <div
                className="p-5 text-center"
                style={{
                  background: `radial-gradient(circle at 50% 0%, ${general.brand_color}22, transparent 70%)`,
                }}
              >
                <div
                  className="mx-auto flex h-10 w-10 items-center justify-center rounded-xl text-sm font-bold text-ink"
                  style={{ background: general.brand_color }}
                >
                  {general.name.slice(0, 2).toUpperCase()}
                </div>
                <p className="mt-2 text-sm font-bold text-mist">{general.name || "Votre boutique"}</p>
                <p className="mt-1 line-clamp-2 text-[10px] text-muted">
                  {general.description || "Votre description apparaîtra ici."}
                </p>
              </div>
            </div>
            <a
              href={`/s/${store.slug}`}
              target="_blank"
              rel="noreferrer"
              className="btn btn-secondary mt-3 w-full"
            >
              <ExternalLink size={13} /> Ouvrir le storefront
            </a>
          </section>

          <section className="card p-5">
            <h2 className="flex items-center gap-2 text-sm font-bold text-mist">
              <ShieldCheck size={15} className="text-lime" /> État de la boutique
            </h2>
            <div className="mt-3 flex items-center justify-between rounded-xl border border-line bg-panel-2/40 p-3">
              <div>
                <p className="text-xs font-semibold text-mist">
                  {store.status === "active" ? "Checkout ouvert" : "Checkout fermé"}
                </p>
                <p className="mt-0.5 text-[10px] text-faint">
                  {store.status === "active"
                    ? "Les clients peuvent commander."
                    : "Le storefront est visible mais refuse les commandes."}
                </p>
              </div>
              <span
                className={cn(
                  "h-2.5 w-2.5 rounded-full",
                  store.status === "active" ? "bg-lime shadow-[0_0_10px_rgba(163,230,53,0.7)]" : "bg-amber",
                )}
              />
            </div>
            <Button
              variant="secondary"
              className="mt-3 w-full"
              onClick={() => pauseMutation.mutate()}
              loading={pauseMutation.isPending}
            >
              {store.status === "active" ? "Mettre la boutique en pause" : "Réactiver la boutique"}
            </Button>
          </section>

          <section className="card p-5">
            <h2 className="flex items-center gap-2 text-sm font-bold text-mist">
              <LockKeyhole size={15} className="text-violet" /> Instance
            </h2>
            <dl className="mt-3 space-y-3 text-[11px]">
              <div className="flex items-center justify-between gap-3">
                <dt className="text-faint">Propriétaire</dt>
                <dd className="truncate text-mist">{session?.user.email}</dd>
              </div>
              <div className="flex items-center justify-between gap-3">
                <dt className="text-faint">ID boutique</dt>
                <dd className="max-w-40 truncate font-mono text-mist/80">{store.id}</dd>
              </div>
              <div className="flex items-center justify-between gap-3">
                <dt className="text-faint">Boutiques</dt>
                <dd className="text-mist">{session?.stores.length ?? 1}</dd>
              </div>
            </dl>
            <Alert tone="info">
              Sauvegardez <code>data/</code> et votre clé maîtresse ensemble. Sans la clé,
              les secrets replayables sont irrécupérables.
            </Alert>
          </section>

          <section className="card border-rose/20 p-5">
            <h2 className="flex items-center gap-2 text-sm font-bold text-rose">
              <AlertTriangle size={15} /> Zone sensible
            </h2>
            <p className="mt-2 text-[11px] leading-relaxed text-muted">
              Mettre la boutique en pause n'annule aucune commande ni licence. Pour une
              suspension complète, arrêtez le service ou révoquez les clés API.
            </p>
          </section>
        </div>
      </div>
    </div>
  );
}
