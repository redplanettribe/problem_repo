import { getTranslations } from "next-intl/server";
import type { ReactNode } from "react";
import { describedBy, FieldError } from "@/components/field-error";

// What each question is given. `id` is the field's, which its hint, its limit and its error build
// theirs from. A form that says why under each field gives the sentence as `error`; one that says it
// in a summary marks the field `invalid` alone.
type QuestionProps = {
  id: string;
  name: string;
  value: string;
  invalid: boolean;
  error?: string;
};

/** "¿Cuál es el Problema?", its title. */
export async function TitleQuestion({
  id,
  name,
  value,
  invalid,
  error,
}: QuestionProps) {
  const t = await getTranslations("PostingPage.questions.title");
  return (
    <>
      <label htmlFor={id}>{t("label")}</label>
      <p id={`${id}-hint`} className="form-hint">
        {t("hint")}
      </p>
      <FieldError id={`${id}-error`} error={error} />
      <input
        id={id}
        name={name}
        required
        maxLength={120}
        defaultValue={value}
        aria-invalid={invalid ? true : undefined}
        aria-describedby={describedBy(
          `${id}-hint`,
          error && `${id}-error`,
          `${id}-limit`,
        )}
      />
      <p id={`${id}-limit`} className="posting-limit">
        {t("limit")}
      </p>
    </>
  );
}

/** "Cuéntalo con detalle", its description. */
export async function DescriptionQuestion({
  id,
  name,
  value,
  rows,
  invalid,
  error,
}: QuestionProps & { rows: number }) {
  const t = await getTranslations("PostingPage.questions.description");
  return (
    <>
      <label htmlFor={id}>{t("label")}</label>
      <ul id={`${id}-hint`} className="form-hint">
        <li>{t("hints.who")}</li>
        <li>{t("hints.today")}</li>
        <li>{t("hints.change")}</li>
      </ul>
      <FieldError id={`${id}-error`} error={error} />
      <textarea
        id={id}
        name={name}
        required
        maxLength={5000}
        rows={rows}
        defaultValue={value}
        aria-invalid={invalid ? true : undefined}
        aria-describedby={describedBy(
          `${id}-hint`,
          error && `${id}-error`,
          `${id}-limit`,
        )}
      />
      <p id={`${id}-limit`} className="posting-limit">
        {t("limit")}
      </p>
    </>
  );
}

/** "¿Dónde ocurre?", its Place, which may be left empty. */
export async function PlaceQuestion({
  id,
  name,
  value,
  invalid,
  error,
}: QuestionProps) {
  const t = await getTranslations("PostingPage.questions.place");
  return (
    <>
      <label htmlFor={id}>
        {t.rich("label", {
          optional: (chunks: ReactNode) => (
            <span className="posting-optional">{chunks}</span>
          ),
        })}
      </label>
      <p id={`${id}-hint`} className="form-hint">
        {t("hint")}
      </p>
      <FieldError id={`${id}-error`} error={error} />
      <input
        id={id}
        name={name}
        maxLength={80}
        defaultValue={value}
        aria-invalid={invalid ? true : undefined}
        aria-describedby={describedBy(`${id}-hint`, error && `${id}-error`)}
      />
    </>
  );
}
