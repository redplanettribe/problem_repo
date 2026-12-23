import Link from "next/link";
import { getTranslations } from "next-intl/server";
import type { ReactNode } from "react";
import {
  PostingBlocked,
  solutionLimitInWords,
} from "@/components/posting-limits";
import {
  FoundProblems,
  ProblemSearchField,
  searchedProblems,
} from "@/components/problem-search";
import {
  type PostingState,
  problemPath,
  type ProblemSearchResults,
} from "@/lib/api/problems";
import {
  addressingBlockPath,
  type AddressingCode,
  logInToAddressPath,
  sayItAddressesAnotherPath,
  type Solution,
} from "@/lib/api/solutions";
import {
  type OutcomeCopy,
  readOutcome,
  SHOWN_FROM_STATE,
} from "@/lib/outcome-code";
import { addressedProblemIn } from "@/lib/outcome-parameters";
import { searchedWordsOf } from "@/lib/search-address";
import { SEARCH_FIELD } from "@/lib/searched-words";

type Query = Record<string, string | string[] | undefined>;

const ALREADY_ADDRESSES = "ya-atiende" satisfies AddressingCode;

/**
 * What the block shows for each code that refuses the Problem picked, which the page's map spreads.
 * A block and the limits refuse every Problem, so they close the block, and the API's answer of now
 * names them for as long as they hold.
 */
export const ADDRESSING_ERRORS = {
  problema: "errors.noneChosen",
  "problema-no-disponible": "errors.unavailable",
  [ALREADY_ADDRESSES]: "errors.alreadyAddresses",
  bloqueado: SHOWN_FROM_STATE,
  "limite-enlazar-minuto": SHOWN_FROM_STATE,
  "limite-enlazar-primer-dia": SHOWN_FROM_STATE,
  "limite-enlazar-diario": SHOWN_FROM_STATE,
} as const satisfies OutcomeCopy<AddressingCode>;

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
    const limit = LIMITS[addressing.refusal];
    // Saying it again within the minute is refused for the Problem first, which is told too.
    return (
      <>
        {refused !== null && <Refused>{refused}</Refused>}
        <p>{await solutionLimitInWords(limit, addressing.wait)}</p>
      </>
    );
  }
  const words = searchedWordsOf(query[SEARCH_FIELD]);
  const found = await searchedProblems(words);
  return (
    <>
      <form method="get" action={addressingBlockPath(solution)} role="search">
        <p id={HINT_ID} className="form-hint">
          {t("hint")}
        </p>
        {refused !== null && <Refused>{refused}</Refused>}
        <ProblemSearchField
          words={words}
          required
          describedBy={refused !== null ? `${HINT_ID} ${ERROR_ID}` : HINT_ID}
        />
      </form>
      {found !== null && <PickOne solution={solution} found={found} />}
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
  query: Query,
  { problems }: Solution,
): Promise<ReactNode> {
  const t = await getTranslations("AddressingBlock");
  const { copy } = readOutcome(ADDRESSING_ERRORS, query.error);
  if (copy !== ADDRESSING_ERRORS[ALREADY_ADDRESSES]) return copy && t(copy);
  // One it no longer addresses, or Hidden by now, is not on the page to be named.
  const addressed = addressedProblemIn(query);
  const already = problems.find(({ number }) => number === addressed);
  if (!already) return null;
  return t.rich(copy, {
    title: already.title,
    problem: (chunks: ReactNode) => (
      <Link href={problemPath(already)}>{chunks}</Link>
    ),
  });
}

// The Problems found and the button that confirms the one picked. One the Solution already
// addresses says so and cannot be picked; when every one is, there is nothing to confirm.
async function PickOne({
  solution,
  found,
}: {
  solution: Solution;
  found: ProblemSearchResults;
}) {
  const t = await getTranslations("AddressingBlock");
  if (found.items.length === 0) {
    const tSearch = await getTranslations("SearchPage");
    return (
      <>
        <FoundProblems found={found} />
        <p>
          {tSearch.rich("postIt", {
            post: (chunks: ReactNode) => <Link href="/publicar">{chunks}</Link>,
          })}
        </p>
      </>
    );
  }
  const addressed = new Set(solution.problems.map(({ number }) => number));
  const pickable = found.items.some(({ number }) => !addressed.has(number));
  return (
    <form method="post" action={sayItAddressesAnotherPath(solution.number)}>
      <FoundProblems found={found} addressed={addressed} required />
      {pickable && (
        <button type="submit" className="button">
          {t("submit")}
        </button>
      )}
    </form>
  );
}
