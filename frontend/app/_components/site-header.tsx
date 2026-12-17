import Link from "next/link";
import { getTranslations } from "next-intl/server";
import { LOG_OUT_PATH, currentMember } from "@/lib/api/members";
import { currentSearchedWords } from "@/lib/request-context";
import { solutionListPath } from "@/lib/solution-list-address";
import {
  SEARCHED_WORDS_MAX,
  SEARCH_FIELD,
  SEARCH_PATH,
} from "@/lib/searched-words";

// The site's name leads home, "Soluciones" to the list of every Solution and "Publicar un
// Problema" to the form from every page, logged in or not: logged out, /publicar itself sends the person to log in first. Logged out, the header
// then leads to the login page; logged in, it shows who the Member is, leads to their private
// profile page and lets them log out. Between the name and the links, a search box: a GET form
// that works without JavaScript (ADR 0001), holding the words searched on /buscar.
export async function SiteHeader() {
  const [member, searchedWords, t] = await Promise.all([
    currentMember(),
    currentSearchedWords(),
    getTranslations(),
  ]);
  return (
    <header className="site-header">
      <Link className="site-name" href="/">
        {t("Metadata.siteName")}
      </Link>
      <form
        className="site-header-search"
        method="get"
        action={SEARCH_PATH}
        role="search"
      >
        <label className="visually-hidden" htmlFor="site-header-search-words">
          {t("Header.searchLabel")}
        </label>
        <input
          id="site-header-search-words"
          type="search"
          name={SEARCH_FIELD}
          defaultValue={searchedWords}
          maxLength={SEARCHED_WORDS_MAX}
          placeholder={t("Header.searchPlaceholder")}
        />
        <button type="submit">{t("Header.search")}</button>
      </form>
      <Link href={solutionListPath()}>{t("Header.solutions")}</Link>
      <Link className="site-header-post" href="/publicar">
        {t("Header.post")}
      </Link>
      {member ? (
        <>
          <Link href="/perfil">{member.username}</Link>
          {/* A plain form the browser itself posts to the Rust API, which clears the cookie and
              answers 303 to the home page; it works without JavaScript (ADR 0011). */}
          <form method="post" action={LOG_OUT_PATH}>
            <button type="submit">{t("Header.logOut")}</button>
          </form>
        </>
      ) : (
        <Link href="/entrar">{t("Header.logIn")}</Link>
      )}
    </header>
  );
}
