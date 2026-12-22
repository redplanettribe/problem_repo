import Link from "next/link";
import { getTranslations } from "next-intl/server";
import type { ReactNode } from "react";
import { isKeyOf } from "@/lib/is-key-of";
import {
  isBlankProblem,
  type SolutionFormValues,
} from "@/lib/solution-form-values";
import {
  CategoriesField,
  filingRefusal,
  isFilingError,
  TagsField,
} from "./filing-fields";
import { type FormPurpose, formCopy } from "./problem-form/form-refused";
import { SOLUTION_CATEGORIES_ID } from "./problem-picker";
import { type ProblemAsked, ProblemSection } from "./problem-section";

// The codes the API sends a refused post or edit back with, one for each rule a text breaks, and
// the field it is about; those of the Categories and the Tags are with their fields
// (filing-fields.tsx). Any other code shows nothing.
const ERRORS = {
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
} as const;

type Field = (typeof ERRORS)[keyof typeof ERRORS]["field"];

/** Whether a code of the query string names a rule a field broke, which the form says under it. */
export function isSolutionFieldError(code: unknown): boolean {
  return isKeyOf(ERRORS, code) || isFilingError(code);
}

const TAGS_ID = "solution-tags";

// The form that posts a Solution, in the second step of either way in, or edits it: a plain one
// the browser itself posts to the Rust API at `action`, which answers 303 to a page of the site or
// back here with why, so it works without JavaScript. `required` and `maxLength` let the browser
// stop a blank or long answer first, as the posting form does. `repositoryUrl` is the checked
// address a post sends, which is not a field to type in; an edit sends none, as the Repository never
// changes.
//
// `values` are what the fields open with, or what was typed when a search or a refusal brought it
// back (solution-form-values.ts). When the text was too long to travel, a line here says how to
// recover it, but on the edit page, which says so itself, above the form.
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
  problem,
  error: code,
  tag,
}: {
  purpose: FormPurpose;
  action: string;
  cancelHref: string;
  repositoryUrl?: string;
  values: SolutionFormValues;
  justFilledIn?: boolean;
  problem?: ProblemAsked;
  error: string | string[] | undefined;
  tag: string | string[] | undefined;
}) {
  const [t, copy, filingRefused] = await Promise.all([
    getTranslations("SolutionForm"),
    formCopy(purpose),
    filingRefusal(code, tag),
  ]);
  const refused = isKeyOf(ERRORS, code) ? ERRORS[code] : undefined;
  const errorOn = (field: Field) =>
    refused?.field === field ? t(refused.copy, { purpose }) : null;
  const nameError = errorOn("name");
  const descriptionError = errorOn("description");
  const whereToUseError = errorOn("whereToUse");
  const filingField = (field: "categories" | "tags") => ({
    invalid: filingRefused?.field === field,
    error: filingRefused?.field === field ? filingRefused.sentence : undefined,
  });
  // Not the Tags, which a Problem may have filled in.
  const nothingCameBack =
    [values.name, values.description, values.whereToUse].every(
      (text) => text === "",
    ) &&
    (problem === undefined || isBlankProblem(problem.typed));

  return (
    <form className="proposal-form" method="post" action={action}>
      {repositoryUrl !== undefined && (
        <input type="hidden" name="repository" value={repositoryUrl} />
      )}
      {purpose === "post" &&
        (refused || filingRefused || (problem && code !== undefined)) &&
        nothingCameBack && <p className="proposal-recover">{copy.recover}</p>}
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
        <ProblemSection
          repositoryUrl={repositoryUrl}
          asked={problem}
          error={code}
        />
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
        <Link href={cancelHref}>{copy.cancel}</Link>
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
