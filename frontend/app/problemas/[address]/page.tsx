import type { Metadata } from "next";
import Link from "next/link";
import { notFound } from "next/navigation";
import { getFormatter, getTranslations } from "next-intl/server";
import type { ReactNode } from "react";
import { CategoryLinks, TagLinks } from "@/components/filed-under";
import { PostDescription } from "@/components/post-description";
import { PostedBy } from "@/components/posted-by";
import { VoteBlockedNotice } from "@/components/vote-blocked-notice";
import { VotePill } from "@/components/vote-pill";
import {
  IMAGES_PER_PROBLEM_MAX,
  imageFormPath,
  imageDeletionPath,
  largeImagePath,
} from "@/lib/api/images";
import {
  editFormPath,
  logInToProblemPath,
  problemPath,
  removalFormPath,
} from "@/lib/api/problems";
import { currentMember } from "@/lib/api/members";
import { reportFormPath } from "@/lib/api/reports";
import { readProblemSolutions } from "@/lib/api/solutions";
import { requireCurrentConsentUnlessTheirs } from "@/lib/consent";
import { isKeyOf } from "@/lib/is-key-of";
import { OPERATOR_EMAIL } from "@/lib/operator";
import { siteOpenGraph } from "@/lib/open-graph";
import { problemAt } from "@/lib/problem-address";
import { imageAlt, ProblemImages } from "./_components/problem-images";
import { ProblemSolutions } from "./_components/problem-solutions";
import { ProposingBlock } from "./_components/proposing-block";

// What the API's 303 says in `aviso` once something was done, and the line the page says it with.
// `reporte` is sent once it received a Report, stored or not, so a script cannot tell which;
// `editado` once its poster saved the edit form, changed or not; `foto-agregada` and
// `foto-eliminada` once an Image was added or deleted; and `solucion-publicada`, `solucion-enlazada`
// and `solucion-desenlazada` once a Member posted a Solution for the Problem, said that one
// addresses it, or undid that. `publicado` is the page's
// own to word.
const NOTICES = {
  reporte: "reported",
  editado: "edited",
  "foto-agregada": "imageAdded",
  "foto-eliminada": "imageDeleted",
  "solucion-publicada": "solutionPosted",
  "solucion-enlazada": "solutionAddresses",
  "solucion-desenlazada": "solutionWithdrawn",
} as const;

// Why "Quitar de este Problema" was refused, on a page left open since: the button is beside no
// Solution the Member may not take off. One Hidden or Removed since has a code of its own, as
// `solucion-no-disponible` is the block's, about an address just sent.
const WITHDRAWAL_ERRORS = {
  "desenlazar-ajena": "withdrawNotTheirs",
  "desenlazar-ultima": "withdrawLast",
  "desenlazar-no-disponible": "withdrawUnavailable",
} as const;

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
// and when it was last edited if it ever was, the Categories and Tags it is filed under, its
// Images if it has any, with "Eliminar esta foto" under each for its poster, a description, the
// count again with a line inviting the reader to vote, the Solutions that address it with the
// block that proposes another, and the way to report it, with "Editar", "Agregar una foto" and
// "Eliminar" beside it for its poster, and above them the notice that it was just posted, its
// changes saved, an Image added or deleted, or a Solution posted, said to address it or taken
// off it. A Hidden one, which only its poster reads, says so
// instead of offering a Vote, the block, the Report or an edit: nobody else could see a Vote
// counted, and what a maintainer is reviewing must not change under them. Its poster may still
// remove it, and delete its Images, so "Eliminar" and "Eliminar esta foto" stay.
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
  const problemSolutions = await readProblemSolutions(problem.number);
  // Hidden or Removed since it was read a moment ago.
  if (!problemSolutions) notFound();
  const { solutions, proposing } = problemSolutions;
  const { aviso, error } = query;
  const notice = isKeyOf(NOTICES, aviso) ? t(NOTICES[aviso]) : null;
  const withdrawalError = isKeyOf(WITHDRAWAL_ERRORS, error)
    ? t(WITHDRAWAL_ERRORS[error])
    : null;
  // The API sends the browser here with `aviso=publicado` once the Member posted the Problem, or
  // posted the same one moments before.
  const posted = aviso === "publicado";
  // And with `error=edicion-oculto` when the edit was refused because the Problem is Hidden,
  // which only its poster reads.
  const editHidden = problem.hidden && error === "edicion-oculto";
  // Only to the Member who posted it, as long as it is not Hidden: the API takes no other edit.
  const editable = problem.postedByMe && !problem.hidden;
  // Removing is theirs whether Hidden or not, so a Hidden one keeps "Eliminar" alone.
  const removable = problem.postedByMe;
  // Deleting an Image is theirs on the same terms, Hidden or Blocked; the API refuses anyone
  // else, and a Problem posted by nobody keeps its Images.
  const imagesDeletable = problem.postedByMe;
  // The way to add an Image, while it holds fewer than the most it may; the API reads it only
  // for its poster, and never offers it on a Hidden one. A cap leaves the link, and the form
  // says why.
  const imageAddable =
    editable &&
    problem.imageAdding !== null &&
    problem.imageAdding.refusal !== "three" &&
    problem.imageAdding.refusal !== "hidden";
  const { editedAt, categories, tags } = problem;
  // The API sends a Blocked Member back here with `error=voto-bloqueado` when it refused their
  // press of a pill; only somebody logged in can have pressed one. A Vote cast or withdrawn has
  // no notice: both pills and the line under the description say it.
  const voteBlocked = member !== null && error === "voto-bloqueado";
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
      {notice !== null && (
        <p className="form-status" role="status">
          {notice}
        </p>
      )}
      {/* Its poster is asked straight away whether to add Images, at the moment they would
          want to. */}
      {posted && (
        <p className="form-status" role="status">
          {imageAddable
            ? t.rich("posted", {
                images: (chunks: ReactNode) => (
                  <Link href={imageFormPath(problem)}>{chunks}</Link>
                ),
              })
            : t("postedNoImages")}
        </p>
      )}
      {withdrawalError !== null && (
        <p className="form-status" role="status">
          {withdrawalError}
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
        {/* An empty paragraph would still take the meta line's margin. */}
        {(categories.length > 0 || tags.length > 0) && (
          <p className="problem-filing">
            <CategoryLinks categories={categories} />
            <TagLinks tags={tags} />
          </p>
        )}
      </header>
      <ProblemImages
        images={problem.images}
        alt={t("imageAlt", { title: problem.title })}
        poster={
          imagesDeletable
            ? {
                position: (position) =>
                  t("imagePosition", {
                    position,
                    count: problem.images.length,
                  }),
                deleteLabel: t("deleteImage"),
                deletionPath: (key) => imageDeletionPath(problem, key),
              }
            : null
        }
      />
      <PostDescription text={problem.description} />
      {!problem.hidden && (
        <div className="vote-line">
          {pill}
          <p>{invitation}</p>
        </div>
      )}
      <ProblemSolutions problemNumber={problem.number} solutions={solutions}>
        {!problem.hidden && (
          <ProposingBlock
            problemNumber={problem.number}
            solutions={solutions}
            proposing={proposing}
            query={query}
          />
        )}
      </ProblemSolutions>
      {(!problem.hidden || removable) && (
        <p className="post-actions">
          {!problem.hidden && (
            <Link href={reportFormPath(problem)}>{t("report")}</Link>
          )}
          {editable && <Link href={editFormPath(problem)}>{t("edit")}</Link>}
          {imageAddable && (
            <Link href={imageFormPath(problem)}>
              {t("addImage", {
                count: problem.images.length,
                max: IMAGES_PER_PROBLEM_MAX,
              })}
            </Link>
          )}
          {removable && (
            <Link href={removalFormPath(problem)}>{t("remove")}</Link>
          )}
        </p>
      )}
    </main>
  );
}
