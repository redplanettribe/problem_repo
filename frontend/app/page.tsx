import { apiInternalUrl } from "@/lib/api";

// Render on every request, never from a cache (ADR 0001).
export const dynamic = "force-dynamic";

type Health = { ready: boolean; version: string | null };

async function fetchHealth(): Promise<Health> {
  const [live, ready] = await Promise.allSettled([
    fetch(`${apiInternalUrl}/api/health/live`, { cache: "no-store" }),
    fetch(`${apiInternalUrl}/api/health/ready`, { cache: "no-store" }),
  ]);

  let version: string | null = null;
  if (live.status === "fulfilled" && live.value.ok) {
    const body = (await live.value.json()) as { version?: unknown };
    version = typeof body.version === "string" ? body.version : null;
  }

  return {
    ready: ready.status === "fulfilled" && ready.value.ok,
    version,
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
