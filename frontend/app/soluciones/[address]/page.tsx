import type { Metadata } from "next";
import Link from "next/link";
import { getFormatter, getTranslations } from "next-intl/server";
import type { ReactNode } from "react";
import { OutsideLink } from "@/components/outside-link";
import { PostDescription } from "@/components/post-description";
import { PostedBy } from "@/components/posted-by";
import { imageAlt, PostImages } from "@/components/post-images";
import { RepositoryLink } from "@/components/repository-link";
import { SolutionFiling } from "@/components/solution-filing";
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
import { currentMember } from "@/lib/api/members";
import { solutionReportFormPath } from "@/lib/api/reports";
import {
  logInToSolutionPath,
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
import { AddressingBlock } from "./_components/addressing-block";

// What the API's 303 says in `aviso` once something was done, and the line the page says it with,
// as a Problem's page does: `reporte` once it received a Report, stored or not, `editado` once
// its poster saved the edit form, changed or not, `solucion-publicada` once it was posted from its
// Repository and not from a Problem's page, which says so itself,
// `solucion-y-problema-publicados` once a new Problem was posted with it, `imagen-agregada` and `imagen-eliminada` once
// an Image was added or deleted, and `solucion-enlazada` once a Member said in the block here that
// it addresses another Problem.
const NOTICES = {
  reporte: "reported",
  editado: "edited",
  "solucion-publicada": "posted",
  "solucion-y-problema-publicados": "postedWithProblem",
  "imagen-agregada": "imageAdded",
  "imagen-eliminada": "imageDeleted",
  "solucion-enlazada": "addressesAnother",
} as const;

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
// that says it addresses another, and the way to report it, with "Editar", "Agregar una imagen" and
// "Eliminar" beside it for its poster, and above them the notice that it was posted, a Report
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
  const { aviso, error } = query;
  const { repository, whereToUse, editedAt } = solution;
  const notice = isKeyOf(NOTICES, aviso) ? t(NOTICES[aviso]) : null;
  // The API sends the browser here with `error=edicion-oculto` when the edit was refused because
  // the Solution is Hidden, which only its poster reads.
  const editHidden = solution.hidden && error === "edicion-oculto";
  const editable = solution.postedByMe && !solution.hidden;
  const imageAddable = offersImageAdding(solution);
  // As on a Problem's page: a Blocked Member's refused press of the pill comes back here.
  const voteBlocked = member !== null && error === "voto-bloqueado";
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
      {voteBlocked && (
        <VoteRefusedNotice copy={VOTE_ERRORS["voto-bloqueado"]} />
      )}
      <p className="back-link">
        <Link href={solutionListPath()}>{t("back")}</Link>
      </p>
      <header className="page-header">
        <div className="solution-title">
          <h1>{solution.name}</h1>
          {/* Pressed here, the pill sends no `desde`, so the API answers back on this page. */}
          {!solution.hidden && (
            <VotePill
              post="Solution"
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
