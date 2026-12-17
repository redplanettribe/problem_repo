import Link from "next/link";
import { getTranslations } from "next-intl/server";
import type { ReactNode } from "react";
import { type Problem, problemPath } from "@/lib/api/problems";
import {
  postSolutionPath,
  type Repository,
  repositoryAddress,
} from "@/lib/api/solutions";

// The codes the API sends a refused post back with, one for each rule a field breaks, and the
// field it is about. Any other code shows nothing.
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

function isKnownError(value: unknown): value is keyof typeof ERRORS {
  return typeof value === "string" && Object.hasOwn(ERRORS, value);
}

// The form that posts a Solution: a plain one the browser itself posts to the Rust API, which
// answers 303 to the Problem's page or back here with why, so it works without JavaScript.
// `required` and `maxLength` let the browser stop a blank or long answer first, as the posting
// form does. A refused form comes back empty but for the Repository, which is the checked address
// and not a field to type in: nothing typed travels in the URL, so a line says how to recover it.
export async function SolutionForm({
  problem,
  repository,
  error: code,
}: {
  problem: Problem;
  repository: Repository;
  error: string | string[] | undefined;
}) {
  const [t, tPosting] = await Promise.all([
    getTranslations("ProposalPage"),
    getTranslations("PostingPage"),
  ]);
  const refused = isKnownError(code) ? ERRORS[code] : undefined;
  const errorOn = (field: Field) =>
    refused?.field === field ? t(refused.copy) : null;
  const nameError = errorOn("name");
  const descriptionError = errorOn("description");
  const whereToUseError = errorOn("whereToUse");

  return (
    <form
      className="proposal-form"
      method="post"
      action={postSolutionPath(problem.number)}
    >
      <input
        type="hidden"
        name="repository"
        value={`https://${repositoryAddress(repository)}`}
      />
      {refused && (
        <p className="proposal-recover">{tPosting("refused.recover")}</p>
      )}
      <label htmlFor="solution-name">{t("fields.name.label")}</label>
      <div>
        <input
          id="solution-name"
          name="name"
          required
          maxLength={120}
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
          aria-invalid={descriptionError !== null ? true : undefined}
          aria-describedby="solution-description-note"
        />
        <FieldNote
          id="solution-description-note"
          error={descriptionError}
          hint={t("fields.description.hint")}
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
          aria-invalid={whereToUseError !== null ? true : undefined}
          aria-describedby={
            whereToUseError !== null ? "solution-where-to-use-note" : undefined
          }
        />
        <FieldNote id="solution-where-to-use-note" error={whereToUseError} />
      </div>
      <div className="proposal-actions">
        <button type="submit" className="button">
          {t("submit")}
        </button>
        <Link href={problemPath(problem)}>{t("cancel")}</Link>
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
