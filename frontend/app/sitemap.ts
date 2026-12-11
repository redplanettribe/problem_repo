import type { MetadataRoute } from "next";
import { listProblemSitemapEntries, problemPath } from "@/lib/api/problems";
import { siteUrl } from "@/lib/site-url";

// Read SITE_URL on each request, not at build time, so the image stays host-agnostic.
export const dynamic = "force-dynamic";

// One file holds 50,000 addresses; split it into several only when the site nears that.
export default async function sitemap(): Promise<MetadataRoute.Sitemap> {
  // A failed read throws and the sitemap answers an error: a short one would tell search
  // engines that the Problems missing from it are gone. Pages behind a login stay out.
  const problems = await listProblemSitemapEntries();
  return [
    { url: new URL("/", siteUrl()).href, changeFrequency: "daily" },
    { url: new URL("/privacidad", siteUrl()).href },
    ...problems.map((problem) => ({
      url: new URL(problemPath(problem), siteUrl()).href,
      lastModified: problem.updatedAt,
    })),
  ];
}
