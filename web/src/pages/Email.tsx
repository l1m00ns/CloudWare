import { useEffect, useState } from "react";
import { useMutation, useQuery } from "@tanstack/react-query";
import {
  CheckCircle2,
  Inbox,
  Mail,
  RefreshCcw,
  Save,
  Send,
  Server,
  ShieldCheck,
} from "lucide-react";
import { api, errorMessage } from "../lib/api";
import type { EmailOutboxRow, Store } from "../lib/types";
import { useWorkspace } from "../lib/workspace";
import {
  Button,
  Field,
  Input,
  PageHeader,
  Select,
  StatusBadge,
} from "../components/ui";
import { useToast } from "../lib/toast";
import { date, relative } from "../lib/format";
import { cn } from "../lib/utils";

export function Email() {
  const { store, refreshStores } = useWorkspace();
  const toast = useToast();
  const [form, setForm] = useState({
    smtp_host: "",
    smtp_port: "587",
    smtp_username: "",
    smtp_password: "",
    smtp_from_email: "",
    smtp_from_name: "",
    smtp_security: "starttls",
    email_order_enabled: true,
    email_delivery_enabled: true,
  });
  const [recipient, setRecipient] = useState("");

  useEffect(() => {
    setForm({
      smtp_host: store.smtp_host ?? "",
      smtp_port: store.smtp_port ? String(store.smtp_port) : "587",
      smtp_username: store.smtp_username ?? "",
      smtp_password: "",
      smtp_from_email: store.smtp_from_email ?? "",
      smtp_from_name: store.smtp_from_name ?? "",
      smtp_security: store.smtp_security ?? "starttls",
      email_order_enabled: store.email_order_enabled ?? true,
      email_delivery_enabled: store.email_delivery_enabled ?? true,
    });
  }, [
    store.id,
    store.smtp_host,
    store.smtp_port,
    store.smtp_username,
    store.smtp_from_email,
    store.smtp_from_name,
    store.smtp_security,
    store.email_order_enabled,
    store.email_delivery_enabled,
  ]);

  const outboxQuery = useQuery({
    queryKey: ["email-outbox", store.id],
    queryFn: () =>
      api<{ messages: EmailOutboxRow[] }>(`/v1/stores/${store.id}/email/outbox`),
  });

  const save = useMutation({
    mutationFn: () => {
      const json: Record<string, unknown> = {
        smtp_host: form.smtp_host,
        smtp_port: Number(form.smtp_port || 0),
        smtp_username: form.smtp_username,
        smtp_from_email: form.smtp_from_email,
        smtp_from_name: form.smtp_from_name,
        smtp_security: form.smtp_security,
        email_order_enabled: form.email_order_enabled,
        email_delivery_enabled: form.email_delivery_enabled,
      };
      if (form.smtp_password.trim()) json.smtp_password = form.smtp_password.trim();
      return api<Store>(`/v1/stores/${store.id}`, { method: "PATCH", json });
    },
    onSuccess: async () => {
      setForm((current) => ({ ...current, smtp_password: "" }));
      await refreshStores();
      toast.success("SMTP enregistré", "Les prochains e-mails utiliseront cette configuration.");
    },
    onError: (cause) => toast.error("Enregistrement impossible", errorMessage(cause)),
  });

  const test = useMutation({
    mutationFn: () =>
      api<{ ok: boolean; message: string }>(`/v1/stores/${store.id}/email/test`, {
        method: "POST",
        json: { recipient: recipient || store.support_email || store.smtp_from_email || "" },
      }),
    onSuccess: () => {
      toast.success("E-mail de test envoyé", "Vérifiez la boîte de réception et les indésirables.");
      outboxQuery.refetch();
    },
    onError: (cause) => toast.error("Envoi impossible", errorMessage(cause)),
  });

  const messages = outboxQuery.data?.messages ?? [];

  return (
    <div className="animate-fade">
      <PageHeader
        eyebrow="E-mail"
        title="Un SMTP qui vous appartient"
        description="Reliez votre serveur SMTP, personnalisez l'expéditeur et suivez chaque envoi depuis une file chiffrée."
        actions={
          <Button onClick={() => save.mutate()} loading={save.isPending}>
            <Save size={15} /> Enregistrer
          </Button>
        }
      />

      <div className="grid gap-5 xl:grid-cols-[1.35fr_1fr]">
        <div className="space-y-5">
          <section className="card p-5 sm:p-6">
            <div className="flex items-start justify-between gap-3">
              <div>
                <h2 className="flex items-center gap-2 text-sm font-bold text-mist">
                  <Server size={16} className="text-neon" /> Serveur SMTP
                </h2>
                <p className="mt-1 text-xs leading-relaxed text-muted">
                  Compatible avec Postfix, Mailcow, Resend SMTP, Amazon SES, Brevo, OVH et tout serveur standard.
                </p>
              </div>
              <span
                className={cn(
                  "badge",
                  store.smtp_configured
                    ? "border-lime/20 bg-lime/5 text-lime"
                    : "border-line bg-panel-2 text-faint",
                )}
              >
                {store.smtp_configured ? "opérationnel" : "non configuré"}
              </span>
            </div>

            <div className="mt-5 grid gap-4 sm:grid-cols-2">
              <Field label="Hôte SMTP">
                <Input
                  value={form.smtp_host}
                  onChange={(event) =>
                    setForm((current) => ({ ...current, smtp_host: event.target.value }))
                  }
                  placeholder="smtp.mailcow.example"
                />
              </Field>
              <Field label="Port">
                <Input
                  type="number"
                  value={form.smtp_port}
                  onChange={(event) =>
                    setForm((current) => ({ ...current, smtp_port: event.target.value }))
                  }
                  placeholder="587"
                />
              </Field>
              <Field label="Sécurité">
                <Select
                  value={form.smtp_security}
                  onChange={(event) =>
                    setForm((current) => ({ ...current, smtp_security: event.target.value }))
                  }
                >
                  <option value="starttls">STARTTLS · port 587</option>
                  <option value="tls">TLS implicite · port 465</option>
                  <option value="none">Aucune · réseau privé uniquement</option>
                </Select>
              </Field>
              <Field label="Utilisateur">
                <Input
                  value={form.smtp_username}
                  onChange={(event) =>
                    setForm((current) => ({ ...current, smtp_username: event.target.value }))
                  }
                  placeholder="mailer@example.com"
                />
              </Field>
              <Field
                label="Mot de passe"
                className="sm:col-span-2"
                hint="Chiffré AES-256-GCM. Laisser vide pour conserver l'actuel."
              >
                <Input
                  type="password"
                  value={form.smtp_password}
                  onChange={(event) =>
                    setForm((current) => ({ ...current, smtp_password: event.target.value }))
                  }
                  placeholder={store.smtp_configured ? "•••••••• configuré" : "Mot de passe SMTP"}
                />
              </Field>
              <Field label="Expéditeur — e-mail">
                <Input
                  type="email"
                  value={form.smtp_from_email}
                  onChange={(event) =>
                    setForm((current) => ({ ...current, smtp_from_email: event.target.value }))
                  }
                  placeholder="boutique@example.com"
                />
              </Field>
              <Field label="Expéditeur — nom">
                <Input
                  value={form.smtp_from_name}
                  onChange={(event) =>
                    setForm((current) => ({ ...current, smtp_from_name: event.target.value }))
                  }
                  placeholder={store.name}
                />
              </Field>
            </div>

            <div className="mt-5 grid gap-2 sm:grid-cols-2">
              <Toggle
                label="E-mail de commande"
                description="Confirme la commande et le lien de suivi."
                checked={form.email_order_enabled}
                onChange={(value) =>
                  setForm((current) => ({ ...current, email_order_enabled: value }))
                }
              />
              <Toggle
                label="E-mail de livraison"
                description="Envoie les clés, fichiers et instructions."
                checked={form.email_delivery_enabled}
                onChange={(value) =>
                  setForm((current) => ({ ...current, email_delivery_enabled: value }))
                }
              />
            </div>
          </section>

          <section className="card p-5 sm:p-6">
            <h2 className="flex items-center gap-2 text-sm font-bold text-mist">
              <Send size={16} className="text-violet" /> Tester la configuration
            </h2>
            <p className="mt-1 text-xs text-muted">
              Enregistrez d'abord, puis envoyez un message réel. Un échec affiche l'erreur SMTP exacte.
            </p>
            <div className="mt-4 flex flex-col gap-3 sm:flex-row">
              <Input
                value={recipient}
                onChange={(event) => setRecipient(event.target.value)}
                placeholder={store.support_email || "vous@exemple.com"}
                className="flex-1"
              />
              <Button
                variant="secondary"
                onClick={() => test.mutate()}
                loading={test.isPending}
                disabled={!store.smtp_configured}
              >
                <Mail size={14} /> Envoyer un test
              </Button>
            </div>
            {!store.smtp_configured && (
              <p className="mt-2 text-[10px] text-amber">
                Ajoutez un hôte et un expéditeur, puis enregistrez pour activer l'envoi.
              </p>
            )}
          </section>
        </div>

        <div className="space-y-5">
          <section className="card p-5">
            <div className="flex items-center justify-between">
              <h2 className="flex items-center gap-2 text-sm font-bold text-mist">
                <Inbox size={16} className="text-neon" /> File d'envoi
              </h2>
              <Button
                size="sm"
                variant="ghost"
                onClick={() => outboxQuery.refetch()}
                loading={outboxQuery.isFetching}
              >
                <RefreshCcw size={13} />
              </Button>
            </div>
            <p className="mt-1 text-xs text-muted">
              Les 50 derniers messages. Le contenu est chiffré au repos.
            </p>
            <div className="mt-4 space-y-2">
              {outboxQuery.isLoading ? (
                <div className="skeleton h-24" />
              ) : messages.length === 0 ? (
                <p className="rounded-xl border border-dashed border-line py-10 text-center text-xs text-faint">
                  Aucun e-mail pour le moment.
                </p>
              ) : (
                messages.map((message) => (
                  <div
                    key={message.id}
                    className="rounded-xl border border-line bg-panel-2/30 p-3"
                  >
                    <div className="flex items-start justify-between gap-2">
                      <div className="min-w-0">
                        <p className="truncate text-xs font-semibold text-mist">{message.subject || "(sans sujet)"}</p>
                        <p className="truncate text-[10px] text-faint">{message.recipient}</p>
                      </div>
                      <StatusBadge status={message.status} />
                    </div>
                    <p className="mt-1.5 text-[9px] text-faint">
                      {message.kind} · {relative(message.created_at)}
                      {message.last_error ? ` · ${message.last_error.slice(0, 80)}` : ""}
                    </p>
                  </div>
                ))
              )}
            </div>
          </section>

          <section className="card p-5">
            <h2 className="flex items-center gap-2 text-sm font-bold text-mist">
              <ShieldCheck size={16} className="text-lime" /> Bonnes pratiques
            </h2>
            <ul className="mt-3 space-y-2 text-[11px] leading-relaxed text-muted">
              {[
                "Utilisez un sous-domaine dédié (mail.example.com) et SPF/DKIM/DMARC.",
                "STARTTLS sur 587, TLS implicite sur 465.",
                "Gardez un expéditeur aligné avec votre domaine vérifié.",
                "Surveillez la file : les échecs sont réessayés automatiquement.",
              ].map((line) => (
                <li key={line} className="flex gap-2">
                  <CheckCircle2 size={12} className="mt-0.5 shrink-0 text-lime" /> {line}
                </li>
              ))}
            </ul>
            <p className="mt-3 border-t border-line-soft pt-3 text-[10px] text-faint">
              Dernier e-mail :{" "}
              {messages[0] ? date(messages[0].created_at, true) : "aucun envoi enregistré"}
            </p>
          </section>
        </div>
      </div>
    </div>
  );
}

function Toggle({
  label,
  description,
  checked,
  onChange,
}: {
  label: string;
  description: string;
  checked: boolean;
  onChange: (value: boolean) => void;
}) {
  return (
    <button
      type="button"
      onClick={() => onChange(!checked)}
      className={cn(
        "flex items-start gap-3 rounded-xl border p-3 text-left transition",
        checked ? "border-lime/20 bg-lime/[0.03]" : "border-line bg-panel-2/20",
      )}
    >
      <span
        className={cn(
          "mt-0.5 flex h-4 w-4 items-center justify-center rounded border",
          checked ? "border-lime bg-lime text-ink" : "border-line text-transparent",
        )}
      >
        <CheckCircle2 size={11} />
      </span>
      <span>
        <span className="block text-xs font-semibold text-mist">{label}</span>
        <span className="mt-0.5 block text-[10px] leading-relaxed text-muted">{description}</span>
      </span>
    </button>
  );
}
