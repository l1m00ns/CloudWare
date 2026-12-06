import { useEffect, useState } from "react";
import { Link, useLocation, useNavigate } from "react-router-dom";
import { ArrowRight, Eye, EyeOff, LockKeyhole } from "lucide-react";
import { AuthShell } from "../components/AuthShell";
import { Button, Field, Input } from "../components/ui";
import { errorMessage } from "../lib/api";
import { useAuth } from "../lib/auth";

export function Login() {
  const { login, session, setupNeeded, loading: authLoading } = useAuth();
  const navigate = useNavigate();
  const location = useLocation();
  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");
  const [show, setShow] = useState(false);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState("");

  const from =
    (location.state as { from?: string } | null)?.from ?? "/app";

  useEffect(() => {
    if (!authLoading && session) navigate("/app", { replace: true });
  }, [authLoading, session, navigate]);

  async function submit(event: React.FormEvent) {
    event.preventDefault();
    setError("");
    setLoading(true);
    try {
      await login(email, password);
      navigate(from, { replace: true });
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      setLoading(false);
    }
  }

  return (
    <AuthShell>
      <div className="animate-rise">
        <span className="eyebrow">
          <LockKeyhole size={12} />
          Console sécurisée
        </span>
        <h1 className="mt-5 text-2xl font-bold tracking-tight text-mist">Bon retour.</h1>
        <p className="mt-2 text-sm leading-relaxed text-muted">
          Connectez-vous à votre instance CloudWare pour gérer vos ventes et vos licences.
        </p>

        {setupNeeded ? (
          <div className="mt-8 rounded-xl border border-neon/20 bg-neon/5 p-5">
            <p className="text-sm font-semibold text-mist">Cette instance n'est pas encore configurée.</p>
            <p className="mt-1 text-xs leading-relaxed text-muted">
              Créez le premier compte propriétaire pour initialiser votre boutique.
            </p>
            <Link to="/setup" className="btn btn-primary mt-4 w-full">
              Configurer CloudWare <ArrowRight size={15} />
            </Link>
          </div>
        ) : (
          <form onSubmit={submit} className="mt-8 space-y-4">
            <Field label="Adresse e-mail">
              <Input
                type="email"
                autoComplete="email"
                value={email}
                onChange={(event) => setEmail(event.target.value)}
                placeholder="vous@exemple.com"
                required
              />
            </Field>
            <Field label="Mot de passe">
              <div className="relative">
                <Input
                  type={show ? "text" : "password"}
                  autoComplete="current-password"
                  value={password}
                  onChange={(event) => setPassword(event.target.value)}
                  placeholder="••••••••••"
                  className="pr-11"
                  required
                />
                <button
                  type="button"
                  onClick={() => setShow((value) => !value)}
                  className="absolute right-3 top-1/2 -translate-y-1/2 rounded p-1 text-faint hover:text-mist"
                  aria-label={show ? "Masquer" : "Afficher"}
                >
                  {show ? <EyeOff size={16} /> : <Eye size={16} />}
                </button>
              </div>
            </Field>
            {error && (
              <div className="rounded-lg border border-rose/25 bg-rose/5 px-3 py-2.5 text-xs text-rose">
                {error}
              </div>
            )}
            <Button type="submit" className="w-full" loading={loading}>
              Accéder à la console
              <ArrowRight size={15} />
            </Button>
          </form>
        )}

        <p className="mt-6 text-center text-[11px] leading-relaxed text-faint">
          Les sessions sont chiffrées par cookie HttpOnly, les mutations protégées par CSRF.
          <br />
          Aucun mot de passe ne quitte votre serveur.
        </p>
      </div>
    </AuthShell>
  );
}
