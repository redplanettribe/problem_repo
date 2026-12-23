import { getTranslations } from "next-intl/server";
import type { ReactNode } from "react";
import { FILING_ERRORS } from "@/components/filing-fields";
import { DraftKept } from "@/components/form-draft/draft-kept";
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

const DUPLICATE = "duplicado" satisfies ProblemFormCode;

const BLOCKED = "bloqueado" satisfies ProblemFormCode;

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
 * summary's heading, its lines on what was typed, and its line when a block was lifted. `kept` and
 * `keptForLater` are said when the tab holds a draft, in the form or until there is one, and
 * `recover` when it holds none. An edit's summary then also says that the form below it holds the
 * text as stored; a post's form comes back empty, which needs no saying.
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
      kept: t("refused.kept"),
      keptForLater: t("refused.keptForLater"),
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
    kept: t("refused.kept"),
    keptForLater: t("refused.keptForLater"),
    recover: t("refused.recover"),
    blockLifted: t("refused.blockLifted"),
  };
}

// The one summary of a refused post or edit: it was not saved, why when there is a reason to
// give here, and where what was written is: in the draft the tab keeps (ADR 0019) or, without one, as
// without JavaScript, perhaps a step Back in the browser, which not every browser recovers it with.
// `formBelow` says that the form is under the summary, rather than a block in its place, and what the
// server filled it with: `typed`, as a Solution's, leaves nothing to say, and `typed-in-part` lacks a
// text too long to travel.
export async function FormRefused({
  purpose,
  draftKey,
  reason,
  formBelow,
}: {
  purpose: FormPurpose;
  draftKey: string;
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
          <DraftKept
            draftKey={draftKey}
            kept={formBelow === undefined ? copy.keptForLater : copy.kept}
          >
            {formBelow === "stored" &&
              copy.stored !== null &&
              `${copy.stored} `}
            {copy.recover}
          </DraftKept>
        </p>
      )}
    </div>
  );
}
