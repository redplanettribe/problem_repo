import type { Metadata } from "next";
import Link from "next/link";
import { getFormatter, getTranslations } from "next-intl/server";
import type { ReactNode } from "react";
import { OutsideLink } from "@/components/outside-link";
import { PostDescription } from "@/components/post-description";
import { PostedBy } from "@/components/posted-by";
import { RepositoryLink } from "@/components/repository-link";
import { currentMember } from "@/lib/api/members";
import { solutionReportFormPath } from "@/lib/api/reports";
import {
  solutionEditFormPath,
  solutionPath,
  solutionRemovalFormPath,
} from "@/lib/api/solutions";
import { requireCurrentConsentUnlessTheirs } from "@/lib/consent";
import { isKeyOf } from "@/lib/is-key-of";
import { siteOpenGraph } from "@/lib/open-graph";
import { OPERATOR_EMAIL } from "@/lib/operator";
import { solutionAt } from "@/lib/solution-address";
import { solutionListPath } from "@/lib/solution-list-address";
import { AddressedProblems } from "./_components/addressed-problems";

// What the API's 303 says in `aviso` once something was done, and the line the page says it with,
// as a Problem's page does: `reporte` once it received a Report, stored or not, and `editado` once
// its poster saved the edit form, changed or not.
const NOTICES = {
  reporte: "reported",
  editado: "edited",
} as const;

export async function generateMetadata({
  params,
}: PageProps<"/soluciones/[address]">): Promise<Metadata> {
  const { address } = await params;
  const [solution, openGraph] = await Promise.all([
    solutionAt(address),
    siteOpenGraph(),
  ]);
  const path = solutionPath(solution);
  return {
    title: solution.name,
    description: solution.excerpt,
    alternates: { canonical: path },
    openGraph: {
      ...openGraph,
      type: "article",
      url: path,
      title: solution.name,
      description: solution.excerpt,
    },
    // Only its poster reads a Hidden Solution, and their view is not one to find.
    ...(solution.hidden && { robots: { index: false, follow: false } }),
  };
}

// One Solution's page: its name, a sheet of its facts with the Problems it addresses, its
// description, how to say that it addresses another, and the way to report it, with "Editar" and
// "Eliminar" beside it for its poster, and above them the notice that a Report was received or the
// changes saved. A Hidden one, which only its poster reads, says so instead
// of offering the Report, an edit or another Problem, none of which the API would take; its
// poster may still remove it.
export default async function SolutionPage({
  params,
  searchParams,
}: PageProps<"/soluciones/[address]">) {
  const { address } = await params;
  const [solution, { aviso, error }, member, t, format] = await Promise.all([
    solutionAt(address),
    searchParams,
    currentMember(),
    getTranslations("SolutionPage"),
    getFormatter(),
  ]);
  // A Member who declines a new Privacy notice still reads a Solution they posted, to reach its
  // "Eliminar" before leaving.
  requireCurrentConsentUnlessTheirs(member, solution.postedByMe);
  const { repository, whereToUse, editedAt } = solution;
  const notice = isKeyOf(NOTICES, aviso) ? t(NOTICES[aviso]) : null;
  // The API sends the browser here with `error=edicion-oculto` when the edit was refused because
  // the Solution is Hidden, which only its poster reads.
  const editHidden = solution.hidden && error === "edicion-oculto";
  return (
    <main className="page">
      {notice !== null && (
        <p className="form-status" role="status">
          {notice}
        </p>
      )}
      {editHidden && (
        <p className="form-status" role="status">
          {t("editHidden")}
        </p>
      )}
      {solution.hidden && (
        <p className="form-status">
          {t.rich("hidden", {
            email: OPERATOR_EMAIL,
            contact: (chunks: ReactNode) => (
              <a href={`mailto:${OPERATOR_EMAIL}`}>{chunks}</a>
            ),
          })}
        </p>
      )}
      <p className="back-link">
        <Link href={solutionListPath()}>{t("back")}</Link>
      </p>
      <header className="page-header">
        <h1>{solution.name}</h1>
      </header>
      <dl className="fact-sheet">
        <dt>{t("facts.repository")}</dt>
        <dd>
          <RepositoryLink repository={repository} />
        </dd>
        {whereToUse !== null && (
          <>
            <dt>{t("facts.whereToUse")}</dt>
            <dd>
              {/* Without its scheme, as the Repository's address above it. */}
              <OutsideLink href={whereToUse}>
                {whereToUse.replace(/^https:\/\//, "")}
              </OutsideLink>
            </dd>
          </>
        )}
        <dt>{t("facts.licence")}</dt>
        <dd>{repository.licence ?? t("facts.noLicence")}</dd>
        <dt>{t("facts.posted")}</dt>
        <dd className="fact-dates">
          <span>
            <PostedBy
              post="Solution"
              postedBy={solution.postedBy}
              createdAt={solution.createdAt}
            />
          </span>
          {editedAt !== null && (
            <span>
              {t.rich("editedOn", {
                date: format.dateTime(new Date(editedAt), {
                  dateStyle: "long",
                }),
                time: (chunks: ReactNode) => (
                  <time dateTime={editedAt}>{chunks}</time>
                ),
              })}
            </span>
          )}
        </dd>
        <dt>{t("facts.addresses")}</dt>
        <dd>
          <AddressedProblems problems={solution.problems} />
        </dd>
      </dl>
      <PostDescription text={solution.description} />
      {!solution.hidden && <p className="form-hint">{t("anotherProblem")}</p>}
      <p className="post-actions">
        {!solution.hidden && (
          <Link href={solutionReportFormPath(solution)}>{t("report")}</Link>
        )}
        {solution.postedByMe && !solution.hidden && (
          <Link href={solutionEditFormPath(solution)}>{t("edit")}</Link>
        )}
        {solution.postedByMe && (
          <Link href={solutionRemovalFormPath(solution)}>{t("remove")}</Link>
        )}
      </p>
    </main>
  );
}
