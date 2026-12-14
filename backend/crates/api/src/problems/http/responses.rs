//! The Problems' response DTOs. The slug, the excerpt and the folded **Username** are rules of the
//! `domain` crate, applied in each `From` here because a read skips the domain otherwise.

use std::collections::HashMap;

use serde::Serialize;
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use domain::images::{NotAdded, judge_adding};
use domain::members::{AvatarKey, Username};
use domain::problems::CapReached;
use domain::problems::application::PostingState;
use domain::text;

use crate::http::pagination::{Page, PageRequest};
use crate::http::wait::WaitResponse;
use crate::problems::infrastructure::{
    CategoryReadModel, ProblemImageReadModel, ProblemReadModel, ProblemSearchReadModel,
    ProblemSitemapEntryReadModel, SIMILAR_PROBLEMS_MAX,
};

/// A concrete need someone in the community has, in full, as its own page shows it.
// Named `Problem` in the API contract; the suffix keeps it apart from the domain entity here.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = Problem)]
pub struct ProblemResponse {
    /// A UUIDv7, so ids sort by creation time.
    pub id: Uuid,
    /// The public number its address carries, from 1; never changed and never given to
    /// another Problem (ADR 0018).
    pub number: i64,
    pub title: String,
    /// The decorative part of its address, derived from the current title: lowercase `a` to
    /// `z`, `0` to `9` and hyphens, at most 60 characters, and empty when the title leaves
    /// nothing usable (ADR 0018).
    pub slug: String,
    /// The whole text, line breaks included.
    pub description: String,
    /// The start of the description read as one line: at most 280 characters, ending in "…"
    /// when anything was cut.
    pub excerpt: String,
    /// Where it occurs, in the words of the Member who posted it; null when they gave none.
    // Sent as null rather than left out, so the contract marks it required, as `posted_by`.
    #[schema(required = true)]
    pub place: Option<String>,
    /// The **Member** it was posted by; null once they left the site (ADR 0017).
    #[schema(required = true)]
    pub posted_by: Option<PostedByResponse>,
    /// Whether the logged-in **Member** asking posted it, so the page offers them "Editar" and
    /// "Eliminar"; false when nobody is logged in.
    pub posted_by_me: bool,
    /// Whether a maintainer hid it. Only the Member it was posted by reads a **Hidden**
    /// Problem, so only they are ever sent `true`; why it was hidden is never sent.
    pub hidden: bool,
    /// RFC 3339.
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    /// RFC 3339.
    #[serde(with = "time::serde::rfc3339")]
    pub updated_at: OffsetDateTime,
    /// When its poster last edited it, RFC 3339; null when they never did. An edit keeps no
    /// earlier version, only this date.
    #[serde(with = "time::serde::rfc3339::option")]
    #[schema(required = true)]
    pub edited_at: Option<OffsetDateTime>,
    /// How many **Votes** it holds, from 0, a **Blocked** **Member's** included.
    #[schema(minimum = 0)]
    pub votes: i64,
    /// Whether the logged-in **Member** asking holds one of its **Votes**; false when nobody is
    /// logged in.
    pub voted_by_me: bool,
    /// The **Categories** it is filed under, one to three, in the list's order; none for a
    /// Problem posted before Categories existed, until its poster edits it.
    pub categories: Vec<CategoryResponse>,
    /// The display form of each **Tag** it carries, at most six, alphabetical by folded form:
    /// capitals and accents do not move a Tag.
    pub tags: Vec<String>,
    /// Its **Images**, at most 3, in upload order: the time each was added, then its key.
    pub images: Vec<ProblemImageResponse>,
    /// Whether the logged-in **Member** asking may add one more **Image**, and if not why; null
    /// for anyone but the Member it was posted by.
    #[schema(required = true)]
    pub image_adding: Option<ImageAddingResponse>,
}

impl ProblemResponse {
    /// The Problem `problem`, filed under `categories` in the list's order, carrying `tags`
    /// in their order and holding `images` in upload order, as read by a Member the upload
    /// `cap` refuses one more **Image** from, if one does.
    pub fn new(
        problem: ProblemReadModel,
        categories: Vec<CategoryReadModel>,
        tags: Vec<String>,
        images: Vec<ProblemImageReadModel>,
        cap: Option<CapReached>,
    ) -> Self {
        let image_adding = problem
            .posted_by_me
            .then(|| ImageAddingResponse::new(problem.hidden, images.len(), cap));
        Self {
            id: problem.id,
            number: problem.number,
            slug: text::slug(&problem.title),
            title: problem.title,
            excerpt: text::excerpt(&problem.description),
            description: problem.description,
            place: problem.place,
            posted_by: problem.posted_by.map(PostedByResponse::from),
            posted_by_me: problem.posted_by_me,
            hidden: problem.hidden,
            created_at: problem.created_at,
            updated_at: problem.updated_at,
            edited_at: problem.edited_at,
            votes: problem.votes,
            voted_by_me: problem.voted_by_me,
            categories: categories.into_iter().map(CategoryResponse::from).collect(),
            tags,
            images: images.into_iter().map(ProblemImageResponse::from).collect(),
            image_adding,
        }
    }
}

/// A **Category**: one of the subjects maintainers define, which a Problem is filed under.
// Named `Category` in the API contract.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = Category)]
pub struct CategoryResponse {
    /// What names it in an address: lowercase words joined by hyphens; never changed.
    pub slug: String,
    /// Its name, in Spanish, as the site shows it; it may change.
    pub name: String,
}

impl From<CategoryReadModel> for CategoryResponse {
    fn from(category: CategoryReadModel) -> Self {
        Self {
            slug: category.slug,
            name: category.name,
        }
    }
}

/// An **Image** of a Problem: a picture its poster added, kept as a JPEG at most 1600 pixels
/// on its longest side, and at most 400 for lists.
// Named `ProblemImage` in the API contract.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = ProblemImage)]
pub struct ProblemImageResponse {
    /// 32 lowercase hexadecimal digits, which its address carries; never changed.
    pub key: String,
    /// What its poster said it shows, for whoever cannot see it: one line of at most 200
    /// characters; null when they said nothing, and the page gives its own alt text.
    #[schema(required = true)]
    pub description: Option<String>,
    /// The width of the 1600 px version, in pixels, so the page keeps its place as it loads.
    #[schema(minimum = 1, maximum = 1600)]
    pub width: i64,
    /// Its height, in pixels.
    #[schema(minimum = 1, maximum = 1600)]
    pub height: i64,
}

impl From<ProblemImageReadModel> for ProblemImageResponse {
    fn from(image: ProblemImageReadModel) -> Self {
        Self {
            key: image.key,
            description: image.description,
            width: image.width,
            height: image.height,
        }
    }
}

/// Whether the **Member** a Problem was posted by may add one more **Image** to it now. The
/// refusal is null when they may.
// Named `ImageAdding` in the API contract.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = ImageAdding)]
pub struct ImageAddingResponse {
    /// Why one more would be refused now, or null when it would not.
    #[schema(required = true)]
    pub refusal: Option<ImageAddingRefusalResponse>,
    /// How long until one more fits, for the Member's own cap; null otherwise, the site's cap
    /// included, which closes uploading for an unknown while.
    #[schema(required = true)]
    pub wait: Option<WaitResponse>,
}

impl ImageAddingResponse {
    /// For a Problem that is `hidden` or not and holds `held` **Images**, posted by a Member the
    /// upload `cap` refuses one more from, if one does. The Problem's own reasons come first,
    /// as the upload checks them before it reads the file and the caps after.
    fn new(hidden: bool, held: usize, cap: Option<CapReached>) -> Self {
        let judged = judge_adding(hidden, held)
            .and_then(|()| cap.map_or(Ok(()), |reached| Err(NotAdded::CapReached(reached))));
        let (refusal, wait) = match judged {
            Ok(()) => (None, None),
            Err(NotAdded::Hidden) => (Some(ImageAddingRefusalResponse::Hidden), None),
            // The poster asks about their own Problem, so it is never someone else's.
            Err(NotAdded::Full | NotAdded::NoProblem) => {
                (Some(ImageAddingRefusalResponse::Three), None)
            }
            // The form says to try later, as the route's answer carries no wait either.
            Err(NotAdded::CapReached(reached @ CapReached::SiteWide(_))) => {
                (Some(ImageAddingRefusalResponse::from(reached)), None)
            }
            Err(NotAdded::CapReached(reached)) => (
                Some(ImageAddingRefusalResponse::from(reached)),
                Some(WaitResponse::from(reached.wait())),
            ),
        };
        Self { refusal, wait }
    }
}

/// Why one more **Image** would be refused now. The Problem's own reasons come before the
/// caps, and the whole site's cap before the Member's.
// Named `ImageAddingRefusal` in the API contract.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = ImageAddingRefusal)]
pub enum ImageAddingRefusalResponse {
    /// A maintainer hid the Problem, which takes no new Images.
    Hidden,
    /// The Problem already holds 3 Images; one must be deleted first.
    Three,
    /// The whole site took 100 uploads in the last hour or 300 in the last day, Images and
    /// Avatars together: uploading is closed for everyone, while posting stays open.
    SiteWide,
    /// The Member, within 24 hours of consenting, added 3 Images in the last day.
    FirstDay,
    /// The Member added 10 Images in the last day.
    PerDay,
}

impl From<CapReached> for ImageAddingRefusalResponse {
    fn from(reached: CapReached) -> Self {
        match reached {
            CapReached::SiteWide(_) => Self::SiteWide,
            CapReached::FirstDay(_) => Self::FirstDay,
            // Images have no cap by the minute, so this is only ever the daily one.
            CapReached::PerDay(_) | CapReached::PerMinute(_) => Self::PerDay,
        }
    }
}

/// The **Member** a Problem is **posted by**, as the site names them and as the address of their
/// **Public page** spells them, so no page folds a **Username** itself (ADR 0013, ADR 0021).
// Named `PostedBy` in the API contract.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = PostedBy)]
pub struct PostedByResponse {
    /// The **Username**, exactly as the Member typed it, which is how the site shows it.
    pub username: String,
    /// The **Username's** folded form: lowercased, accents removed, ñ read as n.
    pub username_folded: String,
}

impl From<String> for PostedByResponse {
    /// The folding is the `domain` crate's, applied again to the stored name.
    fn from(username: String) -> Self {
        let username = Username::from_storage(username);
        Self {
            username_folded: username.folded().to_owned(),
            username: username.as_typed().to_owned(),
        }
    }
}

/// A Problem as every list shows it: the excerpt instead of the whole description, which only
/// its own page carries.
// Named `ProblemSummary` in the API contract, as `ProblemResponse` is named `Problem`.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = ProblemSummary)]
pub struct ProblemSummaryResponse {
    /// A UUIDv7, so ids sort by creation time.
    pub id: Uuid,
    /// The public number its address carries, from 1; never changed and never given to
    /// another Problem (ADR 0018).
    pub number: i64,
    pub title: String,
    /// The decorative part of its address, derived from the current title: lowercase `a` to
    /// `z`, `0` to `9` and hyphens, at most 60 characters, and empty when the title leaves
    /// nothing usable (ADR 0018).
    pub slug: String,
    /// The start of the description read as one line: at most 280 characters, ending in "…"
    /// when anything was cut.
    pub excerpt: String,
    /// Where it occurs, in the words of the Member who posted it; null when they gave none.
    // Sent as null rather than left out, so the contract marks it required, as `posted_by`.
    #[schema(required = true)]
    pub place: Option<String>,
    /// The **Member** it was posted by; null once they left the site (ADR 0017).
    #[schema(required = true)]
    pub posted_by: Option<PostedByResponse>,
    /// RFC 3339.
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    /// RFC 3339.
    #[serde(with = "time::serde::rfc3339")]
    pub updated_at: OffsetDateTime,
    /// How many **Votes** it holds, from 0, a **Blocked** **Member's** included.
    #[schema(minimum = 0)]
    pub votes: i64,
    /// Whether the logged-in **Member** asking holds one of its **Votes**; false when nobody is
    /// logged in.
    pub voted_by_me: bool,
}

impl From<ProblemReadModel> for ProblemSummaryResponse {
    fn from(problem: ProblemReadModel) -> Self {
        Self {
            id: problem.id,
            number: problem.number,
            slug: text::slug(&problem.title),
            title: problem.title,
            excerpt: text::excerpt(&problem.description),
            place: problem.place,
            posted_by: problem.posted_by.map(PostedByResponse::from),
            created_at: problem.created_at,
            updated_at: problem.updated_at,
            votes: problem.votes,
            voted_by_me: problem.voted_by_me,
        }
    }
}

/// A Problem as the list and the search results show it: as every list does, with the
/// **Categories** it is filed under, but not its **Tags**, which only its own page carries.
// Named `ProblemListItem` in the API contract.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = ProblemListItem)]
pub struct ProblemListItemResponse {
    #[serde(flatten)]
    pub summary: ProblemSummaryResponse,
    /// The **Categories** it is filed under, in the list's order; none for a Problem posted
    /// before Categories existed.
    pub categories: Vec<CategoryResponse>,
}

impl ProblemListItemResponse {
    /// Each of `problems`, in its order, with the **Categories** `categories` holds for it by
    /// its id.
    pub fn each(
        problems: Vec<ProblemReadModel>,
        mut categories: HashMap<Uuid, Vec<CategoryReadModel>>,
    ) -> Vec<Self> {
        problems
            .into_iter()
            .map(|problem| Self {
                categories: categories
                    .remove(&problem.id)
                    .unwrap_or_default()
                    .into_iter()
                    .map(CategoryResponse::from)
                    .collect(),
                summary: ProblemSummaryResponse::from(problem),
            })
            .collect()
    }
}

/// What the sitemap lists for a Problem: what its address is built from, and when it last
/// changed.
// Named `ProblemSitemapEntry` in the API contract, as `ProblemResponse` is named `Problem`.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = ProblemSitemapEntry)]
pub struct ProblemSitemapEntryResponse {
    /// The public number its address carries, from 1; never changed and never given to
    /// another Problem (ADR 0018).
    pub number: i64,
    /// The decorative part of its address, derived from the current title: lowercase `a` to
    /// `z`, `0` to `9` and hyphens, at most 60 characters, and empty when the title leaves
    /// nothing usable (ADR 0018).
    pub slug: String,
    /// RFC 3339.
    #[serde(with = "time::serde::rfc3339")]
    pub updated_at: OffsetDateTime,
}

impl From<ProblemSitemapEntryReadModel> for ProblemSitemapEntryResponse {
    fn from(problem: ProblemSitemapEntryReadModel) -> Self {
        Self {
            number: problem.number,
            slug: text::slug(&problem.title),
            updated_at: problem.updated_at,
        }
    }
}

/// What the site's sitemap lists from the Problems: every visible Problem, and each
/// **Category** whose narrowed list holds one.
// Named `ProblemSitemap` in the API contract.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = ProblemSitemap)]
pub struct ProblemSitemapResponse {
    /// Every visible Problem, in order of number.
    pub problems: Vec<ProblemSitemapEntryResponse>,
    /// The slug of each **Category** at least one visible Problem is filed under, in the
    /// list's order. An empty Category's list is not one to index.
    pub categories: Vec<String>,
}

/// Whether the **Member** asking may post a **Problem** now, so the form at `/publicar` tells
/// them before they write. Both fields are null when they may.
// Named `PostingState` in the API contract, as the use case's answer is named in the domain.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = PostingState)]
pub struct PostingStateResponse {
    /// Why a post would be refused now, or null when it would not.
    // Sent as null rather than left out, so the contract marks both required.
    #[schema(required = true)]
    pub refusal: Option<PostingRefusalResponse>,
    /// How long until one more Problem fits, for a cap; null otherwise.
    #[schema(required = true)]
    pub wait: Option<WaitResponse>,
}

impl From<PostingState> for PostingStateResponse {
    fn from(state: PostingState) -> Self {
        let (refusal, wait) = match state {
            PostingState::Open => (None, None),
            PostingState::Blocked => (Some(PostingRefusalResponse::Blocked), None),
            PostingState::CapReached(reached) => (
                Some(PostingRefusalResponse::from(reached)),
                Some(WaitResponse::from(reached.wait())),
            ),
        };
        Self { refusal, wait }
    }
}

/// Why a post would be refused now. A block is answered before any cap, as the post checks
/// it first, and the whole site's cap before the Member's.
// Named `PostingRefusal` in the API contract.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = PostingRefusal)]
pub enum PostingRefusalResponse {
    /// The Member is Blocked, and may write to the Operator if they think it a mistake.
    Blocked,
    /// The whole site took 60 Problems in the last hour or 200 in the last day: posting is
    /// closed for everyone.
    SiteWide,
    /// The Member posted one in the last minute.
    PerMinute,
    /// The Member, within 24 hours of consenting, posted 2 in the last day.
    FirstDay,
    /// The Member posted 5 in the last day.
    PerDay,
}

impl From<CapReached> for PostingRefusalResponse {
    fn from(reached: CapReached) -> Self {
        match reached {
            CapReached::SiteWide(_) => Self::SiteWide,
            CapReached::PerMinute(_) => Self::PerMinute,
            CapReached::FirstDay(_) => Self::FirstDay,
            CapReached::PerDay(_) => Self::PerDay,
        }
    }
}

/// What a search found: one page of Problems as the list shows them, best match first, with the
/// words searched.
// Named `ProblemSearchResults` in the API contract.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = ProblemSearchResults)]
pub struct ProblemSearchResultsResponse {
    #[serde(flatten)]
    pub page: Page<ProblemListItemResponse>,
    /// The words searched, as cleaned: control characters and line breaks made spaces, runs of
    /// spaces made one, the ends trimmed and cut to 100 characters. Empty when nothing was left
    /// to search.
    pub query: String,
    /// Whether `items` are similar Problems rather than exact matches, offered when nothing
    /// matched exactly; then `total` is how many are listed.
    pub similar: bool,
}

impl ProblemSearchResultsResponse {
    /// What a search found, on the page asked for, for the words as cleaned, each Problem with
    /// the **Categories** `categories` holds for it by its id. Similar Problems are one page
    /// whatever page was asked for, with `total` the number listed, so the answer describes
    /// what it holds.
    pub fn new(
        found: ProblemSearchReadModel,
        page: PageRequest,
        query: String,
        categories: HashMap<Uuid, Vec<CategoryReadModel>>,
    ) -> Self {
        let (page, problems, total, similar) = match found {
            ProblemSearchReadModel::Matched { problems, total } => (page, problems, total, false),
            // Similar to nothing answers as a search that matched nothing, on the page asked for.
            ProblemSearchReadModel::Similar(problems) if problems.is_empty() => {
                (page, problems, 0, false)
            }
            ProblemSearchReadModel::Similar(problems) => {
                let listed = i64::try_from(problems.len()).unwrap_or(i64::MAX);
                let one_page = PageRequest {
                    page: 1,
                    per_page: SIMILAR_PROBLEMS_MAX,
                };
                (one_page, problems, listed, true)
            }
        };
        let items = ProblemListItemResponse::each(problems, categories);
        Self {
            page: Page::new(page, items, total),
            query,
            similar,
        }
    }
}

/// One page of the list, and what narrowed it.
// Named `ProblemList` in the API contract.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = ProblemList)]
pub struct ProblemListResponse {
    #[serde(flatten)]
    pub page: Page<ProblemListItemResponse>,
    /// The **Category** the list was narrowed by; null when it was not.
    // Sent as null rather than left out, so the contract marks both required.
    #[schema(required = true)]
    pub category: Option<CategoryResponse>,
    /// The display form of the **Tag** the list was narrowed by, whatever spelling was asked
    /// for; null when it was not.
    #[schema(required = true)]
    pub tag: Option<String>,
}

/// What a **Member's** **Public page** shows: their **Username**, their **Avatar** and one page
/// of the Problems they posted, and nothing else about them: no **Votes** they cast, no join
/// date, no mark of a block (ADR 0021).
// Named `PublicPage` in the API contract.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = PublicPage)]
pub struct PublicPageResponse {
    /// The **Username**, exactly as the Member typed it, which is how the page shows it.
    pub username: String,
    /// The **Username's** folded form, which is the page's address: lowercased, accents
    /// removed, ñ read as n.
    pub username_folded: String,
    /// The key of the Member's **Avatar**, which `/api/v1/avatars/<key>.jpg` serves: 32
    /// lowercase hexadecimal digits; null when they have none, and the page shows nothing in
    /// its place.
    #[schema(required = true)]
    pub avatar_key: Option<String>,
    /// Whether the logged-in **Member** asking is the one the page is of, who alone is sent
    /// their **Hidden** Problems; false when nobody is logged in.
    pub is_me: bool,
    /// Whether any of the Problems they posted is **Hidden**, on whatever page is asked: always
    /// false unless `isMe`, as only they are told of their **Hidden** Problems.
    pub any_hidden: bool,
    /// One page of the Problems they posted, newest first. `total` counts what the asker sees,
    /// so the Member's own **Hidden** ones only to them.
    pub problems: Page<PublicPageProblemResponse>,
}

impl PublicPageResponse {
    pub fn new(
        username: &Username,
        avatar: Option<&AvatarKey>,
        is_me: bool,
        any_hidden: bool,
        problems: Page<PublicPageProblemResponse>,
    ) -> Self {
        Self {
            username: username.as_typed().to_owned(),
            username_folded: username.folded().to_owned(),
            avatar_key: avatar.map(|key| key.as_str().to_owned()),
            is_me,
            any_hidden,
            problems,
        }
    }
}

/// A Problem as a **Public page** lists it: as every list shows it, with neither its
/// **Categories** nor its **Tags**, and whether a maintainer hid it.
// Named `PublicPageProblem` in the API contract.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = PublicPageProblem)]
pub struct PublicPageProblemResponse {
    #[serde(flatten)]
    pub item: ProblemSummaryResponse,
    /// Whether a maintainer hid it. Only the Member it was posted by is sent a **Hidden**
    /// Problem, so only they are ever sent `true`; why it was hidden is never sent.
    pub hidden: bool,
}

impl From<ProblemReadModel> for PublicPageProblemResponse {
    fn from(problem: ProblemReadModel) -> Self {
        Self {
            hidden: problem.hidden,
            item: ProblemSummaryResponse::from(problem),
        }
    }
}
