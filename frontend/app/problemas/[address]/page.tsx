import type { Metadata } from "next";
import Link from "next/link";
import { getFormatter, getTranslations } from "next-intl/server";
import type { ReactNode } from "react";
import { PostedBy } from "@/components/posted-by";
import { VoteBlockedNotice } from "@/components/vote-blocked-notice";
import { VotePill } from "@/components/vote-pill";
import { largeImagePath } from "@/lib/api/images";
import {
  editFormPath,
  logInToProblemPath,
  problemPath,
  removalFormPath,
} from "@/lib/api/problems";
import { currentMember } from "@/lib/api/members";
import { reportFormPath } from "@/lib/api/reports";
import { requireCurrentConsentUnlessTheirs } from "@/lib/consent";
import { OPERATOR_EMAIL } from "@/lib/operator";
import { siteOpenGraph } from "@/lib/open-graph";
import { problemAt } from "@/lib/problem-address";
import { ProblemDescription } from "./_components/problem-description";
import { imageAlt, ProblemImages } from "./_components/problem-images";

export async function generateMetadata({
  params,
}: PageProps<"/problemas/[address]">): Promise<Metadata> {
  const { address } = await params;
  const [problem, openGraph, t] = await Promise.all([
    problemAt(address),
    siteOpenGraph(),
    getTranslations("ProblemPage"),
  ]);
  const path = problemPath(problem);
  // The link preview is the first Image, at 1600 px; with none, the site's own picture.
  // `metadataBase` makes its path an absolute address under the canonical origin, as it does
  // the site's picture.
  const [first] = problem.images;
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
      ...(first && {
        images: [
          {
            url: largeImagePath(first.key),
            type: "image/jpeg",
            width: first.width,
            height: first.height,
            alt: imageAlt(first, t("imageAlt", { title: problem.title })),
          },
        ],
      }),
    },
    // Only its poster reads a Hidden Problem, and their view is not one to find.
    ...(problem.hidden && { robots: { index: false, follow: false } }),
  };
}

// One Problem's page: a title with its count of Votes, its Place, who it was posted by and when,
// and when it was last edited if it ever was, its Images if it has any, a description, the count
// again with a line inviting the reader to vote, and the way to report it, with "Editar" and "Eliminar" beside it
// for its poster, and above them the notice that it was just posted or its changes saved. A
// Hidden one, which only its poster reads, says so instead of offering a Vote, the Report or an
// edit: nobody else could see a Vote counted, and what a maintainer is reviewing must not change
// under them. Its poster may still remove it, so "Eliminar" stays.
// What later specs add (Solutions) has no placeholder here.
//
// The count is not in the metadata: the description and the Open Graph tags are the excerpt,
// which a shared link keeps however the count moves.
export default async function ProblemPage({
  params,
  searchParams,
}: PageProps<"/problemas/[address]">) {
  const { address } = await params;
  const [problem, query, member, t, tVote, format] = await Promise.all([
    problemAt(address),
    searchParams,
    currentMember(),
    getTranslations("ProblemPage"),
    getTranslations("Vote"),
    getFormatter(),
  ]);
  // A Member who declines a new Privacy notice still reads a Problem they posted, to reach its
  // "Eliminar" before leaving.
  requireCurrentConsentUnlessTheirs(member, problem.postedByMe);
  // The API sends the browser here with `aviso=reporte` once it received a Report, stored or
  // not, so a script cannot tell which, and with `aviso=publicado` once the Member posted it,
  // or posted the same one moments before.
  const reported = query.aviso === "reporte";
  const posted = query.aviso === "publicado";
  // And with `aviso=editado` once its poster saved the edit form, changed or not, and with
  // `error=edicion-oculto` when the edit was refused because the Problem is Hidden, which only
  // its poster reads.
  const edited = query.aviso === "editado";
  const editHidden = problem.hidden && query.error === "edicion-oculto";
  // Only to the Member who posted it, as long as it is not Hidden: the API takes no other edit.
  const editable = problem.postedByMe && !problem.hidden;
  // Removing is theirs whether Hidden or not, so a Hidden one keeps "Eliminar" alone.
  const removable = problem.postedByMe;
  const { editedAt } = problem;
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
      loginPath={logInToProblemPath(problem.number)}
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
      {edited && (
        <p className="form-status" role="status">
          {t("edited")}
        </p>
      )}
      {editHidden && (
        <p className="form-status" role="status">
          {t("editHidden")}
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
      {voteBlocked && <VoteBlockedNotice />}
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
          {/* The date only, in the site's format: the list's cards carry no such mark. */}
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
        </p>
      </header>
      <ProblemImages
        images={problem.images}
        alt={t("imageAlt", { title: problem.title })}
      />
      <ProblemDescription text={problem.description} />
      {!problem.hidden && (
        <div className="vote-line">
          {pill}
          <p>{invitation}</p>
        </div>
      )}
      {(!problem.hidden || removable) && (
        <p className="problem-actions">
          {!problem.hidden && (
            <Link href={reportFormPath(problem)}>{t("report")}</Link>
          )}
          {editable && <Link href={editFormPath(problem)}>{t("edit")}</Link>}
          {removable && (
            <Link href={removalFormPath(problem)}>{t("remove")}</Link>
          )}
        </p>
      )}
    </main>
  );
}
