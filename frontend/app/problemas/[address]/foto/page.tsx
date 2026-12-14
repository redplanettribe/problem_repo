import type { Metadata } from "next";
import Link from "next/link";
import { notFound, redirect } from "next/navigation";
import { getTranslations } from "next-intl/server";
import type { ReactNode } from "react";
import {
  addImagePath,
  IMAGES_PER_PROBLEM_MAX,
  type ImageAdding,
  imageFormPath,
} from "@/lib/api/images";
import { logInToProblemPath, problemPath } from "@/lib/api/problems";
import { currentMemberWithCurrentConsent } from "@/lib/consent";
import { problemAt } from "@/lib/problem-address";

// The Problem this page adds an Image to: only the Member who posted it, and never once it is
// Hidden, as for the edit page, so a Hidden one, and anyone else's, is the 404 page. Nobody
// logged in is sent to log in and come back to the Problem; a Member whose consent is to an
// older Privacy notice is asked to accept the current one first.
async function addableAt(segment: string) {
  const [problem, member] = await Promise.all([
    problemAt(segment, imageFormPath),
    currentMemberWithCurrentConsent(),
  ]);
  if (!member) redirect(logInToProblemPath(problem.number));
  if (!problem.postedByMe || problem.hidden) notFound();
  return problem;
}

export async function generateMetadata({
  params,
}: PageProps<"/problemas/[address]/foto">): Promise<Metadata> {
  const { address } = await params;
  const [, t] = await Promise.all([
    addableAt(address),
    getTranslations("ImagePage"),
  ]);
  return {
    title: t("title"),
    // A form behind a login, not content: the Problem's own page is the one to find.
    robots: { index: false, follow: false },
  };
}

// The codes the API sends a refused upload back with, and the field each is shown above. Any
// other code shows nothing: the caps and the three Images come from the page's own read.
const REFUSALS = {
  pesada: { copy: "refused.tooHeavy", field: "file" },
  ilegible: { copy: "refused.unreadable", field: "file" },
  ocupado: { copy: "refused.busy", field: "file" },
  "descripcion-larga": {
    copy: "refused.descriptionTooLong",
    field: "description",
  },
} as const;

function isKnownRefusal(value: unknown): value is keyof typeof REFUSALS {
  return typeof value === "string" && Object.hasOwn(REFUSALS, value);
}

// The sentence that replaces the form while the read says one more Image would be refused. A
// Hidden Problem never gets here: its form is the 404 page.
async function closedCopy(adding: ImageAdding | null) {
  const refusal = adding?.refusal;
  if (!refusal || refusal === "hidden") return undefined;
  const t = await getTranslations("ImagePage.closed");
  const { wait } = adding;
  let waitCopy = "";
  if (wait !== null) {
    waitCopy =
      "minutes" in wait
        ? t("minutes", { count: wait.minutes })
        : t("hours", { count: wait.hours });
  }
  switch (refusal) {
    case "three":
      return t("three");
    case "siteWide":
      return t("siteWide");
    case "firstDay":
      return t("firstDay", { wait: waitCopy });
    case "perDay":
      return t("perDay", { wait: waitCopy });
  }
}

// The page where a Problem's poster adds one Image, at its address followed by /foto, which
// answers 308 and 404 by the same rules as the Problem's page. A short page at the site's width,
// as the Report form is: the way back, the heading with the Problem and its count, then the
// form, or the one sentence of its read that says why no Image may be added now. A refused file
// comes back here with its reason above the file field; the description typed is lost with it,
// as nothing typed travels in the URL.
export default async function ImagePage({
  params,
  searchParams,
}: PageProps<"/problemas/[address]/foto">) {
  const { address } = await params;
  // Who may see the page first, as on the edit page.
  const problem = await addableAt(address);
  const [query, t, closed] = await Promise.all([
    searchParams,
    getTranslations("ImagePage"),
    closedCopy(problem.imageAdding),
  ]);
  const refusal = isKnownRefusal(query.error)
    ? REFUSALS[query.error]
    : undefined;
  const refusalOn = (field: "file" | "description") =>
    refusal?.field === field ? t(refusal.copy) : undefined;
  const fileError = refusalOn("file");
  const descriptionError = refusalOn("description");
  const back = problemPath(problem);

  return (
    <main className="page">
      <p className="back-link">
        <Link href={back}>{t("back")}</Link>
      </p>
      <header className="page-header">
        <h1>{t("title")}</h1>
        <p>
          {t("lead", {
            title: problem.title,
            count: problem.images.length,
            max: IMAGES_PER_PROBLEM_MAX,
          })}
        </p>
      </header>
      {closed ? (
        <p className="form-status" role="status">
          {closed}
        </p>
      ) : (
        // The site's first multipart form, which the browser itself posts to the Rust API with
        // no JavaScript (ADR 0001); it answers 303 to the Problem's page or back here with why.
        // The description comes before the file, so a body Next.js cut short at 10 MiB loses
        // only the end of the file, and the API still answers with the reason.
        <form
          className="form report-form image-form"
          method="post"
          action={addImagePath(problem.number)}
          encType="multipart/form-data"
        >
          <label htmlFor="image-description">
            {t.rich("descriptionLabel", {
              optional: (chunks: ReactNode) => (
                <span className="posting-optional">{chunks}</span>
              ),
            })}
          </label>
          <p id="image-description-hint" className="form-hint">
            {t("descriptionHint")}
          </p>
          {descriptionError && (
            <p id="image-description-error" className="form-error" role="alert">
              {descriptionError}
            </p>
          )}
          <input
            id="image-description"
            name="description"
            type="text"
            maxLength={200}
            aria-invalid={descriptionError ? true : undefined}
            aria-describedby={
              descriptionError
                ? "image-description-hint image-description-error"
                : "image-description-hint"
            }
          />
          <label htmlFor="image-file">{t("fileLabel")}</label>
          <p id="image-file-hint" className="form-hint">
            {t("fileHint")}
          </p>
          {fileError && (
            <p id="image-file-error" className="form-error" role="alert">
              {fileError}
            </p>
          )}
          {/* The browser's own control, which on a phone offers the library and the camera.
              `accept` narrows what it offers; the API tells the file from its bytes all the
              same. */}
          <input
            id="image-file"
            className="file-field"
            name="file"
            type="file"
            accept="image/jpeg,image/png,image/webp"
            required
            aria-invalid={fileError ? true : undefined}
            aria-describedby={
              fileError ? "image-file-hint image-file-error" : "image-file-hint"
            }
          />
          {/* What not to upload, read just before the button; a rule to know, not a box to
              tick. */}
          <p className="image-guidance">{t("guidance")}</p>
          <button type="submit">{t("submit")}</button>
        </form>
      )}
      <div className="form-links">
        <Link href={back}>{t("cancel")}</Link>
      </div>
    </main>
  );
}
