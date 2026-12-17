import type { Metadata } from "next";
import { notFound } from "next/navigation";
import { getTranslations } from "next-intl/server";
import { ReportForm } from "@/components/report-form";
import {
  sendSolutionReportPath,
  solutionReportFormPath,
} from "@/lib/api/reports";
import { solutionPath } from "@/lib/api/solutions";
import { solutionAt } from "@/lib/solution-address";

// The Solution a Report form is for: one anyone may see. A Hidden one, which only its poster
// reads, has no Report form, as the API takes no Report of it, so it is the 404 page.
async function reportableAt(segment: string) {
  const solution = await solutionAt(segment, solutionReportFormPath);
  if (solution.hidden) notFound();
  return solution;
}

export async function generateMetadata({
  params,
}: PageProps<"/soluciones/[address]/reportar">): Promise<Metadata> {
  const { address } = await params;
  const [solution, t] = await Promise.all([
    reportableAt(address),
    getTranslations("ReportPage"),
  ]);
  return {
    title: t("title", { title: solution.name }),
    // A form, not content: the Solution's own page is the one to find.
    robots: { index: false, follow: false },
  };
}

// The Report form of one Solution, at its address followed by /reportar, which answers 308 and
// 404 by the same rules as the Solution's page, but for a Hidden one, which is 404 here even to
// its poster.
export default async function SolutionReportPage({
  params,
  searchParams,
}: PageProps<"/soluciones/[address]/reportar">) {
  const { address } = await params;
  const [solution, query, t] = await Promise.all([
    reportableAt(address),
    searchParams,
    getTranslations("ReportPage"),
  ]);

  return (
    <main className="page">
      <header className="page-header">
        <h1>{t("title", { title: solution.name })}</h1>
      </header>
      <ReportForm
        post="Solution"
        action={sendSolutionReportPath(solution.number)}
        cancelHref={solutionPath(solution)}
        error={query.error}
      />
    </main>
  );
}
