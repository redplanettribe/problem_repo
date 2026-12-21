import Link from "next/link";
import { getTranslations } from "next-intl/server";
import type { ReactNode } from "react";
import {
  CategoriesField,
  filingRefusal,
  TagsField,
} from "@/components/filing-fields";
import { problemPath } from "@/lib/api/problems";
import {
  BLOCKED,
  CLOSED_ERRORS,
  DUPLICATE,
  FIELD_ERRORS,
  type FormPurpose,
  FormRefused,
  formCopy,
  isClosedError,
  isFieldError,
} from "./form-refused";

// The id of each question's field, keyed by the name of what it asks for; its hint and its
// limit take the same id with `-hint` and `-limit`. The last two are fields a Solution's form
// shares (filing-fields.tsx).
const FIELD_IDS = {
  title: "posting-title",
  description: "posting-description",
  place: "posting-place",
  categories: "posting-categories",
  tags: "posting-tags",
} as const;

type Field = keyof typeof FIELD_IDS;

// The number of the Problem a duplicate leads to, when the API sent one the page can link to.
function duplicateNumber(value: unknown): number | null {
  return typeof value === "string" && /^[1-9]\d{0,15}$/.test(value)
    ? Number(value)
    : null;
}

type QueryValue = string | string[] | undefined;

/**
 * What the five questions open with: empty to post, the Problem as stored to edit it, its
 * Categories by slug and its Tags written into the field as the Member would type them.
 */
export type FormValues = {
  title: string;
  description: string;
  place: string;
  categories: string[];
  tags: string;
};

const EMPTY: FormValues = {
  title: "",
  description: "",
  place: "",
  categories: [],
  tags: "",
};

// The five questions, each with its hint above the field and its limit as text, and the
// actions. A plain form the browser itself posts to the Rust API at `action`, which answers 303
// to the Problem's page or back here with why; it works without JavaScript. `required` and `maxlength` let the
// browser stop a blank or long answer first; a browser counts some characters as two, so it
// may stop a text slightly before the API would, never after. A refused form comes back with what it opened with, empty to post and as stored to edit, and
// one summary at the top: nothing typed travels in the URL.
export async function ProblemForm({
  purpose,
  action,
  cancelHref,
  values = EMPTY,
  error,
  number,
  tag,
}: {
  purpose: FormPurpose;
  action: string;
  cancelHref: string;
  values?: FormValues;
  error: QueryValue;
  number: QueryValue;
  tag: QueryValue;
}) {
  const [t, copy, filingRefused] = await Promise.all([
    getTranslations("PostingPage"),
    formCopy(purpose),
    filingRefusal(error, tag),
  ]);
  const fieldError = isFieldError(error) ? FIELD_ERRORS[error] : undefined;
  const invalidField: Field | undefined =
    filingRefused?.field ?? fieldError?.field;
  const invalid = (field: Field) => (invalidField === field ? true : undefined);

  let reason: ReactNode = null;
  if (fieldError) {
    reason = (
      <a href={`#${FIELD_IDS[fieldError.field]}`}>{t(fieldError.copy)}</a>
    );
  } else if (filingRefused) {
    reason = (
      <a href={`#${FIELD_IDS[filingRefused.field]}`}>
        {filingRefused.sentence}
      </a>
    );
  } else if (error === DUPLICATE) {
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
  } else if (isClosedError(purpose, error)) {
    // The block or the cap that refused the form has passed since: the form is back, and the
    // Member is told their text was not saved rather than shown a bare form.
    reason = error === BLOCKED ? copy.blockLifted : t(CLOSED_ERRORS[error]);
  }

  return (
    <form className="posting-form" method="post" action={action}>
      {reason && (
        <FormRefused purpose={purpose} reason={reason} formBelow="stored" />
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
            defaultValue={values.title}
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
            defaultValue={values.description}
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
            defaultValue={values.place}
            aria-invalid={invalid("place")}
            aria-describedby={`${FIELD_IDS.place}-hint`}
          />
        </li>
        <li>
          <CategoriesField
            id={FIELD_IDS.categories}
            ticked={values.categories}
            invalid={invalidField === "categories"}
          />
        </li>
        <li>
          <TagsField
            id={FIELD_IDS.tags}
            post="Problem"
            value={values.tags}
            invalid={invalidField === "tags"}
          />
        </li>
      </ol>
      <div className="posting-actions">
        <button type="submit">{copy.submit}</button>
        <Link href={cancelHref}>{copy.cancel}</Link>
      </div>
    </form>
  );
}
