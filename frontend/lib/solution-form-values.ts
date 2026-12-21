import { type Problem, readProblem } from "@/lib/api/problems";

type Query = Record<string, string | string[] | undefined>;

/** What the fields of a Solution's form hold: its text, its Categories by slug and its Tags as the
 * Member types them. */
export type SolutionFormValues = {
  name: string;
  description: string;
  whereToUse: string;
  categories: string[];
  tags: string;
};

/** The Categories and the Tags of a post as the form's fields hold them. */
export function filingValues({
  categories,
  tags,
}: Pick<Problem, "categories" | "tags">): Pick<
  SolutionFormValues,
  "categories" | "tags"
> {
  return {
    categories: categories.map(({ slug }) => slug),
    tags: tags.join(", "),
  };
}

/** The one value of the field `name` in the query; a field missing or repeated is empty. */
export function fieldIn(query: Query, name: string): string {
  const value = query[name];
  return typeof value === "string" ? value : "";
}

/**
 * What was typed and ticked in a form of a Solution, which a refusal and a search bring back in the
 * query string under the names of the fields.
 */
export function typedSolutionIn(query: Query): SolutionFormValues {
  return {
    name: fieldIn(query, "name"),
    description: fieldIn(query, "description"),
    whereToUse: fieldIn(query, "where_to_use"),
    categories: [query.category ?? []].flat(),
    tags: fieldIn(query, "tags"),
  };
}

/** Whether a text came back; one too long for an address does not, though the boxes ticked do. */
export function textCameBack(typed: SolutionFormValues): boolean {
  return [typed.name, typed.description, typed.whereToUse, typed.tags].some(
    (text) => text !== "",
  );
}

/**
 * What a form that opens with `stored` shows once a refusal brought `typed` back: what was typed, a
 * field left empty included, or, when the text did not travel, `stored` with the boxes ticked.
 */
export function backInTheForm(
  typed: SolutionFormValues,
  stored: SolutionFormValues,
): SolutionFormValues {
  if (textCameBack(typed)) return typed;
  return typed.categories.length > 0
    ? { ...stored, categories: typed.categories }
    : stored;
}

/** What the form that asks for the Problem shows, the number of the Problem its Categories and Tags
 * were last filled in from, and whether they were just now. */
type FilledIn = {
  values: SolutionFormValues;
  filledFrom: number | null;
  filledIn: boolean;
};

/**
 * `typed` with the Categories and the Tags of the Problem `picked`, once for each one picked: a
 * second search leaves what the Member changed, or cleared, as it is. Of the two fields, only one
 * that is empty, or that still holds what the Problem picked before filled in, is filled in.
 *
 * A form `posted` with a Category ticked comes back as it was posted.
 */
export async function filledInFrom(
  picked: Problem | null,
  typed: SolutionFormValues,
  filledFrom: number | null,
  posted: boolean,
): Promise<FilledIn> {
  if (picked === null || picked.number === filledFrom) {
    return { values: typed, filledFrom, filledIn: false };
  }
  if (posted && typed.categories.length > 0) {
    return { values: typed, filledFrom: picked.number, filledIn: false };
  }
  const earlier = filledFrom === null ? null : await readProblem(filledFrom);
  const before = earlier && filingValues(earlier);
  const filing = filingValues(picked);
  const values = {
    ...typed,
    ...((typed.categories.length === 0 ||
      sameSlugs(typed.categories, before?.categories)) && {
      categories: filing.categories,
    }),
    ...((typed.tags.trim() === "" || typed.tags === before?.tags) && {
      tags: filing.tags,
    }),
  };
  return {
    values,
    filledFrom: picked.number,
    filledIn:
      (values.categories === filing.categories &&
        filing.categories.length > 0) ||
      (values.tags !== typed.tags && filing.tags !== ""),
  };
}

function sameSlugs(some: string[], others: string[] = []): boolean {
  return (
    some.length === others.length && some.every((slug) => others.includes(slug))
  );
}
