import type { Metadata } from "next";
import { notFound } from "next/navigation";
import { getTranslations } from "next-intl/server";
import { ReportForm } from "@/components/report-form";
import { problemPath } from "@/lib/api/problems";
import { reportFormPath, sendReportPath } from "@/lib/api/reports";
import { problemAt } from "@/lib/problem-address";

// The Problem a Report form is for: one anyone may see. A Hidden one, which only its poster
// reads, has no Report form, as the API takes no Report of it, so it is the 404 page.
async function reportableAt(segment: string) {
  const problem = await problemAt(segment, reportFormPath);
  if (problem.hidden) notFound();
  return problem;
}

export async function generateMetadata({
  params,
}: PageProps<"/problemas/[address]/reportar">): Promise<Metadata> {
  const { address } = await params;
  const [problem, t] = await Promise.all([
    reportableAt(address),
    getTranslations("ReportPage"),
  ]);
  return {
    title: t("title", { title: problem.title }),
    // A form, not content: the Problem's own page is the one to find.
    robots: { index: false, follow: false },
  };
}

// The Report form of one Problem, at its address followed by /reportar, which answers 308 and
// 404 by the same rules as the Problem's page, but for a Hidden one, which is 404 here even to
// its poster.
export default async function ReportPage({
  params,
  searchParams,
}: PageProps<"/problemas/[address]/reportar">) {
  const { address } = await params;
  const [problem, query, t] = await Promise.all([
    reportableAt(address),
    searchParams,
    getTranslations("ReportPage"),
  ]);

  return (
    <main className="page">
      <header className="page-header">
        <h1>{t("title", { title: problem.title })}</h1>
      </header>
      <ReportForm
        post="Problem"
        action={sendReportPath(problem.number)}
        cancelHref={problemPath(problem)}
        error={query.error}
      />
    </main>
  );
}
