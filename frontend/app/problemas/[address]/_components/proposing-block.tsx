import Link from "next/link";
import { getTranslations } from "next-intl/server";
import type { ReactNode } from "react";
import {
  PostingBlocked,
  solutionLimitInWords,
} from "@/components/posting-limits";
import {
  REPOSITORY_ERRORS,
  RepositoryForm,
  RepositoryRefused,
  repositoryRefusalIn,
} from "@/components/repository-form";
import type { PostingCapCode } from "@/lib/api/problems";
import {
  checkRepositoryPath,
  logInToProposePath,
  type ProblemSolution,
  type ProposalRefusal,
  type ProposingCode,
  type ProposingRefusal,
  type ProposingState,
  solutionPath,
  type StatementCapCode,
} from "@/lib/api/solutions";
import {
  type OutcomeCopy,
  readOutcome,
  SHOWN_FROM_STATE,
} from "@/lib/outcome-code";
import { addressingSolutionIn, waitIn } from "@/lib/outcome-parameters";

type Query = Record<string, string | string[] | undefined>;

const ALREADY_ADDRESSES = "ya-atiende" satisfies ProposalRefusal;

// The codes of the limits that can refuse one address while another would be taken: a cap on
// posting leaves saying that a Solution addresses the Problem, and the cap on that leaves
// posting.
const LIMIT_ERRORS = {
  "limite-sitio": "siteWide",
  "limite-minuto": "perMinute",
  "limite-primer-dia": "firstDay",
  "limite-diario": "perDay",
  "limite-enlazar-minuto": "statementsPerMinute",
  "limite-enlazar-primer-dia": "statementsFirstDay",
  "limite-enlazar-diario": "statementsPerDay",
} as const satisfies OutcomeCopy<
  PostingCapCode | StatementCapCode,
  Exclude<ProposingRefusal, "blocked">
>;

/**
 * What the block shows for each code that refuses a step of proposing, which the page's map spreads.
 * A block, as the checks used up, refuses every address, so the API's answer of now names it for as
 * long as it holds. The copy of each group is a key of its own messages, so the block reads the code
 * against the group; against this map it reads only `ya-atiende`, which has no group, and the page
 * whether the code is known.
 */
export const PROPOSING_ERRORS = {
  ...REPOSITORY_ERRORS,
  ...LIMIT_ERRORS,
  [ALREADY_ADDRESSES]: "alreadyAddresses",
  bloqueado: SHOWN_FROM_STATE,
} as const satisfies OutcomeCopy<ProposingCode>;

// Why the address just sent was refused, or null when none was, or when the query string names
// nothing the page can say.
async function refusalIn(
  query: Query,
  solutions: ProblemSolution[],
): Promise<ReactNode> {
  const { copy } = readOutcome(PROPOSING_ERRORS, query.error);
  if (copy !== PROPOSING_ERRORS[ALREADY_ADDRESSES]) {
    return repositoryRefusalIn(query.error);
  }
  // One that no longer addresses it, or is Hidden by now, is not on the page to be named.
  const addressing = addressingSolutionIn(query);
  const already = solutions.find(({ number }) => number === addressing);
  if (!already) return null;
  const t = await getTranslations("ProposingBlock");
  return t.rich(copy, {
    name: already.name,
    solution: (chunks: ReactNode) => (
      <Link href={solutionPath(already)}>{chunks}</Link>
    ),
  });
}

// The limit that refused the address just sent, or null when none the query string names did.
async function limitIn(query: Query): Promise<string | null> {
  const { copy } = readOutcome(LIMIT_ERRORS, query.error);
  const wait = waitIn(query);
  if (copy === null || wait === null) return null;
  return solutionLimitInWords(copy, wait);
}

const HEADING_ID = "proponer-titulo";

type ProposingBlockProps = {
  problemNumber: number;
  solutions: ProblemSolution[];
  proposing: ProposingState | null;
  query: Query;
};

/**
 * "Proponer una Solución", the first step of proposing one for a Problem: a plain form with the
 * address of a Repository, which the browser itself posts to the Rust API. The API answers 303 to
 * the second step, or back here, at the block's id, with why. `proposing` is the API's answer of
 * now: null for a person who is not logged in, who gets a link to the login page in place of the
 * field, so no address typed is lost on the way; and a block or a limit that refuses any address
 * takes the place of the hint and the field.
 */
export async function ProposingBlock(props: ProposingBlockProps) {
  const t = await getTranslations("ProposingBlock");
  return (
    // The id the API's 303 names (`proposing_outcome.rs`), which an address can point at.
    <div id="proponer" className="proposing">
      <h3 id={HEADING_ID}>{t("title")}</h3>
      <BlockBody {...props} />
    </div>
  );
}

async function BlockBody({
  problemNumber,
  solutions,
  proposing,
  query,
}: ProposingBlockProps) {
  if (proposing === null) {
    const [t, tForm] = await Promise.all([
      getTranslations("ProposingBlock"),
      getTranslations("RepositoryForm"),
    ]);
    return (
      <>
        <p className="form-hint">{tForm("hint")}</p>
        <p>
          <Link href={logInToProposePath(problemNumber)}>{t("logIn")}</Link>
        </p>
      </>
    );
  }
  if (proposing.refusal === "blocked") {
    return (
      <p>
        <PostingBlocked />
      </p>
    );
  }
  const refused = await refusalIn(query, solutions);
  if (proposing.refusal !== null) {
    // The last check of the day may itself have been refused, which its Member still reads.
    return (
      <>
        {refused !== null && <RepositoryRefused>{refused}</RepositoryRefused>}
        <p>{await solutionLimitInWords(proposing.refusal, proposing.wait)}</p>
      </>
    );
  }
  return (
    <RepositoryForm
      action={checkRepositoryPath(problemNumber)}
      labelledBy={HEADING_ID}
      refused={refused}
      limited={await limitIn(query)}
    />
  );
}
