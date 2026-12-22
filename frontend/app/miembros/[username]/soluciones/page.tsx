import type { Metadata } from "next";
import { getTranslations } from "next-intl/server";
import { PageLinks } from "@/components/page-links";
import { SolutionList } from "@/components/solution-list";
import { currentMember } from "@/lib/api/members";
import { publicPageSolutionsPath } from "@/lib/api/solutions";
import { requireCurrentConsentUnlessTheirs } from "@/lib/consent";
import { lastPageOf, pageNumber } from "@/lib/page-number";
import { publicPageSolutionsAt } from "@/lib/public-page-address";
import { PublicPageFrame } from "../_components/public-page-frame";

export async function generateMetadata({
  params,
  searchParams,
}: PageProps<"/miembros/[username]/soluciones">): Promise<Metadata> {
  const [{ username }, query, t] = await Promise.all([
    params,
    searchParams,
    getTranslations("PublicPage"),
  ]);
  const publicPage = await publicPageSolutionsAt(
    username,
    pageNumber(query.pagina),
  );
  return {
    title: t("solutionsTitle", { username: publicPage.username }),
    // Not indexed, for the reason the list of Problems is not (ADR 0021).
    robots: { index: false, follow: true },
  };
}

// The second list of a Member's Public page, `/miembros/<folded Username>/soluciones`: the
// Solutions they posted, newest first, 20 to a page. One they only said addresses a Problem is
// not among them.
export default async function PublicPageSolutionsPage({
  params,
  searchParams,
}: PageProps<"/miembros/[username]/soluciones">) {
  const [{ username }, query] = await Promise.all([params, searchParams]);
  const page = pageNumber(query.pagina);
  const [publicPage, member] = await Promise.all([
    publicPageSolutionsAt(username, page),
    currentMember(),
  ]);
  const { solutions, problemCount } = publicPage;
  // As on the list of Problems: a Member who declines a new Privacy notice still reads theirs.
  requireCurrentConsentUnlessTheirs(member, publicPage.isMe);

  return (
    <PublicPageFrame
      shown="solutions"
      publicPage={publicPage}
      problemCount={problemCount}
      solutionCount={solutions.total}
    >
      <SolutionList solutions={solutions.items} loggedIn={member !== null} />
      <PageLinks
        page={page}
        last={lastPageOf(solutions)}
        pathOf={(to) => publicPageSolutionsPath(publicPage.usernameFolded, to)}
      />
    </PublicPageFrame>
  );
}
