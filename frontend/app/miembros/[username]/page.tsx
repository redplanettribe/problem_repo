import type { Metadata } from "next";
import Link from "next/link";
import { getTranslations } from "next-intl/server";
import type { ReactNode } from "react";
import { Avatar } from "@/components/avatar";
import { PageLinks } from "@/components/page-links";
import { publicPagePath } from "@/lib/api/problems";
import { currentMember } from "@/lib/api/members";
import { requireCurrentConsentUnlessTheirs } from "@/lib/consent";
import { pageNumber } from "@/lib/page-number";
import { lastPage, publicPageAt } from "@/lib/public-page-address";
import { ProblemList } from "@/components/problem-list";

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

// A Member's Public page, `/miembros/<folded Username>`: their Avatar as a small circle at the
// left of their Username as they typed it, or nothing in its place without one, how many
// Problems they posted, and those Problems on the home list's cards, newest first, 20 to a
// page. Nothing else about them: no Votes they cast, no join date, no mark of a block, and no
// actions on the rows, so removing always passes through a Problem's confirmation page.
//
// To its own Member, and only to them, the API also lists and counts their Hidden Problems, and
// the page opens with a notice that this is what others see.
export default async function PublicPage({
  params,
  searchParams,
}: PageProps<"/miembros/[username]">) {
  const [{ username }, query] = await Promise.all([params, searchParams]);
  const page = pageNumber(query.pagina);
  const [publicPage, member, t] = await Promise.all([
    publicPageAt(username, page),
    currentMember(),
    getTranslations("PublicPage"),
  ]);
  const { isMe, anyHidden, problems } = publicPage;
  // A Member who declines a new Privacy notice still reads their own page, to remove what they
  // posted before leaving.
  requireCurrentConsentUnlessTheirs(member, isMe);

  return (
    <main className="page">
      {isMe && (
        <div className="form-status public-page-own">
          <p>
            {t.rich("own", {
              profile: (chunks: ReactNode) => (
                <Link href="/perfil">{chunks}</Link>
              ),
            })}
          </p>
          {anyHidden && <p>{t("ownHidden")}</p>}
        </div>
      )}
      <header className="page-header public-page-head">
        {publicPage.avatarKey && (
          <Avatar
            avatarKey={publicPage.avatarKey}
            username={publicPage.username}
          />
        )}
        <h1 className="public-page-username">{publicPage.username}</h1>
      </header>
      {/* One entry while the site has only Problems; "Soluciones (N)" joins it when they exist,
          and the two become links to each other. */}
      <p className="list-counts">
        <strong>{t("problems", { count: problems.total })}</strong>
      </p>
      {problems.items.length === 0 ? (
        <div className="public-page-empty">
          <p>{isMe ? t("emptyOwn") : t("empty")}</p>
          {isMe && (
            <p>
              <Link href="/publicar">{t("post")}</Link>
            </p>
          )}
        </div>
      ) : (
        <>
          {/* Pressed here, a pill sends no `desde`, so the API lands on the Problem's page, where
              the new count shows: a Username is not one of the places a Vote returns to. */}
          <ProblemList problems={problems.items} loggedIn={member !== null} />
          <PageLinks
            page={page}
            last={lastPage(publicPage)}
            pathOf={(to) => publicPagePath(publicPage.usernameFolded, to)}
          />
        </>
      )}
    </main>
  );
}
