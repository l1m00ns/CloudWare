import { useEffect, useState } from "react";
import { useMutation } from "@tanstack/react-query";
import {
  BellRing,
  Bitcoin,
  CheckCircle2,
  CreditCard,
  Landmark,
  Link2,
  MessageSquare,
  Save,
  Send,
  ShieldCheck,
  Wallet,
} from "lucide-react";
import { api, errorMessage } from "../lib/api";
import type { Store } from "../lib/types";
import { useWorkspace } from "../lib/workspace";
import {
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

type Form = {
  paypal_client_id: string;
  paypal_secret_key: string;
  paypal_webhook_id: string;
  paypal_mode: string;
  mollie_api_key: string;
  coinbase_api_key: string;
  coinbase_webhook_secret: string;
  discord_webhook_url: string;
  telegram_bot_token: string;
  telegram_chat_id: string;
  manual_instructions: string;
};

const EMPTY: Form = {
  paypal_client_id: "",
  paypal_secret_key: "",
  paypal_webhook_id: "",
  paypal_mode: "live",
  mollie_api_key: "",
  coinbase_api_key: "",
  coinbase_webhook_secret: "",
  discord_webhook_url: "",
  telegram_bot_token: "",
  telegram_chat_id: "",
  manual_instructions: "",
};

const PROVIDERS = [
  {
    id: "stripe",
    name: "Stripe",
    icon: CreditCard,
    tone: "text-neon",
    body: "Cartes internationales, Apple Pay et Google Pay. Configuration dans Identité & paiements.",
  },
  {
    id: "paypal",
    name: "PayPal",
    icon: Wallet,
    tone: "text-[#60a5fa]",
    body: "Orders v2, capture serveur et webhooks vérifiés. Mode sandbox inclus.",
  },
  {
    id: "mollie",
    name: "Mollie",
    icon: Landmark,
    tone: "text-violet",
    body: "iDEAL, Bancontact, cartes européennes et portefeuilles locaux.",
  },
  {
    id: "coinbase",
    name: "Coinbase Commerce",
    icon: Bitcoin,
    tone: "text-amber",
    body: "Crypto on-chain avec vérification HMAC et confirmation par webhook.",
  },
  {
    id: "manual",
    name: "Paiement manuel",
    icon: MessageSquare,
    tone: "text-muted",
    body: "Virement, crypto, cash : instructions propres à votre boutique.",
  },
] as const;

export function Payments() {
  const { store, refreshStores } = useWorkspace();
  const toast = useToast();
  const [form, setForm] = useState<Form>(EMPTY);

  useEffect(() => {
    setForm({
      ...EMPTY,
      paypal_client_id: store.paypal_client_id ?? "",
      paypal_webhook_id: store.paypal_webhook_id ?? "",
      paypal_mode: store.paypal_mode ?? "live",
      telegram_chat_id: store.telegram_chat_id ?? "",
      manual_instructions: store.manual_instructions ?? "",
    });
  }, [
    store.id,
    store.paypal_client_id,
    store.paypal_webhook_id,
    store.paypal_mode,
    store.telegram_chat_id,
    store.manual_instructions,
  ]);

  const save = useMutation({
    mutationFn: () => {
      const json: Record<string, unknown> = {
        paypal_client_id: form.paypal_client_id,
        paypal_webhook_id: form.paypal_webhook_id,
        paypal_mode: form.paypal_mode,
        telegram_chat_id: form.telegram_chat_id,
        manual_instructions: form.manual_instructions,
      };
      for (const key of [
        "paypal_secret_key",
        "mollie_api_key",
        "coinbase_api_key",
        "coinbase_webhook_secret",
        "discord_webhook_url",
        "telegram_bot_token",
      ] as const) {
        if (form[key].trim()) json[key] = form[key].trim();
      }
      return api<Store>(`/v1/stores/${store.id}`, { method: "PATCH", json });
    },
    onSuccess: async () => {
      setForm((current) => ({
        ...current,
        paypal_secret_key: "",
        mollie_api_key: "",
        coinbase_api_key: "",
        coinbase_webhook_secret: "",
        discord_webhook_url: "",
        telegram_bot_token: "",
      }));
      await refreshStores();
      toast.success("Paiements enregistrés", "Les passerelles configurées apparaissent au checkout.");
    },
    onError: (cause) => toast.error("Enregistrement impossible", errorMessage(cause)),
  });

  const testNotifications = useMutation({
    mutationFn: () =>
      api<{ ok: boolean; message: string }>(`/v1/stores/${store.id}/notifications/test`, {
        method: "POST",
        json: {},
      }),
    onSuccess: () => toast.success("Notification envoyée", "Vérifiez Discord ou Telegram."),
    onError: (cause) => toast.error("Envoi impossible", errorMessage(cause)),
  });

  const methods = store.payment_methods ?? ["manual"];
  const origin = window.location.origin;
  const webhooks = {
    stripe: `${origin}/api/public/payments/stripe/${store.id}`,
    paypal: `${origin}/api/public/payments/paypal/${store.id}`,
    mollie: `${origin}/api/public/payments/mollie/${store.id}`,
    coinbase: `${origin}/api/public/payments/coinbase/${store.id}`,
  };

  return (
    <div className="animate-fade">
      <PageHeader
        eyebrow="Paiements"
        title="Encaisser partout, sans friction"
        description="Activez plusieurs passerelles, gardez le paiement manuel et recevez chaque événement dans vos alertes."
        actions={
          <Button onClick={() => save.mutate()} loading={save.isPending}>
            <Save size={15} /> Enregistrer
          </Button>
        }
      />

      <div className="mb-5 grid gap-3 sm:grid-cols-2 xl:grid-cols-5">
        {PROVIDERS.map((provider) => {
          const active = methods.includes(provider.id);
          const Icon = provider.icon;
          return (
            <div
              key={provider.id}
              className={cn(
                "card flex items-center gap-3 p-3.5",
                active ? "border-lime/20" : "opacity-70",
              )}
            >
              <div
                className={cn(
                  "flex h-9 w-9 items-center justify-center rounded-lg border border-line bg-panel-2",
                  provider.tone,
                )}
              >
                <Icon size={16} />
              </div>
              <div className="min-w-0">
                <p className="truncate text-xs font-semibold text-mist">{provider.name}</p>
                <p className={cn("text-[9px] font-semibold", active ? "text-lime" : "text-faint")}>
                  {active ? "Actif au checkout" : "Non configuré"}
                </p>
              </div>
            </div>
          );
        })}
      </div>

      <div className="grid gap-5 xl:grid-cols-[1.45fr_1fr]">
        <div className="space-y-5">
          <section className="card p-5 sm:p-6">
            <div className="flex items-start justify-between gap-3">
              <div>
                <h2 className="flex items-center gap-2 text-sm font-bold text-mist">
                  <Wallet size={16} className="text-[#60a5fa]" /> PayPal Orders v2
                </h2>
                <p className="mt-1 text-xs leading-relaxed text-muted">
                  La capture est faite côté serveur. Le webhook vérifie la signature avant toute livraison.
                </p>
              </div>
              <span
                className={cn(
                  "badge",
                  store.paypal_configured
                    ? "border-lime/20 bg-lime/5 text-lime"
                    : "border-line bg-panel-2 text-faint",
                )}
              >
                {store.paypal_configured ? "configuré" : "inactif"}
              </span>
            </div>
            <div className="mt-4 grid gap-4 sm:grid-cols-2">
              <Field label="Client ID">
                <Input
                  value={form.paypal_client_id}
                  onChange={(event) =>
                    setForm((current) => ({ ...current, paypal_client_id: event.target.value }))
                  }
                  placeholder="AX..."
                />
              </Field>
              <Field label="Mode">
                <Select
                  value={form.paypal_mode}
                  onChange={(event) =>
                    setForm((current) => ({ ...current, paypal_mode: event.target.value }))
                  }
                >
                  <option value="live">Live</option>
                  <option value="sandbox">Sandbox</option>
                </Select>
              </Field>
              <Field label="Secret" hint="Chiffré AES-256-GCM. Laisser vide pour conserver.">
                <Input
                  type="password"
                  value={form.paypal_secret_key}
                  onChange={(event) =>
                    setForm((current) => ({ ...current, paypal_secret_key: event.target.value }))
                  }
                  placeholder={store.paypal_configured ? "•••••••• configuré" : "Secret PayPal"}
                />
              </Field>
              <Field label="Webhook ID">
                <Input
                  value={form.paypal_webhook_id}
                  onChange={(event) =>
                    setForm((current) => ({ ...current, paypal_webhook_id: event.target.value }))
                  }
                  placeholder="WH-..."
                />
              </Field>
            </div>
            <WebhookRow label="Webhook PayPal" url={webhooks.paypal} />
          </section>

          <section className="card p-5 sm:p-6">
            <div className="flex items-start justify-between gap-3">
              <div>
                <h2 className="flex items-center gap-2 text-sm font-bold text-mist">
                  <Landmark size={16} className="text-violet" /> Mollie
                </h2>
                <p className="mt-1 text-xs leading-relaxed text-muted">
                  Idéal pour l'Europe : iDEAL, Bancontact, cartes et wallets locaux.
                </p>
              </div>
              <span
                className={cn(
                  "badge",
                  store.mollie_configured
                    ? "border-lime/20 bg-lime/5 text-lime"
                    : "border-line bg-panel-2 text-faint",
                )}
              >
                {store.mollie_configured ? "configuré" : "inactif"}
              </span>
            </div>
            <div className="mt-4">
              <Field label="Clé API Mollie" hint="Chiffrée. Laisser vide pour conserver l'actuelle.">
                <Input
                  type="password"
                  value={form.mollie_api_key}
                  onChange={(event) =>
                    setForm((current) => ({ ...current, mollie_api_key: event.target.value }))
                  }
                  placeholder={store.mollie_configured ? "•••••••• configuré" : "live_..."}
                />
              </Field>
            </div>
            <WebhookRow label="Webhook Mollie" url={webhooks.mollie} />
          </section>

          <section className="card p-5 sm:p-6">
            <div className="flex items-start justify-between gap-3">
              <div>
                <h2 className="flex items-center gap-2 text-sm font-bold text-mist">
                  <Bitcoin size={16} className="text-amber" /> Coinbase Commerce
                </h2>
                <p className="mt-1 text-xs leading-relaxed text-muted">
                  Paiement crypto vérifié par signature HMAC du webhook.
                </p>
              </div>
              <span
                className={cn(
                  "badge",
                  store.coinbase_configured
                    ? "border-lime/20 bg-lime/5 text-lime"
                    : "border-line bg-panel-2 text-faint",
                )}
              >
                {store.coinbase_configured ? "configuré" : "inactif"}
              </span>
            </div>
            <div className="mt-4 grid gap-4 sm:grid-cols-2">
              <Field label="Clé API">
                <Input
                  type="password"
                  value={form.coinbase_api_key}
                  onChange={(event) =>
                    setForm((current) => ({ ...current, coinbase_api_key: event.target.value }))
                  }
                  placeholder={store.coinbase_configured ? "•••••••• configuré" : "Clé Coinbase"}
                />
              </Field>
              <Field label="Secret webhook">
                <Input
                  type="password"
                  value={form.coinbase_webhook_secret}
                  onChange={(event) =>
                    setForm((current) => ({
                      ...current,
                      coinbase_webhook_secret: event.target.value,
                    }))
                  }
                  placeholder={store.coinbase_configured ? "•••••••• configuré" : "Secret partagé"}
                />
              </Field>
            </div>
            <WebhookRow label="Webhook Coinbase" url={webhooks.coinbase} />
          </section>

          <section className="card p-5 sm:p-6">
            <h2 className="flex items-center gap-2 text-sm font-bold text-mist">
              <MessageSquare size={16} className="text-muted" /> Paiement manuel
            </h2>
            <p className="mt-1 text-xs text-muted">
              Instructions affichées sur la page de commande pour virement, crypto ou paiement direct.
            </p>
            <div className="mt-4">
              <Field label="Instructions">
                <Textarea
                  value={form.manual_instructions}
                  onChange={(event) =>
                    setForm((current) => ({ ...current, manual_instructions: event.target.value }))
                  }
                  className="min-h-28 font-mono text-[11.5px]"
                  placeholder={"Virement : FR76 ...\nBTC : bc1...\nPuis envoyez la preuve au support."}
                />
              </Field>
            </div>
          </section>
        </div>

        <div className="space-y-5">
          <section className="card p-5">
            <h2 className="flex items-center gap-2 text-sm font-bold text-mist">
              <Link2 size={16} className="text-neon" /> Endpoints webhook
            </h2>
            <p className="mt-1 text-xs leading-relaxed text-muted">
              Collez ces URLs dans chaque tableau de bord fournisseur. Elles sont propres à cette boutique.
            </p>
            <div className="mt-4 space-y-3">
              {Object.entries(webhooks).map(([provider, url]) => (
                <div key={provider}>
                  <div className="mb-1 flex items-center justify-between">
                    <p className="text-[10px] font-bold uppercase tracking-wider text-faint">
                      {provider}
                    </p>
                    <CopyButton compact value={url} />
                  </div>
                  <div className="overflow-hidden rounded-lg border border-line bg-ink/60 px-2.5 py-2">
                    <p className="truncate font-mono text-[9.5px] text-cyan-100/80">{url}</p>
                  </div>
                </div>
              ))}
            </div>
          </section>

          <section className="card p-5">
            <div className="flex items-start justify-between">
              <div>
                <h2 className="flex items-center gap-2 text-sm font-bold text-mist">
                  <BellRing size={16} className="text-violet" /> Alertes temps réel
                </h2>
                <p className="mt-1 text-xs leading-relaxed text-muted">
                  Discord et Telegram, envoyés à chaque commande payée et nouveau ticket.
                </p>
              </div>
              <Button
                size="sm"
                variant="secondary"
                onClick={() => testNotifications.mutate()}
                loading={testNotifications.isPending}
                disabled={!store.discord_configured && !store.telegram_configured}
              >
                <Send size={13} /> Tester
              </Button>
            </div>
            <div className="mt-4 space-y-4">
              <Field
                label="Webhook Discord"
                hint={store.discord_configured ? "Configuré. Laissez vide pour conserver." : undefined}
              >
                <Input
                  type="password"
                  value={form.discord_webhook_url}
                  onChange={(event) =>
                    setForm((current) => ({ ...current, discord_webhook_url: event.target.value }))
                  }
                  placeholder="https://discord.com/api/webhooks/..."
                />
              </Field>
              <Field label="Bot Telegram (optionnel)">
                <Input
                  type="password"
                  value={form.telegram_bot_token}
                  onChange={(event) =>
                    setForm((current) => ({ ...current, telegram_bot_token: event.target.value }))
                  }
                  placeholder={store.telegram_configured ? "•••••••• configuré" : "123456:ABC..."}
                />
              </Field>
              <Field label="Chat ID Telegram">
                <Input
                  value={form.telegram_chat_id}
                  onChange={(event) =>
                    setForm((current) => ({ ...current, telegram_chat_id: event.target.value }))
                  }
                  placeholder="-1001234567890"
                />
              </Field>
            </div>
          </section>

          <section className="card p-5">
            <h2 className="flex items-center gap-2 text-sm font-bold text-mist">
              <ShieldCheck size={16} className="text-lime" /> Sécurité des paiements
            </h2>
            <ul className="mt-3 space-y-2 text-[11px] leading-relaxed text-muted">
              {[
                "Webhooks signés et vérifiés côté serveur avant livraison.",
                "Montants et devises revérifiés contre la commande.",
                "Secrets chiffrés AES-256-GCM avec la master key.",
                "Aucune donnée de carte ne touche vos serveurs.",
                "Les paiements en double sont rejetés par référence.",
              ].map((item) => (
                <li key={item} className="flex gap-2">
                  <CheckCircle2 size={12} className="mt-0.5 shrink-0 text-lime" /> {item}
                </li>
              ))}
            </ul>
          </section>
        </div>
      </div>
    </div>
  );
}

function WebhookRow({ label, url }: { label: string; url: string }) {
  return (
    <div className="mt-3 flex items-center justify-between gap-2 rounded-lg border border-line bg-panel-2/30 px-3 py-2">
      <div className="min-w-0">
        <p className="text-[9px] font-bold uppercase tracking-wider text-faint">{label}</p>
        <p className="truncate font-mono text-[9.5px] text-muted">{url}</p>
      </div>
      <CopyButton compact value={url} />
    </div>
  );
}
