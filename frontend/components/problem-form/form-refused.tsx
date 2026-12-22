import { getTranslations } from "next-intl/server";
import type { ReactNode } from "react";
import { FILING_ERRORS } from "@/components/filing-fields";
import type {
  PostingCapCode,
  PostingPageError,
  ProblemEditPageError,
  ProblemFormCode,
  ProblemTextCode,
} from "@/lib/api/problems";
import type { OutcomeCopy } from "@/lib/outcome-code";

// What the form of a Problem is for: posting a new one at /publicar, or editing one its Member
// posted at its address followed by /editar. The two share the questions, the summary and the codes
// but those of the posting caps; only the words around them differ. A Solution's form has the same two purposes, with
// codes of its own (solution-form.tsx), and its edit page shows the same summary.
export type FormPurpose = "post" | "edit";

/** What a form shows for each rule the text of a Problem breaks, and the field it is about. */
export const PROBLEM_TEXT_ERRORS = {
  titulo: { copy: "refused.blankTitle", field: "title" },
  "titulo-largo": { copy: "refused.titleTooLong", field: "title" },
  descripcion: { copy: "refused.blankDescription", field: "description" },
  "descripcion-larga": {
    copy: "refused.descriptionTooLong",
    field: "description",
  },
  "lugar-largo": { copy: "refused.placeTooLong", field: "place" },
} as const satisfies OutcomeCopy<
  ProblemTextCode,
  { copy: string; field: "title" | "description" | "place" }
>;

/**
 * What a form shows for each posting cap that refused it, once the posting state no longer names
 * one: while it does, the page says so from there.
 */
export const POSTING_CAP_ERRORS = {
  "limite-sitio": "refused.siteWidePassed",
  "limite-minuto": "refused.capPassed",
  "limite-primer-dia": "refused.capPassed",
  "limite-diario": "refused.capPassed",
} as const satisfies OutcomeCopy<PostingCapCode>;

export const DUPLICATE = "duplicado" satisfies ProblemFormCode;

export const BLOCKED = "bloqueado" satisfies ProblemFormCode;

// The block, as a cap, is said here only once it was lifted.
const PROBLEM_FORM_ERRORS = {
  [DUPLICATE]: "refused.duplicate",
  [BLOCKED]: "refused.blockLifted",
} as const satisfies OutcomeCopy<ProblemFormCode>;

/** What the edit page of a Problem shows for each code that refuses an edit. */
export const EDIT_ERRORS = {
  ...PROBLEM_TEXT_ERRORS,
  ...FILING_ERRORS,
  ...PROBLEM_FORM_ERRORS,
} as const satisfies OutcomeCopy<ProblemEditPageError, unknown>;

/** What /publicar shows for each code that refuses a post: an edit's, and the posting caps. */
export const POSTING_ERRORS = {
  ...PROBLEM_TEXT_ERRORS,
  ...FILING_ERRORS,
  ...PROBLEM_FORM_ERRORS,
  ...POSTING_CAP_ERRORS,
} as const satisfies OutcomeCopy<PostingPageError, unknown>;

/** Why a post or an edit was refused, as the form's summary says it. */
export type ProblemRefusal =
  (typeof POSTING_ERRORS)[keyof typeof POSTING_ERRORS];

/**
 * The words that differ between posting and editing: the button, the way out, and the
 * summary's heading, its line on recovering the text, and its line when a block was lifted.
 * An edit's summary also says when the form below it holds the text as stored; a post's form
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
// give here, and that the browser's Back recovers what was written, since nothing typed in a
// Problem's form travels in the URL and no draft is kept. A refused edit's form shows the text as
// stored, not the one refused, so Back is the only way to what was typed there too. `formBelow` says that
// the form is under the summary, rather than a block in its place, and what it holds: `typed`, as a
// Solution's does, leaves nothing to recover, and `typed-in-part` lacks a text too long to travel.
export async function FormRefused({
  purpose,
  reason,
  formBelow,
}: {
  purpose: FormPurpose;
  reason?: ReactNode;
  formBelow?: "stored" | "typed" | "typed-in-part";
}) {
  const copy = await formCopy(purpose);
  return (
    <div className="posting-summary posting-summary-error" role="alert">
      <h2>{copy.heading}</h2>
      {reason && <p>{reason}</p>}
      {formBelow !== "typed" && (
        <p>
          {formBelow === "stored" && copy.stored !== null && `${copy.stored} `}
          {copy.recover}
        </p>
      )}
    </div>
  );
}
