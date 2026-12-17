import Link from "next/link";
import { getTranslations } from "next-intl/server";
import type { ReactNode } from "react";
import { OutsideLink } from "@/components/outside-link";
import { PostedBy } from "@/components/posted-by";
import { RepositoryLink } from "@/components/repository-link";
import {
  type ProblemSolution,
  solutionPath,
  withdrawStatementPath,
} from "@/lib/api/solutions";

// The Solutions that address a Problem, as dense rows in one block, in the order the API answers
// them: the one it was said of first leading. The page puts the block that proposes another
// under them, as `children`.
export async function ProblemSolutions({
  problemNumber,
  solutions,
  children,
}: {
  problemNumber: number;
  solutions: ProblemSolution[];
  children: ReactNode;
}) {
  const t = await getTranslations("ProblemSolutions");
  return (
    <section className="problem-solutions" aria-labelledby="soluciones">
      <h2 id="soluciones">{t("title")}</h2>
      {solutions.length === 0 ? (
        <p>{t("empty")}</p>
      ) : (
        <ul>
          {solutions.map((solution) => (
            <SolutionRow
              key={solution.id}
              problemNumber={problemNumber}
              solution={solution}
            />
          ))}
        </ul>
      )}
      {children}
    </section>
  );
}

// The host of Where to use it, which the API answers as `https://<host>` and what follows. Cut
// from the text, since `new URL` throws in some versions of Node on names the API takes, such as
// `xn--a.org`, and one row would then fail the whole page.
function hostOf(address: string): string {
  return address.replace(/^https:\/\/([^/?#]*).*$/, "$1");
}

async function SolutionRow({
  problemNumber,
  solution,
}: {
  problemNumber: number;
  solution: ProblemSolution;
}) {
  const t = await getTranslations("ProblemSolutions");
  const { repository, whereToUse } = solution;
  return (
    <li>
      <div className="solution-line">
        <Link className="solution-name" href={solutionPath(solution)}>
          {solution.name}
        </Link>
        {repository.licence !== null && (
          <span className="licence-badge">{repository.licence}</span>
        )}
        <RepositoryLink repository={repository} />
      </div>
      <p className="solution-excerpt">{solution.excerpt}</p>
      {/* Not a paragraph, which could not hold the form. */}
      <div className="solution-meta">
        {whereToUse !== null && (
          <OutsideLink href={whereToUse}>
            {t("whereToUse", { host: hostOf(whereToUse) })}
          </OutsideLink>
        )}
        <span>
          <PostedBy
            post="Solution"
            postedBy={solution.postedBy}
            createdAt={solution.createdAt}
          />
        </span>
        {/* Only to the Member who may undo it, as the API answers: they said it, and the
            Solution addresses another Problem too. A plain form with no field, which the API
            answers with a 303 back to this page. */}
        {solution.mayWithdraw && (
          <form
            method="post"
            action={withdrawStatementPath(problemNumber, solution.number)}
          >
            <button
              type="submit"
              className="link-button"
              aria-label={t("withdrawLabel", { name: solution.name })}
            >
              {t("withdraw")}
            </button>
          </form>
        )}
      </div>
    </li>
  );
}
