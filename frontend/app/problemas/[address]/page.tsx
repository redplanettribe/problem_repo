import type { Metadata } from "next";
import Link from "next/link";
import { notFound } from "next/navigation";
import { getFormatter, getTranslations } from "next-intl/server";
import type { ReactNode } from "react";
import { COMMENT_ERRORS } from "@/components/comment-forms";
import { CommentThread } from "@/components/comment-thread";
import { CategoryLinks, TagLinks } from "@/components/filed-under";
import { ClearStoredDraft } from "@/components/form-draft/clear-drafts";
import { PostDescription } from "@/components/post-description";
import { PostedBy } from "@/components/posted-by";
import { imageAlt, PostImages } from "@/components/post-images";
import { UnknownRefusal } from "@/components/unknown-refusal";
import {
  VOTE_ERRORS,
  VoteRefusedNotice,
} from "@/components/vote-refused-notice";
import { VotePill } from "@/components/vote-pill";
import {
  IMAGES_PER_POST_MAX,
  imageFormPath,
  imageDeletionPath,
  largeImagePath,
  offersImageAdding,
} from "@/lib/api/images";
import {
  editFormPath,
  type HiddenPostCode,
  logInToProblemPath,
  type ProblemPageError,
  type ProblemPageNotice,
  problemPath,
  removalFormPath,
} from "@/lib/api/problems";
import type { CommentNoticeCode } from "@/lib/api/comments";
import { currentMember } from "@/lib/api/members";
import { reportFormPath } from "@/lib/api/reports";
import { readProblemSolutions, type WithdrawalCode } from "@/lib/api/solutions";
import { threadAt } from "@/lib/comment-thread";
import { requireCurrentConsentUnlessTheirs } from "@/lib/consent";
import { DRAFT_FORMS } from "@/lib/form-draft";
import { OPERATOR_EMAIL } from "@/lib/operator";
import { listPath } from "@/lib/list-address";
import { siteOpenGraph } from "@/lib/open-graph";
import { type OutcomeCopy, readOutcome } from "@/lib/outcome-code";
import { problemAt } from "@/lib/problem-address";
import { ProblemSolutions } from "./_components/problem-solutions";
import {
  PROPOSING_ERRORS,
  ProposingBlock,
} from "./_components/proposing-block";

const POSTED = "publicado" satisfies ProblemPageNotice;
const EDITED = "editado" satisfies ProblemPageNotice;
const SOLUTION_POSTED = "solucion-publicada" satisfies ProblemPageNotice;

// The line the page says each notice with, but those of its thread (COMMENT_NOTICES). The one of a
// Problem just posted depends on whether its poster may add Images.
const NOTICES = {
  [POSTED]: "posted",
  [EDITED]: "edited",
  reporte: "reported",
  "foto-agregada": "imageAdded",
  "foto-eliminada": "imageDeleted",
  [SOLUTION_POSTED]: "solutionPosted",
  "solucion-enlazada": "solutionAddresses",
  "solucion-desenlazada": "solutionWithdrawn",
} as const satisfies OutcomeCopy<Exclude<ProblemPageNotice, CommentNoticeCode>>;

// Why "Quitar de este Problema" was refused, on a page left open since: the button is beside no
// Solution the Member may not take off.
const WITHDRAWAL_ERRORS = {
  "desenlazar-no-disponible": "withdrawUnavailable",
  "desenlazar-ajena": "withdrawNotTheirs",
  "desenlazar-ultima": "withdrawLast",
} as const satisfies OutcomeCopy<WithdrawalCode>;

const HIDDEN_ERRORS = {
  "edicion-oculto": "editHidden",
} as const satisfies OutcomeCopy<HiddenPostCode>;

// The whole set, which tells an unknown code: every block reads the same `error`, each against its
// own part, so only the page can say that none knows it.
const ERRORS = {
  ...PROPOSING_ERRORS,
  ...VOTE_ERRORS,
  ...WITHDRAWAL_ERRORS,
  ...HIDDEN_ERRORS,
  ...COMMENT_ERRORS,
} as const satisfies OutcomeCopy<ProblemPageError>;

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
// block that proposes another, the thread of its Comments with its forms, and the way to report it,
// with "Editar", "Agregar una foto" and "Eliminar" beside it for its poster, and above them the notice that it was just posted, its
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
  const post = { kind: "problem", ...problem } as const;
  const [problemSolutions, thread] = await Promise.all([
    readProblemSolutions(problem.number),
    threadAt(post, query.pagina),
  ]);
  // Hidden or Removed since it was read a moment ago.
  if (!problemSolutions) notFound();
  const { solutions, proposing } = problemSolutions;
  const { error } = query;
  const notice = readOutcome(NOTICES, query.aviso).copy;
  const { unknown } = readOutcome(ERRORS, error);
  const withdrawalError = readOutcome(WITHDRAWAL_ERRORS, error).copy;
  // Not once it is shown again, when an old address would be wrong.
  const hiddenError = problem.hidden
    ? readOutcome(HIDDEN_ERRORS, error).copy
    : null;
  // Only to the Member who posted it, as long as it is not Hidden: the API takes no other edit.
  const editable = problem.postedByMe && !problem.hidden;
  // Removing is theirs whether Hidden or not, so a Hidden one keeps "Eliminar" alone.
  const removable = problem.postedByMe;
  // Deleting an Image is theirs on the same terms, Hidden or Blocked; the API refuses anyone
  // else, and a Problem posted by nobody keeps its Images.
  const imagesDeletable = problem.postedByMe;
  const imageAddable = offersImageAdding(problem);
  const { editedAt, categories, tags } = problem;
  // Only somebody logged in can have pressed a pill. A Vote cast or withdrawn has no notice: both
  // pills and the line under the description say it.
  const voteError =
    member !== null ? readOutcome(VOTE_ERRORS, error).copy : null;
  // Pressed here, the pill sends no `desde`, so the API answers back on this page. Logged out, it
  // leads to the login page, which then lands on this Problem; logging in casts nothing.
  const pill = (
    <VotePill
      post="Problem"
      on={problem}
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
      {unknown && <UnknownRefusal />}
      {notice === NOTICES[POSTED] && (
        <ClearStoredDraft form={DRAFT_FORMS.newProblem} />
      )}
      {notice === NOTICES[EDITED] && (
        <ClearStoredDraft form={DRAFT_FORMS.problemEdit(problem.number)} />
      )}
      {notice === NOTICES[SOLUTION_POSTED] && (
        <ClearStoredDraft
          form={DRAFT_FORMS.newSolutionOfAnyRepository(problem.number)}
        />
      )}
      {notice !== null && notice !== NOTICES[POSTED] && (
        <p className="form-status" role="status">
          {t(notice)}
        </p>
      )}
      {/* Its poster is asked straight away whether to add Images, at the moment they would
          want to. */}
      {notice === NOTICES[POSTED] && (
        <p className="form-status" role="status">
          {imageAddable
            ? t.rich(notice, {
                images: (chunks: ReactNode) => (
                  <Link href={imageFormPath(problem)}>{chunks}</Link>
                ),
              })
            : t("postedNoImages")}
        </p>
      )}
      {withdrawalError !== null && (
        <p className="form-status" role="status">
          {t(withdrawalError)}
        </p>
      )}
      {hiddenError !== null && (
        <p className="form-status" role="status">
          {t(hiddenError)}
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
      {voteError !== null && <VoteRefusedNotice copy={voteError} />}
      <p className="back-link">
        <Link href={listPath()}>{t("back")}</Link>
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
            <CategoryLinks categories={categories} pathOf={listPath} />
            <TagLinks tags={tags} pathOf={listPath} />
          </p>
        )}
      </header>
      <PostImages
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
      <CommentThread post={post} thread={thread} query={query} />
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
                max: IMAGES_PER_POST_MAX,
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
