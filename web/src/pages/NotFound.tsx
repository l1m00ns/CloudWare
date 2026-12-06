import { Link } from "react-router-dom";
import { ArrowLeft } from "lucide-react";
import { Logo } from "../components/Logo";

export function NotFound() {
  return (
    <div className="grid-bg flex min-h-screen flex-col items-center justify-center px-6 text-center">
      <Logo />
      <p className="mt-12 font-mono text-xs uppercase tracking-[0.3em] text-neon">404</p>
      <h1 className="mt-3 text-3xl font-bold tracking-tight text-mist">Cette page s'est évaporée.</h1>
      <p className="mt-3 max-w-sm text-sm leading-relaxed text-muted">
        Le lien est peut-être obsolète, ou la ressource n'existe pas sur cette instance.
      </p>
      <Link to="/" className="btn btn-secondary mt-7">
        <ArrowLeft size={15} /> Revenir à l'accueil
      </Link>
    </div>
  );
}
