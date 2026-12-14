import Link from "next/link";
import { getTranslations } from "next-intl/server";
import type { ReactNode } from "react";
import {
  listCategories,
  listPopularTags,
  problemPath,
} from "@/lib/api/problems";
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
  isNamedTagError,
  NAMED_TAG_ERRORS,
} from "./form-refused";

// The id of each question's field, keyed by the name of what it asks for; its hint and its
// limit take the same id with `-hint` and `-limit`. The Categories are a group of boxes, so
// theirs is the group's, which a refusal's link leads to, and each box adds its slug.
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

// How much of the Tag a refusal names the summary shows: the API cuts it to 40 characters
// already, and a link written by hand gets no more.
const NAMED_TAG_CHARACTERS = 40;

// The Tag a refusal names, as the API sent it: the first, should a link repeat it.
function namedTag(value: QueryValue): string {
  const tag = Array.isArray(value) ? value[0] : value;
  return Array.from(tag ?? "")
    .slice(0, NAMED_TAG_CHARACTERS)
    .join("");
}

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
// to the Problem's page or back here with why; it works without JavaScript, so the popular
// Tags are a line of text under the field, not suggestions. `required` and `maxlength` let the
// browser stop a blank or long answer first; a browser counts some characters as two, so it
// may stop a text slightly before the API would, never after. The boxes carry no `required`,
// which HTML would read as every box required, so the API alone refuses none ticked; nor does
// the Tags field carry a limit, since six Tags are counted only once repeats are merged. A
// refused form comes back with what it opened with, empty to post and as stored to edit, and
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
  const [t, copy, categories, popularTags] = await Promise.all([
    getTranslations("PostingPage"),
    formCopy(purpose),
    listCategories(),
    listPopularTags(),
  ]);
  const fieldError = isFieldError(error) ? FIELD_ERRORS[error] : undefined;
  const invalidField: Field | undefined = isNamedTagError(error)
    ? "tags"
    : fieldError?.field;
  const invalid = (field: Field) => (invalidField === field ? true : undefined);

  let reason: ReactNode = null;
  if (fieldError) {
    reason = (
      <a href={`#${FIELD_IDS[fieldError.field]}`}>{t(fieldError.copy)}</a>
    );
  } else if (isNamedTagError(error)) {
    reason = (
      <a href={`#${FIELD_IDS.tags}`}>
        {t(NAMED_TAG_ERRORS[error], { tag: namedTag(tag) })}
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
      {reason && <FormRefused purpose={purpose} reason={reason} aboveForm />}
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
          {/* A group of boxes, named by its question as the other fields are by their label. Not
              a fieldset: the list's number could not sit beside a legend. Its id is the
              group's, so a refusal's link leads to the question, not to one box. */}
          <div
            id={FIELD_IDS.categories}
            role="group"
            aria-labelledby={`${FIELD_IDS.categories}-label`}
            aria-describedby={`${FIELD_IDS.categories}-hint`}
          >
            <p
              id={`${FIELD_IDS.categories}-label`}
              className="posting-question"
            >
              {t("questions.categories.label")}
            </p>
            <p id={`${FIELD_IDS.categories}-hint`} className="form-hint">
              {t("questions.categories.hint")}
            </p>
            <ul className="posting-categories">
              {categories.map((category) => (
                <li key={category.slug}>
                  <input
                    id={`${FIELD_IDS.categories}-${category.slug}`}
                    type="checkbox"
                    name="category"
                    value={category.slug}
                    defaultChecked={values.categories.includes(category.slug)}
                    aria-invalid={invalid("categories")}
                  />
                  <label htmlFor={`${FIELD_IDS.categories}-${category.slug}`}>
                    {category.name}
                  </label>
                </li>
              ))}
            </ul>
          </div>
        </li>
        <li>
          <label htmlFor={FIELD_IDS.tags}>
            {t.rich("questions.tags.label", {
              optional: (chunks: ReactNode) => (
                <span className="posting-optional">{chunks}</span>
              ),
            })}
          </label>
          <p id={`${FIELD_IDS.tags}-hint`} className="form-hint">
            {t("questions.tags.hint")}
          </p>
          <input
            id={FIELD_IDS.tags}
            name="tags"
            defaultValue={values.tags}
            aria-invalid={invalid("tags")}
            aria-describedby={
              popularTags.length > 0
                ? `${FIELD_IDS.tags}-hint ${FIELD_IDS.tags}-popular`
                : `${FIELD_IDS.tags}-hint`
            }
          />
          {/* Plain text, not links nor suggestions: no client JavaScript (ADR 0001), and a Tag
              is typed. None on the site yet, no line. */}
          {popularTags.length > 0 && (
            <p id={`${FIELD_IDS.tags}-popular`} className="posting-popular">
              {t("questions.tags.popular", { tags: popularTags.join(", ") })}
            </p>
          )}
        </li>
      </ol>
      <div className="posting-actions">
        <button type="submit">{copy.submit}</button>
        <Link href={cancelHref}>{copy.cancel}</Link>
      </div>
    </form>
  );
}
