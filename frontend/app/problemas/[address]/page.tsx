import type { Metadata } from "next";
import Link from "next/link";
import { getTranslations } from "next-intl/server";
import type { ReactNode } from "react";
import { PostedBy } from "@/components/posted-by";
import { VotePill } from "@/components/vote-pill";
import { problemPath } from "@/lib/api/problems";
import { reportFormPath } from "@/lib/api/reports";
import { currentMemberWithCurrentConsent } from "@/lib/consent";
import { OPERATOR_EMAIL } from "@/lib/operator";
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
    // Only its poster reads a Hidden Problem, and their view is not one to find.
    ...(problem.hidden && { robots: { index: false, follow: false } }),
  };
}

// One Problem's page: a title with its count of Votes, its Place, who it was posted by and when,
// a description, the count again with a line inviting the reader to vote, and the way to report
// it, and above them the notice that it was just posted. A Hidden one, which only its poster
// reads, says so instead of offering a Vote or the Report: nobody else could see a Vote counted.
// What later specs add (Images, Solutions) has no placeholder here.
//
// The count is not in the metadata: the description and the Open Graph tags are the excerpt,
// which a shared link keeps however the count moves.
export default async function ProblemPage({
  params,
  searchParams,
}: PageProps<"/problemas/[address]">) {
  const { address } = await params;
  const [problem, query, member, t, tVote] = await Promise.all([
    problemAt(address),
    searchParams,
    currentMemberWithCurrentConsent(),
    getTranslations("ProblemPage"),
    getTranslations("Vote"),
  ]);
  // The API sends the browser here with `aviso=reporte` once it received a Report, stored or
  // not, so a script cannot tell which, and with `aviso=publicado` once the Member posted it,
  // or posted the same one moments before.
  const reported = query.aviso === "reporte";
  const posted = query.aviso === "publicado";
  // The API sends a Blocked Member back here with `error=voto-bloqueado` when it refused their
  // press of a pill; only somebody logged in can have pressed one. A Vote cast or withdrawn has
  // no notice: both pills and the line under the description say it.
  const voteBlocked = member !== null && query.error === "voto-bloqueado";
  // Pressed here, the pill sends no `desde`, so the API answers back on this page. Logged out, it
  // leads to the login page, which then lands on this Problem; logging in casts nothing.
  const pill = (
    <VotePill
      problem={problem}
      loggedIn={member !== null}
      loginPath={`/entrar?destino=problema-${problem.number}`}
      spelled
    />
  );
  let invitation: string;
  if (member !== null && problem.votedByMe) {
    invitation = tVote("voted");
  } else if (problem.votes === 0) {
    invitation = tVote("inviteFirst");
  } else {
    invitation = tVote("invite");
  }
  return (
    <main className="page">
      {reported && (
        <p className="form-status" role="status">
          {t("reported")}
        </p>
      )}
      {posted && (
        <p className="form-status" role="status">
          {t("posted")}
        </p>
      )}
      {problem.hidden && (
        <p className="form-status">
          {t.rich("hidden", {
            email: OPERATOR_EMAIL,
            contact: (chunks: ReactNode) => (
              <a href={`mailto:${OPERATOR_EMAIL}`}>{chunks}</a>
            ),
          })}
        </p>
      )}
      {voteBlocked && (
        <p className="form-status" role="status">
          {tVote.rich("blocked", {
            email: OPERATOR_EMAIL,
            contact: (chunks: ReactNode) => (
              <a href={`mailto:${OPERATOR_EMAIL}`}>{chunks}</a>
            ),
          })}
        </p>
      )}
      <p className="back-link">
        <Link href="/">{t("back")}</Link>
      </p>
      <header className="page-header">
        <div className="problem-title">
          <h1>{problem.title}</h1>
          {!problem.hidden && pill}
        </div>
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
      {!problem.hidden && (
        <div className="vote-line">
          {pill}
          <p>{invitation}</p>
        </div>
      )}
      {!problem.hidden && (
        <p className="report-link">
          <Link href={reportFormPath(problem)}>{t("report")}</Link>
        </p>
      )}
    </main>
  );
}
