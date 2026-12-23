# The outcome codes a page can receive are stated once, in the API

A plain HTML form is answered `303` to a page of the site with an outcome code in its query string, `error` or `aviso` ([ADR 0001](0001-nextjs-as-thin-ssr-frontend.md)), and the page turns the code into Spanish copy.
Nothing tied the two sides together: a code the page did not know showed nothing, so a **Member** could believe that what they sent was saved when it was refused.

The codes are now enums in the API, one set per page that reads them and per kind, `error` or `aviso`.
Smaller enums nest in a page's set, so that a group several pages can receive, such as why a picture was not kept, is stated once.
The sets are published in `backend/openapi.json` as schemas **that no route returns**, and reach the site through the generated types ([ADR 0009](0009-openapi-typesafe-generates-the-api-types-openapi-fetch-stays.md)), whose intent this extends from the answers of the API to its redirects.
The site keeps one map per set, checked against the generated type, in which each code has its copy or an explicit mark that the page shows it from the API's current state.
Decided 2026-12-22, with spec #388.

## Considered Options

- **A set per form**: it follows the handler, but one form can lead to several pages and one page receives codes from several forms, so no set would say what a page must have copy for.
- **An enum on a query parameter of a route**: the codes would hang from an operation, as generators expect, but the parameter belongs to a page of the site and not to a route of the API, so the contract would describe something the API does not take.
- **A separate generated file for the codes**: it keeps the contract to what routes use, but it needs a generator, a drift check and a place of its own, when `just gen` and the checks on the contract already do all three.

## Consequences

- A schema no route returns is not a leftover: do not delete one because nothing in the document refers to it.
- A page's sets are named `<Page>PageError` and `<Page>PageNotice`; the test that no code is stated twice within a set finds them by that name.
- A code left out of a page's map, or kept after the API dropped it, fails the site's type check.
  A page that starts reading outcomes for the first time still needs its map written, which review must catch.
- An `error` the page does not know, as while a deploy is in progress, shows one generic line at the top of the page.
  An unknown `aviso` shows nothing, since the site never claims that something was done.
- What travels beside a code, such as the wait, is not in the contract: the router tests and the end-to-end run hold it.
- The pages were converted one at a time under spec #388, and no outcome module builds a code from a string any more; `just check-backend` fails on an `error=` or `aviso=` written by hand in the API.
