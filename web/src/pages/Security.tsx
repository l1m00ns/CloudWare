import { useEffect, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  Activity,
  CheckCircle2,
  Database,
  EyeOff,
  Fingerprint,
  KeyRound,
  Lock,
  LogOut,
  Monitor,
  Save,
  Shield,
  ShieldAlert,
  ShieldCheck,
  Smartphone,
} from "lucide-react";
import { api, errorMessage } from "../lib/api";
import type { AuditLog, SessionRow, Store } from "../lib/types";
import { useWorkspace } from "../lib/workspace";
import { useAuth } from "../lib/auth";
import {
  Alert,
  Button,
  Field,
  Input,
  PageHeader,
  Select,
} from "../components/ui";
import { useToast } from "../lib/toast";
import { date, relative } from "../lib/format";
import { cn } from "../lib/utils";

export function Security() {
  const { store, refreshStores } = useWorkspace();
  const { session } = useAuth();
  const toast = useToast();
  const queryClient = useQueryClient();
  const [captcha, setCaptcha] = useState({
    captcha_provider: "none",
    captcha_site_key: "",
    captcha_secret: "",
  });
  const [passwords, setPasswords] = useState({ current_password: "", new_password: "", confirm: "" });

  useEffect(() => {
    setCaptcha({
      captcha_provider: store.captcha_provider ?? "none",
      captcha_site_key: store.captcha_site_key ?? "",
      captcha_secret: "",
    });
  }, [store.captcha_provider, store.captcha_site_key]);

  const sessionsQuery = useQuery({
    queryKey: ["sessions"],
    queryFn: () => api<{ sessions: SessionRow[] }>("/v1/auth/sessions"),
  });

  const auditQuery = useQuery({
    queryKey: ["audit", store.id],
    queryFn: () => api<{ logs: AuditLog[] }>(`/v1/stores/${store.id}/audit?limit=80`),
  });

  const saveCaptcha = useMutation({
    mutationFn: () => {
      const json: Record<string, unknown> = {
        captcha_provider: captcha.captcha_provider,
        captcha_site_key: captcha.captcha_site_key,
      };
      if (captcha.captcha_secret.trim()) json.captcha_secret = captcha.captcha_secret.trim();
      return api<Store>(`/v1/stores/${store.id}`, { method: "PATCH", json });
    },
    onSuccess: async () => {
      setCaptcha((current) => ({ ...current, captcha_secret: "" }));
      await refreshStores();
      toast.success("Captcha enregistré", "La vérification s'applique au checkout et au support.");
    },
    onError: (cause) => toast.error("Enregistrement impossible", errorMessage(cause)),
  });

  const revokeSession = useMutation({
    mutationFn: (id: string) => api(`/v1/auth/sessions/${id}`, { method: "DELETE" }),
    onSuccess: () => {
      sessionsQuery.refetch();
      toast.success("Session révoquée");
    },
    onError: (cause) => toast.error("Révocation impossible", errorMessage(cause)),
  });

  const revokeOthers = useMutation({
    mutationFn: () => api<{ revoked: number }>("/v1/auth/sessions", { method: "DELETE" }),
    onSuccess: (data) => {
      sessionsQuery.refetch();
      toast.success(`${data.revoked} session(s) révoquée(s)`);
    },
    onError: (cause) => toast.error("Révocation impossible", errorMessage(cause)),
  });

  const changePassword = useMutation({
    mutationFn: () => {
      if (passwords.new_password !== passwords.confirm) {
        throw new Error("Les deux mots de passe ne correspondent pas.");
      }
      return api("/v1/auth/password", {
        method: "POST",
        json: {
          current_password: passwords.current_password,
          new_password: passwords.new_password,
        },
      });
    },
    onSuccess: () => {
      setPasswords({ current_password: "", new_password: "", confirm: "" });
      sessionsQuery.refetch();
      toast.success("Mot de passe modifié", "Les autres sessions ont été déconnectées.");
    },
    onError: (cause) => toast.error("Modification impossible", errorMessage(cause)),
  });

  const sessions = sessionsQuery.data?.sessions ?? [];
  const logs = auditQuery.data?.logs ?? [];
  const checks = [
    { label: "Captcha actif", ok: Boolean(store.captcha_configured) },
    { label: "SMTP personnalisé", ok: Boolean(store.smtp_configured) },
    { label: "Paiement chiffré", ok: Boolean(store.stripe_configured || store.paypal_configured || store.mollie_configured || store.coinbase_configured) },
    { label: "Support sécurisé", ok: Boolean(store.support_widget_enabled) },
    { label: "Sessions révocables", ok: sessions.length > 0 },
    { label: "Audit activé", ok: logs.length > 0 },
  ];
  const score = Math.round((checks.filter((check) => check.ok).length / checks.length) * 100);
  const captchaEnabled = captcha.captcha_provider !== "none";

  return (
    <div className="animate-fade">
      <PageHeader
        eyebrow="Sécurité"
        title="Chaque accès est vérifié, chaque action tracée"
        description="Captcha anti-bot, sessions révocables, mot de passe fort, journal d'audit local et zéro télémétrie."
        actions={
          <span className="flex items-center gap-2 rounded-full border border-lime/20 bg-lime/5 px-3 py-1.5 text-[11px] font-semibold text-lime">
            <ShieldCheck size={14} /> Score {score}/100
          </span>
        }
      />

      <div className="mb-5 grid gap-3 sm:grid-cols-2 xl:grid-cols-3">
        {checks.map((check) => (
          <div key={check.label} className="card flex items-center gap-3 p-3.5">
            <span
              className={cn(
                "flex h-8 w-8 items-center justify-center rounded-lg border",
                check.ok
                  ? "border-lime/20 bg-lime/5 text-lime"
                  : "border-amber/20 bg-amber/5 text-amber",
              )}
            >
              {check.ok ? <CheckCircle2 size={15} /> : <ShieldAlert size={15} />}
            </span>
            <div>
              <p className="text-xs font-semibold text-mist">{check.label}</p>
              <p className={cn("text-[9px] font-semibold uppercase", check.ok ? "text-lime" : "text-amber")}>
                {check.ok ? "actif" : "à configurer"}
              </p>
            </div>
          </div>
        ))}
      </div>

      <section className="card mb-5 p-5 sm:p-6">
        <div className="flex items-start gap-3">
          <span className="flex h-9 w-9 shrink-0 items-center justify-center rounded-lg border border-violet/20 bg-violet/10 text-violet">
            <EyeOff size={16} />
          </span>
          <div>
            <h2 className="text-sm font-bold text-mist">Confidentialité par conception</h2>
            <p className="mt-1 max-w-3xl text-xs leading-relaxed text-muted">
              Tout reste dans votre base SQLite et votre dossier <code className="text-cyan-200">data/</code>.
              Aucun tracker, aucune télémétrie, aucune requête vers un service CloudWare.
            </p>
          </div>
        </div>
        <div className="mt-4 grid gap-3 md:grid-cols-3">
          <div className="rounded-xl border border-line bg-panel-2/40 p-3.5">
            <Database size={15} className="text-neon" />
            <p className="mt-2 text-xs font-semibold text-mist">Collecte locale complète</p>
            <p className="mt-1 text-[10px] leading-relaxed text-muted">
              Vues, checkout, commandes, licences et audit sont agrégés localement. Aucun cookie marketing.
            </p>
          </div>
          <div className="rounded-xl border border-line bg-panel-2/40 p-3.5">
            <Fingerprint size={15} className="text-violet" />
            <p className="mt-2 text-xs font-semibold text-mist">IP jamais stockée en clair</p>
            <p className="mt-1 text-[10px] leading-relaxed text-muted">
              Les adresses sont hachées en HMAC-SHA256 avec un secret dérivé de votre clé maîtresse. Pour une rétention
              nulle, <code className="text-cyan-200">CW_STORE_IP_HASHES=false</code> ne conserve aucune empreinte.
            </p>
          </div>
          <div className="rounded-xl border border-line bg-panel-2/40 p-3.5">
            <ShieldCheck size={15} className="text-lime" />
            <p className="mt-2 text-xs font-semibold text-mist">Fournisseurs tiers</p>
            <p className="mt-1 text-[10px] leading-relaxed text-muted">
              L'IP n'est pas envoyée au captcha par défaut. Les paiements et l'e-mail ne sortent que vers les prestataires
              que vous activez explicitement.
            </p>
          </div>
        </div>
      </section>

      <div className="grid gap-5 xl:grid-cols-[1.35fr_1fr]">
        <div className="space-y-5">
          <section className="card p-5 sm:p-6">
            <div className="flex items-start justify-between gap-3">
              <div>
                <h2 className="flex items-center gap-2 text-sm font-bold text-mist">
                  <Fingerprint size={16} className="text-neon" /> Captcha anti-bot
                </h2>
                <p className="mt-1 text-xs leading-relaxed text-muted">
                  Turnstile (Cloudflare) ou hCaptcha, vérifié côté serveur. L'IP du visiteur
                  n'est pas transmise au fournisseur par défaut (option globale CW_CAPTCHA_SEND_IP).
                  S'applique au checkout, au support et aux réponses publiques.
                </p>
              </div>
              <span
                className={cn(
                  "badge",
                  store.captcha_configured
                    ? "border-lime/20 bg-lime/5 text-lime"
                    : "border-line bg-panel-2 text-faint",
                )}
              >
                {store.captcha_configured ? "actif" : "inactif"}
              </span>
            </div>

            <div className="mt-5 grid gap-4 sm:grid-cols-2">
              <Field label="Fournisseur">
                <Select
                  value={captcha.captcha_provider}
                  onChange={(event) =>
                    setCaptcha((current) => ({ ...current, captcha_provider: event.target.value }))
                  }
                >
                  <option value="none">Désactivé</option>
                  <option value="turnstile">Cloudflare Turnstile</option>
                  <option value="hcaptcha">hCaptcha</option>
                </Select>
              </Field>
              <Field label="Site key">
                <Input
                  value={captcha.captcha_site_key}
                  onChange={(event) =>
                    setCaptcha((current) => ({ ...current, captcha_site_key: event.target.value }))
                  }
                  placeholder="0x4AAAAAAA..."
                />
              </Field>
              <Field
                label="Secret key"
                className="sm:col-span-2"
                hint="Chiffré AES-256-GCM. Laisser vide pour conserver."
              >
                <Input
                  type="password"
                  value={captcha.captcha_secret}
                  onChange={(event) =>
                    setCaptcha((current) => ({ ...current, captcha_secret: event.target.value }))
                  }
                  placeholder={store.captcha_configured ? "•••••••• configuré" : "Secret du fournisseur"}
                />
              </Field>
            </div>
            {captchaEnabled && !captcha.captcha_site_key && (
              <p className="mt-3 text-[10px] text-amber">
                Une site key est obligatoire pour activer la vérification.
              </p>
            )}
            <div className="mt-4 flex justify-end">
              <Button onClick={() => saveCaptcha.mutate()} loading={saveCaptcha.isPending}>
                <Save size={14} /> Enregistrer le captcha
              </Button>
            </div>
          </section>

          <section className="card p-5 sm:p-6">
            <h2 className="flex items-center gap-2 text-sm font-bold text-mist">
              <Activity size={16} className="text-violet" /> Journal d'audit
            </h2>
            <p className="mt-1 text-xs text-muted">
              Les 80 dernières actions sensibles de cette boutique, avec acteur, cible et horodatage.
            </p>
            <div className="mt-4 max-h-[360px] overflow-y-auto">
              {auditQuery.isLoading ? (
                <div className="skeleton h-40" />
              ) : logs.length === 0 ? (
                <p className="rounded-xl border border-dashed border-line py-10 text-center text-xs text-faint">
                  Aucune action enregistrée.
                </p>
              ) : (
                <div className="space-y-1">
                  {logs.map((log) => (
                    <div
                      key={log.id}
                      className="flex items-start gap-3 rounded-lg px-2 py-2 hover:bg-panel-2/40"
                    >
                      <span className="mt-1 h-1.5 w-1.5 shrink-0 rounded-full bg-neon/60" />
                      <div className="min-w-0 flex-1">
                        <div className="flex items-center justify-between gap-2">
                          <p className="truncate font-mono text-[10.5px] text-mist">{log.action}</p>
                          <span className="shrink-0 text-[9px] text-faint">
                            {relative(log.created_at)}
                          </span>
                        </div>
                        <p className="truncate text-[10px] text-faint">
                          {log.actor_type} · {log.target || "—"}
                          {log.ip_hash ? ` · ip ${log.ip_hash.slice(0, 10)}` : ""}
                        </p>
                      </div>
                    </div>
                  ))}
                </div>
              )}
            </div>
          </section>
        </div>

        <div className="space-y-5">
          <section className="card p-5">
            <div className="flex items-center justify-between gap-3">
              <div>
                <h2 className="flex items-center gap-2 text-sm font-bold text-mist">
                  <Monitor size={16} className="text-neon" /> Sessions actives
                </h2>
                <p className="mt-1 text-[11px] text-muted">
                  {sessions.length} session{sessions.length > 1 ? "s" : ""} pour {session?.user.email}.
                </p>
              </div>
              <Button
                size="sm"
                variant="secondary"
                onClick={() => revokeOthers.mutate()}
                loading={revokeOthers.isPending}
                disabled={sessions.length <= 1}
              >
                <LogOut size={13} /> Autres
              </Button>
            </div>
            <div className="mt-4 space-y-2">
              {sessionsQuery.isLoading ? (
                <div className="skeleton h-24" />
              ) : (
                sessions.map((entry) => (
                  <div
                    key={entry.id}
                    className="flex items-start gap-2.5 rounded-xl border border-line bg-panel-2/30 p-3"
                  >
                    <span className="mt-0.5 text-faint">
                      {/mobile|android|iphone/i.test(entry.user_agent ?? "") ? (
                        <Smartphone size={15} />
                      ) : (
                        <Monitor size={15} />
                      )}
                    </span>
                    <div className="min-w-0 flex-1">
                      <p className="truncate text-[11px] font-semibold text-mist">
                        {entry.current ? "Cet appareil" : "Autre appareil"}
                      </p>
                      <p className="truncate text-[9px] text-faint">
                        {entry.user_agent?.slice(0, 60) || "Client inconnu"}
                      </p>
                      <p className="mt-0.5 text-[9px] text-faint">
                        depuis {relative(entry.created_at)} · expire {date(entry.expires_at)}
                      </p>
                    </div>
                    {!entry.current && (
                      <button
                        onClick={() => revokeSession.mutate(entry.id)}
                        className="rounded p-1 text-faint hover:bg-rose/10 hover:text-rose"
                        title="Révoquer"
                      >
                        <LogOut size={13} />
                      </button>
                    )}
                  </div>
                ))
              )}
            </div>
          </section>

          <section className="card p-5">
            <h2 className="flex items-center gap-2 text-sm font-bold text-mist">
              <KeyRound size={16} className="text-amber" /> Mot de passe
            </h2>
            <p className="mt-1 text-[11px] leading-relaxed text-muted">
              Le changement déconnecte toutes les autres sessions. 12 caractères minimum.
            </p>
            <div className="mt-3 space-y-3">
              <Field label="Mot de passe actuel">
                <Input
                  type="password"
                  value={passwords.current_password}
                  onChange={(event) =>
                    setPasswords((current) => ({ ...current, current_password: event.target.value }))
                  }
                  autoComplete="current-password"
                />
              </Field>
              <Field label="Nouveau mot de passe">
                <Input
                  type="password"
                  value={passwords.new_password}
                  onChange={(event) =>
                    setPasswords((current) => ({ ...current, new_password: event.target.value }))
                  }
                  autoComplete="new-password"
                />
              </Field>
              <Field label="Confirmer">
                <Input
                  type="password"
                  value={passwords.confirm}
                  onChange={(event) =>
                    setPasswords((current) => ({ ...current, confirm: event.target.value }))
                  }
                  autoComplete="new-password"
                />
              </Field>
              <Button
                className="w-full"
                variant="secondary"
                onClick={() => changePassword.mutate()}
                loading={changePassword.isPending}
                disabled={!passwords.current_password || passwords.new_password.length < 12}
              >
                <Lock size={14} /> Mettre à jour
              </Button>
            </div>
          </section>

          <Alert tone="info">
            <strong>Défense en profondeur.</strong> Cookies HttpOnly + SameSite, CSRF sur chaque
                                mutation, rate limiting par IP en mémoire, hash Argon2id et secrets chiffrés. Placez CloudWare
            derrière HTTPS et un reverse proxy.
          </Alert>
        </div>
      </div>
    </div>
  );
}

export const SecurityIcons = { Shield, ShieldCheck };
