import type { Metadata } from "next";
import { PageLinks } from "@/components/page-links";
import { ProblemList } from "@/components/problem-list";
import { currentMember } from "@/lib/api/members";
import { publicPagePath } from "@/lib/api/problems";
import { requireCurrentConsentUnlessTheirs } from "@/lib/consent";
import { lastPageOf, pageNumber } from "@/lib/page-number";
import { publicPageAt } from "@/lib/public-page-address";
import { PublicPageFrame } from "./_components/public-page-frame";

export async function generateMetadata({
  params,
  searchParams,
}: PageProps<"/miembros/[username]">): Promise<Metadata> {
  const [{ username }, query] = await Promise.all([params, searchParams]);
  const publicPage = await publicPageAt(username, pageNumber(query.pagina));
  return {
    title: publicPage.username,
    // A page grouping a Member's posts is not what people should find about them (ADR 0021);
    // its links lead to Problems, which are. No description and no Open Graph of its own: the
    // layout's, which say only the site's name, are all a shared link shows.
    robots: { index: false, follow: true },
  };
}

// A Member's Public page, `/miembros/<folded Username>`: the Problems they posted on the home
// list's cards, newest first, 20 to a page, with no actions on the rows, so removing always
// passes through a Problem's confirmation page.
export default async function PublicPage({
  params,
  searchParams,
}: PageProps<"/miembros/[username]">) {
  const [{ username }, query] = await Promise.all([params, searchParams]);
  const page = pageNumber(query.pagina);
  const [publicPage, member] = await Promise.all([
    publicPageAt(username, page),
    currentMember(),
  ]);
  const { problems, solutionCount } = publicPage;
  // A Member who declines a new Privacy notice still reads their own page, to remove what they
  // posted before leaving.
  requireCurrentConsentUnlessTheirs(member, publicPage.isMe);

  return (
    <PublicPageFrame
      shown="problems"
      publicPage={publicPage}
      problemCount={problems.total}
      solutionCount={solutionCount}
    >
      {/* Pressed here, a pill sends no `desde`, so the API lands on the Problem's page, where
          the new count shows: a Username is not one of the places a Vote returns to. */}
      <ProblemList problems={problems.items} loggedIn={member !== null} />
      <PageLinks
        page={page}
        last={lastPageOf(problems)}
        pathOf={(to) => publicPagePath(publicPage.usernameFolded, to)}
      />
    </PublicPageFrame>
  );
}
