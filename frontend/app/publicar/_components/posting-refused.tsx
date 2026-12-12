import { getTranslations } from "next-intl/server";
import type { ReactNode } from "react";

// The outcome codes the API sends the browser back here with when it refuses a post: one for
// each rule of the entity a field breaks (with the field it is about), the duplicate, and the
// block and the caps, which the posting state may still name or may have lifted by now.
export const FIELD_ERRORS = {
  titulo: { copy: "refused.blankTitle", field: "title" },
  "titulo-largo": { copy: "refused.titleTooLong", field: "title" },
  descripcion: { copy: "refused.blankDescription", field: "description" },
  "descripcion-larga": {
    copy: "refused.descriptionTooLong",
    field: "description",
  },
  "lugar-largo": { copy: "refused.placeTooLong", field: "place" },
} as const;

export const DUPLICATE = "duplicado";

export const CLOSED_ERRORS = {
  bloqueado: "refused.blockLifted",
  "limite-sitio": "refused.siteWidePassed",
  "limite-minuto": "refused.capPassed",
  "limite-primer-dia": "refused.capPassed",
  "limite-diario": "refused.capPassed",
} as const;

export function isFieldError(
  value: unknown,
): value is keyof typeof FIELD_ERRORS {
  return typeof value === "string" && Object.hasOwn(FIELD_ERRORS, value);
}

export function isClosedError(
  value: unknown,
): value is keyof typeof CLOSED_ERRORS {
  return typeof value === "string" && Object.hasOwn(CLOSED_ERRORS, value);
}

// Whether the browser came back from a post the API refused, so the Member may have lost a
// text: only then does the page say so, since a page merely requested had nothing written.
export function wasRefused(value: unknown): boolean {
  return isFieldError(value) || isClosedError(value) || value === DUPLICATE;
}

// The one summary of a refused post: it was not published, why when there is a reason to give
// here, and that the browser's Back recovers what was written, since nothing typed travels in
// the URL and no draft is kept.
export async function PostingRefused({ reason }: { reason?: ReactNode }) {
  const t = await getTranslations("PostingPage.refused");
  return (
    <div className="posting-summary posting-summary-error" role="alert">
      <h2>{t("heading")}</h2>
      {reason && <p>{reason}</p>}
      <p>{t("recover")}</p>
    </div>
  );
}
