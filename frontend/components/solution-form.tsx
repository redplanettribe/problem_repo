import Link from "next/link";
import { getTranslations } from "next-intl/server";
import type { ReactNode } from "react";
import { isKeyOf } from "@/lib/is-key-of";
import { type FormPurpose, formCopy } from "./problem-form/form-refused";
import { ProblemPicker } from "./problem-picker";

// The codes the API sends a refused post or edit back with, one for each rule a field breaks,
// and the field it is about. Any other code shows nothing.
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
  return isKeyOf(ERRORS, code);
}

/** What the three fields open with: empty to post, what was typed when a search or a refusal
 * brought it back, or the Solution as stored to edit it. */
export type SolutionFormValues = {
  name: string;
  description: string;
  whereToUse: string;
};

const EMPTY: SolutionFormValues = { name: "", description: "", whereToUse: "" };

/** The slugs of the Categories and the Tags the form sends. */
export type SolutionFiling = { categories: string[]; tags: string[] };

const UNFILED: SolutionFiling = { categories: [], tags: [] };

// The form that posts a Solution, in the second step of either way in, or edits it: a plain one
// the browser itself posts to the Rust API at `action`, which answers 303 to a page of the site or
// back here with why, so it works without JavaScript. `required` and `maxLength` let the browser
// stop a blank or long answer first, as the posting form does. `repositoryUrl` is the checked
// address a post sends, which is not a field to type in; an edit sends none, as the Repository never
// changes.
//
// `search` is given when no Problem's page was the start, and adds the part that asks for the
// Problem: the words searched and the number picked. That form comes back from a search or a
// refusal with what was typed. The others come back with what they opened with, since nothing typed
// in them travels in the URL: posting, a line here says how to recover it, as it does in the first
// when the text was too long to travel; the edit page says so itself, above the form.
//
// `filing` goes in hidden fields, since the API refuses a Solution under no Category; #416 puts the
// fields of the Categories and the Tags in their place. Until then one with no Category is filed
// under "Otro", though ADR 0027 has the Member choose.
export async function SolutionForm({
  purpose,
  action,
  cancelHref,
  repositoryUrl,
  values = EMPTY,
  filing: { categories, tags } = UNFILED,
  search,
  error: code,
}: {
  purpose: FormPurpose;
  action: string;
  cancelHref: string;
  repositoryUrl?: string;
  values?: SolutionFormValues;
  filing?: SolutionFiling;
  search?: { words: string; picked: number | null };
  error: string | string[] | undefined;
}) {
  const [t, copy] = await Promise.all([
    getTranslations("SolutionForm"),
    formCopy(purpose),
  ]);
  const refused = isKeyOf(ERRORS, code) ? ERRORS[code] : undefined;
  const errorOn = (field: Field) =>
    refused?.field === field ? t(refused.copy, { purpose }) : null;
  const nameError = errorOn("name");
  const descriptionError = errorOn("description");
  const whereToUseError = errorOn("whereToUse");
  const nothingCameBack = Object.values(values).every((value) => value === "");

  return (
    <form className="proposal-form" method="post" action={action}>
      {repositoryUrl !== undefined && (
        <input type="hidden" name="repository" value={repositoryUrl} />
      )}
      {(categories.length > 0 ? categories : ["otro"]).map((slug) => (
        <input key={slug} type="hidden" name="category" value={slug} />
      ))}
      {tags.length > 0 && (
        <input type="hidden" name="tags" value={tags.join(", ")} />
      )}
      {purpose === "post" &&
        (refused || (search && code !== undefined)) &&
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
      {search && repositoryUrl !== undefined && (
        <ProblemPicker {...search} repositoryUrl={repositoryUrl} error={code} />
      )}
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
