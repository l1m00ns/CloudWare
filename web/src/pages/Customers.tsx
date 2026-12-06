import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Ban, Mail, Plus, Search, ShieldBan, Trash2, UserRound } from "lucide-react";
import { api, errorMessage } from "../lib/api";
import { date, initials, money } from "../lib/format";
import type { BlacklistEntry, Customer } from "../lib/types";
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
import { useToast } from "../lib/toast";

export function Customers() {
  const { store } = useWorkspace();
  const toast = useToast();
  const queryClient = useQueryClient();
  const [search, setSearch] = useState("");
  const [blacklistOpen, setBlacklistOpen] = useState(false);
  const [blacklistForm, setBlacklistForm] = useState({
    kind: "email",
    value: "",
    reason: "",
  });
  const [deleteEntry, setDeleteEntry] = useState<BlacklistEntry | null>(null);

  const customersQuery = useQuery({
    queryKey: ["customers", store.id],
    queryFn: () => api<{ customers: Customer[] }>(`/v1/stores/${store.id}/customers`),
  });

  const blacklistQuery = useQuery({
    queryKey: ["blacklist", store.id],
    queryFn: () => api<{ entries: BlacklistEntry[] }>(`/v1/stores/${store.id}/blacklist`),
  });

  const addMutation = useMutation({
    mutationFn: () =>
      api(`/v1/stores/${store.id}/blacklist`, {
        method: "POST",
        json: blacklistForm,
      }),
    onSuccess: () => {
      toast.success("Entrée ajoutée", "Le checkout bloquera désormais cette valeur.");
      setBlacklistOpen(false);
      setBlacklistForm({ kind: "email", value: "", reason: "" });
      queryClient.invalidateQueries({ queryKey: ["blacklist", store.id] });
    },
    onError: (cause) => toast.error("Ajout impossible", errorMessage(cause)),
  });

  const deleteMutation = useMutation({
    mutationFn: (id: string) =>
      api(`/v1/stores/${store.id}/blacklist/${id}`, { method: "DELETE" }),
    onSuccess: () => {
      toast.success("Entrée supprimée");
      setDeleteEntry(null);
      queryClient.invalidateQueries({ queryKey: ["blacklist", store.id] });
    },
    onError: (cause) => toast.error("Suppression impossible", errorMessage(cause)),
  });

  const customers = (customersQuery.data?.customers ?? []).filter((customer) =>
    `${customer.email} ${customer.name}`.toLowerCase().includes(search.toLowerCase()),
  );
  const entries = blacklistQuery.data?.entries ?? [];
  const totalRevenue = customers.reduce((sum, customer) => sum + customer.spent_cents, 0);

  return (
    <div className="animate-fade">
      <PageHeader
        eyebrow="Relations clients"
        title="Clients"
        description="Les clients sont agrégés depuis les commandes. Aucun compte séparé, aucune donnée revendue."
        actions={
          <Button variant="secondary" onClick={() => setBlacklistOpen(true)}>
            <ShieldBan size={15} /> Ajouter à la blacklist
          </Button>
        }
      />

      <div className="mb-5 grid gap-4 sm:grid-cols-3">
        {[
          ["Clients uniques", String(customers.length), "sur toutes les commandes"],
          [
            "Valeur client",
            money(totalRevenue, store.currency),
            "revenus cumulés",
          ],
          [
            "Panier moyen",
            customers.length
              ? money(Math.round(totalRevenue / Math.max(1, customers.reduce((sum, c) => sum + c.orders, 0))), store.currency)
              : "—",
            "par commande",
          ],
        ].map(([label, value, hint]) => (
          <div key={label} className="card p-5">
            <p className="text-[10px] font-semibold uppercase tracking-[0.15em] text-faint">{label}</p>
            <p className="mt-3 text-2xl font-bold text-mist">{value}</p>
            <p className="mt-1 text-[11px] text-muted">{hint}</p>
          </div>
        ))}
      </div>

      <div className="grid gap-5 xl:grid-cols-[1.6fr_1fr]">
        <section className="card overflow-hidden p-0">
          <div className="flex flex-col justify-between gap-3 border-b border-line-soft p-5 sm:flex-row sm:items-center">
            <div>
              <h2 className="text-sm font-bold text-mist">Vos clients</h2>
              <p className="mt-1 text-xs text-muted">Triés par dépense cumulée.</p>
            </div>
            <div className="relative sm:w-64">
              <Search size={14} className="pointer-events-none absolute left-3.5 top-1/2 -translate-y-1/2 text-faint" />
              <Input
                className="pl-9"
                placeholder="Rechercher…"
                value={search}
                onChange={(event) => setSearch(event.target.value)}
              />
            </div>
          </div>
          {customersQuery.isLoading ? (
            <div className="space-y-2 p-5">
              {[0, 1, 2].map((key) => (
                <div key={key} className="skeleton h-14 w-full" />
              ))}
            </div>
          ) : customers.length === 0 ? (
            <div className="p-5">
              <EmptyState
                title="Pas encore de client"
                description="Dès la première commande, vos clients apparaissent ici avec leur valeur à vie."
                icon={<UserRound size={19} />}
              />
            </div>
          ) : (
            <div className="table-wrap">
              <table className="table">
                <thead>
                  <tr>
                    <th>Client</th>
                    <th>Commandes</th>
                    <th>Dernier achat</th>
                    <th className="text-right">Dépensé</th>
                    <th />
                  </tr>
                </thead>
                <tbody>
                  {customers.map((customer) => (
                    <tr key={customer.email}>
                      <td>
                        <div className="flex items-center gap-3">
                          <div className="flex h-9 w-9 items-center justify-center rounded-full border border-line bg-panel-2 text-[10px] font-bold text-muted">
                            {initials(customer.name || customer.email)}
                          </div>
                          <div>
                            <p className="text-xs font-semibold text-mist">{customer.name || "—"}</p>
                            <p className="text-[10px] text-faint">{customer.email}</p>
                          </div>
                        </div>
                      </td>
                      <td className="text-xs text-muted">{customer.orders}</td>
                      <td className="text-[11px] text-faint">{date(customer.last_order)}</td>
                      <td className="text-right text-xs font-bold text-mist">
                        {money(customer.spent_cents, store.currency)}
                      </td>
                      <td className="text-right">
                        <CopyButton compact value={customer.email} />
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </section>

        <section className="card p-5">
          <div className="flex items-start justify-between">
            <div>
              <h2 className="flex items-center gap-2 text-sm font-bold text-mist">
                <Ban size={15} className="text-rose" /> Blacklist
              </h2>
              <p className="mt-1 text-xs leading-relaxed text-muted">
                Bloque e-mail, domaine, IP ou pays au checkout.
              </p>
            </div>
            <span className="badge border-line bg-panel-2 text-muted">{entries.length}</span>
          </div>

          {blacklistQuery.isLoading ? (
            <div className="mt-4 space-y-2">
              <div className="skeleton h-10 w-full" />
              <div className="skeleton h-10 w-full" />
            </div>
          ) : entries.length === 0 ? (
            <div className="mt-5 rounded-xl border border-dashed border-line p-4 text-center">
              <p className="text-xs text-muted">Aucune règle de blocage.</p>
              <button
                className="mt-2 text-[11px] font-semibold text-neon hover:text-cyan-200"
                onClick={() => setBlacklistOpen(true)}
              >
                Ajouter une première règle
              </button>
            </div>
          ) : (
            <div className="mt-4 space-y-2">
              {entries.map((entry) => (
                <div
                  key={entry.id}
                  className="flex items-start justify-between gap-3 rounded-xl border border-line bg-panel-2/40 p-3"
                >
                  <div className="min-w-0">
                    <div className="flex items-center gap-2">
                      <StatusBadge status="banned" />
                      <span className="text-[9px] uppercase tracking-wider text-faint">
                        {entry.kind === "ip" ? "ip · protégée" : entry.kind}
                      </span>
                    </div>
                    <p className="mt-1.5 truncate font-mono text-[11px] text-mist">
                      {entry.kind === "ip" && /^[a-f0-9]{64}$/i.test(entry.value)
                        ? `empreinte ${entry.value.slice(0, 12)}…`
                        : entry.value}
                    </p>
                    {entry.reason && <p className="mt-0.5 truncate text-[10px] text-faint">{entry.reason}</p>}
                  </div>
                  <button
                    className="rounded p-1.5 text-faint hover:bg-rose/10 hover:text-rose"
                    onClick={() => setDeleteEntry(entry)}
                    aria-label="Supprimer"
                  >
                    <Trash2 size={13} />
                  </button>
                </div>
              ))}
            </div>
          )}

          <div className="mt-5 rounded-xl border border-amber/20 bg-amber/5 p-3 text-[10px] leading-relaxed text-amber/90">
            Les adresses jetables connues sont déjà refusées. Les nouvelles règles IP
            sont stockées en HMAC-SHA256, jamais en clair. La vérification dépend du
            reverse proxy et de <span className="font-mono">CW_TRUST_PROXY</span>.
          </div>
        </section>
      </div>

      <Modal
        open={blacklistOpen}
        onClose={() => setBlacklistOpen(false)}
        title="Bloquer un client"
        description="La règle est appliquée avant la création de la commande."
        footer={
          <>
            <Button variant="ghost" onClick={() => setBlacklistOpen(false)}>
              Annuler
            </Button>
            <Button
              onClick={() => addMutation.mutate()}
              loading={addMutation.isPending}
              disabled={!blacklistForm.value.trim()}
            >
              <Plus size={14} /> Ajouter
            </Button>
          </>
        }
      >
        <div className="space-y-4">
          <Field label="Type">
            <Select
              value={blacklistForm.kind}
              onChange={(event) =>
                setBlacklistForm((current) => ({ ...current, kind: event.target.value }))
              }
            >
              <option value="email">Adresse e-mail</option>
              <option value="domain">Domaine e-mail</option>
              <option value="ip">Adresse IP</option>
              <option value="country">Pays</option>
            </Select>
          </Field>
          <Field label="Valeur">
            <Input
              value={blacklistForm.value}
              onChange={(event) =>
                setBlacklistForm((current) => ({ ...current, value: event.target.value }))
              }
              placeholder="spam@exemple.com"
            />
          </Field>
          <Field label="Raison (optionnel)">
            <Input
              value={blacklistForm.reason}
              onChange={(event) =>
                setBlacklistForm((current) => ({ ...current, reason: event.target.value }))
              }
              placeholder="Chargeback, fraude…"
            />
          </Field>
        </div>
      </Modal>

      <ConfirmModal
        open={Boolean(deleteEntry)}
        onClose={() => setDeleteEntry(null)}
        onConfirm={() => deleteEntry && deleteMutation.mutate(deleteEntry.id)}
        title="Supprimer cette règle ?"
        description={`${deleteEntry?.value ?? ""} ne sera plus bloqué au checkout.`}
        confirmLabel="Supprimer"
        loading={deleteMutation.isPending}
      />
    </div>
  );
}

export const CustomerIcons = { Mail };
