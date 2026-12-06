import { useEffect, useState } from "react";
import { Link, useNavigate } from "react-router-dom";
import { ArrowRight, Check, ShieldCheck, Store, UserRound } from "lucide-react";
import { AuthShell } from "../components/AuthShell";
import { Button, Field, Input } from "../components/ui";
import { errorMessage } from "../lib/api";
import { useAuth } from "../lib/auth";

export function Setup() {
  const { setup, setupNeeded, session, loading: authLoading, version } = useAuth();
  const navigate = useNavigate();
  const [form, setForm] = useState({
    name: "",
    email: "",
    password: "",
    confirm: "",
    store_name: "",
  });
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState("");

  useEffect(() => {
    if (!authLoading && !setupNeeded) {
      if (session) navigate("/app", { replace: true });
    }
  }, [authLoading, setupNeeded, session, navigate]);

  function update(key: keyof typeof form, value: string) {
    setForm((current) => ({ ...current, [key]: value }));
  }

  async function submit(event: React.FormEvent) {
    event.preventDefault();
    setError("");
    if (form.password !== form.confirm) {
      setError("Les mots de passe ne correspondent pas.");
      return;
    }
    setLoading(true);
    try {
      await setup({
        name: form.name.trim(),
        email: form.email.trim(),
        password: form.password,
        store_name: form.store_name.trim() || "Ma boutique",
      });
      navigate("/app", { replace: true });
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      setLoading(false);
    }
  }

  if (!authLoading && !setupNeeded && !session) {
    return (
      <AuthShell>
        <div className="card p-7 text-center animate-rise">
          <div className="mx-auto flex h-12 w-12 items-center justify-center rounded-2xl bg-lime/10 text-lime">
            <Check size={22} />
          </div>
          <h1 className="mt-4 text-xl font-bold text-mist">Instance déjà configurée</h1>
          <p className="mt-2 text-sm text-muted">
            Un propriétaire existe déjà. Connectez-vous pour accéder à la console.
          </p>
          <Link to="/login" className="btn btn-primary mt-6 w-full">
            Se connecter <ArrowRight size={15} />
          </Link>
        </div>
      </AuthShell>
    );
  }

  return (
    <AuthShell>
      <div className="animate-rise">
        <span className="eyebrow">
          <ShieldCheck size={12} />
          Première initialisation{version ? ` · v${version}` : ""}
        </span>
        <h1 className="mt-5 text-2xl font-bold tracking-tight text-mist">
          Votre instance, votre contrôle.
        </h1>
        <p className="mt-2 text-sm leading-relaxed text-muted">
          Créez le compte propriétaire. Aucune inscription distante, aucune
          télémétrie : tout reste sur ce serveur.
        </p>

        <form onSubmit={submit} className="mt-7 space-y-4">
          <div className="grid gap-4 sm:grid-cols-2">
            <Field label="Votre nom">
              <div className="relative">
                <UserRound size={14} className="pointer-events-none absolute left-3.5 top-1/2 -translate-y-1/2 text-faint" />
                <Input
                  className="pl-9"
                  value={form.name}
                  onChange={(event) => update("name", event.target.value)}
                  placeholder="Nova Seller"
                  required
                />
              </div>
            </Field>
            <Field label="Nom de la boutique">
              <div className="relative">
                <Store size={14} className="pointer-events-none absolute left-3.5 top-1/2 -translate-y-1/2 text-faint" />
                <Input
                  className="pl-9"
                  value={form.store_name}
                  onChange={(event) => update("store_name", event.target.value)}
                  placeholder="Nova Studio"
                />
              </div>
            </Field>
          </div>
          <Field label="Adresse e-mail">
            <Input
              type="email"
              autoComplete="email"
              value={form.email}
              onChange={(event) => update("email", event.target.value)}
              placeholder="vous@exemple.com"
              required
            />
          </Field>
          <Field
            label="Mot de passe"
            hint="10 caractères minimum, avec au moins deux des trois : minuscules, majuscules, chiffres."
          >
            <Input
              type="password"
              autoComplete="new-password"
              value={form.password}
              onChange={(event) => update("password", event.target.value)}
              placeholder="••••••••••"
              required
            />
          </Field>
          <Field label="Confirmation">
            <Input
              type="password"
              autoComplete="new-password"
              value={form.confirm}
              onChange={(event) => update("confirm", event.target.value)}
              placeholder="••••••••••"
              required
            />
          </Field>

          {error && (
            <div className="rounded-lg border border-rose/25 bg-rose/5 px-3 py-2.5 text-xs text-rose">
              {error}
            </div>
          )}

          <Button type="submit" className="w-full" loading={loading}>
            Initialiser CloudWare
            <ArrowRight size={15} />
          </Button>
        </form>

        <div className="mt-6 grid grid-cols-3 gap-2 text-center text-[10px] text-faint">
          {["Argon2id", "CSRF + HttpOnly", "Clé maîtresse"].map((label) => (
            <div key={label} className="rounded-lg border border-line bg-panel/50 px-2 py-2">
              {label}
            </div>
          ))}
        </div>
      </div>
    </AuthShell>
  );
}
