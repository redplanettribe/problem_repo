import Link from "next/link";
import { getTranslations } from "next-intl/server";
import type { ReactNode } from "react";
import { OutsideLink } from "@/components/outside-link";
import { PostedBy } from "@/components/posted-by";
import { type ProblemSolution, solutionPath } from "@/lib/api/solutions";

// The Solutions that address a Problem, as dense rows in one block, in the order the API answers
// them: the one it was said of first leading. The page puts the block that proposes another
// under them, as `children`.
export async function ProblemSolutions({
  solutions,
  children,
}: {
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
            <SolutionRow key={solution.id} solution={solution} />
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

async function SolutionRow({ solution }: { solution: ProblemSolution }) {
  const t = await getTranslations("ProblemSolutions");
  const { repository, whereToUse } = solution;
  const repositoryAddress = `${repository.host}/${repository.path}`;
  return (
    <li>
      <div className="solution-line">
        <Link className="solution-name" href={solutionPath(solution)}>
          {solution.name}
        </Link>
        {repository.licence !== null && (
          <span className="licence-badge">{repository.licence}</span>
        )}
        <OutsideLink
          className="solution-repository"
          href={`https://${repositoryAddress}`}
        >
          {repositoryAddress}
        </OutsideLink>
      </div>
      <p className="solution-excerpt">{solution.excerpt}</p>
      <p className="solution-meta">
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
      </p>
    </li>
  );
}
