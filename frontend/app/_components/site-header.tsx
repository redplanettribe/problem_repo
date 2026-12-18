import Link from "next/link";
import { getTranslations } from "next-intl/server";
import { LOG_OUT_PATH, currentMember } from "@/lib/api/members";
import { currentList, currentSearchedWords } from "@/lib/request-context";
import { solutionListPath } from "@/lib/solution-list-address";
import {
  SEARCHED_WORDS_MAX,
  SEARCH_FIELD,
  SEARCH_PATH,
} from "@/lib/searched-words";

// "Problemas" leads to `/`, the list of Problems, which is also the way home, and "Soluciones" to
// the list of Solutions; the link of the list being read is marked as the current page (spec
// #383). Then a search box: a GET form that works without JavaScript (ADR 0001), holding the words
// searched on /buscar, which takes the header's free room. Then "Publicar un Problema", to the
// form from every page, logged in or not: logged out, /publicar itself sends the person to log in
// first. Logged out, the header ends with the login page; logged in, it shows who the Member is,
// leads to their private profile page and lets them log out. The site's name is not here: it is
// in every page's title and in the footer.
export async function SiteHeader() {
  const [member, searchedWords, list, t] = await Promise.all([
    currentMember(),
    currentSearchedWords(),
    currentList(),
    getTranslations("Header"),
  ]);
  // aria-current tells a screen reader which list is being read; the stylesheet draws it heavier
  // for everyone else.
  const current = (linked: typeof list) =>
    list === linked ? ("page" as const) : undefined;
  return (
    <header className="site-header">
      <Link href="/" aria-current={current("problems")}>
        {t("problems")}
      </Link>
      <Link href={solutionListPath()} aria-current={current("solutions")}>
        {t("solutions")}
      </Link>
      <form
        className="site-header-search"
        method="get"
        action={SEARCH_PATH}
        role="search"
      >
        <label className="visually-hidden" htmlFor="site-header-search-words">
          {t("searchLabel")}
        </label>
        <input
          id="site-header-search-words"
          type="search"
          name={SEARCH_FIELD}
          defaultValue={searchedWords}
          maxLength={SEARCHED_WORDS_MAX}
          placeholder={t("searchPlaceholder")}
        />
        <button type="submit">{t("search")}</button>
      </form>
      <Link className="site-header-post" href="/publicar">
        {t("post")}
      </Link>
      {member ? (
        <>
          <Link href="/perfil">{member.username}</Link>
          {/* A plain form the browser itself posts to the Rust API, which clears the cookie and
              answers 303 to the home page; it works without JavaScript (ADR 0011). */}
          <form method="post" action={LOG_OUT_PATH}>
            <button type="submit">{t("logOut")}</button>
          </form>
        </>
      ) : (
        <Link href="/entrar">{t("logIn")}</Link>
      )}
    </header>
  );
}
