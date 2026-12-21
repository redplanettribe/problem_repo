import { getTranslations } from "next-intl/server";
import type { ReactNode } from "react";
import { listCategories, listPopularTags } from "@/lib/api/problems";
import { isKeyOf } from "@/lib/is-key-of";

// The codes the API refuses the Categories or the Tags of either kind of post with, and the field
// each is about. The two that name the first Tag refused come with `etiqueta=<tag>` beside them.
const FILING_ERRORS = {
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
} as const;

type FilingField = (typeof FILING_ERRORS)[keyof typeof FILING_ERRORS]["field"];

/** Whether a code of the query string names a rule the Categories or the Tags broke. */
export function isFilingError(
  code: unknown,
): code is keyof typeof FILING_ERRORS {
  return isKeyOf(FILING_ERRORS, code);
}

// How much of the Tag a refusal names the page shows: the API cuts it to 40 characters
// already, and a link written by hand gets no more.
const NAMED_TAG_CHARACTERS = 40;

// The Tag a refusal names, as the API sent it: the first, should a link repeat it.
function namedTag(value: string | string[] | undefined): string {
  const tag = Array.isArray(value) ? value[0] : value;
  return Array.from(tag ?? "")
    .slice(0, NAMED_TAG_CHARACTERS)
    .join("");
}

/**
 * The field the refusal `code` is about and the sentence that says why, naming the Tag in the
 * query's `tag` where it is about one; null for any code that is not about the filing.
 */
export async function filingRefusal(
  code: unknown,
  tag: string | string[] | undefined,
): Promise<{ field: FilingField; sentence: string } | null> {
  if (!isFilingError(code)) return null;
  const { copy, field } = FILING_ERRORS[code];
  const t = await getTranslations("FilingFields");
  return { field, sentence: t(copy, { tag: namedTag(tag) }) };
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

function describedBy(...ids: (string | false | undefined)[]): string {
  return ids.filter(Boolean).join(" ");
}

function FieldError({ id, error }: { id: string; error?: string }) {
  return error === undefined ? null : (
    <p id={id} className="form-error" role="alert">
      {error}
    </p>
  );
}
