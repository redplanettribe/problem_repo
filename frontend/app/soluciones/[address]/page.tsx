import type { Metadata } from "next";
import Link from "next/link";
import { getFormatter, getTranslations } from "next-intl/server";
import type { ReactNode } from "react";
import { COMMENT_ERRORS } from "@/components/comment-forms";
import { CommentThread } from "@/components/comment-thread";
import { ClearStoredDraft } from "@/components/form-draft/clear-drafts";
import { OutsideLink } from "@/components/outside-link";
import { PostDescription } from "@/components/post-description";
import { PostedBy } from "@/components/posted-by";
import { imageAlt, PostImages } from "@/components/post-images";
import { RepositoryLink } from "@/components/repository-link";
import { SolutionFiling } from "@/components/solution-filing";
import { UnknownRefusal } from "@/components/unknown-refusal";
import {
  VOTE_ERRORS,
  VoteRefusedNotice,
} from "@/components/vote-refused-notice";
import { VotePill } from "@/components/vote-pill";
import {
  IMAGES_PER_POST_MAX,
  largeImagePath,
  offersImageAdding,
  solutionImageDeletionPath,
  solutionImageFormPath,
} from "@/lib/api/images";
import type { CommentNoticeCode } from "@/lib/api/comments";
import { currentMember } from "@/lib/api/members";
import type { HiddenPostCode } from "@/lib/api/problems";
import { solutionReportFormPath } from "@/lib/api/reports";
import {
  logInToSolutionPath,
  solutionEditFormPath,
  type SolutionPageError,
  type SolutionPageNotice,
  solutionPath,
  solutionRemovalFormPath,
} from "@/lib/api/solutions";
import { threadAt } from "@/lib/comment-thread";
import { requireCurrentConsentUnlessTheirs } from "@/lib/consent";
import { siteOpenGraph } from "@/lib/open-graph";
import { DRAFT_FORMS } from "@/lib/form-draft";
import { OPERATOR_EMAIL } from "@/lib/operator";
import { type OutcomeCopy, readOutcome } from "@/lib/outcome-code";
import { solutionAt } from "@/lib/solution-address";
import { solutionListPath } from "@/lib/solution-list-address";
import { AddressedProblems } from "./_components/addressed-problems";
import {
  ADDRESSING_ERRORS,
  AddressingBlock,
} from "./_components/addressing-block";

const EDITED = "editado" satisfies SolutionPageNotice;
const POSTED = "solucion-publicada" satisfies SolutionPageNotice;
const POSTED_WITH_PROBLEM =
  "solucion-y-problema-publicados" satisfies SolutionPageNotice;

// The line the page says each notice with, but those of its thread (COMMENT_NOTICES).
const NOTICES = {
  reporte: "reported",
  [EDITED]: "edited",
  [POSTED]: "posted",
  [POSTED_WITH_PROBLEM]: "postedWithProblem",
  "imagen-agregada": "imageAdded",
  "imagen-eliminada": "imageDeleted",
  "solucion-enlazada": "addressesAnother",
} as const satisfies OutcomeCopy<
  Exclude<SolutionPageNotice, CommentNoticeCode>
>;

const HIDDEN_ERRORS = {
  "edicion-oculto": "editHidden",
} as const satisfies OutcomeCopy<HiddenPostCode>;

// The whole set, which tells an unknown code, as on a Problem's page: every block reads the same
// `error`, each against its own part, so only the page can say that none knows it.
const ERRORS = {
  ...ADDRESSING_ERRORS,
  ...VOTE_ERRORS,
  ...HIDDEN_ERRORS,
  ...COMMENT_ERRORS,
} as const satisfies OutcomeCopy<SolutionPageError>;

export async function generateMetadata({
  params,
}: PageProps<"/soluciones/[address]">): Promise<Metadata> {
  const { address } = await params;
  const [solution, openGraph, t] = await Promise.all([
    solutionAt(address),
    siteOpenGraph(),
    getTranslations("SolutionPage"),
  ]);
  const path = solutionPath(solution);
  // The link preview is the first Image, at 1600 px, as a Problem's is; with none, the site's own
  // picture.
  const [first] = solution.images;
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
      ...(first && {
        images: [
          {
            url: largeImagePath(first.key),
            type: "image/jpeg",
            width: first.width,
            height: first.height,
            alt: imageAlt(first, t("imageAlt", { name: solution.name })),
          },
        ],
      }),
    },
    // Only its poster reads a Hidden Solution, and their view is not one to find.
    ...(solution.hidden && { robots: { index: false, follow: false } }),
  };
}

// One Solution's page: its name with its count of Votes, its Categories and Tags, a sheet of its facts with the Problems it addresses, its Images
// if it has any, with "Eliminar esta imagen" under each for its poster, its description, the block
// that says it addresses another, the thread of its Comments with its forms, and the way to report it,
// with "Editar", "Agregar una imagen" and "Eliminar" beside it for its poster, and above them the notice that it was posted, a Report
// received, the changes saved, an Image added or deleted, or another Problem said. A Hidden one, which only its
// poster reads, says so instead of offering a Vote, the Report, an edit, an Image or another Problem, none
// of which the API would take; its poster may still remove it and delete its Images.
export default async function SolutionPage({
  params,
  searchParams,
}: PageProps<"/soluciones/[address]">) {
  const { address } = await params;
  const [solution, query, member, t, format] = await Promise.all([
    solutionAt(address),
    searchParams,
    currentMember(),
    getTranslations("SolutionPage"),
    getFormatter(),
  ]);
  // A Member who declines a new Privacy notice still reads a Solution they posted, to reach its
  // "Eliminar" before leaving.
  requireCurrentConsentUnlessTheirs(member, solution.postedByMe);
  const post = { kind: "solution", ...solution } as const;
  const thread = await threadAt(post, query.pagina);
  const { error } = query;
  const { repository, whereToUse, editedAt } = solution;
  const notice = readOutcome(NOTICES, query.aviso).copy;
  const { unknown } = readOutcome(ERRORS, error);
  // Not once it is shown again, when an old address would be wrong.
  const hiddenError = solution.hidden
    ? readOutcome(HIDDEN_ERRORS, error).copy
    : null;
  const editable = solution.postedByMe && !solution.hidden;
  const imageAddable = offersImageAdding(solution);
  // As on a Problem's page, only somebody logged in can have pressed the pill.
  const voteError =
    member !== null ? readOutcome(VOTE_ERRORS, error).copy : null;
  return (
    <main className="page">
      {unknown && <UnknownRefusal />}
      {notice === NOTICES[EDITED] && (
        <ClearStoredDraft form={DRAFT_FORMS.solutionEdit(solution.number)} />
      )}
      {(notice === NOTICES[POSTED] ||
        notice === NOTICES[POSTED_WITH_PROBLEM]) && (
        <ClearStoredDraft form={DRAFT_FORMS.newSolutionOfAnyRepository(null)} />
      )}
      {notice !== null && (
        <p className="form-status" role="status">
          {t(notice)}
        </p>
      )}
      {hiddenError !== null && (
        <p className="form-status" role="status">
          {t(hiddenError)}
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
      {voteError !== null && <VoteRefusedNotice copy={voteError} />}
      <p className="back-link">
        <Link href={solutionListPath()}>{t("back")}</Link>
      </p>
      <header className="page-header">
        <div className="solution-title">
          <h1>{solution.name}</h1>
          {/* Pressed here, the pill sends no `desde`, so the API answers back on this page. */}
          {!solution.hidden && (
            <VotePill
              kind="Solution"
              on={solution}
              loggedIn={member !== null}
              loginPath={logInToSolutionPath(solution.number)}
              spelled
            />
          )}
        </div>
        <SolutionFiling solution={solution} />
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
      {/* Deleting an Image is its poster's, Hidden or Blocked, as removing it is; the API refuses
          anyone else, and a Solution posted by nobody keeps its Images. */}
      <PostImages
        images={solution.images}
        alt={t("imageAlt", { name: solution.name })}
        poster={
          solution.postedByMe
            ? {
                position: (position) =>
                  t("imagePosition", {
                    position,
                    count: solution.images.length,
                  }),
                deleteLabel: t("deleteImage"),
                deletionPath: (key) => solutionImageDeletionPath(solution, key),
              }
            : null
        }
      />
      <PostDescription text={solution.description} />
      {!solution.hidden && (
        <AddressingBlock solution={solution} query={query} />
      )}
      <CommentThread post={post} thread={thread} query={query} />
      <p className="post-actions">
        {!solution.hidden && (
          <Link href={solutionReportFormPath(solution)}>{t("report")}</Link>
        )}
        {editable && (
          <Link href={solutionEditFormPath(solution)}>{t("edit")}</Link>
        )}
        {imageAddable && (
          <Link href={solutionImageFormPath(solution)}>
            {t("addImage", {
              count: solution.images.length,
              max: IMAGES_PER_POST_MAX,
            })}
          </Link>
        )}
        {solution.postedByMe && (
          <Link href={solutionRemovalFormPath(solution)}>{t("remove")}</Link>
        )}
      </p>
    </main>
  );
}
