import type { Metadata } from "next";
import Link from "next/link";
import { notFound, permanentRedirect } from "next/navigation";
import { getTranslations } from "next-intl/server";
import { cache } from "react";
import { PublishedOn } from "@/components/published-on";
import { type Problem, problemPath, readProblem } from "@/lib/api/problems";
import { siteOpenGraph } from "@/lib/open-graph";
import { ProblemDescription } from "./_components/problem-description";

// A number as the site writes it: digits only, no sign, no leading zero.
const NUMBER = /^[1-9][0-9]*$/;

/**
 * The Problem an address segment names, read once per request for the metadata and the page.
 *
 * The number is everything before the first hyphen; the rest is a slug only there to be read
 * (ADR 0018). The current address renders; the right number with any other slug, or none,
 * redirects with a 308 to the current one, dropping the query string; anything else is the
 * 404 page. Next.js hands the segment over percent-decoded, so `1-a%2Db` renders as `1-a-b`:
 * RFC 3986 makes an encoded unreserved character the same address as the plain one. Both are thrown before anything renders, so they are the response's real status.
 */
const problemAt = cache(async (segment: string): Promise<Problem> => {
  const hyphen = segment.indexOf("-");
  const digits = hyphen === -1 ? segment : segment.slice(0, hyphen);
  const number = Number(digits);
  // Past the largest safe integer a number would be read as a different one.
  if (!NUMBER.test(digits) || !Number.isSafeInteger(number)) notFound();
  const problem = await readProblem(number);
  if (!problem) notFound();
  const path = problemPath(problem);
  if (`/problemas/${segment}` !== path) permanentRedirect(path);
  return problem;
});

export async function generateMetadata({
  params,
}: PageProps<"/problemas/[address]">): Promise<Metadata> {
  const { address } = await params;
  const [problem, openGraph] = await Promise.all([
    problemAt(address),
    siteOpenGraph(),
  ]);
  const path = problemPath(problem);
  return {
    title: problem.title,
    description: problem.excerpt,
    alternates: { canonical: path },
    openGraph: {
      ...openGraph,
      type: "article",
      url: path,
      title: problem.title,
      description: problem.excerpt,
    },
  };
}

// One Problem's page: what it has today, a title, a date and a description. What later specs
// add (Place, Posted by, Images, the Vote box, Solutions, Report) has no placeholder here.
export default async function ProblemPage({
  params,
}: PageProps<"/problemas/[address]">) {
  const { address } = await params;
  const [problem, t] = await Promise.all([
    problemAt(address),
    getTranslations("ProblemPage"),
  ]);
  return (
    <main className="page">
      <p className="back-link">
        <Link href="/">{t("back")}</Link>
      </p>
      <header className="page-header">
        <h1>{problem.title}</h1>
        <p>
          <PublishedOn createdAt={problem.createdAt} />
        </p>
      </header>
      <ProblemDescription text={problem.description} />
    </main>
  );
}
