import { NewProblemFields } from "@/components/new-problem-fields";
import { ProblemPicker } from "@/components/problem-picker";
import type { Problem } from "@/lib/api/problems";
import { REPOSITORY_PARAMETER } from "@/lib/api/solutions";
import { TYPED_BY_THE_MEMBER } from "@/lib/form-draft";
import { SEARCH_FIELD } from "@/lib/searched-words";
import {
  FILLED_FROM_FIELD,
  NEW_PROBLEM,
  NEW_PROBLEM_FIELDS,
  PICKED_PROBLEM_FIELD,
  PROBLEM_SEARCH,
  PROBLEM_SECTION_FIELD,
  type ProblemText,
} from "@/lib/solution-form-values";

/** The fields the page reads from its address to choose what this part shows. */
export const PROBLEM_ADDRESS_FIELDS = [
  PROBLEM_SECTION_FIELD,
  PICKED_PROBLEM_FIELD,
  SEARCH_FIELD,
  FILLED_FROM_FIELD,
] as const;

/** What the part of the form that asks for the Problem opens with. */
export type ProblemAsked = {
  /** The words last searched. */
  words: string;
  /** The Problem picked on the site, kept while a new one is written. */
  picked: Problem | null;
  /** Whether one was picked that nobody can see any more. */
  pickedIsGone: boolean;
  /** The number of the Problem the Categories and the Tags were last filled in from. */
  filledFrom: number | null;
  /** Whether it shows the fields of a new Problem in place of the search. */
  writing: boolean;
  /** What was typed of a new Problem, kept while the search is shown. */
  typed: ProblemText;
  /** The cap on Problems that a Member who asked to write one is at, in words. */
  limit: string | null;
  /** The Problem a new one repeats, when a refusal named one anyone can see. */
  duplicate: Problem | null;
  /** The `error` of the page's address, which may be about the Problem. */
  error: string | string[] | undefined;
};

/**
 * The part of a Solution's form that asks for the one Problem it addresses, when it starts from no
 * Problem's page: the search of those on the site or, once "No encuentro el Problema" or a refusal of
 * a new one opened them, its fields. Each sends what the other holds along in hidden fields, so opening and
 * closing keeps everything, and says which is shown, so the API posts that one alone.
 */
export function ProblemSection({
  repositoryUrl,
  asked,
}: {
  repositoryUrl: string;
  asked: ProblemAsked;
}) {
  const { words, picked, filledFrom, writing, typed, limit, duplicate, error } =
    asked;
  const hidden = {
    // The name the page reads the Repository by, where the post sends `repository`.
    [REPOSITORY_PARAMETER]: repositoryUrl,
    [PROBLEM_SECTION_FIELD]: writing ? NEW_PROBLEM : PROBLEM_SEARCH,
    [FILLED_FROM_FIELD]: filledFrom ?? undefined,
    ...(writing && {
      [PICKED_PROBLEM_FIELD]: picked?.number,
      [SEARCH_FIELD]: words,
    }),
  };
  return (
    <>
      {Object.entries(hidden).map(
        ([name, value]) =>
          value !== undefined &&
          value !== "" && (
            <input key={name} type="hidden" name={name} value={value} />
          ),
      )}
      {/* Here while empty too, for the draft to fill in. */}
      {!writing &&
        Object.entries(NEW_PROBLEM_FIELDS).map(([field, name]) => (
          <input
            key={name}
            type="hidden"
            name={name}
            defaultValue={typed[field as keyof ProblemText]}
            {...TYPED_BY_THE_MEMBER}
          />
        ))}
      {writing ? (
        <NewProblemFields
          typed={typed}
          limit={limit}
          duplicate={duplicate}
          error={error}
        />
      ) : (
        <ProblemPicker
          words={words}
          picked={picked}
          pickedIsGone={asked.pickedIsGone}
          limit={limit}
          error={error}
        />
      )}
    </>
  );
}
