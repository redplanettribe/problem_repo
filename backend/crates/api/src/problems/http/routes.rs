use std::collections::HashMap;

use axum::extract::rejection::{FormRejection, PathRejection, QueryRejection};
use axum::extract::{Path, Query, State};
use axum::response::Response;
use axum::{Form, Json};
use domain::members::{Member, MemberId};
use domain::problems::application::{
    self, EditProblemError, EditRequest, PostProblemError, PostingRequest, ProblemEdited,
    ProblemPosted, ProblemRemoved, RemoveProblemError, VoteError, VoteRequest, VotedProblem,
};
use domain::problems::{PostId, Remover, Tag};
use domain::text;
use sqlx::PgPool;
use time::OffsetDateTime;
use utoipa::OpenApi;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;
use uuid::Uuid;

use super::address::post_number;
use super::edit_outcome;
use super::posting_outcome;
use super::removal_outcome;
use super::requests::{ListNarrowingParams, ListOrderParams, ProblemForm, SearchParams, VoteForm};
use super::responses::{
    CategoryResponse, PostingStateResponse, ProblemListItemResponse, ProblemListResponse,
    ProblemResponse, ProblemSearchResultsResponse, ProblemSitemapEntryResponse,
    ProblemSitemapResponse, PublicPageProblemResponse, PublicPageResponse,
};
use super::vote_outcome::{self, VotedFrom, VotedOn};
use crate::app::AppState;
use crate::http::error::{AppError, ProblemDetails};
use crate::http::pagination::{Page, PageParams, PageRequest};
use crate::images::{image_upload_cap_reached, images_of};
use crate::members::{CONSENT_VERSION, CurrentMember, PgMemberRepository, public_page_member};
use crate::problems::infrastructure::{
    self, CategoryReadModel, ListNarrowing, ListOrder, PgProblemRepository, PgTagRepository,
    PgVoteRepository, ProblemReadModel, ProblemSearchReadModel,
};
use crate::solutions;

/// How many **Tags** the forms hint (spec #311, "The API").
const POPULAR_TAGS_MAX: i64 = 20;

/// The schemas the feature's routes name only inside another's, which utoipa then inlines:
/// a list item is flattened into the list's answer and the search's, and the site names its
/// type.
#[derive(OpenApi)]
#[openapi(components(schemas(ProblemListItemResponse)))]
struct NamedSchemas;

/// The feature's routes, relative to where `app` nests them, with their OpenAPI paths.
pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::with_openapi(NamedSchemas::openapi())
        .routes(routes!(list, post_problem))
        .routes(routes!(read))
        .routes(routes!(search))
        .routes(routes!(sitemap))
        .routes(routes!(categories))
        .routes(routes!(popular_tags))
        .routes(routes!(posting_state))
        .routes(routes!(cast_vote))
        .routes(routes!(withdraw_vote))
        .routes(routes!(edit_problem))
        .routes(routes!(remove_problem))
}

/// The routes of the Problems a **Member** posted, relative to where `app` nests them: beside
/// the Members feature's, since the path names the Member, as the **Public page's** own
/// address does (ADR 0021).
pub fn public_page_routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new().routes(routes!(public_page))
}

/// What a **Member's** **Public page** shows, by their **Username** in any capitals and
/// accents (ADR 0013): the Username as typed and folded, the key of their Avatar if they have
/// one, whether the logged-in Member asking is
/// that Member, one page of the Problems they posted, newest first, each as the list shows
/// it with whether it is **Hidden**, and how many **Solutions** they posted, which the page's
/// other read lists.
///
/// Their **Hidden** posts are listed and counted only to the Member themselves. A Member who
/// posted nothing has an empty page. Nothing else about the Member is sent. Paging is the
/// list's, by offset.
#[utoipa::path(
    get,
    path = "/members/{username}/problems",
    tag = "problems",
    operation_id = "readPublicPage",
    security((), ("sessionCookie" = [])),
    params(
        ("username" = String, Path, description = "The Member's Username, in any capitals and accents"),
        PageParams,
    ),
    responses(
        (status = OK, description = "The Member's Public page", body = PublicPageResponse),
        (
            status = BAD_REQUEST,
            description = "Invalid query parameters",
            body = ProblemDetails,
            content_type = "application/problem+json",
        ),
        (
            status = NOT_FOUND,
            description = "No Member has this Username, as once they left the site, or it could \
                           not be one",
            body = ProblemDetails,
            content_type = "application/problem+json",
        ),
        (
            status = INTERNAL_SERVER_ERROR,
            description = "The server could not complete the request",
            body = ProblemDetails,
            content_type = "application/problem+json",
        ),
    ),
)]
async fn public_page(
    State(state): State<AppState>,
    member: Option<CurrentMember>,
    typed: Result<Path<String>, PathRejection>,
    params: Result<Query<PageParams>, QueryRejection>,
) -> Result<Json<PublicPageResponse>, AppError> {
    let Path(typed) = typed.map_err(|_| AppError::NoMember)?;
    let Query(params) = params?;
    let page = PageRequest::try_from(params)?;
    let owner = public_page_member(&state.pool, typed).await?;
    let reader = member.map(|CurrentMember(member)| member.id());
    let problems = infrastructure::posted_by_member(
        &state.pool,
        owner.id,
        page.limit(),
        page.offset(),
        reader,
    )
    .await?;
    let count = infrastructure::count_posted_by_member(&state.pool, owner.id, reader).await?;
    let solutions = solutions::count_posted_by_member(&state.pool, owner.id, reader).await?;
    let solution_counts = solution_counts(&state.pool, &problems).await?;
    let items = PublicPageProblemResponse::each(problems, &solution_counts);
    let is_me = reader == Some(owner.id);
    Ok(Json(PublicPageResponse::new(
        &owner.username,
        owner.avatar.as_ref(),
        is_me,
        // visible_problems! already counts no Hidden Problem for anyone else; `is_me` guards
        // it a second time, as this field exists only to tell a Member about their own.
        is_me && count.any_hidden,
        solutions.total,
        Page::new(page, items, count.total),
    )))
}

/// One page of Problems, newest first or by **Votes**, each with its excerpt rather than its
/// whole description, its count of **Votes**, whether the logged-in Member asking holds one, how
/// many **Solutions** anyone can see address it, and the **Categories** it is filed under, but not
/// its **Tags**.
///
/// The list may be narrowed by one **Category**, by one **Tag** typed in any capitals and
/// accents, or by both, and the answer names them: the Category by its slug and name, the Tag
/// by its display form. A Problem filed under no Category is in no list narrowed by one. A
/// Category the list of them does not hold is a `404`; one that holds no Problems is an empty
/// page. A Tag no visible Problem carries is a `404`, whether nobody ever used it or only
/// Hidden Problems carry it, to their poster too.
///
/// A **Hidden** Problem is in neither order, to its poster too. Paging is by offset in either
/// order, so a Problem may move between pages while someone pages.
#[utoipa::path(
    get,
    path = "",
    tag = "problems",
    operation_id = "listProblems",
    security((), ("sessionCookie" = [])),
    params(PageParams, ListOrderParams, ListNarrowingParams),
    responses(
        (status = OK, description = "A page of Problems, and what narrowed it", body = ProblemListResponse),
        (
            status = BAD_REQUEST,
            description = "Invalid query parameters",
            body = ProblemDetails,
            content_type = "application/problem+json",
        ),
        (
            status = NOT_FOUND,
            description = "No Category has the slug asked for, or no visible Problem carries the \
                           Tag asked for",
            body = ProblemDetails,
            content_type = "application/problem+json",
        ),
        (
            status = INTERNAL_SERVER_ERROR,
            description = "The server could not complete the request",
            body = ProblemDetails,
            content_type = "application/problem+json",
        ),
    ),
)]
async fn list(
    State(state): State<AppState>,
    member: Option<CurrentMember>,
    params: Result<Query<PageParams>, QueryRejection>,
    order: Result<Query<ListOrderParams>, QueryRejection>,
    narrowing: Result<Query<ListNarrowingParams>, QueryRejection>,
) -> Result<Json<ProblemListResponse>, AppError> {
    let Query(params) = params?;
    let Query(order) = order?;
    let Query(narrowing) = narrowing?;
    let page = PageRequest::try_from(params)?;
    let narrowed = Narrowed::look_up(&state.pool, narrowing).await?;
    let reader = member.map(|CurrentMember(member)| member.id());
    let problems = infrastructure::list(
        &state.pool,
        ListOrder::from(order),
        narrowed.narrowing(),
        page.limit(),
        page.offset(),
        reader,
    )
    .await?;
    let total = infrastructure::count(&state.pool, narrowed.narrowing()).await?;
    let categories = infrastructure::categories_of(&state.pool, &problems).await?;
    let solution_counts = solution_counts(&state.pool, &problems).await?;
    let items = ProblemListItemResponse::each(problems, categories, &solution_counts);
    Ok(Json(ProblemListResponse {
        page: Page::new(page, items, total),
        category: narrowed.category.map(CategoryResponse::from),
        tag: narrowed.tag.map(|(_, display)| display),
    }))
}

/// How many **Solutions** anyone can see address each of `problems`, by the Problem's id; one with
/// none is not a key.
async fn solution_counts(
    pool: &PgPool,
    problems: &[ProblemReadModel],
) -> Result<HashMap<Uuid, i64>, sqlx::Error> {
    let ids: Vec<Uuid> = problems.iter().map(|problem| problem.id).collect();
    solutions::count_of_each_problem(pool, &ids).await
}

/// What a list was asked to be narrowed by, found: the **Category** as stored, and the **Tag**
/// with the display form a visible Problem carries it under.
struct Narrowed {
    category: Option<CategoryReadModel>,
    tag: Option<(Tag, String)>,
}

impl Narrowed {
    /// Looks up the Category and the Tag `params` name, answering `404` for one a person cannot
    /// see.
    async fn look_up(pool: &PgPool, params: ListNarrowingParams) -> Result<Self, AppError> {
        let category = match params.category {
            Some(slug) => Some(
                infrastructure::category_by_slug(pool, &slug)
                    .await?
                    .ok_or(AppError::NoCategory)?,
            ),
            None => None,
        };
        let tag = match params.tag {
            Some(typed) => {
                // Folded by the `domain` crate, through a Tag's own cleaning: a text that could
                // not be a Tag is carried by no Problem.
                let tag = Tag::new(&typed).map_err(|_| AppError::NoTag)?;
                let display = infrastructure::visible_tag(pool, &tag)
                    .await?
                    .ok_or(AppError::NoTag)?;
                Some((tag, display))
            }
            None => None,
        };
        Ok(Self { category, tag })
    }

    fn narrowing(&self) -> ListNarrowing<'_> {
        ListNarrowing {
            category: self
                .category
                .as_ref()
                .map(|category| category.slug.as_str()),
            tag: self.tag.as_ref().map(|(tag, _)| tag),
        }
    }
}

/// One page of the Problems that hold every word searched, in their title, their **Place** or
/// their description, best match first, each as the list shows it, with the words as they were
/// searched.
///
/// A title match ranks above a **Place** match, and a Place match above a description match;
/// equal matches go newest first. Capitals, accents and ñ do not matter, and a plural finds its
/// singular. A **Hidden** Problem is found by nobody, its poster included: the answer is the
/// same for everyone but `votedByMe`. Missing, empty or only filler words, and words nothing
/// holds nor resembles, answer no items and a `total` of 0, never an error.
///
/// When nothing matches exactly, the answer is instead at most 20 Problems whose title or
/// **Place** is similar to the words, most similar first, then newest, on page 1 whatever
/// `page` and `perPage` say, with `similar` true and `total` how many are listed.
///
/// The words are never stored nor logged; the log says only that a search ran, how many
/// Problems it matched exactly and whether it fell back to similar ones.
// The router matches this static path before `/{number}`, so "search" is never read as a
// number.
#[utoipa::path(
    get,
    path = "/search",
    tag = "problems",
    operation_id = "searchProblems",
    security((), ("sessionCookie" = [])),
    params(SearchParams, PageParams),
    responses(
        (status = OK, description = "A page of the Problems found", body = ProblemSearchResultsResponse),
        (
            status = BAD_REQUEST,
            description = "Invalid query parameters",
            body = ProblemDetails,
            content_type = "application/problem+json",
        ),
        (
            status = INTERNAL_SERVER_ERROR,
            description = "The server could not complete the request, as when the search ran \
                           out of time",
            body = ProblemDetails,
            content_type = "application/problem+json",
        ),
    ),
)]
async fn search(
    State(state): State<AppState>,
    member: Option<CurrentMember>,
    words: Result<Query<SearchParams>, QueryRejection>,
    params: Result<Query<PageParams>, QueryRejection>,
) -> Result<Json<ProblemSearchResultsResponse>, AppError> {
    let Query(words) = words?;
    let Query(params) = params?;
    let page = PageRequest::try_from(params)?;
    let query = text::searched_words(&words.q);
    let reader = member.map(|CurrentMember(member)| member.id());
    // An empty query matches nothing, so words that clean to nothing never reach the database.
    let found = if query.is_empty() {
        ProblemSearchReadModel::Matched {
            problems: Vec::new(),
            total: 0,
        }
    } else {
        infrastructure::search(&state.pool, &query, page.limit(), page.offset(), reader).await?
    };
    tracing::info!(
        matched = found.matched(),
        fell_back = found.fell_back(),
        "a search ran"
    );
    let categories = infrastructure::categories_of(&state.pool, found.problems()).await?;
    let solution_counts = solution_counts(&state.pool, found.problems()).await?;
    Ok(Json(ProblemSearchResultsResponse::new(
        found,
        page,
        query,
        categories,
        &solution_counts,
    )))
}

/// One Problem in full, by the public number its address carries (ADR 0018), with its count of
/// **Votes** and whether the logged-in Member asking holds one, how many **Solutions** anyone can
/// see address it, the **Categories** it is filed under in the list's order, its **Tags**
/// alphabetical by folded form, its Images in upload order, and, for the Member it was posted by,
/// whether they may add one more and if not why: it is Hidden, it already holds three, or an upload
/// cap is reached: the whole site's (100 uploads an hour, 300 a day, Images and Avatars together)
/// or theirs (10 Images a day, 3 within 24 hours of consenting), with the wait until one more fits.
///
/// A **Hidden** Problem is read only by the logged-in Member it was posted by, marked
/// `hidden`; to anyone else it answers the same `404` as a number no Problem has. Why it was
/// hidden is never sent.
#[utoipa::path(
    get,
    path = "/{number}",
    tag = "problems",
    operation_id = "readProblem",
    security((), ("sessionCookie" = [])),
    params(("number" = i64, Path, description = "The Problem's public number, from 1")),
    responses(
        (status = OK, description = "The Problem", body = ProblemResponse),
        (
            status = NOT_FOUND,
            description = "No Problem the person asking may see has this number, or it is not a \
                           number at all",
            body = ProblemDetails,
            content_type = "application/problem+json",
        ),
        (
            status = INTERNAL_SERVER_ERROR,
            description = "The server could not complete the request",
            body = ProblemDetails,
            content_type = "application/problem+json",
        ),
    ),
)]
async fn read(
    State(state): State<AppState>,
    member: Option<CurrentMember>,
    number: Result<Path<String>, PathRejection>,
) -> Result<Json<ProblemResponse>, AppError> {
    let number = number
        .ok()
        .and_then(|Path(number)| post_number(&number))
        .ok_or(AppError::NoProblem)?;
    let member = member.map(|CurrentMember(member)| member);
    let reader = member.as_ref().map(Member::id);
    let problem = infrastructure::by_number(&state.pool, number, reader)
        .await?
        .ok_or(AppError::NoProblem)?;
    let categories = infrastructure::categories_of(&state.pool, std::slice::from_ref(&problem))
        .await?
        .remove(&problem.id)
        .unwrap_or_default();
    let tags = infrastructure::tags_of(&state.pool, problem.id).await?;
    let images = images_of(&state.pool, PostId::problem(problem.id)).await?;
    // Only the poster is told whether they may add one more, so only theirs reads the caps.
    let cap = match member.filter(|_| problem.posted_by_me) {
        Some(poster) => {
            image_upload_cap_reached(&state.pool, &poster, OffsetDateTime::now_utc()).await?
        }
        None => None,
    };
    let solution_count = solution_counts(&state.pool, std::slice::from_ref(&problem))
        .await?
        .remove(&problem.id)
        .unwrap_or(0);
    Ok(Json(ProblemResponse::new(
        problem,
        solution_count,
        categories,
        tags,
        images,
        cap,
    )))
}

/// What the site's sitemap lists from the Problems: every visible Problem's address and last
/// change, in order of number, and the slug of each **Category** at least one visible Problem
/// is filed under, in the list's order. Not paged: one sitemap file holds 50,000 addresses.
// The router matches this static path before `/{number}`, so "sitemap" is never read as a
// number.
#[utoipa::path(
    get,
    path = "/sitemap",
    tag = "problems",
    operation_id = "readProblemSitemap",
    responses(
        (status = OK, description = "What the sitemap lists from the Problems", body = ProblemSitemapResponse),
        (
            status = INTERNAL_SERVER_ERROR,
            description = "The server could not complete the request",
            body = ProblemDetails,
            content_type = "application/problem+json",
        ),
    ),
)]
async fn sitemap(State(state): State<AppState>) -> Result<Json<ProblemSitemapResponse>, AppError> {
    let problems = infrastructure::sitemap(&state.pool).await?;
    let categories = infrastructure::categories_holding_a_problem(&state.pool).await?;
    Ok(Json(ProblemSitemapResponse {
        problems: problems
            .into_iter()
            .map(ProblemSitemapEntryResponse::from)
            .collect(),
        categories,
    }))
}

/// Every Category a Problem may be filed under, in the list's order, which the posting form
/// shows as its boxes. "Otro", for a Problem that fits no other, is the last.
// The router matches this static path before `/{number}`, as it does `/sitemap`.
#[utoipa::path(
    get,
    path = "/categories",
    tag = "problems",
    operation_id = "listCategories",
    responses(
        (status = OK, description = "Every Category, in the list's order", body = [CategoryResponse]),
        (
            status = INTERNAL_SERVER_ERROR,
            description = "The server could not complete the request",
            body = ProblemDetails,
            content_type = "application/problem+json",
        ),
    ),
)]
async fn categories(
    State(state): State<AppState>,
) -> Result<Json<Vec<CategoryResponse>>, AppError> {
    let categories = infrastructure::categories(&state.pool).await?;
    Ok(Json(
        categories.into_iter().map(CategoryResponse::from).collect(),
    ))
}

/// The **Tags** the forms hint under their field, so a Member reuses a word others chose: the
/// display forms of the 20 carried by the most visible posts, Problems and Solutions alike, most
/// used first, equal counts alphabetical by folded form. A **Hidden** post counts for none of its
/// Tags, so one only Hidden posts carry is not among them. Empty when no visible post carries a
/// Tag.
// The router matches this static path before `/{number}`, as it does `/sitemap`.
#[utoipa::path(
    get,
    path = "/tags/popular",
    tag = "problems",
    operation_id = "listPopularTags",
    responses(
        (status = OK, description = "The display forms of the most used Tags", body = [String]),
        (
            status = INTERNAL_SERVER_ERROR,
            description = "The server could not complete the request",
            body = ProblemDetails,
            content_type = "application/problem+json",
        ),
    ),
)]
async fn popular_tags(State(state): State<AppState>) -> Result<Json<Vec<String>>, AppError> {
    let tags = infrastructure::popular_tags(&state.pool, POPULAR_TAGS_MAX).await?;
    Ok(Json(tags))
}

/// Whether the logged-in Member may post a Problem now, which the form at `/publicar` asks
/// before the Member writes, so it says so rather than refuse what they wrote.
///
/// It answers what posting would, from the same checks in the same order, leaving out those
/// that need the text: a Blocked Member is `blocked`; then the caps, counted from every Problem
/// stored in a rolling window, a Hidden one included, the whole site's first: `siteWide` (60
/// in the last hour or 200 in the last day), then the Member's, the longest wait first:
/// `perMinute` (one in the last minute), `firstDay` (2 in the last day, within 24 hours of
/// consenting) or `perDay` (5 in the last day). A cap carries the wait until one more fits,
/// rounded up, in `minutes` under an hour and `hours` otherwise. Another Member's post may
/// still close posting before this Member sends theirs; posting checks again.
// The router matches this static path before `/{number}`, as it does `/sitemap`.
#[utoipa::path(
    get,
    path = "/posting",
    tag = "problems",
    operation_id = "readPostingState",
    security(("sessionCookie" = [])),
    responses(
        (status = OK, description = "Whether the Member may post now", body = PostingStateResponse),
        (
            status = UNAUTHORIZED,
            description = "Nobody is logged in",
            body = ProblemDetails,
            content_type = "application/problem+json",
        ),
        (
            status = INTERNAL_SERVER_ERROR,
            description = "The server could not complete the request",
            body = ProblemDetails,
            content_type = "application/problem+json",
        ),
    ),
)]
async fn posting_state(
    State(state): State<AppState>,
    CurrentMember(member): CurrentMember,
) -> Result<Json<PostingStateResponse>, AppError> {
    let members = PgMemberRepository::new(&state.pool, &state.block_list_key);
    let problems = PgProblemRepository::new(&state.pool);
    let now = OffsetDateTime::now_utc();
    let posting = application::posting_state(&members, &problems, &member, now).await?;
    Ok(Json(PostingStateResponse::from(posting)))
}

/// A logged-in Member posts a Problem, which appears on the site at once, then the browser is
/// sent to its page.
///
/// The form at `/publicar` posts here, as a plain HTML form, so every answer but a malformed or
/// cross-site request is a `303`. The title and the Place are stored trimmed, with each run of
/// whitespace made one space; the description trimmed, with its line endings made `\n` and runs of
/// blank lines made one; a blank Place is no Place. The checks run in this order, and the first
/// that fails answers. Nobody is logged in: `Location` is `/entrar?destino=publicar`. The Member's
/// consent is to an older Privacy notice: it is `/privacidad/aceptar`. The Member is Blocked:
/// `/publicar?error=bloqueado`. What was typed breaks a rule: `/publicar?error=` `titulo` (blank
/// title), `titulo-largo` (over 120 characters), `descripcion` (blank description),
/// `descripcion-larga` (over 5,000 characters) or `lugar-largo` (Place over 80 characters). The
/// Categories ticked break a rule, a slug the list does not hold counting as not ticked:
/// `categoria` (none), `categorias-demasiadas` (more than three) or `categoria-otro` ("otro" with
/// another). The Tags break a rule, once split on commas, cleaned as the title is, empty ones
/// dropped and repeats that differ only in capitals or accents merged into the first:
/// `etiqueta-forma&etiqueta=<tag>` (the first Tag that is not 2 to 30 letters, digits, single
/// spaces or hyphens, beginning and ending with a letter or digit, percent-encoded and cut to 40
/// characters), `etiqueta-no-disponible&etiqueta=<tag>` (the first Tag a maintainer refused, or
/// merged into one since refused, encoded and cut alike) or `etiquetas-demasiadas` (more than six,
/// once each Tag a maintainer merged into another is read as that one). No Tags at all is no
/// refusal. A Tag nobody has used comes into being with the post; one that exists is reused,
/// whatever spelling was typed, and keeps the display form it has; one a maintainer merged into
/// another is stored as that one, silently, and creates nothing. The Member already posted a
/// Problem with the same title and description, as stored, that is still on the site, a Hidden one
/// included, and whatever its Place: within the last 10 minutes, the post is answered as a success
/// that leads to that Problem; before that, `Location` is
/// `/publicar?error=duplicado&numero=<number>`. Then the caps, counted from every Problem stored in
/// a rolling window, a Hidden one included: the whole site has taken 60 Problems in the last hour
/// or 200 in the last day, `error=limite-sitio`; the Member posted one in the last minute,
/// `error=limite-minuto`; within 24 hours of consenting, they posted 2 in the last day,
/// `error=limite-primer-dia`; after that, 5 in the last day, `error=limite-diario`. Each carries
/// the wait until one more fits, rounded up, as `minutos=<n>` under an hour and `horas=<n>`
/// otherwise. Last, the Tags the post would create, those nobody has used, would take the Member
/// past 20 new Tags in the last 24 hours, counting those since taken off or whose Problem was
/// removed: `error=limite-etiquetas&horas=<n>`, the hours until they all fit, rounded up; reusing a
/// Tag is free. Nothing is stored on any refusal. A Problem posted is answered with its page,
/// `/problemas/<number>-<slug>?aviso=publicado`; the one that fills a site-wide cap is also emailed
/// to the Operator as a warning, and a failed email changes nothing.
#[utoipa::path(
    post,
    path = "",
    tag = "problems",
    operation_id = "postProblem",
    security((), ("sessionCookie" = [])),
    request_body(content = ProblemForm, content_type = "application/x-www-form-urlencoded"),
    responses(
        (
            status = SEE_OTHER,
            description = "The Problem was posted, or the same one was moments before, and \
                           `Location` is its page with `aviso=publicado`; or the post was \
                           refused and `Location` is the login page, the page that asks to \
                           accept the Privacy notice, or the form with an `error`.",
            headers(("Location" = String, description = "The page of the site to show next")),
        ),
        (
            status = BAD_REQUEST,
            description = "The body is not a form",
            body = ProblemDetails,
            content_type = "application/problem+json",
        ),
        (
            status = FORBIDDEN,
            description = "The request did not come from the site itself",
            body = ProblemDetails,
            content_type = "application/problem+json",
        ),
        (
            status = INTERNAL_SERVER_ERROR,
            description = "The server could not complete the request",
            body = ProblemDetails,
            content_type = "application/problem+json",
        ),
    ),
)]
async fn post_problem(
    State(state): State<AppState>,
    member: Option<CurrentMember>,
    // Every field as a pair, since `category` comes once per box ticked.
    form: Result<Form<Vec<(String, String)>>, FormRejection>,
) -> Result<Response, AppError> {
    // Nobody logged in is the first check, so it answers before the body is read.
    let Some(CurrentMember(member)) = member else {
        return Ok(posting_outcome::log_in_first());
    };
    let Form(fields) = form?;
    let form = ProblemForm::from_fields(fields);
    let categories: Vec<&str> = form.category.iter().map(String::as_str).collect();
    let request = PostingRequest {
        member: &member,
        consent_version: CONSENT_VERSION,
        id: Uuid::now_v7(),
        title: &form.title,
        description: &form.description,
        place: Some(&form.place),
        categories: &categories,
        tags: &form.tags,
    };
    let members = PgMemberRepository::new(&state.pool, &state.block_list_key);
    let problems = PgProblemRepository::new(&state.pool);
    let tag_pool = PgTagRepository::new(&state.pool);
    let now = OffsetDateTime::now_utc();
    let posted = application::post_problem(
        &members,
        &problems,
        &tag_pool,
        &state.email_sender,
        request,
        now,
    )
    .await;
    answer(posted, member.id())
}

/// Logs what became of the post and where the browser goes next.
fn answer(
    posted: Result<ProblemPosted, PostProblemError>,
    member_id: MemberId,
) -> Result<Response, AppError> {
    match posted {
        Ok(posted) => Ok(answer_posted(posted, member_id)),
        Err(refused) => answer_refused(refused, member_id),
    }
}

/// Logs a **Problem** posted, warning when it closed posting for everyone, and leads to it.
fn answer_posted(posted: ProblemPosted, member_id: MemberId) -> Response {
    match posted {
        ProblemPosted::Stored(problem) => {
            tracing::info!(%member_id, number = problem.number, "a Member posted a Problem");
            posting_outcome::posted(&problem)
        }
        ProblemPosted::StoredFillingSiteCap(problem, cap) => {
            tracing::warn!(
                %member_id,
                number = problem.number,
                limit = cap.limit(),
                window_hours = cap.window().whole_hours(),
                "a Problem filled the site-wide posting cap; posting is closed until the window rolls over"
            );
            posting_outcome::posted(&problem)
        }
        ProblemPosted::Repeat(problem) => posting_outcome::posted(&problem),
    }
}

/// Logs why a post was refused, where it helps, and sends the browser back.
fn answer_refused(refused: PostProblemError, member_id: MemberId) -> Result<Response, AppError> {
    match refused {
        PostProblemError::ConsentNotCurrent => Ok(posting_outcome::accept_privacy_notice_first()),
        PostProblemError::Blocked => {
            tracing::info!(%member_id, "a Blocked Member's Problem was refused");
            Ok(posting_outcome::blocked())
        }
        PostProblemError::Refused(error) => Ok(posting_outcome::refused(error)),
        // Logged nowhere, since a Tag can hold a name; only the form is told which Tag.
        PostProblemError::Categories(error) => Ok(posting_outcome::categories_refused(error)),
        PostProblemError::Tags(error) => Ok(posting_outcome::tags_refused(&error)),
        PostProblemError::Duplicate(number) => Ok(posting_outcome::duplicate(number)),
        PostProblemError::CapReached(reached) => {
            tracing::info!(%member_id, ?reached, "a Problem was refused by a posting cap");
            Ok(posting_outcome::cap_reached(reached))
        }
        PostProblemError::TagCapReached(reached) => {
            tracing::info!(%member_id, "a Problem was refused by the cap on new Tags");
            Ok(posting_outcome::tag_cap_reached(reached))
        }
        PostProblemError::NoMember => Ok(posting_outcome::log_in_first()),
        PostProblemError::Repository(error) => Err(error.into()),
    }
}

/// The logged-in Member edits the title, description, Place, Categories and Tags of a Problem
/// they posted, then the browser is sent back to its page.
///
/// The edit form is a plain HTML form that posts the posting form's fields here, `category` once
/// per box ticked, so every answer but a malformed or cross-site request, or a number that is not
/// one, is a `303`. What was sent is cleaned and held to the rules posting holds it to. A saved
/// edit overwrites the text, how the Problem is filed and its Tags, keeps no earlier version, marks
/// the Problem edited and moves its last change; a change to the Categories or the Tags alone is an
/// edit. A Tag nobody has used comes into being with the edit, and a Tag the edit takes off the
/// last Problem that carried it, a Hidden one counted, is deleted. There is no time window, no lock
/// once it has Votes and no posting cap, and the last save wins. The checks run in this order, and
/// the first that fails answers; nothing is written on any refusal. Nobody is logged in: `Location`
/// is `/entrar?destino=problema-<number>`. The Member's consent is to an older Privacy notice: it
/// is `/privacidad/aceptar`. The Member is Blocked: the edit page,
/// `/problemas/<number>-<slug>/editar?error=bloqueado`, by the number and slug as stored. No
/// Problem this Member posted has the number: `/problemas/<number>`, which shows the Problem if
/// anyone may see it and renders the `404` page otherwise. The Problem is Hidden: its page with
/// `error=edicion-oculto`. What was sent breaks a rule: the edit page with the posting form's
/// `error`, in the posting form's order: `titulo`, `titulo-largo`, `descripcion`,
/// `descripcion-larga`, `lugar-largo`, `categoria`, `categorias-demasiadas`, `categoria-otro`,
/// `etiqueta-forma&etiqueta=<tag>`, `etiqueta-no-disponible&etiqueta=<tag>` or
/// `etiquetas-demasiadas`, a merged Tag read as posting reads it. A Problem posted before Categories
/// existed is filed under none, so its edit is refused with `categoria` until one is ticked. The
/// Member posted another Problem with the same title and description, as stored, that is still on
/// the site, a Hidden one included, whatever its Place and however it is filed: the edit page with
/// `error=duplicado&numero=<number>`. The Tags the edit would create take the Member past 20 new
/// Tags in a day, as for posting: the edit page with `error=limite-etiquetas&horas=<n>`. Saved, or
/// the form once cleaned is exactly what is stored, the Categories and Tags compared as sets and a
/// Tag whatever its capitals or accents, which writes nothing and marks nothing: the Problem's
/// page, its slug from the title now stored, with `aviso=editado`.
#[utoipa::path(
    post,
    path = "/{number}/edit",
    tag = "problems",
    operation_id = "editProblem",
    security((), ("sessionCookie" = [])),
    params(("number" = i64, Path, description = "The Problem's public number, from 1")),
    request_body(content = ProblemForm, content_type = "application/x-www-form-urlencoded"),
    responses(
        (
            status = SEE_OTHER,
            description = "The edit was saved, or changed nothing, and `Location` is the \
                           Problem's page with `aviso=editado`; or it was refused and \
                           `Location` is the login page, the page that asks to accept the \
                           Privacy notice, the edit page with an `error`, the Problem's page \
                           with an `error`, or `/problemas/<number>`.",
            headers(("Location" = String, description = "The page of the site to show next")),
        ),
        (
            status = BAD_REQUEST,
            description = "The body is not a form",
            body = ProblemDetails,
            content_type = "application/problem+json",
        ),
        (
            status = FORBIDDEN,
            description = "The request did not come from the site itself",
            body = ProblemDetails,
            content_type = "application/problem+json",
        ),
        (
            status = NOT_FOUND,
            description = "The number is not one a Problem could have",
            body = ProblemDetails,
            content_type = "application/problem+json",
        ),
        (
            status = INTERNAL_SERVER_ERROR,
            description = "The server could not complete the request",
            body = ProblemDetails,
            content_type = "application/problem+json",
        ),
    ),
)]
async fn edit_problem(
    State(state): State<AppState>,
    member: Option<CurrentMember>,
    number: Result<Path<String>, PathRejection>,
    // Every field as a pair, since `category` comes once per box ticked.
    form: Result<Form<Vec<(String, String)>>, FormRejection>,
) -> Result<Response, AppError> {
    let number = number
        .ok()
        .and_then(|Path(number)| post_number(&number))
        .ok_or(AppError::NoProblem)?;
    // Nobody logged in answers before the body is read.
    let Some(CurrentMember(member)) = member else {
        return Ok(edit_outcome::log_in_first(number));
    };
    let Form(fields) = form?;
    let form = ProblemForm::from_fields(fields);
    let categories: Vec<&str> = form.category.iter().map(String::as_str).collect();
    let request = EditRequest {
        member: &member,
        consent_version: CONSENT_VERSION,
        number,
        title: &form.title,
        description: &form.description,
        place: Some(&form.place),
        categories: &categories,
        tags: &form.tags,
    };
    let members = PgMemberRepository::new(&state.pool, &state.block_list_key);
    let problems = PgProblemRepository::new(&state.pool);
    let tag_pool = PgTagRepository::new(&state.pool);
    let now = OffsetDateTime::now_utc();
    let edited = application::edit_problem(&members, &problems, &tag_pool, request, now).await;
    let member_id = member.id();
    match edited {
        Ok(ProblemEdited::Saved(problem)) => {
            // The number alone, never a title or any text, before or after: no earlier version
            // is kept anywhere, the logs included (ADR 0022).
            tracing::info!(%member_id, number, "a Member edited a Problem");
            Ok(edit_outcome::saved(&problem))
        }
        Ok(ProblemEdited::Unchanged(problem)) => Ok(edit_outcome::saved(&problem)),
        Err(refused) => answer_edit_refused(&state, number, member_id, refused).await,
    }
}

/// Logs why an edit of the **Problem** numbered `number` was refused, where it helps, and
/// sends the browser back.
async fn answer_edit_refused(
    state: &AppState,
    number: i64,
    member_id: MemberId,
    refused: EditProblemError,
) -> Result<Response, AppError> {
    match refused {
        EditProblemError::ConsentNotCurrent => Ok(posting_outcome::accept_privacy_notice_first()),
        EditProblemError::Blocked => {
            // Their id alone, as for posting and voting.
            tracing::info!(%member_id, "a Blocked Member's edit was refused");
            at_stored_title(state, number, member_id, edit_outcome::blocked).await
        }
        EditProblemError::NoProblem => Ok(edit_outcome::no_problem(number)),
        EditProblemError::Hidden => {
            at_stored_title(state, number, member_id, edit_outcome::hidden).await
        }
        EditProblemError::Refused(error) => {
            at_stored_title(state, number, member_id, |number, title| {
                edit_outcome::refused(number, title, error)
            })
            .await
        }
        EditProblemError::Categories(error) => {
            at_stored_title(state, number, member_id, |number, title| {
                edit_outcome::categories_refused(number, title, error)
            })
            .await
        }
        // Logged nowhere, since a Tag can hold a name; only the form is told which Tag.
        EditProblemError::Tags(error) => {
            at_stored_title(state, number, member_id, |number, title| {
                edit_outcome::tags_refused(number, title, &error)
            })
            .await
        }
        EditProblemError::Duplicate(other) => {
            at_stored_title(state, number, member_id, |number, title| {
                edit_outcome::duplicate(number, title, other)
            })
            .await
        }
        EditProblemError::TagCapReached(reached) => {
            tracing::info!(%member_id, number, "an edit was refused by the cap on new Tags");
            at_stored_title(state, number, member_id, |number, title| {
                edit_outcome::tag_cap_reached(number, title, reached)
            })
            .await
        }
        EditProblemError::NoMember => Ok(edit_outcome::log_in_first(number)),
        EditProblemError::Repository(error) => Err(error.into()),
    }
}

/// The page of a refused edit, named by the **Problem's** title as stored, which the refusal
/// left as it was; read as `member_id` sees it, so a **Hidden** Problem of theirs is found. A
/// **Blocked** Member is refused before the Problem is looked for, so theirs or not, any
/// Problem they may see names the page. With none, it is the bare number, which renders the
/// `404` page.
async fn at_stored_title(
    state: &AppState,
    number: i64,
    member_id: MemberId,
    page: impl FnOnce(i64, &str) -> Response,
) -> Result<Response, AppError> {
    let problem = infrastructure::by_number(&state.pool, number, Some(member_id)).await?;
    Ok(problem.map_or_else(
        || edit_outcome::no_problem(number),
        |problem| page(number, &problem.title),
    ))
}

/// A logged-in Member casts a Vote on a Problem, then the browser is sent back where the pill
/// was pressed.
///
/// The pill is a plain HTML form that posts here, so every answer but a malformed or
/// cross-site request, or a number that is not one, is a `303`. The form's `desde` names where
/// it was: `lista`, the list newest first, is answered `/#problema-<number>`; `mas-votados`,
/// the list by Votes, `/?orden=votos#problema-<number>`; anything else, or nothing, the
/// Problem's page, `/problemas/<number>-<slug>`. A Member who already holds a Vote on the
/// Problem is answered the same, and keeps the one they hold. A Vote has no cap, a Member may
/// vote for a Problem they posted, and the Problem's last change does not move. The checks run
/// in this order, and the first that fails answers; nothing changes on any refusal. Nobody is
/// logged in: `Location` is `/entrar?destino=problema-<number>`. The Member's consent is to an
/// older Privacy notice: it is `/privacidad/aceptar`. The Member is Blocked: back where the
/// pill was pressed with `error=voto-bloqueado`, before the fragment. No Problem anyone can see
/// has the number, as when it is Hidden, even to the Member who posted it: it is
/// `/problemas/<number>`, which renders the `404` page.
#[utoipa::path(
    post,
    path = "/{number}/vote",
    tag = "problems",
    operation_id = "castVote",
    security((), ("sessionCookie" = [])),
    params(("number" = i64, Path, description = "The Problem's public number, from 1")),
    request_body(content = VoteForm, content_type = "application/x-www-form-urlencoded"),
    responses(
        (
            status = SEE_OTHER,
            description = "The Vote was cast, or already was, and `Location` is where the pill \
                           was pressed; or it was refused and `Location` is the login page, the \
                           page that asks to accept the Privacy notice, where the pill was \
                           pressed with an `error`, or `/problemas/<number>`.",
            headers(("Location" = String, description = "The page of the site to show next")),
        ),
        (
            status = BAD_REQUEST,
            description = "The body is not a form",
            body = ProblemDetails,
            content_type = "application/problem+json",
        ),
        (
            status = FORBIDDEN,
            description = "The request did not come from the site itself",
            body = ProblemDetails,
            content_type = "application/problem+json",
        ),
        (
            status = NOT_FOUND,
            description = "The number is not one a Problem could have",
            body = ProblemDetails,
            content_type = "application/problem+json",
        ),
        (
            status = INTERNAL_SERVER_ERROR,
            description = "The server could not complete the request",
            body = ProblemDetails,
            content_type = "application/problem+json",
        ),
    ),
)]
async fn cast_vote(
    State(state): State<AppState>,
    member: Option<CurrentMember>,
    number: Result<Path<String>, PathRejection>,
    form: Result<Form<VoteForm>, FormRejection>,
) -> Result<Response, AppError> {
    vote(&state, VoteAction::Cast, member, number, form).await
}

/// A logged-in Member withdraws their Vote on a Problem, then the browser is sent back where
/// the pill was pressed.
///
/// It answers as casting a Vote does, from the same checks in the same order, with the same
/// `desde` and the same addresses. A Member who holds no Vote on the Problem is answered the
/// same as one who did, and only the Member's own Vote is ever withdrawn. A Blocked Member's
/// Vote stays. A Vote on a Hidden Problem stays, and counts again once it is shown.
#[utoipa::path(
    post,
    path = "/{number}/vote/withdraw",
    tag = "problems",
    operation_id = "withdrawVote",
    security((), ("sessionCookie" = [])),
    params(("number" = i64, Path, description = "The Problem's public number, from 1")),
    request_body(content = VoteForm, content_type = "application/x-www-form-urlencoded"),
    responses(
        (
            status = SEE_OTHER,
            description = "The Vote was withdrawn, or there was none, and `Location` is where \
                           the pill was pressed; or it was refused and `Location` is the login \
                           page, the page that asks to accept the Privacy notice, where the \
                           pill was pressed with an `error`, or `/problemas/<number>`.",
            headers(("Location" = String, description = "The page of the site to show next")),
        ),
        (
            status = BAD_REQUEST,
            description = "The body is not a form",
            body = ProblemDetails,
            content_type = "application/problem+json",
        ),
        (
            status = FORBIDDEN,
            description = "The request did not come from the site itself",
            body = ProblemDetails,
            content_type = "application/problem+json",
        ),
        (
            status = NOT_FOUND,
            description = "The number is not one a Problem could have",
            body = ProblemDetails,
            content_type = "application/problem+json",
        ),
        (
            status = INTERNAL_SERVER_ERROR,
            description = "The server could not complete the request",
            body = ProblemDetails,
            content_type = "application/problem+json",
        ),
    ),
)]
async fn withdraw_vote(
    State(state): State<AppState>,
    member: Option<CurrentMember>,
    number: Result<Path<String>, PathRejection>,
    form: Result<Form<VoteForm>, FormRejection>,
) -> Result<Response, AppError> {
    vote(&state, VoteAction::Withdraw, member, number, form).await
}

/// Which of the pill's two forms was posted. Two actions, not a toggle, so a request sent
/// twice never flips a **Vote** the **Member** did not mean to flip.
#[derive(Debug, Clone, Copy)]
enum VoteAction {
    Cast,
    Withdraw,
}

/// Hands a **Vote** to its use case and answers where the browser goes next.
///
/// Neither the **Vote** nor its withdrawal is logged with the **Member's** id: only the count
/// is public, and a log line naming who voted for which **Problem** would be a list of voters
/// kept where leaving the site cannot erase it (spec #237). A **Blocked** Member's refusal is
/// logged with their id, as for posting.
async fn vote(
    state: &AppState,
    action: VoteAction,
    member: Option<CurrentMember>,
    number: Result<Path<String>, PathRejection>,
    form: Result<Form<VoteForm>, FormRejection>,
) -> Result<Response, AppError> {
    let number = number
        .ok()
        .and_then(|Path(number)| post_number(&number))
        .ok_or(AppError::NoProblem)?;
    // Nobody logged in answers before the body is read.
    let Some(CurrentMember(member)) = member else {
        return Ok(vote_outcome::log_in_first(number));
    };
    let Form(form) = form?;
    let from = VotedFrom::from_code(&form.from);
    let request = VoteRequest {
        member: &member,
        consent_version: CONSENT_VERSION,
        number,
    };
    let members = PgMemberRepository::new(&state.pool, &state.block_list_key);
    let votes = PgVoteRepository::new(&state.pool);
    let now = OffsetDateTime::now_utc();
    let voted = match action {
        VoteAction::Cast => application::cast_vote(&members, &votes, request, now).await,
        VoteAction::Withdraw => application::withdraw_vote(&members, &votes, request, now).await,
    };
    match voted {
        Ok(VotedProblem { number, title }) => {
            let problem = VotedOn {
                number,
                title: Some(&title),
            };
            Ok(vote_outcome::voted(from, &problem))
        }
        Err(VoteError::ConsentNotCurrent) => Ok(vote_outcome::accept_privacy_notice_first()),
        Err(VoteError::Blocked) => {
            // Their id alone, as for posting: with the number it would say which Problem they
            // tried to vote for.
            tracing::info!(member_id = %member.id(), "a Blocked Member's Vote was refused");
            blocked(state, from, number).await
        }
        Err(VoteError::NoProblem) => Ok(vote_outcome::no_problem(number)),
        Err(VoteError::NoMember) => Ok(vote_outcome::log_in_first(number)),
        Err(VoteError::Repository(error)) => Err(error.into()),
    }
}

/// Back where a **Blocked** **Member** pressed the pill. The refusal came before the
/// **Problem** was looked for, so its page's address is read here, as anyone sees it; with no
/// such **Problem**, it is the bare number, which renders the `404` page.
async fn blocked(state: &AppState, from: VotedFrom, number: i64) -> Result<Response, AppError> {
    if from != VotedFrom::ProblemPage {
        let problem = VotedOn {
            number,
            title: None,
        };
        return Ok(vote_outcome::blocked(from, &problem));
    }
    let Some(problem) = infrastructure::by_number(&state.pool, number, None).await? else {
        return Ok(vote_outcome::no_problem(number));
    };
    let problem = VotedOn {
        number,
        title: Some(&problem.title),
    };
    Ok(vote_outcome::blocked(from, &problem))
}

/// The logged-in Member removes a Problem they posted, which is erased at once, then the
/// browser is sent to the list.
///
/// The "Sí, eliminar" of the confirmation page is a plain HTML form that posts here with no fields,
/// so every answer but a cross-site request, or a number that is not one, is a `303`. The Problem's
/// row, its Votes, every statement that a Solution addresses it and the Reports about it are
/// deleted for good, whatever Votes it has and whether or not it is Hidden. The Solutions stay,
/// even one left addressing no Problem. A record with none of the Problem's text is kept, so its
/// number is never given again; its address answers the `404` of a number never assigned from then
/// on. Neither consent to the Privacy notice in force nor the absence of a block is asked: a
/// Blocked Member and one on an older consent remove too. The Problem was removed, or this Member
/// removed it a moment before, as when the button is pressed twice: `Location` is
/// `/?aviso=problema-eliminado`. Nobody is logged in: `/entrar?destino=problema-<number>`. No
/// Problem this Member posted has the number, as when someone else posted it or it was removed long
/// enough ago that its record no longer names them: `/problemas/<number>`, which shows the Problem
/// if anyone may see it and renders the `404` page otherwise. Nothing changes on any refusal.
#[utoipa::path(
    post,
    path = "/{number}/remove",
    tag = "problems",
    operation_id = "removeProblem",
    security((), ("sessionCookie" = [])),
    params(("number" = i64, Path, description = "The Problem's public number, from 1")),
    responses(
        (
            status = SEE_OTHER,
            description = "The Problem was removed, or already was by this Member, and \
                           `Location` is the list with `aviso=problema-eliminado`; or nothing \
                           changed and `Location` is the login page or `/problemas/<number>`.",
            headers(("Location" = String, description = "The page of the site to show next")),
        ),
        (
            status = FORBIDDEN,
            description = "The request did not come from the site itself",
            body = ProblemDetails,
            content_type = "application/problem+json",
        ),
        (
            status = NOT_FOUND,
            description = "The number is not one a Problem could have",
            body = ProblemDetails,
            content_type = "application/problem+json",
        ),
        (
            status = INTERNAL_SERVER_ERROR,
            description = "The server could not complete the request",
            body = ProblemDetails,
            content_type = "application/problem+json",
        ),
    ),
)]
async fn remove_problem(
    State(state): State<AppState>,
    member: Option<CurrentMember>,
    number: Result<Path<String>, PathRejection>,
) -> Result<Response, AppError> {
    let number = number
        .ok()
        .and_then(|Path(number)| post_number(&number))
        .ok_or(AppError::NoProblem)?;
    let Some(CurrentMember(member)) = member else {
        return Ok(removal_outcome::log_in_first(number));
    };
    let member_id = member.id();
    let problems = PgProblemRepository::new(&state.pool);
    let now = OffsetDateTime::now_utc();
    let removal = application::remove_problem(
        &problems,
        &state.image_store,
        number,
        Remover::Poster(member_id),
        now,
    )
    .await;
    match removal {
        Ok(ProblemRemoved::Removed(removed)) => {
            // The number and the counts, never the title or any text: the log is not a copy of
            // what was erased (spec #249).
            tracing::info!(
                %member_id,
                number,
                votes = removed.votes,
                reports = removed.reports,
                images = removed.images.len(),
                "a Member removed a Problem"
            );
            Ok(removal_outcome::removed())
        }
        Ok(ProblemRemoved::AlreadyRemoved) => Ok(removal_outcome::removed()),
        Err(RemoveProblemError::NoProblem) => Ok(removal_outcome::no_problem(number)),
        Err(RemoveProblemError::NoMember) => Ok(removal_outcome::log_in_first(number)),
        Err(RemoveProblemError::Repository(error)) => Err(error.into()),
    }
}
