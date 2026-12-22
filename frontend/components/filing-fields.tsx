import { getTranslations } from "next-intl/server";
import type { ReactNode } from "react";
import { describedBy, FieldError } from "@/components/field-error";
import {
  type CategoriesCode,
  listCategories,
  listPopularTags,
  type TagsCode,
} from "@/lib/api/problems";
import { isKeyOf } from "@/lib/is-key-of";
import type { OutcomeCopy } from "@/lib/outcome-code";

/**
 * What the forms of either kind of post show for each code that refuses the Categories or the Tags:
 * the sentence, and the field it is about.
 */
export const FILING_ERRORS = {
  categoria: { copy: "refused.noCategory", field: "categories" },
  "categorias-demasiadas": {
    copy: "refused.tooManyCategories",
    field: "categories",
  },
  "categoria-otro": { copy: "refused.otherAlone", field: "categories" },
  "etiquetas-demasiadas": { copy: "refused.tooManyTags", field: "tags" },
  "limite-etiquetas": { copy: "refused.tagCap", field: "tags" },
  "etiqueta-forma": { copy: "refused.tagShape", field: "tags" },
  "etiqueta-no-disponible": { copy: "refused.tagUnavailable", field: "tags" },
} as const satisfies OutcomeCopy<CategoriesCode | TagsCode, FieldRefusal>;

type FieldRefusal = { copy: string; field: "categories" | "tags" };
type FilingRefusal = (typeof FILING_ERRORS)[keyof typeof FILING_ERRORS];

/** Whether a code of the query string names a rule the Categories or the Tags broke. */
export function isFilingError(
  code: unknown,
): code is keyof typeof FILING_ERRORS {
  return isKeyOf(FILING_ERRORS, code);
}

/** The sentence that says why the filing was refused, naming `tag` where it is about one. */
export async function filingSentence(
  { copy }: FilingRefusal,
  tag: string,
): Promise<string> {
  const t = await getTranslations("FilingFields");
  return t(copy, { tag });
}

/**
 * The field the refusal `code` is about and the sentence that says why, naming `tag` where it is
 * about one; null for any code that is not about the filing.
 */
export async function filingRefusal(
  code: unknown,
  tag: string,
): Promise<{ field: FilingRefusal["field"]; sentence: string } | null> {
  if (!isFilingError(code)) return null;
  const refusal = FILING_ERRORS[code];
  return {
    field: refusal.field,
    sentence: await filingSentence(refusal, tag),
  };
}

// What the two fields are given. `id` is the field's, which its hint, its boxes and the rest build
// theirs from, and where a refusal's link leads. A form that says why under each field gives the
// sentence as `error`; one that says it in a summary marks the field `invalid` alone.
type FieldProps = { id: string; invalid: boolean; error?: string };

/**
 * "¿De qué trata?", a box for each Category, those whose slugs are `ticked` ticked. The boxes carry
 * no `required`, which HTML would read as every box required, so the API alone refuses none ticked.
 */
export async function CategoriesField({
  id,
  ticked,
  invalid,
  error,
}: FieldProps & { ticked: string[] }) {
  const [t, categories] = await Promise.all([
    getTranslations("FilingFields"),
    listCategories(),
  ]);
  return (
    /* A group of boxes, named by its question as the other fields are by their label. Not a
       fieldset: the number of the posting form's list could not sit beside a legend. Its id is the
       group's, so a refusal's link leads to the question, not to one box. */
    <div
      id={id}
      role="group"
      aria-labelledby={`${id}-label`}
      aria-describedby={describedBy(`${id}-hint`, error && `${id}-error`)}
    >
      <p id={`${id}-label`} className="posting-question">
        {t("categories.label")}
      </p>
      <p id={`${id}-hint`} className="form-hint">
        {t("categories.hint")}
      </p>
      <FieldError id={`${id}-error`} error={error} />
      <ul className="posting-categories">
        {categories.map((category) => (
          <li key={category.slug}>
            <input
              id={`${id}-${category.slug}`}
              type="checkbox"
              name="category"
              value={category.slug}
              defaultChecked={ticked.includes(category.slug)}
              aria-invalid={invalid ? true : undefined}
            />
            <label htmlFor={`${id}-${category.slug}`}>{category.name}</label>
          </li>
        ))}
      </ul>
    </div>
  );
}

/**
 * "Etiquetas", the Tags as text separated by commas, `value` to open with. The popular Tags are a
 * line of text under the field, not links nor suggestions: no client JavaScript (ADR 0001), and a
 * Tag is typed. The field carries no limit, since six Tags are counted only once repeats are merged.
 */
export async function TagsField({
  id,
  post,
  value,
  invalid,
  error,
}: FieldProps & { post: "Problem" | "Solution"; value: string }) {
  const [t, popularTags] = await Promise.all([
    getTranslations("FilingFields"),
    listPopularTags(),
  ]);
  return (
    <>
      <label htmlFor={id}>
        {t.rich("tags.label", {
          optional: (chunks: ReactNode) => (
            <span className="posting-optional">{chunks}</span>
          ),
        })}
      </label>
      <p id={`${id}-hint`} className="form-hint">
        {t("tags.hint", { post })}
      </p>
      <FieldError id={`${id}-error`} error={error} />
      <input
        id={id}
        name="tags"
        defaultValue={value}
        aria-invalid={invalid ? true : undefined}
        aria-describedby={describedBy(
          `${id}-hint`,
          error && `${id}-error`,
          popularTags.length > 0 && `${id}-popular`,
        )}
      />
      {/* None on the site yet, no line. */}
      {popularTags.length > 0 && (
        <p id={`${id}-popular`} className="posting-popular">
          {t("tags.popular", { tags: popularTags.join(", ") })}
        </p>
      )}
    </>
  );
}
