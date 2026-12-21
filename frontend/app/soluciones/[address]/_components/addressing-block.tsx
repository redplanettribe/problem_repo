import Link from "next/link";
import { getTranslations } from "next-intl/server";
import type { ReactNode } from "react";
import { PostingBlocked, waitInWords } from "@/components/posting-limits";
import {
  type PostingState,
  problemPath,
  type ProblemSearchResults,
  searchProblems,
} from "@/lib/api/problems";
import {
  addressingBlockPath,
  logInToAddressPath,
  sayItAddressesAnotherPath,
  type Solution,
} from "@/lib/api/solutions";
import { isKeyOf } from "@/lib/is-key-of";
import { searchedWordsOf } from "@/lib/search-address";
import { SEARCHED_WORDS_MAX, SEARCH_FIELD } from "@/lib/searched-words";

type Query = Record<string, string | string[] | undefined>;

// The codes about the Problem picked. A block and the limits are not read from the query string:
// they close the block, and the API's answer of now names them for as long as they hold.
const PROBLEM_ERRORS = {
  problema: "errors.noneChosen",
  "problema-no-disponible": "errors.unavailable",
} as const;

const ALREADY_ADDRESSES = "ya-atiende";

// The limits on saying it, in the words the block on a Problem's page has for them. None is the
// whole site's, so that one is never answered here.
const LIMITS = {
  siteWide: "statementsPerDay",
  perMinute: "statementsPerMinute",
  firstDay: "statementsFirstDay",
  perDay: "statementsPerDay",
} as const satisfies Record<
  Exclude<NonNullable<PostingState["refusal"]>, "blocked">,
  string
>;

const HEADING_ID = "otro-problema-titulo";
const HINT_ID = "otro-problema-ayuda";
const ERROR_ID = "otro-problema-error";

/**
 * "¿Atiende otro Problema?", where a Member says that the Solution addresses another Problem
 * without leaving its page: a plain GET form that searches the Problems and returns to this block
 * with what it found, and under it the plain form that says it of the one picked, which the
 * browser itself posts to the Rust API. The API answers 303 to the page, or to the block with
 * why not.
 *
 * `solution.addressing` is the API's answer of now: null for a person who is not logged in, who
 * gets a link to the login page in place of the search; and a block or a limit takes its place
 * too. A Hidden Solution has no block, so its page renders none.
 */
export async function AddressingBlock({
  solution,
  query,
}: {
  solution: Solution;
  query: Query;
}) {
  const t = await getTranslations("AddressingBlock");
  return (
    // The id the API's 303 names (`addressing_outcome.rs`), which an address can point at.
    <section
      id="otro-problema"
      className="proposing addressing"
      aria-labelledby={HEADING_ID}
    >
      <h2 id={HEADING_ID}>{t("title")}</h2>
      <BlockBody solution={solution} query={query} />
    </section>
  );
}

async function BlockBody({
  solution,
  query,
}: {
  solution: Solution;
  query: Query;
}) {
  const t = await getTranslations("AddressingBlock");
  const { addressing } = solution;
  if (addressing === null) {
    return (
      <>
        <p className="form-hint">{t("loggedOutHint")}</p>
        <p>
          <Link href={logInToAddressPath(solution.number)}>{t("logIn")}</Link>
        </p>
      </>
    );
  }
  if (addressing.refusal === "blocked") {
    return (
      <p>
        <PostingBlocked />
      </p>
    );
  }
  const refused = await refusalIn(query, solution);
  if (addressing.refusal !== null) {
    const tLimits = await getTranslations("ProposingBlock.limits");
    const wait = await waitInWords(addressing.wait);
    // Saying it again within the minute is refused for the Problem first, which is told too.
    return (
      <>
        {refused !== null && <Refused>{refused}</Refused>}
        <p>{tLimits(LIMITS[addressing.refusal], { wait })}</p>
      </>
    );
  }
  const words = searchedWordsOf(query[SEARCH_FIELD]);
  const found = words === "" ? null : await searchProblems(words, 1);
  return (
    <>
      <form method="get" action={addressingBlockPath(solution)} role="search">
        <p id={HINT_ID} className="form-hint">
          {t("hint")}
        </p>
        {refused !== null && <Refused>{refused}</Refused>}
        <div className="proposing-field">
          <input
            name={SEARCH_FIELD}
            type="search"
            required
            maxLength={SEARCHED_WORDS_MAX}
            defaultValue={words}
            placeholder={t("placeholder")}
            aria-label={t("label")}
            aria-describedby={
              refused !== null ? `${HINT_ID} ${ERROR_ID}` : HINT_ID
            }
          />
          <button type="submit">{t("search")}</button>
        </div>
      </form>
      {/* Words that clean to nothing, such as a few spaces, searched nothing. */}
      {found !== null && found.query !== "" && (
        <FoundProblems solution={solution} found={found} />
      )}
    </>
  );
}

function Refused({ children }: { children: ReactNode }) {
  return (
    <p id={ERROR_ID} className="form-error" role="alert">
      {children}
    </p>
  );
}

// Why the Problem just picked was refused, or null when none was, or when the query string names
// nothing the page can say.
async function refusalIn(
  { error, problema }: Query,
  { problems }: Solution,
): Promise<ReactNode> {
  const t = await getTranslations("AddressingBlock");
  if (isKeyOf(PROBLEM_ERRORS, error)) return t(PROBLEM_ERRORS[error]);
  if (error !== ALREADY_ADDRESSES) return null;
  // One it no longer addresses, or Hidden by now, is not on the page to be named.
  const already = problems.find(({ number }) => String(number) === problema);
  if (!already) return null;
  return t.rich("errors.alreadyAddresses", {
    title: already.title,
    problem: (chunks: ReactNode) => (
      <Link href={problemPath(already)}>{chunks}</Link>
    ),
  });
}

// The first page of the Problems found, each a radio button with its excerpt, so nobody picks the
// wrong one, and the button that confirms. One the Solution already addresses says so and cannot
// be picked; when every one is, there is nothing to confirm. The later pages are not offered:
// more words narrow the search.
async function FoundProblems({
  solution,
  found,
}: {
  solution: Solution;
  found: ProblemSearchResults;
}) {
  const t = await getTranslations("AddressingBlock");
  const { items, query, similar, total } = found;
  if (items.length === 0) {
    const tSearch = await getTranslations("SearchPage");
    return (
      <>
        <p className="addressing-nothing">{tSearch("noProblem", { query })}</p>
        <p>
          {tSearch.rich("postIt", {
            post: (chunks: ReactNode) => <Link href="/publicar">{chunks}</Link>,
          })}
        </p>
      </>
    );
  }
  const addressed = new Set(solution.problems.map(({ number }) => number));
  const pickable = items.some(({ number }) => !addressed.has(number));
  return (
    <form method="post" action={sayItAddressesAnotherPath(solution.number)}>
      <fieldset className="problem-choices">
        <legend>
          {similar ? t("similar", { query }) : t("found", { query })}
        </legend>
        {items.map((problem) => {
          const already = addressed.has(problem.number);
          return (
            <label key={problem.number}>
              <input
                type="radio"
                name="problem"
                value={problem.number}
                required
                disabled={already}
              />
              <span>
                <span className="problem-choice-title">{problem.title}</span>
                {already && (
                  <span className="problem-choice-already">{t("already")}</span>
                )}
                <span className="problem-choice-excerpt">
                  {problem.excerpt}
                </span>
              </span>
            </label>
          );
        })}
      </fieldset>
      {total > items.length && (
        <p className="form-hint">
          {t("more", { shown: items.length, count: total })}
        </p>
      )}
      {pickable && (
        <button type="submit" className="button">
          {t("submit")}
        </button>
      )}
    </form>
  );
}
