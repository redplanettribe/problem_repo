import { getTranslations } from "next-intl/server";
import type { ReactNode } from "react";

// What the form of a Problem is for: posting a new one at /publicar, or editing one its Member
// posted at its address followed by /editar. The two share the questions, the codes and the
// summary; only the words around them differ. A Solution's form has the same two purposes, with
// codes of its own (solution-form.tsx), and its edit page shows the same summary.
export type FormPurpose = "post" | "edit";

// The outcome codes the API sends the browser back to the form with when it refuses a post or
// an edit: one for each rule a field breaks (with the field it is about), those that name the
// Tag they refused, the duplicate, and the block and the caps, which the posting state may still
// name or may have lifted by now. An edit fills no posting cap, so it is only ever sent back with
// the block; the cap on new Tags refuses an edit as it does a post, and is judged on the form
// sent, never by the posting state, so it stays a refusal of what was typed.
export const FIELD_ERRORS = {
  titulo: { copy: "refused.blankTitle", field: "title" },
  "titulo-largo": { copy: "refused.titleTooLong", field: "title" },
  descripcion: { copy: "refused.blankDescription", field: "description" },
  "descripcion-larga": {
    copy: "refused.descriptionTooLong",
    field: "description",
  },
  "lugar-largo": { copy: "refused.placeTooLong", field: "place" },
  categoria: { copy: "refused.noCategory", field: "categories" },
  "categorias-demasiadas": {
    copy: "refused.tooManyCategories",
    field: "categories",
  },
  "categoria-otro": { copy: "refused.otherAlone", field: "categories" },
  "etiquetas-demasiadas": { copy: "refused.tooManyTags", field: "tags" },
  "limite-etiquetas": { copy: "refused.tagCap", field: "tags" },
} as const;

// The refusals of the Tags field that name the first Tag refused, which the API sends as
// `etiqueta=<tag>` beside the code.
export const NAMED_TAG_ERRORS = {
  "etiqueta-forma": "refused.tagShape",
  "etiqueta-no-disponible": "refused.tagUnavailable",
} as const;

export const DUPLICATE = "duplicado";

export const BLOCKED = "bloqueado";

export const CLOSED_ERRORS = {
  [BLOCKED]: "refused.blockLifted",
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

export function isNamedTagError(
  value: unknown,
): value is keyof typeof NAMED_TAG_ERRORS {
  return typeof value === "string" && Object.hasOwn(NAMED_TAG_ERRORS, value);
}

// Whether the code names a block or a cap that refused the form; an edit is refused by the
// block alone.
export function isClosedError(
  purpose: FormPurpose,
  value: unknown,
): value is keyof typeof CLOSED_ERRORS {
  if (purpose === "edit") return value === BLOCKED;
  return typeof value === "string" && Object.hasOwn(CLOSED_ERRORS, value);
}

// Whether the browser came back from a post or an edit the API refused, so the Member may have
// lost a text: only then does the page say so, since a page merely requested had nothing
// written.
export function wasRefused(purpose: FormPurpose, value: unknown): boolean {
  return (
    isFieldError(value) ||
    isNamedTagError(value) ||
    isClosedError(purpose, value) ||
    value === DUPLICATE
  );
}

/**
 * The words that differ between posting and editing: the button, the way out, and the
 * summary's heading, its line on recovering the text, and its line when a block was lifted.
 * An edit's summary also says that the form below it holds the text as stored; a post's form
 * comes back empty, which needs no saying.
 * Each purpose reads its own namespace, so a missing key is a type error in either.
 */
export async function formCopy(purpose: FormPurpose) {
  if (purpose === "post") {
    const t = await getTranslations("PostingPage");
    return {
      submit: t("submit"),
      cancel: t("cancel"),
      heading: t("refused.heading"),
      stored: null,
      recover: t("refused.recover"),
      blockLifted: t("refused.blockLifted"),
    };
  }
  const t = await getTranslations("EditPage");
  return {
    submit: t("submit"),
    cancel: t("cancel"),
    heading: t("refused.heading"),
    stored: t("refused.stored"),
    recover: t("refused.recover"),
    blockLifted: t("refused.blockLifted"),
  };
}

// The one summary of a refused post or edit: it was not saved, why when there is a reason to
// give here, and that the browser's Back recovers what was written, since nothing typed travels
// in the URL and no draft is kept. A refused edit's form shows the text as stored, not the one
// refused, so Back is the only way to what was typed there too; `aboveForm` says the form is
// under the summary, rather than a block in its place.
export async function FormRefused({
  purpose,
  reason,
  aboveForm = false,
}: {
  purpose: FormPurpose;
  reason?: ReactNode;
  aboveForm?: boolean;
}) {
  const copy = await formCopy(purpose);
  return (
    <div className="posting-summary posting-summary-error" role="alert">
      <h2>{copy.heading}</h2>
      {reason && <p>{reason}</p>}
      <p>
        {aboveForm && copy.stored !== null && `${copy.stored} `}
        {copy.recover}
      </p>
    </div>
  );
}
