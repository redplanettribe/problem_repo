import Link from "next/link";
import { getTranslations } from "next-intl/server";
import type { ReactNode } from "react";
import {
  PostingBlocked,
  solutionLimitInWords,
} from "@/components/posting-limits";
import {
  RepositoryForm,
  RepositoryRefused,
  repositoryRefusalIn,
} from "@/components/repository-form";
import type { Wait } from "@/lib/api/problems";
import {
  checkRepositoryPath,
  logInToProposePath,
  type ProblemSolution,
  type ProposingRefusal,
  type ProposingState,
  solutionPath,
} from "@/lib/api/solutions";
import { isKeyOf } from "@/lib/is-key-of";

type Query = Record<string, string | string[] | undefined>;

const ALREADY_ADDRESSES = "ya-atiende";

// The codes of the limits that can refuse one address while another would be taken: a cap on
// posting leaves saying that a Solution addresses the Problem, and the cap on that leaves
// posting. `limite-comprobaciones` and `bloqueado` refuse every address, so the API's answer of
// now names them for as long as they hold, and they are not read from the query string.
const LIMIT_ERRORS = {
  "limite-sitio": "siteWide",
  "limite-minuto": "perMinute",
  "limite-primer-dia": "firstDay",
  "limite-diario": "perDay",
  "limite-enlazar-minuto": "statementsPerMinute",
  "limite-enlazar-primer-dia": "statementsFirstDay",
  "limite-enlazar-diario": "statementsPerDay",
} as const satisfies Record<string, Exclude<ProposingRefusal, "blocked">>;

// The wait a refusal carries as `minutos` or `horas`; null when the address names none, as one
// written by hand may not.
function waitIn(query: Query): Wait | null {
  const count = (value: unknown) =>
    typeof value === "string" && /^[1-9]\d?$/.test(value)
      ? Number(value)
      : null;
  const minutes = count(query.minutos);
  if (minutes !== null) return { minutes };
  const hours = count(query.horas);
  return hours === null ? null : { hours };
}

// Why the address just sent was refused, or null when none was, or when the query string names
// nothing the page can say.
async function refusalIn(
  query: Query,
  solutions: ProblemSolution[],
): Promise<ReactNode> {
  const { error } = query;
  if (error !== ALREADY_ADDRESSES) return repositoryRefusalIn(error);
  // One that no longer addresses it, or is Hidden by now, is not on the page to be named.
  const already = solutions.find(
    ({ number }) => String(number) === query.solucion,
  );
  if (!already) return null;
  const t = await getTranslations("ProposingBlock");
  return t.rich("alreadyAddresses", {
    name: already.name,
    solution: (chunks: ReactNode) => (
      <Link href={solutionPath(already)}>{chunks}</Link>
    ),
  });
}

// The limit that refused the address just sent, or null when none the query string names did.
async function limitIn(query: Query): Promise<string | null> {
  const { error } = query;
  const wait = waitIn(query);
  if (!isKeyOf(LIMIT_ERRORS, error) || wait === null) return null;
  return solutionLimitInWords(LIMIT_ERRORS[error], wait);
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
