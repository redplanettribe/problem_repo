import { api } from "@/lib/api";

// Render on every request, never from a cache (ADR 0001).
export const dynamic = "force-dynamic";

type Health = { ready: boolean; version: string | null };

async function fetchHealth(): Promise<Health> {
  const [live, ready] = await Promise.allSettled([
    api.GET("/api/health/live", { cache: "no-store" }),
    api.GET("/api/health/ready", { cache: "no-store" }),
  ]);

  return {
    ready: ready.status === "fulfilled" && ready.value.response.ok,
    version:
      live.status === "fulfilled" ? (live.value.data?.version ?? null) : null,
  };
}

export default async function Home() {
  const health = await fetchHealth();

  return (
    <main>
      <h1>Problem Repository</h1>
      <dl>
        <dt>Estado de la API</dt>
        <dd data-testid="api-status">
          {health.ready ? "Disponible" : "No disponible"}
        </dd>
        <dt>Versión</dt>
        <dd data-testid="api-version">{health.version ?? "desconocida"}</dd>
      </dl>
    </main>
  );
}
