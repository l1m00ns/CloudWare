import { useEffect, useMemo, useRef, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  CheckCircle2,
  Clock,
  Inbox,
  LifeBuoy,
  Mail,
  MessageSquare,
  Search,
  Send,
  ShieldAlert,
  UserRound,
} from "lucide-react";
import { api, errorMessage } from "../lib/api";
import type { SupportMessage, SupportTicket } from "../lib/types";
import { useWorkspace } from "../lib/workspace";
import {
  Button,
  Field,
  Input,
  PageHeader,
  Select,
  StatusBadge,
  Textarea,
} from "../components/ui";
import { useToast } from "../lib/toast";
import { date, relative } from "../lib/format";
import { cn } from "../lib/utils";

type TicketList = {
  tickets: SupportTicket[];
  counts: { open: number; pending: number; closed: number };
};

type TicketDetail = { ticket: SupportTicket; messages: SupportMessage[] };

const FILTERS = [
  { value: "", label: "Tous" },
  { value: "open", label: "Ouverts" },
  { value: "pending", label: "En attente" },
  { value: "closed", label: "Fermés" },
];

const PRIORITY_TONE: Record<string, string> = {
  low: "text-faint",
  normal: "text-muted",
  high: "text-amber",
  urgent: "text-rose",
};

export function Support() {
  const { store } = useWorkspace();
  const toast = useToast();
  const queryClient = useQueryClient();
  const [status, setStatus] = useState("");
  const [search, setSearch] = useState("");
  const [selected, setSelected] = useState<string | null>(null);
  const [reply, setReply] = useState("");
  const endRef = useRef<HTMLDivElement>(null);

  const ticketsQuery = useQuery({
    queryKey: ["support", store.id, status, search],
    queryFn: () =>
      api<TicketList>(
        `/v1/stores/${store.id}/support?status=${encodeURIComponent(status)}&q=${encodeURIComponent(search)}`,
      ),
    refetchInterval: 8000,
  });

  const detailQuery = useQuery({
    queryKey: ["support-ticket", store.id, selected],
    queryFn: () =>
      api<TicketDetail>(`/v1/stores/${store.id}/support/${selected}`),
    enabled: Boolean(selected),
    refetchInterval: selected ? 4000 : false,
  });

  useEffect(() => {
    if (!selected && ticketsQuery.data?.tickets.length) {
      setSelected(ticketsQuery.data.tickets[0].id);
    }
  }, [selected, ticketsQuery.data?.tickets]);

  useEffect(() => {
    endRef.current?.scrollIntoView({ behavior: "smooth" });
  }, [detailQuery.data?.messages.length]);

  const replyMutation = useMutation({
    mutationFn: () =>
      api(`/v1/stores/${store.id}/support/${selected}/reply`, {
        method: "POST",
        json: { body: reply },
      }),
    onSuccess: () => {
      setReply("");
      queryClient.invalidateQueries({ queryKey: ["support-ticket", store.id, selected] });
      queryClient.invalidateQueries({ queryKey: ["support", store.id] });
      toast.success("Réponse envoyée", "Le client reçoit un e-mail et voit le message en direct.");
    },
    onError: (cause) => toast.error("Envoi impossible", errorMessage(cause)),
  });

  const updateMutation = useMutation({
    mutationFn: (payload: { status?: string; priority?: string }) =>
      api(`/v1/stores/${store.id}/support/${selected}`, {
        method: "PATCH",
        json: payload,
      }),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ["support-ticket", store.id, selected] });
      queryClient.invalidateQueries({ queryKey: ["support", store.id] });
    },
    onError: (cause) => toast.error("Mise à jour impossible", errorMessage(cause)),
  });

  const tickets = ticketsQuery.data?.tickets ?? [];
  const counts = ticketsQuery.data?.counts ?? { open: 0, pending: 0, closed: 0 };
  const detail = detailQuery.data;
  const activeTicket = detail?.ticket;

  const stats = useMemo(
    () => [
      { label: "Ouverts", value: counts.open, icon: Inbox, tone: "text-neon" },
      { label: "En attente", value: counts.pending, icon: Clock, tone: "text-amber" },
      { label: "Fermés", value: counts.closed, icon: CheckCircle2, tone: "text-lime" },
    ],
    [counts],
  );

  return (
    <div className="animate-fade">
      <PageHeader
        eyebrow="Support"
        title="Une boîte de réception humaine"
        description="Chaque ticket a un lien privé, une conversation en temps réel et une réponse e-mail automatique."
        actions={
          <a
            href={`/s/${store.slug}`}
            target="_blank"
            rel="noreferrer"
            className="btn btn-secondary btn-sm"
          >
            <LifeBuoy size={14} /> Tester le widget
          </a>
        }
      />

      <div className="mb-5 grid gap-3 sm:grid-cols-3">
        {stats.map(({ label, value, icon: Icon, tone }) => (
          <div key={label} className="card flex items-center gap-4 p-4">
            <div className={cn("flex h-10 w-10 items-center justify-center rounded-xl border border-line bg-panel-2", tone)}>
              <Icon size={17} />
            </div>
            <div>
              <p className="text-[10px] font-semibold uppercase tracking-wider text-faint">{label}</p>
              <p className="text-xl font-bold text-mist">{value}</p>
            </div>
          </div>
        ))}
      </div>

      <div className="card grid min-h-[620px] overflow-hidden p-0 xl:grid-cols-[340px_1fr]">
        <aside className="border-b border-line-soft xl:border-b-0 xl:border-r">
          <div className="border-b border-line-soft p-3.5">
            <div className="relative">
              <Search size={13} className="absolute left-3 top-1/2 -translate-y-1/2 text-faint" />
              <Input
                value={search}
                onChange={(event) => setSearch(event.target.value)}
                placeholder="Rechercher un client, un sujet…"
                className="pl-8"
              />
            </div>
            <div className="mt-2.5 flex gap-1">
              {FILTERS.map((filter) => (
                <button
                  key={filter.value}
                  onClick={() => setStatus(filter.value)}
                  className={cn(
                    "flex-1 rounded-lg px-2 py-1.5 text-[10px] font-semibold transition",
                    status === filter.value
                      ? "bg-neon/10 text-neon"
                      : "text-muted hover:bg-panel-2 hover:text-mist",
                  )}
                >
                  {filter.label}
                </button>
              ))}
            </div>
          </div>

          <div className="max-h-[520px] overflow-y-auto">
            {ticketsQuery.isLoading ? (
              <div className="space-y-2 p-3">
                {[0, 1, 2].map((index) => (
                  <div key={index} className="skeleton h-20" />
                ))}
              </div>
            ) : tickets.length === 0 ? (
              <div className="px-4 py-16 text-center">
                <Inbox size={24} className="mx-auto text-faint" />
                <p className="mt-3 text-xs font-semibold text-mist">Aucun ticket</p>
                <p className="mt-1 text-[10px] text-faint">Les demandes du widget apparaissent ici.</p>
              </div>
            ) : (
              tickets.map((ticket) => (
                <button
                  key={ticket.id}
                  onClick={() => setSelected(ticket.id)}
                  className={cn(
                    "w-full border-b border-line-soft px-4 py-3 text-left transition",
                    selected === ticket.id
                      ? "bg-neon/[0.05] shadow-[inset_2px_0_0_#22d3ee]"
                      : "hover:bg-panel-2/40",
                  )}
                >
                  <div className="flex items-start justify-between gap-2">
                    <p className="truncate text-xs font-semibold text-mist">{ticket.subject}</p>
                    <span className={cn("shrink-0 text-[9px] font-bold uppercase", PRIORITY_TONE[ticket.priority])}>
                      {ticket.priority}
                    </span>
                  </div>
                  <p className="mt-1 truncate text-[10px] text-muted">
                    {ticket.name || ticket.email}
                  </p>
                  <p className="mt-1 line-clamp-2 text-[10px] leading-relaxed text-faint">
                    {ticket.last_message || "Nouveau ticket"}
                  </p>
                  <div className="mt-2 flex items-center justify-between">
                    <StatusBadge status={ticket.status} />
                    <span className="text-[9px] text-faint">{relative(ticket.last_message_at)}</span>
                  </div>
                </button>
              ))
            )}
          </div>
        </aside>

        <section className="flex min-h-[620px] flex-col">
          {!selected || !activeTicket ? (
            <div className="flex flex-1 flex-col items-center justify-center px-6 text-center">
              <MessageSquare size={30} className="text-faint" />
              <h3 className="mt-3 text-sm font-bold text-mist">Sélectionnez une conversation</h3>
              <p className="mt-1 max-w-sm text-xs leading-relaxed text-muted">
                Les tickets sont triés par priorité puis par dernier message. La conversation se
                rafraîchit toutes les 4 secondes.
              </p>
            </div>
          ) : (
            <>
              <header className="flex flex-wrap items-start justify-between gap-3 border-b border-line-soft p-4">
                <div className="min-w-0">
                  <div className="flex flex-wrap items-center gap-2">
                    <h2 className="text-sm font-bold text-mist">{activeTicket.subject}</h2>
                    <StatusBadge status={activeTicket.status} />
                    <span className={cn("text-[9px] font-bold uppercase", PRIORITY_TONE[activeTicket.priority])}>
                      {activeTicket.priority}
                    </span>
                  </div>
                  <p className="mt-1 flex flex-wrap items-center gap-x-3 gap-y-1 text-[10px] text-faint">
                    <span className="flex items-center gap-1">
                      <UserRound size={10} /> {activeTicket.name || "Client"}
                    </span>
                    <span className="flex items-center gap-1">
                      <Mail size={10} /> {activeTicket.email}
                    </span>
                    <span>créé {date(activeTicket.created_at, true)}</span>
                  </p>
                </div>
                <div className="flex items-center gap-2">
                  <Select
                    value={activeTicket.status}
                    onChange={(event) => updateMutation.mutate({ status: event.target.value })}
                    className="h-8 w-28 text-[11px]"
                  >
                    <option value="open">Ouvert</option>
                    <option value="pending">En attente</option>
                    <option value="closed">Fermé</option>
                  </Select>
                  <Select
                    value={activeTicket.priority}
                    onChange={(event) => updateMutation.mutate({ priority: event.target.value })}
                    className="h-8 w-28 text-[11px]"
                  >
                    <option value="low">Basse</option>
                    <option value="normal">Normale</option>
                    <option value="high">Haute</option>
                    <option value="urgent">Urgente</option>
                  </Select>
                </div>
              </header>

              <div className="flex-1 space-y-4 overflow-y-auto p-5">
                {(detail?.messages ?? []).map((message) => {
                  const staff = message.author_type === "owner" || message.author_type === "staff";
                  return (
                    <div key={message.id} className={cn("flex", staff ? "justify-end" : "justify-start")}>
                      <div
                        className={cn(
                          "max-w-[78%] rounded-2xl px-4 py-3",
                          staff
                            ? "rounded-br-sm border border-neon/20 bg-neon/[0.06]"
                            : "rounded-bl-sm border border-line bg-panel-2/40",
                        )}
                      >
                        <p className="mb-1 text-[9px] font-bold uppercase tracking-wider text-faint">
                          {staff ? "Vous" : message.author_name || "Client"} ·{" "}
                          {new Date(message.created_at).toLocaleString("fr-FR", {
                            day: "2-digit",
                            month: "short",
                            hour: "2-digit",
                            minute: "2-digit",
                          })}
                        </p>
                        <p className="whitespace-pre-wrap break-words text-xs leading-relaxed text-mist">
                          {message.body}
                        </p>
                      </div>
                    </div>
                  );
                })}
                <div ref={endRef} />
              </div>

              <div className="border-t border-line-soft p-4">
                {activeTicket.status === "closed" ? (
                  <div className="flex items-center justify-between gap-3 rounded-xl border border-line bg-panel-2/30 px-3 py-2.5">
                    <p className="text-[11px] text-muted">Ce ticket est clôturé.</p>
                    <Button
                      size="sm"
                      variant="secondary"
                      onClick={() => updateMutation.mutate({ status: "open" })}
                    >
                      Réouvrir
                    </Button>
                  </div>
                ) : (
                  <>
                    <Field label="Réponse au client" hint="Envoyée par e-mail et visible instantanément dans le widget.">
                      <Textarea
                        value={reply}
                        onChange={(event) => setReply(event.target.value)}
                        placeholder="Bonjour, merci pour votre message…"
                        className="min-h-24"
                      />
                    </Field>
                    <div className="mt-2 flex items-center justify-between gap-2">
                      <p className="flex items-center gap-1 text-[9px] text-faint">
                        <ShieldAlert size={10} /> La réponse passe par votre SMTP.
                      </p>
                      <Button
                        size="sm"
                        onClick={() => replyMutation.mutate()}
                        loading={replyMutation.isPending}
                        disabled={!reply.trim()}
                      >
                        <Send size={13} /> Envoyer
                      </Button>
                    </div>
                  </>
                )}
              </div>
            </>
          )}
        </section>
      </div>
    </div>
  );
}
