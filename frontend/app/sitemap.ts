import type { MetadataRoute } from "next";
import { problemPath, readProblemSitemap } from "@/lib/api/problems";
import { readSolutionSitemap, solutionPath } from "@/lib/api/solutions";
import { listPath } from "@/lib/list-address";
import { siteUrl } from "@/lib/site-url";
import { solutionListPath } from "@/lib/solution-list-address";

// Read SITE_URL on each request, not at build time, so the image stays host-agnostic.
export const dynamic = "force-dynamic";

// One file holds 50,000 addresses; split it into several only when the site nears that.
export default async function sitemap(): Promise<MetadataRoute.Sitemap> {
  // A failed read throws, so the sitemap answers an error. Pages behind a login stay out.
  const [{ problems, categories }, solutionSitemap] = await Promise.all([
    readProblemSitemap(),
    readSolutionSitemap(),
  ]);
  return [
    { url: new URL("/", siteUrl()).href, changeFrequency: "daily" },
    { url: new URL(listPath(), siteUrl()).href, changeFrequency: "daily" },
    {
      url: new URL(solutionListPath(), siteUrl()).href,
      changeFrequency: "daily",
    },
    { url: new URL("/privacidad", siteUrl()).href },
    { url: new URL("/normas", siteUrl()).href },
    // Each Category's list that holds a Problem; an empty one, and a Tag's, are noindex.
    ...categories.map((category) => ({
      url: new URL(listPath({ category }), siteUrl()).href,
      changeFrequency: "daily" as const,
    })),
    // Each Category's list of Solutions that holds one, by the same rule.
    ...solutionSitemap.categories.map((category) => ({
      url: new URL(solutionListPath({ category }), siteUrl()).href,
      changeFrequency: "daily" as const,
    })),
    ...problems.map((problem) => ({
      url: new URL(problemPath(problem), siteUrl()).href,
      lastModified: problem.updatedAt,
    })),
    ...solutionSitemap.solutions.map((solution) => ({
      url: new URL(solutionPath(solution), siteUrl()).href,
      lastModified: solution.updatedAt,
    })),
  ];
}
