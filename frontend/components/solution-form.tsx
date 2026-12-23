import Link from "next/link";
import { getTranslations } from "next-intl/server";
import type { ReactNode } from "react";
import type {
  ProposalPageError,
  SolutionEditPageError,
  SolutionFieldsCode,
  SolutionTextCode,
} from "@/lib/api/solutions";
import type { OutcomeCopy } from "@/lib/outcome-code";
import { CANCELS_THE_DRAFT, type FormDraftSettings } from "@/lib/form-draft";
import type { SolutionFormValues } from "@/lib/solution-form-values";
import {
  CategoriesField,
  FILING_ERRORS,
  filingSentence,
  TagsField,
} from "./filing-fields";
import { DraftKept } from "./form-draft/draft-kept";
import { FormDraft } from "./form-draft/form-draft";
import { type FormPurpose, formCopy } from "./problem-form/form-refused";
import { SOLUTION_CATEGORIES_ID } from "./problem-picker";
import {
  PROBLEM_ADDRESS_FIELDS,
  type ProblemAsked,
  ProblemSection,
} from "./problem-section";

/** What a form shows for each rule the text of a Solution breaks, and the field it is about. */
const SOLUTION_TEXT_ERRORS = {
  nombre: { copy: "errors.blankName", field: "name" },
  "nombre-largo": { copy: "errors.nameTooLong", field: "name" },
  descripcion: { copy: "errors.blankDescription", field: "description" },
  "descripcion-larga": {
    copy: "errors.descriptionTooLong",
    field: "description",
  },
  "uso-espacios": { copy: "errors.whereToUse.spaces", field: "whereToUse" },
  "uso-https": { copy: "errors.whereToUse.notHttps", field: "whereToUse" },
  "uso-credenciales": {
    copy: "errors.whereToUse.credentials",
    field: "whereToUse",
  },
  "uso-ip": { copy: "errors.whereToUse.ipAddress", field: "whereToUse" },
  "uso-dominio": {
    copy: "errors.whereToUse.notADomainName",
    field: "whereToUse",
  },
  "uso-largo": { copy: "errors.whereToUse.tooLong", field: "whereToUse" },
} as const satisfies OutcomeCopy<
  SolutionTextCode,
  { copy: string; field: "name" | "description" | "whereToUse" }
>;

/** What every form of a Solution shows for each code that refuses what its fields hold. */
export const SOLUTION_FIELDS_ERRORS = {
  ...SOLUTION_TEXT_ERRORS,
  ...FILING_ERRORS,
} as const satisfies OutcomeCopy<SolutionFieldsCode, unknown>;

/** What the second step of proposing a Solution shows for each code that refuses its form. */
export const PROPOSAL_ERRORS = {
  ...SOLUTION_FIELDS_ERRORS,
} as const satisfies OutcomeCopy<ProposalPageError, unknown>;

/**
 * What a Solution's edit page shows for each code that refuses an edit: the second step's, and the
 * block, by the name of its line in formCopy(), said only once it was lifted.
 */
export const SOLUTION_EDIT_ERRORS = {
  ...SOLUTION_FIELDS_ERRORS,
  bloqueado: "blockLifted",
} as const satisfies OutcomeCopy<SolutionEditPageError, unknown>;

/** The rule or the cap that refused what a field holds, which the form says under it. */
export type SolutionFieldRefusal =
  (typeof SOLUTION_FIELDS_ERRORS)[keyof typeof SOLUTION_FIELDS_ERRORS];

const TAGS_ID = "solution-tags";

// The form that posts a Solution, in the second step of either way in, or edits it: a plain one
// the browser itself posts to the Rust API at `action`, which answers 303 to a page of the site or
// back here with why, so it works without JavaScript. `required` and `maxLength` let the browser
// stop a blank or long answer first, as the posting form does. `repositoryUrl` is the checked
// address a post sends, which is not a field to type in; an edit sends none, as the Repository never
// changes.
//
// `values` are what the fields open with, or what was typed when a search or a refusal brought it
// back (solution-form-values.ts). `textMissing` says that a refusal left out one too long to travel, and
// a line here says where it is; the browser fills the form in from the `draft` it kept; the edit page says so itself, above the form, for a refusal it
// knows. `refusal` is the rule a field broke, null when none did, and `tag` the Tag it names.
//
// `problem` is given when no Problem's page was the start, and adds the part that asks for the
// Problem: one picked on the site or a new one. It goes before the Categories and the Tags, which
// are filled in from the one picked; `justFilledIn` says so above them, and that they may be
// changed. While a new one is written, a line there says that they are filed on both.
export async function SolutionForm({
  purpose,
  action,
  cancelHref,
  repositoryUrl,
  values,
  justFilledIn = false,
  textMissing = false,
  draft,
  problem,
  refusal,
  tag,
}: {
  purpose: FormPurpose;
  action: string;
  cancelHref: string;
  repositoryUrl?: string;
  values: SolutionFormValues;
  justFilledIn?: boolean;
  textMissing?: boolean;
  draft: FormDraftSettings;
  problem?: ProblemAsked;
  refusal: SolutionFieldRefusal | null;
  tag: string;
}) {
  const [t, copy] = await Promise.all([
    getTranslations("SolutionForm"),
    formCopy(purpose),
  ]);
  let sentence: string | null = null;
  if (refusal !== null) {
    sentence =
      refusal.field === "categories" || refusal.field === "tags"
        ? await filingSentence(refusal, tag)
        : t(refusal.copy, { purpose });
  }
  const errorOn = (field: SolutionFieldRefusal["field"]) =>
    refusal?.field === field ? sentence : null;
  const nameError = errorOn("name");
  const descriptionError = errorOn("description");
  const whereToUseError = errorOn("whereToUse");
  const filingField = (field: "categories" | "tags") => ({
    invalid: refusal?.field === field,
    error: errorOn(field) ?? undefined,
  });

  return (
    <form className="proposal-form" method="post" action={action}>
      <FormDraft {...draft} addressFields={problem && PROBLEM_ADDRESS_FIELDS} />
      {repositoryUrl !== undefined && (
        <input type="hidden" name="repository" value={repositoryUrl} />
      )}
      {textMissing && (
        <p className="proposal-recover">
          <DraftKept draftKey={draft.draftKey} kept={copy.kept}>
            {copy.recover}
          </DraftKept>
        </p>
      )}
      <label htmlFor="solution-name">{t("fields.name.label")}</label>
      <div>
        <input
          id="solution-name"
          name="name"
          required
          maxLength={120}
          defaultValue={values.name}
          aria-invalid={nameError !== null ? true : undefined}
          aria-describedby="solution-name-note"
        />
        <FieldNote
          id="solution-name-note"
          error={nameError}
          hint={t("fields.name.hint")}
        />
      </div>
      <label htmlFor="solution-description">
        {t("fields.description.label")}
      </label>
      <div>
        <textarea
          id="solution-description"
          name="description"
          required
          maxLength={5000}
          rows={8}
          defaultValue={values.description}
          aria-invalid={descriptionError !== null ? true : undefined}
          aria-describedby="solution-description-note"
        />
        <FieldNote
          id="solution-description-note"
          error={descriptionError}
          hint={t("fields.description.hint", { purpose })}
        />
      </div>
      <label htmlFor="solution-where-to-use">
        {t.rich("fields.whereToUse.label", {
          optional: (chunks: ReactNode) => (
            <span className="posting-optional">{chunks}</span>
          ),
        })}
      </label>
      <div>
        {/* Not `type="url"`, which would refuse an address with no scheme that the API takes. */}
        <input
          id="solution-where-to-use"
          name="where_to_use"
          type="text"
          inputMode="url"
          autoCapitalize="none"
          autoComplete="off"
          spellCheck={false}
          placeholder="https://"
          maxLength={200}
          defaultValue={values.whereToUse}
          aria-invalid={whereToUseError !== null ? true : undefined}
          aria-describedby={
            whereToUseError !== null ? "solution-where-to-use-note" : undefined
          }
        />
        <FieldNote id="solution-where-to-use-note" error={whereToUseError} />
      </div>
      {problem && repositoryUrl !== undefined && (
        <ProblemSection repositoryUrl={repositoryUrl} asked={problem} />
      )}
      {problem?.writing && (
        <p className="proposal-filled-in">{t("filedOnBoth")}</p>
      )}
      {justFilledIn && (
        <p className="proposal-filled-in" role="status">
          {t("filledIn")}
        </p>
      )}
      <div className="proposal-filing">
        <CategoriesField
          id={SOLUTION_CATEGORIES_ID}
          ticked={values.categories}
          {...filingField("categories")}
        />
      </div>
      <div className="proposal-filing">
        <TagsField
          id={TAGS_ID}
          post="Solution"
          value={values.tags}
          {...filingField("tags")}
        />
      </div>
      <div className="proposal-actions">
        <button type="submit" className="button">
          {purpose === "post" ? t("submit") : copy.submit}
        </button>
        <Link href={cancelHref} {...CANCELS_THE_DRAFT}>
          {copy.cancel}
        </Link>
      </div>
    </form>
  );
}

// The line under a field: what is wrong with what was sent, in place of the hint.
function FieldNote({
  id,
  error,
  hint,
}: {
  id: string;
  error: string | null;
  hint?: string;
}) {
  if (error !== null) {
    return (
      <p id={id} className="form-error" role="alert">
        {error}
      </p>
    );
  }
  return hint === undefined ? null : (
    <p id={id} className="form-hint">
      {hint}
    </p>
  );
}
