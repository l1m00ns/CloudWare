import { useQuery } from "@tanstack/react-query";
import { Loader2 } from "lucide-react";
import { api } from "../lib/api";
import { Landing } from "./Landing";
import { Storefront } from "./Storefront";

type DomainContext = {
  domain: string | null;
  store?: { slug: string; name: string; brand_color: string };
};

export function Home() {
  const domainQuery = useQuery({
    queryKey: ["public-domain"],
    queryFn: () => api<DomainContext>("/public/domain"),
    retry: false,
    staleTime: 60_000,
  });

  if (domainQuery.isLoading) {
    return (
      <div className="flex min-h-screen items-center justify-center">
        <Loader2 className="h-5 w-5 animate-spin text-neon" />
      </div>
    );
  }

  if (domainQuery.data?.store) {
    return <Storefront slugOverride={domainQuery.data.store.slug} />;
  }

  return <Landing />;
}
