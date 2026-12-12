import type { Metadata } from "next";
import Link from "next/link";
import { getTranslations } from "next-intl/server";
import { PostedBy } from "@/components/posted-by";
import { problemPath } from "@/lib/api/problems";
import { reportFormPath } from "@/lib/api/reports";
import { siteOpenGraph } from "@/lib/open-graph";
import { problemAt } from "@/lib/problem-address";
import { ProblemDescription } from "./_components/problem-description";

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

// One Problem's page: what it has today, a title, its Place, who it was posted by and when, a
// description and the way to report it. What later specs add (Images, the Vote box,
// Solutions) has no placeholder here.
export default async function ProblemPage({
  params,
  searchParams,
}: PageProps<"/problemas/[address]">) {
  const { address } = await params;
  const [problem, query, t] = await Promise.all([
    problemAt(address),
    searchParams,
    getTranslations("ProblemPage"),
  ]);
  // The API sends the browser here with `aviso=reporte` once it received a Report, stored or
  // not, so a script cannot tell which.
  const reported = query.aviso === "reporte";
  return (
    <main className="page">
      {reported && (
        <p className="form-status" role="status">
          {t("reported")}
        </p>
      )}
      <p className="back-link">
        <Link href="/">{t("back")}</Link>
      </p>
      <header className="page-header">
        <h1>{problem.title}</h1>
        <p className="problem-meta">
          {problem.place !== null && <span>{problem.place}</span>}
          <span>
            <PostedBy
              postedBy={problem.postedBy}
              createdAt={problem.createdAt}
            />
          </span>
        </p>
      </header>
      <ProblemDescription text={problem.description} />
      <p className="report-link">
        <Link href={reportFormPath(problem)}>{t("report")}</Link>
      </p>
    </main>
  );
}
