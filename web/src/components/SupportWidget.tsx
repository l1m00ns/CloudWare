import { useEffect, useRef, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { ArrowLeft, LifeBuoy, Loader2, MessageCircle, Send, X } from "lucide-react";
import { api, errorMessage } from "../lib/api";
import type { SupportMessage, SupportTicket } from "../lib/types";
import { Button, Field, Input, Textarea } from "./ui";
import { CaptchaWidget } from "./CaptchaWidget";
import { cn } from "../lib/utils";

type PublicTicket = {
  store: { name: string; slug: string; brand_color: string; support_email: string | null };
  ticket: SupportTicket;
  messages: SupportMessage[];
};

export function SupportWidget({
  slug,
  brandColor,
  captcha,
}: {
  slug: string;
  brandColor: string;
  captcha: { provider: string; site_key: string } | null;
}) {
  const [open, setOpen] = useState(false);
  const [token, setToken] = useState<string | null>(null);
  const [form, setForm] = useState({ email: "", name: "", subject: "", message: "" });
  const [captchaToken, setCaptchaToken] = useState<string | null>(null);
  const [reply, setReply] = useState("");
  const [replyCaptcha, setReplyCaptcha] = useState<string | null>(null);
  const [error, setError] = useState("");
  const endRef = useRef<HTMLDivElement>(null);
  const queryClient = useQueryClient();
  const storageKey = `cw_support_${slug}`;

  useEffect(() => {
    setToken(localStorage.getItem(storageKey));
  }, [storageKey]);

  const ticketQuery = useQuery({
    queryKey: ["public-ticket", slug, token],
    queryFn: () => api<PublicTicket>(`/public/support/${slug}/tickets/${token}`),
    enabled: open && Boolean(token),
    retry: false,
    refetchInterval: open && token ? 4000 : false,
  });

  useEffect(() => {
    if (ticketQuery.error) {
      localStorage.removeItem(storageKey);
      setToken(null);
    }
  }, [ticketQuery.error, storageKey]);

  useEffect(() => {
    if (open) endRef.current?.scrollIntoView({ behavior: "smooth" });
  }, [open, ticketQuery.data?.messages.length]);

  const createTicket = useMutation({
    mutationFn: () =>
      api<{ ticket: SupportTicket; token: string }>(`/public/support/${slug}/tickets`, {
        method: "POST",
        json: {
          email: form.email,
          name: form.name,
          subject: form.subject,
          message: form.message,
          captcha_token: captchaToken,
        },
      }),
    onSuccess: (data) => {
      localStorage.setItem(storageKey, data.token);
      setToken(data.token);
      setForm({ email: "", name: "", subject: "", message: "" });
      setCaptchaToken(null);
      setError("");
      queryClient.invalidateQueries({ queryKey: ["public-ticket", slug] });
    },
    onError: (cause) => setError(errorMessage(cause)),
  });

  const sendReply = useMutation({
    mutationFn: () =>
      api(`/public/support/${slug}/tickets/${token}`, {
        method: "POST",
        json: { body: reply, captcha_token: replyCaptcha },
      }),
    onSuccess: () => {
      setReply("");
      setReplyCaptcha(null);
      setError("");
      queryClient.invalidateQueries({ queryKey: ["public-ticket", slug, token] });
    },
    onError: (cause) => setError(errorMessage(cause)),
  });

  const thread = ticketQuery.data;
  const captchaEnabled = Boolean(captcha?.site_key && captcha.provider !== "none");

  return (
    <>
      <button
        onClick={() => setOpen((value) => !value)}
        className="fixed bottom-5 right-5 z-[60] flex h-12 w-12 items-center justify-center rounded-full border border-white/15 text-ink shadow-[0_12px_40px_rgba(0,0,0,0.45)] transition hover:scale-105"
        style={{ background: brandColor }}
        aria-label="Ouvrir le support"
      >
        {open ? <X size={20} /> : <MessageCircle size={20} />}
        {!open && (
          <span className="absolute -right-0.5 -top-0.5 h-3 w-3 rounded-full border-2 border-ink bg-lime" />
        )}
      </button>

      {open && (
        <div className="fixed bottom-20 right-4 z-[60] flex max-h-[min(620px,calc(100vh-110px))] w-[min(380px,calc(100vw-32px))] animate-pop flex-col overflow-hidden rounded-2xl border border-white/12 bg-[#080d18] shadow-[0_24px_80px_rgba(0,0,0,0.65)]">
          <header className="flex items-center gap-3 border-b border-white/10 px-4 py-3.5">
            <div
              className="flex h-9 w-9 items-center justify-center rounded-xl text-ink"
              style={{ background: brandColor }}
            >
              <LifeBuoy size={17} />
            </div>
            <div className="min-w-0 flex-1">
              <p className="text-xs font-bold text-mist">Support en direct</p>
              <p className="text-[10px] text-faint">
                {token ? "Votre ticket est suivi en temps réel" : "Réponse humaine, sans compte"}
              </p>
            </div>
            <span className="flex items-center gap-1 rounded-full border border-lime/20 bg-lime/5 px-2 py-0.5 text-[9px] font-semibold text-lime">
              <span className="h-1 w-1 rounded-full bg-lime" /> En ligne
            </span>
          </header>

          <div className="flex-1 overflow-y-auto p-4">
            {token ? (
              ticketQuery.isLoading ? (
                <div className="flex justify-center py-10">
                  <Loader2 size={20} className="animate-spin text-neon" />
                </div>
              ) : thread ? (
                <div className="space-y-3">
                  <div className="rounded-xl border border-line bg-panel-2/40 p-3">
                    <p className="text-[10px] font-bold uppercase tracking-wider text-faint">
                      Ticket · {thread.ticket.subject}
                    </p>
                    <p className="mt-1 text-[10px] text-muted">
                      {thread.ticket.status === "closed"
                        ? "Ce ticket est clôturé."
                        : "Un membre de l'équipe vous répond ici."}
                    </p>
                  </div>
                  {thread.messages.map((message) => {
                    const mine = message.author_type === "customer";
                    return (
                      <div key={message.id} className={cn("flex", mine ? "justify-end" : "justify-start")}>
                        <div
                          className={cn(
                            "max-w-[85%] rounded-2xl px-3.5 py-2.5",
                            mine
                              ? "rounded-br-sm text-ink"
                              : "rounded-bl-sm border border-white/10 bg-white/[0.04] text-mist",
                          )}
                          style={mine ? { background: brandColor } : undefined}
                        >
                          {!mine && (
                            <p className="mb-1 text-[9px] font-bold uppercase tracking-wider opacity-60">
                              {message.author_name || "Support"}
                            </p>
                          )}
                          <p className="whitespace-pre-wrap break-words text-[12px] leading-relaxed">
                            {message.body}
                          </p>
                          <p className={cn("mt-1 text-[8.5px]", mine ? "text-ink/60" : "text-faint")}>
                            {new Date(message.created_at).toLocaleTimeString("fr-FR", {
                              hour: "2-digit",
                              minute: "2-digit",
                            })}
                          </p>
                        </div>
                      </div>
                    );
                  })}
                  <div ref={endRef} />
                </div>
              ) : (
                <p className="py-8 text-center text-xs text-faint">Ticket introuvable.</p>
              )
            ) : (
              <div className="space-y-3">
                <div>
                  <p className="text-sm font-bold text-mist">Comment pouvons-nous aider ?</p>
                  <p className="mt-1 text-[11px] leading-relaxed text-muted">
                    Décrivez votre problème. Vous recevrez un lien privé pour suivre la réponse.
                  </p>
                </div>
                <Field label="E-mail">
                  <Input
                    type="email"
                    value={form.email}
                    onChange={(event) => setForm((current) => ({ ...current, email: event.target.value }))}
                    placeholder="vous@exemple.com"
                  />
                </Field>
                <Field label="Nom (optionnel)">
                  <Input
                    value={form.name}
                    onChange={(event) => setForm((current) => ({ ...current, name: event.target.value }))}
                    placeholder="Alex Martin"
                  />
                </Field>
                <Field label="Sujet">
                  <Input
                    value={form.subject}
                    onChange={(event) => setForm((current) => ({ ...current, subject: event.target.value }))}
                    placeholder="Problème avec ma licence"
                  />
                </Field>
                <Field label="Message">
                  <Textarea
                    value={form.message}
                    onChange={(event) => setForm((current) => ({ ...current, message: event.target.value }))}
                    placeholder="Décrivez ce qui se passe…"
                    className="min-h-24"
                  />
                </Field>
                <CaptchaWidget
                  provider={captcha?.provider ?? "none"}
                  siteKey={captcha?.site_key ?? ""}
                  onToken={setCaptchaToken}
                />
                {error && <p className="text-[11px] text-rose">{error}</p>}
                <Button
                  className="w-full"
                  size="sm"
                  disabled={
                    !form.email ||
                    form.subject.trim().length < 3 ||
                    form.message.trim().length < 5 ||
                    (captchaEnabled && !captchaToken)
                  }
                  loading={createTicket.isPending}
                  onClick={() => {
                    setError("");
                    createTicket.mutate();
                  }}
                >
                  <Send size={13} /> Envoyer au support
                </Button>
              </div>
            )}
          </div>

          {token && thread && (
            <div className="border-t border-white/10 p-3">
              {error && <p className="mb-2 text-[11px] text-rose">{error}</p>}
              <div className="flex items-end gap-2">
                <Textarea
                  value={reply}
                  onChange={(event) => setReply(event.target.value)}
                  placeholder="Écrire un message…"
                  className="min-h-10 max-h-28 flex-1 resize-none py-2 text-[12px]"
                  disabled={thread.ticket.status === "closed"}
                />
                <Button
                  size="sm"
                  onClick={() => {
                    setError("");
                    sendReply.mutate();
                  }}
                  loading={sendReply.isPending}
                  disabled={
                    !reply.trim() ||
                    thread.ticket.status === "closed" ||
                    (captchaEnabled && !replyCaptcha)
                  }
                >
                  <Send size={14} />
                </Button>
              </div>
              {captchaEnabled && reply.trim().length > 0 && (
                <CaptchaWidget
                  provider={captcha?.provider ?? "none"}
                  siteKey={captcha?.site_key ?? ""}
                  onToken={setReplyCaptcha}
                />
              )}
              <button
                onClick={() => {
                  localStorage.removeItem(storageKey);
                  setToken(null);
                  setReply("");
                }}
                className="mt-1 flex items-center gap-1 text-[9px] text-faint hover:text-mist"
              >
                <ArrowLeft size={9} /> Nouveau ticket
              </button>
            </div>
          )}
        </div>
      )}
    </>
  );
}
