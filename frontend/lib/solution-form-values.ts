import { type Problem, readProblem } from "@/lib/api/problems";
import { postNumberIn } from "@/lib/post-number";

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

/** The text of a new Problem written in a Solution's form. */
export type ProblemText = { title: string; description: string; place: string };

/** The names of its fields, which differ from those of the Solution's own. */
export const NEW_PROBLEM_FIELDS = {
  title: "problem_title",
  description: "problem_description",
  place: "problem_place",
} as const satisfies Record<keyof ProblemText, string>;

/** What was typed of a new Problem, which travels with the form while its fields are closed too. */
export function typedProblemIn(query: Query): ProblemText {
  return {
    title: fieldIn(query, NEW_PROBLEM_FIELDS.title),
    description: fieldIn(query, NEW_PROBLEM_FIELDS.description),
    place: fieldIn(query, NEW_PROBLEM_FIELDS.place),
  };
}

/** Whether nothing is typed of a new Problem. */
export function isBlankProblem(typed: ProblemText): boolean {
  return Object.values(typed).every((text) => text.trim() === "");
}

/** The field that says which part asks for the Problem: `new`, the fields of a new one, or
 * `search`. The API posts what that part holds and carries the rest back. */
export const PROBLEM_SECTION_FIELD = "problem_section";
export const NEW_PROBLEM = "new";
export const PROBLEM_SEARCH = "search";

/** The field that holds the number of the Problem picked. */
export const PICKED_PROBLEM_FIELD = "problem";

/** The field that holds the number of the one the Categories and the Tags were last filled in from. */
export const FILLED_FROM_FIELD = "filled_from";

/** The field of the button that takes the Problem a new one repeats, by its number. */
export const TAKEN_PROBLEM_FIELD = "problem_taken";

/**
 * Whether the form is to show the fields of a new Problem, and the number of the Problem picked. The
 * button that opens or closes them sends the field after the form's own, so the last one counts; the
 * Problem taken in place of a new one is picked, in the search. An address that says neither part, as
 * the API's 303 to a request made by hand does, shows the fields when they say its refusal,
 * `newProblemRefused`.
 */
export function problemAskedIn(
  query: Query,
  newProblemRefused: boolean,
): {
  writing: boolean;
  picked: number | null;
} {
  const taken = postNumberIn(fieldIn(query, TAKEN_PROBLEM_FIELD));
  if (taken !== null) return { writing: false, picked: taken };
  const section = [query[PROBLEM_SECTION_FIELD]].flat().at(-1);
  return {
    writing:
      section === NEW_PROBLEM ||
      (section !== PROBLEM_SEARCH && newProblemRefused),
    picked: postNumberIn(fieldIn(query, PICKED_PROBLEM_FIELD)),
  };
}

/** Whether a refusal left out of the address a text too long for it (`typed_in_query.rs`). */
export function isTextMissing(query: Query): boolean {
  return query.incompleto !== undefined;
}

/** Whether any text came back. */
export function textCameBack(typed: SolutionFormValues): boolean {
  return [typed.name, typed.description, typed.whereToUse, typed.tags].some(
    (text) => text !== "",
  );
}

/**
 * What a form that opens with `stored` shows once a refusal brought `typed` back: what was typed, a
 * field left empty included, or, when no text came back, `stored` with the boxes ticked.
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

/** What the form that asks for the Problem opens with, the number of the Problem its Categories and
 * Tags were last filled in from, and whether they were just now. */
export type StandaloneOpening = {
  values: SolutionFormValues;
  filledFrom: number | null;
  justFilledIn: boolean;
};

/**
 * `typed` with the Categories and the Tags of the Problem `picked`, once for each one picked: a
 * second search leaves what the Member changed, or cleared, as it is. Of the two fields, only one
 * that is empty, or that still holds what the Problem picked before filled in, is filled in.
 */
export async function withFilingOf(
  picked: Problem | null,
  typed: SolutionFormValues,
  filledFrom: number | null,
): Promise<StandaloneOpening> {
  if (picked === null || picked.number === filledFrom) {
    return { values: typed, filledFrom, justFilledIn: false };
  }
  const earlier = filledFrom === null ? null : await readProblem(filledFrom);
  const before = earlier && filingValues(earlier);
  const { categories, tags } = filingValues(picked);
  const takesCategories =
    typed.categories.length === 0 ||
    sameSlugs(typed.categories, before?.categories);
  const takesTags = typed.tags.trim() === "" || typed.tags === before?.tags;
  return {
    values: {
      ...typed,
      ...(takesCategories && { categories }),
      ...(takesTags && { tags }),
    },
    filledFrom: picked.number,
    justFilledIn:
      (takesCategories && categories.length > 0) || (takesTags && tags !== ""),
  };
}

function sameSlugs(some: string[], others: string[] = []): boolean {
  return (
    some.length === others.length && some.every((slug) => others.includes(slug))
  );
}
