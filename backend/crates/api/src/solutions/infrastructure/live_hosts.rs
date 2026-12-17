use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use axum::body::Bytes;
use axum::http::{HeaderMap, Request, Response, StatusCode, Uri, header};
use domain::solutions::application::HostAnswer;
use domain::solutions::{RepositoryAddress, RepositoryHost};
use http_body_util::{BodyExt as _, Empty, LengthLimitError, Limited};
use hyper_rustls::{HttpsConnector, HttpsConnectorBuilder};
use hyper_util::client::legacy::Client;
use hyper_util::client::legacy::connect::HttpConnector;
use hyper_util::rt::TokioExecutor;
use time::OffsetDateTime;

use super::allowance::{Allowance, UNNAMED_WAIT};
use super::host_api::{self, Description};

/// How long a host is given for the whole check, a redirect included (ADR 0025). The person is
/// waiting on the form they posted.
const TIMEOUT: Duration = Duration::from_secs(5);

/// The most bytes read of an answer, a hundred times what a host describes a **Repository** in.
const LONGEST_BODY: usize = 1024 * 1024;

/// Who the hosts are told is asking: the site, and no person. GitHub refuses a request without
/// one.
const USER_AGENT: &str = "ProblemRepository";

/// Asks the hosts of **Repositories** themselves, production's adapter (ADR 0025), over the
/// client the SES sender uses (ADR 0016).
///
/// A request is anonymous and goes to the host's API at a constant address; of what a
/// **Member** typed it carries the path alone, which [`RepositoryAddress`] has already held to
/// its pattern.
pub struct LiveHosts {
    client: Client<HttpsConnector<HttpConnector>, Empty<Bytes>>,
    github: HostState,
    gitlab: HostState,
    codeberg: HostState,
    timeout: Duration,
}

/// Where one host is reached, and whether it may be asked.
struct HostState {
    /// The scheme and host of its API.
    origin: String,
    /// When it may be asked again, once it has said that its limit is spent.
    spent_until: Mutex<Option<OffsetDateTime>>,
}

impl HostState {
    const fn reached_at(origin: String) -> Self {
        Self {
            origin,
            spent_until: Mutex::new(None),
        }
    }

    fn is_spent(&self, now: OffsetDateTime) -> bool {
        self.spent_until
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .is_some_and(|until| now < until)
    }

    /// Keeps the latest time named, as answers to two checks at once come in any order.
    fn leave_alone_until(&self, until: OffsetDateTime) {
        let mut spent_until = self
            .spent_until
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        *spent_until = (*spent_until).max(Some(until));
    }
}

impl LiveHosts {
    /// The adapter that reaches the three hosts over HTTPS.
    pub fn new() -> Self {
        let connector = HttpsConnectorBuilder::new()
            .with_webpki_roots()
            .https_only()
            .enable_http1()
            .build();
        Self::reaching(|host| host_api::origin(host).to_owned(), connector, TIMEOUT)
    }

    fn reaching(
        origin: impl Fn(RepositoryHost) -> String,
        connector: HttpsConnector<HttpConnector>,
        timeout: Duration,
    ) -> Self {
        Self {
            client: Client::builder(TokioExecutor::new()).build(connector),
            github: HostState::reached_at(origin(RepositoryHost::GitHub)),
            gitlab: HostState::reached_at(origin(RepositoryHost::GitLab)),
            codeberg: HostState::reached_at(origin(RepositoryHost::Codeberg)),
            timeout,
        }
    }

    /// Asks the host of `address` for the **Repository** there, unless it has said that its
    /// limit is spent, which is [`HostAnswer::NotAsked`], and logs how the check went.
    pub async fn ask(&self, address: &RepositoryAddress) -> HostAnswer {
        self.ask_at(address, OffsetDateTime::now_utc()).await
    }

    async fn ask_at(&self, address: &RepositoryAddress, now: OffsetDateTime) -> HostAnswer {
        let mut check = Check {
            client: &self.client,
            host: address.host(),
            state: self.state(address.host()),
            asked_at: now,
            started: Instant::now(),
            host_asked: false,
            allowance_left: None,
        };
        let outcome = tokio::time::timeout(self.timeout, check.run(address))
            .await
            .unwrap_or(Err(Failure::TimedOut));
        check.log(&outcome);
        match outcome {
            Ok(Description::Public(repository)) => HostAnswer::Public(repository),
            Ok(Description::NotPublic) => HostAnswer::NoPublicRepository,
            Err(_) if check.host_asked => HostAnswer::CouldNotAnswer,
            Err(_) => HostAnswer::NotAsked,
        }
    }

    const fn state(&self, host: RepositoryHost) -> &HostState {
        match host {
            RepositoryHost::GitHub => &self.github,
            RepositoryHost::GitLab => &self.gitlab,
            RepositoryHost::Codeberg => &self.codeberg,
        }
    }
}

/// One check of one **Repository**, which takes one request, or two when it was renamed.
struct Check<'a> {
    client: &'a Client<HttpsConnector<HttpConnector>, Empty<Bytes>>,
    host: RepositoryHost,
    state: &'a HostState,
    asked_at: OffsetDateTime,
    started: Instant,
    /// Whether a request was attempted, however it ended: one that never reached the host counts
    /// too. Kept here because a check that runs out of time is dropped with whatever it would
    /// have returned.
    host_asked: bool,
    /// The requests the host last said it still allows.
    allowance_left: Option<u64>,
}

impl Check<'_> {
    async fn run(&mut self, address: &RepositoryAddress) -> Result<Description, Failure> {
        match self.request(&host_api::path_and_query(address)).await? {
            Answer::Described(description) => Ok(description),
            Answer::Moved(path_and_query) => match self.request(&path_and_query).await? {
                Answer::Described(description) => Ok(description),
                Answer::Moved(_) => Err(Failure::RedirectedTwice),
            },
        }
    }

    /// What the host answers at `path_and_query`.
    async fn request(&mut self, path_and_query: &str) -> Result<Answer, Failure> {
        if self.state.is_spent(self.now()) {
            return Err(Failure::LimitSpent);
        }
        let request = Request::get(format!("{}{path_and_query}", self.state.origin))
            .header(header::USER_AGENT, USER_AGENT)
            .header(header::ACCEPT, "application/json")
            .body(Empty::new())
            .map_err(|_| Failure::Unbuildable)?;
        self.host_asked = true;
        let response = self
            .client
            .request(request)
            .await
            .map_err(Failure::Unreachable)?;
        let allowance = self.note_allowance(response.status(), response.headers());
        match response.status() {
            StatusCode::OK => {
                let body = body_of(response).await?;
                host_api::read(self.host, &body)
                    .map(Answer::Described)
                    .ok_or(Failure::Unreadable)
            }
            StatusCode::NOT_FOUND => Ok(Answer::Described(Description::NotPublic)),
            status if status.is_redirection() => {
                path_on(&self.state.origin, response.headers()).map(Answer::Moved)
            }
            _ if allowance.spent_until.is_some() => Err(Failure::LimitSpent),
            StatusCode::FORBIDDEN if names_a_limit(&body_of(response).await?) => {
                self.state.leave_alone_until(self.now() + UNNAMED_WAIT);
                Err(Failure::LimitSpent)
            }
            status => Err(Failure::Refused(status)),
        }
    }

    /// Reads what an answer says of the host's limit, and keeps it for the log and the checks
    /// to come.
    fn note_allowance(&mut self, status: StatusCode, headers: &HeaderMap) -> Allowance {
        let allowance = Allowance::read(status, headers, self.now());
        self.allowance_left = allowance.left.or(self.allowance_left);
        if let Some(until) = allowance.spent_until {
            self.state.leave_alone_until(until);
        }
        allowance
    }

    fn now(&self) -> OffsetDateTime {
        self.asked_at + self.started.elapsed()
    }

    /// One line per check, which never holds the path: it would say what a **Member** is about
    /// to post. The allowance left is how we learn whether the address production calls from is
    /// shared (ADR 0025).
    fn log(&self, outcome: &Result<Description, Failure>) {
        let host = self.host.domain_name();
        let duration_ms = u64::try_from(self.started.elapsed().as_millis()).unwrap_or(u64::MAX);
        let allowance_left = self.allowance_left;
        let outcome = match outcome {
            Ok(Description::Public(_)) => "public",
            Ok(Description::NotPublic) => "no public Repository",
            Err(failure) => {
                tracing::warn!(
                    host,
                    outcome = "could not answer",
                    reason = %failure,
                    duration_ms,
                    allowance_left,
                    "the check of a Repository ended"
                );
                return;
            }
        };
        tracing::info!(
            host,
            outcome,
            duration_ms,
            allowance_left,
            "the check of a Repository ended"
        );
    }
}

/// What a host answers one request with.
enum Answer {
    Described(Description),
    /// It redirects, as it does when a **Repository** was renamed: what to ask the same host
    /// for instead.
    Moved(String),
}

/// Why a host could not answer, as far as the log may know it.
#[derive(Debug, thiserror::Error)]
enum Failure {
    #[error("the request to it cannot be built")]
    Unbuildable,
    #[error("its limit is spent")]
    LimitSpent,
    #[error("it did not answer in time")]
    TimedOut,
    #[error("it cannot be reached: {0}")]
    Unreachable(hyper_util::client::legacy::Error),
    #[error("it answered with the status {}", .0.as_u16())]
    Refused(StatusCode),
    #[error("it redirected to another host, or to nowhere")]
    RedirectedAway,
    #[error("it redirected twice")]
    RedirectedTwice,
    #[error("its answer is too long")]
    TooLong,
    #[error("its answer was cut short")]
    CutShort,
    #[error("its answer cannot be read")]
    Unreadable,
}

async fn body_of<B>(response: Response<B>) -> Result<Bytes, Failure>
where
    B: axum::body::HttpBody,
    B::Error: Into<Box<dyn std::error::Error + Send + Sync>>,
{
    Limited::new(response.into_body(), LONGEST_BODY)
        .collect()
        .await
        .map(http_body_util::Collected::to_bytes)
        .map_err(|error| {
            if error.is::<LengthLimitError>() {
                Failure::TooLong
            } else {
                Failure::CutShort
            }
        })
}

/// Whether the `body` of a refusal says it is for the host's limit. GitHub may say so of its
/// second limit, on requests in a burst, there alone; its other refusals, such as that of a
/// blocked **Repository**, say nothing of when to ask again.
fn names_a_limit(body: &[u8]) -> bool {
    String::from_utf8_lossy(body)
        .to_ascii_lowercase()
        .contains("rate limit")
}

/// The path and query a redirect names, if they are on `origin`: Codeberg names them alone, the
/// others after their own scheme and host.
fn path_on(origin: &str, headers: &HeaderMap) -> Result<String, Failure> {
    let location: Uri = headers
        .get(header::LOCATION)
        .and_then(|location| location.to_str().ok())
        // Another host, with the scheme left out.
        .filter(|location| !location.starts_with("//"))
        .and_then(|location| location.parse().ok())
        .ok_or(Failure::RedirectedAway)?;
    let is_on_origin = match (location.scheme_str(), location.authority()) {
        (None, None) => true,
        (Some(scheme), Some(authority)) => format!("{scheme}://{authority}") == origin,
        _ => false,
    };
    location
        .path_and_query()
        .filter(|_| is_on_origin)
        .map(|path_and_query| path_and_query.as_str().to_owned())
        .ok_or(Failure::RedirectedAway)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use std::collections::VecDeque;
    use std::sync::Arc;

    use axum::Router;
    use axum::body::Body;
    use domain::solutions::application::PublicRepository;
    use serde_json::{Value, json};
    use time::macros::datetime;
    use tokio::net::TcpListener;

    use super::*;
    use crate::platform::telemetry::{LogFormat, subscriber};

    // What each host answered on 2026-12-16 to the request this adapter makes, laid out by `jq`.
    const GITHUB: &str = include_str!("../../../tests/hosts/github.json");
    const GITHUB_NOASSERTION: &str = include_str!("../../../tests/hosts/github-noassertion.json");
    const GITHUB_RENAMED: &str = include_str!("../../../tests/hosts/github-renamed.json");
    const GITLAB: &str = include_str!("../../../tests/hosts/gitlab.json");
    const GITLAB_OTHER: &str = include_str!("../../../tests/hosts/gitlab-other-licence.json");
    const GITLAB_RENAMED: &str = include_str!("../../../tests/hosts/gitlab-renamed.json");
    const CODEBERG: &str = include_str!("../../../tests/hosts/codeberg.json");
    const CODEBERG_RENAMED: &str = include_str!("../../../tests/hosts/codeberg-renamed.json");

    const NOW: OffsetDateTime = datetime!(2026-12-16 12:00 UTC);

    /// A public **Repository** of each host, as a **Member** would paste it.
    const ONE_PER_HOST: [(&str, &str); 3] = [
        ("github.com/rust-lang/rust", GITHUB),
        ("gitlab.com/gitlab-org/gitlab-runner", GITLAB),
        ("codeberg.org/forgejo/forgejo", CODEBERG),
    ];

    /// A server on this machine that plays a host: it gives the answers it was handed, in their
    /// order, and keeps what it was asked.
    #[derive(Clone)]
    struct StandIn {
        origin: String,
        /// How long it takes over each answer.
        delay: Duration,
        answers: Arc<Mutex<VecDeque<Response<Body>>>>,
        asked: Arc<Mutex<Vec<(String, HeaderMap)>>>,
    }

    impl StandIn {
        async fn answering(answers: impl IntoIterator<Item = Response<Body>>) -> Self {
            Self::answering_after(Duration::ZERO, answers).await
        }

        async fn answering_after(
            delay: Duration,
            answers: impl IntoIterator<Item = Response<Body>>,
        ) -> Self {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let stand_in = Self {
                origin: format!("http://{}", listener.local_addr().unwrap()),
                delay,
                answers: Arc::new(Mutex::new(answers.into_iter().collect())),
                asked: Arc::default(),
            };
            let host = stand_in.clone();
            let app = Router::new().fallback(move |request: Request<Body>| async move {
                let asked = (request.uri().to_string(), request.headers().clone());
                host.asked.lock().unwrap().push(asked);
                tokio::time::sleep(host.delay).await;
                let answer = host.answers.lock().unwrap().pop_front();
                answer.unwrap_or_else(|| refusal(500, &[]))
            });
            tokio::spawn(async move { axum::serve(listener, app).await });
            stand_in
        }

        fn will_answer(&self, answer: Response<Body>) {
            self.answers.lock().unwrap().push_back(answer);
        }

        /// The path and query of every request it was sent.
        fn asked(&self) -> Vec<String> {
            let asked = self.asked.lock().unwrap();
            asked.iter().map(|(uri, _)| uri.clone()).collect()
        }

        /// The adapter that reaches it in the place of all three hosts.
        fn hosts(&self) -> LiveHosts {
            self.hosts_within(TIMEOUT)
        }

        fn hosts_within(&self, timeout: Duration) -> LiveHosts {
            let connector = HttpsConnectorBuilder::new()
                .with_webpki_roots()
                .https_or_http()
                .enable_http1()
                .build();
            LiveHosts::reaching(|_| self.origin.clone(), connector, timeout)
        }
    }

    fn answer(status: u16, headers: &[(&str, &str)], body: impl Into<Body>) -> Response<Body> {
        let mut response = Response::builder().status(status);
        for (name, value) in headers {
            response = response.header(*name, *value);
        }
        response.body(body.into()).unwrap()
    }

    fn ok(body: impl Into<Body>) -> Response<Body> {
        answer(200, &[("content-type", "application/json")], body)
    }

    fn refusal(status: u16, headers: &[(&str, &str)]) -> Response<Body> {
        answer(status, headers, r#"{"message":"the stand-in's refusal"}"#)
    }

    fn redirect(location: &str) -> Response<Body> {
        refusal(301, &[("location", location)])
    }

    fn address(typed: &str) -> RepositoryAddress {
        RepositoryAddress::new(typed).unwrap()
    }

    fn public(
        host: RepositoryHost,
        host_repository_id: i64,
        path: &str,
        licence: Option<&str>,
    ) -> HostAnswer {
        HostAnswer::Public(PublicRepository {
            host,
            host_repository_id,
            path: path.to_owned(),
            licence: licence.map(str::to_owned),
        })
    }

    /// What is made of the one `answer` of the host of `typed`.
    async fn made_of(typed: &str, answer: Response<Body>) -> HostAnswer {
        let stand_in = StandIn::answering([answer]).await;
        stand_in.hosts().ask(&address(typed)).await
    }

    /// `recorded` with the field `name` set to `value`, or taken out.
    fn with(recorded: &str, name: &str, value: Option<Value>) -> String {
        let mut body: Value = serde_json::from_str(recorded).unwrap();
        let fields = body.as_object_mut().unwrap();
        assert!(fields.remove(name).is_some(), "{name} is not in the answer");
        if let Some(value) = value {
            fields.insert(name.to_owned(), value);
        }
        body.to_string()
    }

    #[tokio::test]
    async fn the_recorded_answer_of_each_host_describes_a_public_repository() {
        let described = [
            public(
                RepositoryHost::GitHub,
                724_712,
                "rust-lang/rust",
                Some("Apache-2.0"),
            ),
            public(
                RepositoryHost::GitLab,
                250_833,
                "gitlab-org/gitlab-runner",
                Some("MIT"),
            ),
            public(RepositoryHost::Codeberg, 73_144, "forgejo/forgejo", None),
        ];

        for ((typed, recorded), described) in ONE_PER_HOST.into_iter().zip(described) {
            assert_eq!(made_of(typed, ok(recorded)).await, described, "{typed}");
        }
    }

    #[tokio::test]
    async fn a_licence_the_host_cannot_tell_is_none() {
        let github_without = with(GITHUB, "license", Some(Value::Null));
        let gitlab_without = with(GITLAB, "license", None);
        let gitlab_unknown = with(GITLAB, "license", Some(json!({ "key": "cc-by-nc-9.9" })));

        for (typed, body) in [
            ("github.com/nodejs/node", GITHUB_NOASSERTION),
            ("github.com/rust-lang/rust", &github_without),
            ("gitlab.com/inkscape/inkscape", GITLAB_OTHER),
            ("gitlab.com/gitlab-org/gitlab-runner", &gitlab_without),
            ("gitlab.com/gitlab-org/gitlab-runner", &gitlab_unknown),
        ] {
            let answer = made_of(typed, ok(body.to_owned())).await;

            let HostAnswer::Public(repository) = answer else {
                panic!("{typed}: {answer:?}");
            };
            assert_eq!(repository.licence, None, "{typed}");
        }
    }

    #[tokio::test]
    async fn a_key_of_gitlab_is_turned_into_the_spdx_id_in_its_own_capitals() {
        for (key, id) in [
            ("agpl-3.0", "AGPL-3.0"),
            ("odbl-1.0", "ODbL-1.0"),
            ("postgresql", "PostgreSQL"),
        ] {
            let body = with(GITLAB, "license", Some(json!({ "key": key })));

            let answer = made_of("gitlab.com/gitlab-org/gitlab-runner", ok(body)).await;

            assert_eq!(
                answer,
                public(
                    RepositoryHost::GitLab,
                    250_833,
                    "gitlab-org/gitlab-runner",
                    Some(id)
                )
            );
        }
    }

    #[tokio::test]
    async fn a_missing_and_a_private_repository_are_the_same_outcome() {
        // What each host answered on 2026-12-16 for a path nobody has.
        let missing = [
            r#"{"message":"Not Found","documentation_url":"https://docs.github.com/rest/repos/repos#get-a-repository","status":"404"}"#,
            r#"{"message":"404 Project Not Found"}"#,
            r#"{"message":"GetUserByName","url":"https://codeberg.org/api/swagger","errors":["user redirect does not exist [name: minka-ec]"]}"#,
        ];
        let not_public = [
            with(GITHUB, "private", Some(json!(true))),
            with(GITLAB, "visibility", Some(json!("private"))),
            with(CODEBERG, "private", Some(json!(true))),
        ];

        let answers = missing.into_iter().zip(not_public);
        for ((typed, _), (missing, private)) in ONE_PER_HOST.into_iter().zip(answers) {
            for answer in [answer(404, &[], missing), ok(private)] {
                assert_eq!(
                    made_of(typed, answer).await,
                    HostAnswer::NoPublicRepository,
                    "{typed}"
                );
            }
        }
    }

    #[tokio::test]
    async fn one_shown_only_to_whoever_is_logged_in_is_not_public() {
        let gitlab = with(GITLAB, "visibility", Some(json!("internal")));
        let codeberg = with(CODEBERG, "internal", Some(json!(true)));

        for (typed, body) in [
            ("gitlab.com/gitlab-org/gitlab-runner", gitlab),
            ("codeberg.org/forgejo/forgejo", codeberg),
        ] {
            assert_eq!(
                made_of(typed, ok(body)).await,
                HostAnswer::NoPublicRepository,
                "{typed}"
            );
        }
    }

    #[tokio::test]
    async fn an_answer_that_does_not_say_it_is_public_is_no_answer() {
        let silent = [
            with(GITHUB, "private", None),
            with(GITLAB, "visibility", None),
            with(CODEBERG, "private", None),
        ];

        for ((typed, _), body) in ONE_PER_HOST.into_iter().zip(silent) {
            assert_eq!(
                made_of(typed, ok(body)).await,
                HostAnswer::CouldNotAnswer,
                "{typed}"
            );
        }
    }

    #[tokio::test]
    async fn a_body_that_cannot_be_read_is_no_answer() {
        let no_path = with(GITHUB, "full_name", Some(json!("rust-lang/<script>")));

        for body in ["", "<html>", "{}", "[]", &no_path] {
            assert_eq!(
                made_of("github.com/rust-lang/rust", ok(body.to_owned())).await,
                HostAnswer::CouldNotAnswer,
                "{body}"
            );
        }
    }

    #[tokio::test]
    async fn an_error_status_is_no_answer() {
        for status in [400, 401, 403, 429, 451, 500, 503] {
            assert_eq!(
                made_of("github.com/rust-lang/rust", refusal(status, &[])).await,
                HostAnswer::CouldNotAnswer,
                "{status}"
            );
        }
    }

    #[tokio::test]
    async fn a_body_is_read_up_to_a_megabyte() {
        let padded = |length: usize| format!("{GITHUB}{}", " ".repeat(length - GITHUB.len()));

        let longest = made_of("github.com/rust-lang/rust", ok(padded(LONGEST_BODY))).await;
        let too_long = made_of("github.com/rust-lang/rust", ok(padded(LONGEST_BODY + 1))).await;

        assert!(matches!(longest, HostAnswer::Public(_)), "{longest:?}");
        assert_eq!(too_long, HostAnswer::CouldNotAnswer);
    }

    #[tokio::test]
    async fn a_renamed_repository_is_found_where_its_host_redirects_to() {
        let renamed = [
            (
                "github.com/rust-lang-nursery/rand",
                "{origin}/repositories/30227790",
                GITHUB_RENAMED,
                public(
                    RepositoryHost::GitHub,
                    30_227_790,
                    "rust-random/rand",
                    Some("Apache-2.0"),
                ),
            ),
            (
                "gitlab.com/gitlab-org/gitlab-ce",
                "{origin}/api/v4/projects/13083?license=true",
                GITLAB_RENAMED,
                public(
                    RepositoryHost::GitLab,
                    13_083,
                    "gitlab-org/gitlab-foss",
                    Some("MIT"),
                ),
            ),
            (
                "codeberg.org/Codeberg/build-deploy-gitea",
                "/api/v1/repos/Codeberg-Infrastructure/build-deploy-forgejo",
                CODEBERG_RENAMED,
                public(
                    RepositoryHost::Codeberg,
                    243,
                    "Codeberg-Infrastructure/build-deploy-forgejo",
                    None,
                ),
            ),
        ];

        for (typed, location, recorded, described) in renamed {
            let stand_in = StandIn::answering([]).await;
            stand_in.will_answer(redirect(&location.replace("{origin}", &stand_in.origin)));
            stand_in.will_answer(ok(recorded));

            let answer = stand_in.hosts().ask(&address(typed)).await;

            assert_eq!(answer, described, "{typed}");
            assert_eq!(stand_in.asked()[1], location.replace("{origin}", ""));
        }
    }

    #[tokio::test]
    async fn a_second_redirect_is_not_followed() {
        let stand_in = StandIn::answering([redirect("/one"), redirect("/two"), ok(GITHUB)]).await;

        let answer = stand_in
            .hosts()
            .ask(&address("github.com/rust-lang/rust"))
            .await;

        assert_eq!(answer, HostAnswer::CouldNotAnswer);
        assert_eq!(stand_in.asked(), ["/repos/rust-lang/rust", "/one"]);
    }

    #[tokio::test]
    async fn a_redirect_to_another_host_is_not_followed() {
        let other = StandIn::answering([ok(GITHUB)]).await;
        let authority = other.origin.strip_prefix("http://").unwrap();

        for location in [
            format!("{}/repos/rust-lang/rust", other.origin),
            format!("//{authority}/repos/rust-lang/rust"),
            authority.to_owned(),
            String::new(),
        ] {
            let stand_in = StandIn::answering([redirect(&location), ok(GITHUB)]).await;

            let answer = stand_in
                .hosts()
                .ask(&address("github.com/rust-lang/rust"))
                .await;

            assert_eq!(answer, HostAnswer::CouldNotAnswer, "{location}");
            assert_eq!(stand_in.asked().len(), 1, "{location}");
        }
        assert!(other.asked().is_empty());
    }

    #[tokio::test]
    async fn a_redirect_to_the_host_under_another_scheme_or_a_user_name_is_not_followed() {
        let stand_in = StandIn::answering([]).await;
        let authority = stand_in.origin.strip_prefix("http://").unwrap();

        for location in [
            format!("https://{authority}/repos/rust-lang/rust"),
            format!("http://ana@{authority}/repos/rust-lang/rust"),
        ] {
            stand_in.will_answer(redirect(&location));

            let answer = stand_in
                .hosts()
                .ask(&address("github.com/rust-lang/rust"))
                .await;

            assert_eq!(answer, HostAnswer::CouldNotAnswer, "{location}");
        }
        assert_eq!(stand_in.asked().len(), 2);
    }

    #[tokio::test]
    async fn an_answer_that_does_not_end_in_time_is_no_answer() {
        // Its sender is kept and never used, so the body neither goes on nor ends.
        let (_sender, unfinished) = http_body_util::channel::Channel::<Bytes>::new(1);
        let stand_in = StandIn::answering([ok(Body::new(unfinished))]).await;

        let answer = stand_in
            .hosts_within(Duration::from_millis(100))
            .ask(&address("github.com/rust-lang/rust"))
            .await;

        assert_eq!(answer, HostAnswer::CouldNotAnswer);
        assert_eq!(stand_in.asked().len(), 1);
    }

    #[tokio::test]
    async fn the_time_is_for_the_whole_check_and_not_for_each_request() {
        let (delay, timeout) = (Duration::from_millis(300), Duration::from_millis(500));
        let redirected = [redirect("/repositories/724712"), ok(GITHUB)];
        let one = StandIn::answering_after(delay, [ok(GITHUB)]).await;
        let two = StandIn::answering_after(delay, redirected).await;
        let address = address("github.com/rust-lang/rust");

        let in_time = one.hosts_within(timeout).ask(&address).await;
        let too_late = two.hosts_within(timeout).ask(&address).await;

        assert!(matches!(in_time, HostAnswer::Public(_)), "{in_time:?}");
        assert_eq!(too_late, HostAnswer::CouldNotAnswer);
        assert_eq!(two.asked().len(), 2);
    }

    #[tokio::test]
    async fn a_host_that_cannot_be_reached_could_not_answer() {
        let mut hosts = StandIn::answering([]).await.hosts();
        // The discard port, which nothing listens on.
        hosts.github.origin = "http://127.0.0.1:9".to_owned();

        let answer = hosts.ask(&address("github.com/rust-lang/rust")).await;

        assert_eq!(answer, HostAnswer::CouldNotAnswer);
    }

    #[test]
    fn production_asks_each_hosts_api_over_https_and_gives_it_five_seconds() {
        let hosts = LiveHosts::new();

        assert_eq!(hosts.github.origin, "https://api.github.com");
        assert_eq!(hosts.gitlab.origin, "https://gitlab.com");
        assert_eq!(hosts.codeberg.origin, "https://codeberg.org");
        assert_eq!(hosts.timeout, Duration::from_secs(5));
    }

    #[tokio::test]
    async fn a_request_carries_the_path_alone_to_the_hosts_api_and_says_nothing_of_who_asks() {
        for (typed, asked) in [
            (
                "HTTP://www.GitHub.com/Rust-Lang/rust.git/issues?author=ana#top",
                "/repos/Rust-Lang/rust",
            ),
            (
                "https://gitlab.com/minka/salud/turnos/-/tree/main?ref=ana",
                "/api/v4/projects/minka%2Fsalud%2Fturnos?license=true",
            ),
            (
                "codeberg.org/forgejo/forgejo/src/branch/ana",
                "/api/v1/repos/forgejo/forgejo",
            ),
        ] {
            let stand_in = StandIn::answering([refusal(404, &[])]).await;

            stand_in.hosts().ask(&address(typed)).await;

            assert_eq!(stand_in.asked(), [asked]);
            let received = stand_in.asked.lock().unwrap();
            let headers = &received[0].1;
            let mut names: Vec<&str> = headers.keys().map(header::HeaderName::as_str).collect();
            names.sort_unstable();
            assert_eq!(names, ["accept", "host", "user-agent"]);
            assert_eq!(headers["user-agent"], "ProblemRepository");
            assert_eq!(
                headers["host"],
                stand_in.origin.strip_prefix("http://").unwrap()
            );
        }
    }

    /// How each host says, an hour before 13:00, that its limit is spent.
    fn spent_until_one() -> [(&'static str, &'static str, Response<Body>); 3] {
        let one = datetime!(2026-12-16 13:00 UTC).unix_timestamp().to_string();
        let [github, gitlab, codeberg] = ONE_PER_HOST;
        [
            (
                github.0,
                github.1,
                refusal(
                    403,
                    &[("x-ratelimit-remaining", "0"), ("x-ratelimit-reset", &one)],
                ),
            ),
            (
                gitlab.0,
                gitlab.1,
                refusal(
                    429,
                    &[("ratelimit-remaining", "0"), ("ratelimit-reset", &one)],
                ),
            ),
            (
                codeberg.0,
                codeberg.1,
                refusal(429, &[("ratelimit", r#""baseline";r=0;t=3600"#)]),
            ),
        ]
    }

    #[tokio::test]
    async fn a_host_whose_limit_is_spent_is_not_asked_again_before_the_time_it_names() {
        for (typed, recorded, spent) in spent_until_one() {
            let stand_in = StandIn::answering([spent, ok(recorded)]).await;
            let hosts = stand_in.hosts();
            let address = address(typed);

            for (now, expected) in [
                // The request that spends the limit was sent.
                (NOW, HostAnswer::CouldNotAnswer),
                (NOW, HostAnswer::NotAsked),
                (datetime!(2026-12-16 12:59:50 UTC), HostAnswer::NotAsked),
            ] {
                let answer = hosts.ask_at(&address, now).await;

                assert_eq!(answer, expected, "{typed} {now}");
                assert_eq!(stand_in.asked().len(), 1, "{typed} {now}");
            }

            let later = hosts
                .ask_at(&address, datetime!(2026-12-16 13:00:10 UTC))
                .await;

            assert!(matches!(later, HostAnswer::Public(_)), "{typed}: {later:?}");
            assert_eq!(stand_in.asked().len(), 2, "{typed}");
        }
    }

    #[tokio::test]
    async fn a_refusal_that_names_the_limit_in_its_body_alone_is_a_spent_limit_for_a_minute() {
        let burst = r#"{"message":"You have exceeded a secondary rate limit."}"#;
        let stand_in = StandIn::answering([answer(403, &[], burst), ok(GITHUB)]).await;
        let hosts = stand_in.hosts();
        let address = address("github.com/rust-lang/rust");

        for (now, expected) in [
            (NOW, HostAnswer::CouldNotAnswer),
            (datetime!(2026-12-16 12:00:50 UTC), HostAnswer::NotAsked),
        ] {
            assert_eq!(hosts.ask_at(&address, now).await, expected, "{now}");
        }
        assert_eq!(stand_in.asked().len(), 1);

        let later = hosts
            .ask_at(&address, datetime!(2026-12-16 12:01:10 UTC))
            .await;
        assert!(matches!(later, HostAnswer::Public(_)), "{later:?}");
    }

    #[tokio::test]
    async fn a_refusal_of_one_repository_leaves_its_host_to_be_asked() {
        let blocked = r#"{"message":"Repository access blocked"}"#;
        let stand_in = StandIn::answering([answer(403, &[], blocked), ok(GITHUB)]).await;
        let hosts = stand_in.hosts();

        let refused = hosts.ask(&address("github.com/minka-ec/bloqueado")).await;
        let next = hosts.ask(&address("github.com/rust-lang/rust")).await;

        assert_eq!(refused, HostAnswer::CouldNotAnswer);
        assert!(matches!(next, HostAnswer::Public(_)), "{next:?}");
    }

    #[tokio::test]
    async fn the_last_answer_a_limit_allows_is_used_and_is_the_last_request() {
        let spent = [("ratelimit", r#""baseline";r=0;t=3600"#)];
        let stand_in = StandIn::answering([answer(200, &spent, CODEBERG), ok(CODEBERG)]).await;
        let hosts = stand_in.hosts();
        let address = address("codeberg.org/forgejo/forgejo");

        let last = hosts.ask_at(&address, NOW).await;
        let next = hosts.ask_at(&address, NOW).await;

        assert!(matches!(last, HostAnswer::Public(_)), "{last:?}");
        assert_eq!(next, HostAnswer::NotAsked);
        assert_eq!(stand_in.asked().len(), 1);
    }

    #[tokio::test]
    async fn a_redirect_that_spends_the_limit_is_not_followed() {
        let headers = [
            ("location", "/repositories/724712"),
            ("ratelimit", r#""baseline";r=0;t=3600"#),
        ];
        let stand_in = StandIn::answering([refusal(301, &headers), ok(GITHUB)]).await;

        let answer = stand_in
            .hosts()
            .ask(&address("github.com/rust-lang/rust"))
            .await;

        assert_eq!(answer, HostAnswer::CouldNotAnswer);
        assert_eq!(stand_in.asked().len(), 1);
    }

    #[tokio::test]
    async fn one_hosts_spent_limit_leaves_the_others_to_be_asked() {
        let stand_in = StandIn::answering([refusal(429, &[]), ok(CODEBERG)]).await;
        let hosts = stand_in.hosts();

        hosts.ask(&address("github.com/rust-lang/rust")).await;
        let codeberg = hosts.ask(&address("codeberg.org/forgejo/forgejo")).await;

        assert!(matches!(codeberg, HostAnswer::Public(_)), "{codeberg:?}");
    }

    /// Every byte the subscriber writes, shared with the test.
    #[derive(Clone, Default)]
    struct Log(Arc<Mutex<Vec<u8>>>);

    impl std::io::Write for Log {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(bytes);
            Ok(bytes.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    /// What production's subscriber logs, with every level on, while each of `answers` is made
    /// of one check of `github.com/rust-lang/rust`: the whole log, and the lines of the checks.
    async fn log_of(answers: Vec<Response<Body>>) -> (String, Vec<Value>) {
        let checks = answers.len();
        let hosts = StandIn::answering(answers).await.hosts();
        // While one subscriber alone is alive, tracing caches whether a call site is listened to
        // by the thread that reaches it first, which may be another test's. With two it asks both.
        let _second = tracing::Dispatch::new(tracing::subscriber::NoSubscriber::default());
        let log = Log::default();
        let writer = log.clone();
        let _guard =
            tracing::subscriber::set_default(subscriber(LogFormat::Json, "trace", move || {
                writer.clone()
            }));

        for _ in 0..checks {
            hosts.ask(&address("github.com/rust-lang/rust")).await;
        }

        let log = String::from_utf8(log.0.lock().unwrap().clone()).unwrap();
        let lines = log
            .lines()
            .filter(|line| line.contains("the check of a Repository ended"))
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        (log, lines)
    }

    #[tokio::test]
    async fn a_check_is_logged_with_its_host_outcome_duration_and_allowance_and_no_path() {
        let left = [("x-ratelimit-remaining", "41")];

        let (log, lines) = log_of(vec![
            answer(200, &left, GITHUB),
            refusal(404, &[]),
            refusal(502, &left),
        ])
        .await;

        assert_eq!(lines.len(), 3, "{log}");
        for (line, (outcome, allowance_left)) in lines.iter().zip([
            ("public", json!(41)),
            ("no public Repository", Value::Null),
            ("could not answer", json!(41)),
        ]) {
            assert_eq!(line["host"], "github.com", "{line}");
            assert_eq!(line["outcome"], outcome, "{line}");
            assert_eq!(line["allowance_left"], allowance_left, "{line}");
            assert!(line["duration_ms"].is_u64(), "{line}");
        }
        assert_eq!(lines[2]["reason"], "it answered with the status 502");
        assert!(!log.contains("rust-lang"), "{log}");
    }
}
