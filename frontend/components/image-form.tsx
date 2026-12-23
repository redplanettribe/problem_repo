import Link from "next/link";
import { getTranslations } from "next-intl/server";
import type { ReactNode } from "react";
import { UnknownRefusal } from "@/components/unknown-refusal";
import {
  IMAGE_DESCRIPTION_CHARS_MAX,
  IMAGES_PER_POST_MAX,
  type ImageAdding,
  type ImagePageError,
} from "@/lib/api/images";
import {
  type OutcomeCopy,
  readOutcome,
  SHOWN_FROM_STATE,
} from "@/lib/outcome-code";

// What refused an upload, and the field each is shown above. The caps come from the post's own
// read, as the three Images do, which have no code.
const ERRORS = {
  pesada: { copy: "refused.tooHeavy", field: "file" },
  ilegible: { copy: "refused.unreadable", field: "file" },
  ocupado: { copy: "refused.busy", field: "file" },
  "descripcion-larga": {
    copy: "refused.descriptionTooLong",
    field: "description",
  },
  "limite-sitio": SHOWN_FROM_STATE,
  "limite-primer-dia": SHOWN_FROM_STATE,
  "limite-diario": SHOWN_FROM_STATE,
} as const satisfies OutcomeCopy<
  ImagePageError,
  { copy: string; field: "file" | "description" }
>;

// The sentence that replaces the form while the read says one more Image would be refused, so
// the poster is not left to choose a file only to have it refused. A Hidden post never gets
// here: its form is the 404 page. The daily caps say "mañana", as the spec's copy does, and do
// not read the wait.
const CLOSED = {
  three: "closed.three",
  siteWide: "closed.siteWide",
  firstDay: "closed.firstDay",
  perDay: "closed.perDay",
} as const;

/**
 * The page where the poster of a Problem or a Solution adds one Image, the same form for both:
 * only the copy of `namespace` differs, since a Problem says "foto" where a Solution says
 * "imagen". A short page at the site's width, as the Report form is: the way back, the heading
 * with the post and its count, then the form, or the one sentence of its read that says why no
 * Image may be added now. A refused file comes back with its reason, the `error` of the query
 * string, above the file field; the description typed is lost with it, as nothing typed travels
 * in the URL.
 */
export async function ImageForm({
  namespace,
  title,
  count,
  imageAdding,
  error,
  action,
  back,
}: {
  namespace: "ImagePage" | "SolutionImagePage";
  /** The post's title or name. */
  title: string;
  /** How many Images the post holds now. */
  count: number;
  imageAdding: ImageAdding | null;
  /** The query string's `error`, as the page received it. */
  error: string | string[] | undefined;
  /** Where the form posts, the API's route that adds an Image to this post. */
  action: string;
  /** The post's page, which the way back and "Cancelar" lead to. */
  back: string;
}) {
  const t = await getTranslations(namespace);
  const refused = imageAdding?.refusal;
  const closed =
    refused && refused !== "hidden" ? t(CLOSED[refused]) : undefined;
  const { copy: refusal, unknown } = readOutcome(ERRORS, error);
  const refusalOn = (field: "file" | "description") =>
    refusal?.field === field ? t(refusal.copy) : undefined;
  const fileError = refusalOn("file");
  const descriptionError = refusalOn("description");

  return (
    <main className="page">
      {unknown && <UnknownRefusal />}
      <p className="back-link">
        <Link href={back}>{t("back")}</Link>
      </p>
      <header className="page-header">
        <h1>{t("title")}</h1>
        <p>{t("lead", { title, count, max: IMAGES_PER_POST_MAX })}</p>
      </header>
      {closed ? (
        <p className="form-status" role="status">
          {closed}
        </p>
      ) : (
        // A multipart form, which the browser itself posts to the Rust API with no JavaScript
        // (ADR 0001); it answers 303 to the post's page or back here with why. The description
        // comes before the file, so a body Next.js cut short at 10 MiB loses only the end of the
        // file, and the API still answers with the reason.
        <form
          className="form report-form image-form"
          method="post"
          action={action}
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
            maxLength={IMAGE_DESCRIPTION_CHARS_MAX}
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
