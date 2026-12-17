import Link from "next/link";
import { getTranslations } from "next-intl/server";
import type { ReactNode } from "react";
import { PostingBlocked, waitInWords } from "@/components/posting-limits";
import type { Wait } from "@/lib/api/problems";
import {
  checkRepositoryPath,
  logInToProposePath,
  type ProblemSolution,
  type ProposingRefusal,
  type ProposingState,
  solutionPath,
} from "@/lib/api/solutions";

type Query = Record<string, string | string[] | undefined>;

// The outcome codes about the Repository whose address was sent, or about the Solution it is.
const REPOSITORY_ERRORS = {
  "repositorio-otro-sitio": "errors.otherHost",
  "repositorio-no-encontrado": "errors.notFound",
  "repositorio-sin-respuesta": "errors.noAnswer",
  "repositorio-vencido": "errors.lapsed",
  "solucion-no-disponible": "errors.unavailable",
} as const;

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

function isKeyOf<T extends object>(codes: T, value: unknown): value is keyof T {
  return typeof value === "string" && Object.hasOwn(codes, value);
}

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
  const t = await getTranslations("ProposingBlock");
  const { error } = query;
  if (isKeyOf(REPOSITORY_ERRORS, error)) return t(REPOSITORY_ERRORS[error]);
  if (error !== ALREADY_ADDRESSES) return null;
  // One that no longer addresses it, or is Hidden by now, is not on the page to be named.
  const already = solutions.find(
    ({ number }) => String(number) === query.solucion,
  );
  if (!already) return null;
  return t.rich("errors.alreadyAddresses", {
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
  return limitSentence(LIMIT_ERRORS[error], wait);
}

async function limitSentence(
  limit: Exclude<ProposingRefusal, "blocked">,
  wait: Wait | null,
): Promise<string> {
  const t = await getTranslations("ProposingBlock.limits");
  return t(limit, { wait: await waitInWords(wait) });
}

const HEADING_ID = "proponer-titulo";
const HINT_ID = "proponer-ayuda";
const ERROR_ID = "proponer-error";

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
  const t = await getTranslations("ProposingBlock");
  if (proposing === null) {
    return (
      <>
        <p className="form-hint">{t("hint")}</p>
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
        {refused !== null && <Refused>{refused}</Refused>}
        <p>{await limitSentence(proposing.refusal, proposing.wait)}</p>
      </>
    );
  }
  return (
    <RepositoryForm
      problemNumber={problemNumber}
      refused={refused}
      limited={await limitIn(query)}
    />
  );
}

function Refused({ children }: { children: ReactNode }) {
  return (
    <p id={ERROR_ID} className="form-error" role="alert">
      {children}
    </p>
  );
}

// The field, under what is wrong with the address just sent, `refused`, or the limit that refused
// it, `limited`, which says nothing against the address itself.
async function RepositoryForm({
  problemNumber,
  refused,
  limited,
}: {
  problemNumber: number;
  refused: ReactNode;
  limited: string | null;
}) {
  const t = await getTranslations("ProposingBlock");
  const error = refused ?? limited;
  return (
    <form method="post" action={checkRepositoryPath(problemNumber)}>
      <p id={HINT_ID} className="form-hint">
        {t("hint")}
      </p>
      {error !== null && <Refused>{error}</Refused>}
      {/* Not `type="url"`, which would refuse an address with no scheme that the API takes. */}
      <div className="proposing-field">
        <input
          name="repository"
          type="text"
          inputMode="url"
          autoCapitalize="none"
          autoComplete="off"
          spellCheck={false}
          required
          placeholder={t("placeholder")}
          aria-labelledby={HEADING_ID}
          aria-invalid={refused !== null ? true : undefined}
          aria-describedby={error !== null ? `${HINT_ID} ${ERROR_ID}` : HINT_ID}
        />
        <button type="submit">{t("submit")}</button>
      </div>
    </form>
  );
}
