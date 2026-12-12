import Link from "next/link";
import { getTranslations } from "next-intl/server";
import type { ReactNode } from "react";
import { POST_PROBLEM_PATH, problemPath } from "@/lib/api/problems";

// The id of each question's field, keyed by the name the API takes; its hint and its limit
// take the same id with `-hint` and `-limit`.
const FIELD_IDS = {
  title: "posting-title",
  description: "posting-description",
  place: "posting-place",
} as const;

type Field = keyof typeof FIELD_IDS;

// The copy for each broken rule the API names when it sends the browser back here, and the
// field it is about. `duplicado` is about no field and links to the Problem already posted;
// the block and the caps are the page's to show, and any other code shows nothing.
const FIELD_ERRORS = {
  titulo: { copy: "refused.blankTitle", field: "title" },
  "titulo-largo": { copy: "refused.titleTooLong", field: "title" },
  descripcion: { copy: "refused.blankDescription", field: "description" },
  "descripcion-larga": {
    copy: "refused.descriptionTooLong",
    field: "description",
  },
  "lugar-largo": { copy: "refused.placeTooLong", field: "place" },
} as const;

function isFieldError(value: unknown): value is keyof typeof FIELD_ERRORS {
  return typeof value === "string" && Object.hasOwn(FIELD_ERRORS, value);
}

// The number of the Problem a duplicate leads to, when the API sent one the page can link to.
function duplicateNumber(value: unknown): number | null {
  return typeof value === "string" && /^[1-9]\d{0,15}$/.test(value)
    ? Number(value)
    : null;
}

type QueryValue = string | string[] | undefined;

// The three questions, each with its hint above the field and its limit as text, and the
// actions. A plain form the browser itself posts to the Rust API, which answers 303 to the new
// Problem's page or back here with why; it works without JavaScript. `required` and
// `maxlength` let the browser stop a blank or long answer first; a browser counts some
// characters as two, so it may stop a text slightly before the API would, never after. A
// refused form comes back empty, with one summary at the top: nothing typed travels in the URL.
export async function PostingForm({
  error,
  number,
}: {
  error: QueryValue;
  number: QueryValue;
}) {
  const t = await getTranslations("PostingPage");
  const fieldError = isFieldError(error) ? FIELD_ERRORS[error] : undefined;
  const invalid = (field: Field) =>
    fieldError?.field === field ? true : undefined;

  let reason: ReactNode = null;
  if (fieldError) {
    reason = (
      <a href={`#${FIELD_IDS[fieldError.field]}`}>{t(fieldError.copy)}</a>
    );
  } else if (error === "duplicado") {
    const earlier = duplicateNumber(number);
    reason = (
      <>
        {t("refused.duplicate")}
        {earlier !== null && (
          <>
            {" "}
            {/* The bare number: the Problem's page answers 308 to its address with the slug. */}
            <Link href={problemPath({ number: earlier, slug: "" })}>
              {t("refused.seeDuplicate")}
            </Link>
          </>
        )}
      </>
    );
  }

  return (
    <form className="posting-form" method="post" action={POST_PROBLEM_PATH}>
      {reason && (
        <div className="posting-summary posting-summary-error" role="alert">
          <h2>{t("refused.heading")}</h2>
          <p>{reason}</p>
          <p>{t("refused.recover")}</p>
        </div>
      )}
      <ol className="posting-questions">
        <li>
          <label htmlFor={FIELD_IDS.title}>{t("questions.title.label")}</label>
          <p id={`${FIELD_IDS.title}-hint`} className="form-hint">
            {t("questions.title.hint")}
          </p>
          <input
            id={FIELD_IDS.title}
            name="title"
            required
            maxLength={120}
            aria-invalid={invalid("title")}
            aria-describedby={`${FIELD_IDS.title}-hint ${FIELD_IDS.title}-limit`}
          />
          <p id={`${FIELD_IDS.title}-limit`} className="posting-limit">
            {t("questions.title.limit")}
          </p>
        </li>
        <li>
          <label htmlFor={FIELD_IDS.description}>
            {t("questions.description.label")}
          </label>
          <ul id={`${FIELD_IDS.description}-hint`} className="form-hint">
            <li>{t("questions.description.hints.who")}</li>
            <li>{t("questions.description.hints.today")}</li>
            <li>{t("questions.description.hints.change")}</li>
          </ul>
          <textarea
            id={FIELD_IDS.description}
            name="description"
            required
            maxLength={5000}
            rows={12}
            aria-invalid={invalid("description")}
            aria-describedby={`${FIELD_IDS.description}-hint ${FIELD_IDS.description}-limit`}
          />
          <p id={`${FIELD_IDS.description}-limit`} className="posting-limit">
            {t("questions.description.limit")}
          </p>
        </li>
        <li>
          <label htmlFor={FIELD_IDS.place}>
            {t.rich("questions.place.label", {
              optional: (chunks: ReactNode) => (
                <span className="posting-optional">{chunks}</span>
              ),
            })}
          </label>
          <p id={`${FIELD_IDS.place}-hint`} className="form-hint">
            {t("questions.place.hint")}
          </p>
          <input
            id={FIELD_IDS.place}
            name="place"
            maxLength={80}
            aria-invalid={invalid("place")}
            aria-describedby={`${FIELD_IDS.place}-hint`}
          />
        </li>
      </ol>
      <div className="posting-actions">
        <button type="submit">{t("submit")}</button>
        <Link href="/">{t("cancel")}</Link>
      </div>
    </form>
  );
}
