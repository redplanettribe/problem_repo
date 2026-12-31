//! The API contract: the committed `backend/openapi.json` is what the code generates and what
//! the API serves, so the frontend's generated types never drift from the handlers.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::openapi_json;
use axum::http::{StatusCode, header};
use serde_json::{Value, json};

use common::{Site, read};

const COMMITTED: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../openapi.json");

fn committed() -> String {
    std::fs::read_to_string(COMMITTED).expect("backend/openapi.json is committed")
}

#[test]
fn the_committed_document_is_up_to_date() {
    assert!(
        openapi_json().unwrap() == committed(),
        "backend/openapi.json is stale; run `just gen` and commit the result"
    );
}

#[tokio::test]
async fn the_api_serves_the_committed_document() {
    // Serving the document never touches the database.
    let response = read(&Site::without_a_database(), "/api/v1/openapi.json", None).await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(response.header(header::CONTENT_TYPE), "application/json");
    let served = response.body;
    let committed: Value = serde_json::from_str(&committed()).unwrap();
    assert_eq!(served, committed);
}

fn document() -> Value {
    serde_json::from_str(&openapi_json().unwrap()).unwrap()
}

#[test]
fn the_document_describes_every_endpoint() {
    let document = document();
    let paths = document["paths"].as_object().unwrap();
    let mut names: Vec<&str> = paths.keys().map(String::as_str).collect();
    names.sort_unstable();

    assert_eq!(
        names,
        [
            "/api/health/live",
            "/api/health/ready",
            "/api/v1/avatars/{file}",
            "/api/v1/comments/{number}",
            "/api/v1/comments/{number}/edit",
            "/api/v1/comments/{number}/remove",
            "/api/v1/comments/{number}/replies",
            "/api/v1/comments/{number}/reports",
            "/api/v1/comments/{number}/vote",
            "/api/v1/comments/{number}/vote/withdraw",
            "/api/v1/images/{key}/1600.jpg",
            "/api/v1/images/{key}/400.jpg",
            "/api/v1/login/attempt",
            "/api/v1/login/attempt/cancel",
            "/api/v1/login/attempt/code",
            "/api/v1/login/codes",
            "/api/v1/me",
            "/api/v1/me/avatar",
            "/api/v1/me/avatar/remove",
            "/api/v1/me/comments",
            "/api/v1/me/comments/{number}",
            "/api/v1/me/consent",
            "/api/v1/me/leave",
            "/api/v1/members",
            "/api/v1/members/{username}/problems",
            "/api/v1/members/{username}/solutions",
            "/api/v1/problems",
            "/api/v1/problems/categories",
            "/api/v1/problems/posting",
            "/api/v1/problems/search",
            "/api/v1/problems/sitemap",
            "/api/v1/problems/tags/popular",
            "/api/v1/problems/{number}",
            "/api/v1/problems/{number}/comments",
            "/api/v1/problems/{number}/edit",
            "/api/v1/problems/{number}/images",
            "/api/v1/problems/{number}/images/{key}/delete",
            "/api/v1/problems/{number}/remove",
            "/api/v1/problems/{number}/reports",
            "/api/v1/problems/{number}/solutions",
            "/api/v1/problems/{number}/solutions/check",
            "/api/v1/problems/{number}/solutions/proposal",
            "/api/v1/problems/{number}/solutions/{solution}/address",
            "/api/v1/problems/{number}/solutions/{solution}/withdraw",
            "/api/v1/problems/{number}/vote",
            "/api/v1/problems/{number}/vote/withdraw",
            "/api/v1/session/logout",
            "/api/v1/solutions",
            "/api/v1/solutions/categories",
            "/api/v1/solutions/check",
            "/api/v1/solutions/posting",
            "/api/v1/solutions/proposal",
            "/api/v1/solutions/search",
            "/api/v1/solutions/sitemap",
            "/api/v1/solutions/{number}",
            "/api/v1/solutions/{number}/address",
            "/api/v1/solutions/{number}/comments",
            "/api/v1/solutions/{number}/edit",
            "/api/v1/solutions/{number}/images",
            "/api/v1/solutions/{number}/images/{key}/delete",
            "/api/v1/solutions/{number}/remove",
            "/api/v1/solutions/{number}/reports",
            "/api/v1/solutions/{number}/vote",
            "/api/v1/solutions/{number}/vote/withdraw",
        ]
    );
}

#[test]
fn every_write_on_a_comment_a_vote_included_takes_a_form_and_answers_303() {
    let document = document();
    let form = "application/x-www-form-urlencoded";

    for (path, operation, schema) in [
        (
            "/api/v1/problems/{number}/comments",
            "writeProblemComment",
            "CommentForm",
        ),
        (
            "/api/v1/solutions/{number}/comments",
            "writeSolutionComment",
            "CommentForm",
        ),
        (
            "/api/v1/comments/{number}/replies",
            "writeReply",
            "ReplyForm",
        ),
        (
            "/api/v1/comments/{number}/edit",
            "editComment",
            "CommentEditForm",
        ),
        (
            "/api/v1/comments/{number}/remove",
            "removeComment",
            "CommentRemovalForm",
        ),
        (
            "/api/v1/comments/{number}/vote",
            "castCommentVote",
            "CommentVoteForm",
        ),
        (
            "/api/v1/comments/{number}/vote/withdraw",
            "withdrawCommentVote",
            "CommentVoteForm",
        ),
    ] {
        let write = &document["paths"][path]["post"];
        assert_eq!(write["operationId"], operation);
        assert_eq!(write["security"], json!([{}, { "sessionCookie": [] }]));
        assert_eq!(
            write["requestBody"]["content"][form]["schema"]["$ref"],
            format!("#/components/schemas/{schema}")
        );
        let answers: Vec<_> = write["responses"].as_object().unwrap().keys().collect();
        assert_eq!(answers, ["303", "400", "403", "404", "500"]);
    }
    let fields = |schema: &str| {
        let properties = &document["components"]["schemas"][schema]["properties"];
        let mut names: Vec<_> = properties.as_object().unwrap().keys().cloned().collect();
        names.sort();
        names
    };
    assert_eq!(fields("CommentForm"), ["orden", "page", "text"]);
    assert_eq!(fields("CommentEditForm"), ["text"]);
    assert_eq!(fields("CommentRemovalForm"), ["page", "post"]);
    assert_eq!(fields("CommentVoteForm"), ["orden"]);
    assert_eq!(fields("ReplyForm"), ["orden", "page", "post", "text"]);
}

#[test]
fn the_document_names_the_session_cookie_as_a_security_scheme() {
    let document = document();

    assert_eq!(
        document["components"]["securitySchemes"]["sessionCookie"]["type"],
        "apiKey"
    );
    assert_eq!(
        document["components"]["securitySchemes"]["sessionCookie"]["in"],
        "cookie"
    );
    assert_eq!(
        document["components"]["securitySchemes"]["sessionCookie"]["name"],
        api::SESSION_COOKIE
    );
}

#[test]
fn a_route_that_needs_a_member_declares_the_session_cookie_and_its_401() {
    let document = document();
    let me = &document["paths"]["/api/v1/me"]["get"];

    assert_eq!(me["security"], json!([{ "sessionCookie": [] }]));
    assert_eq!(
        me["responses"]["401"]["content"]["application/problem+json"]["schema"]["$ref"],
        "#/components/schemas/ProblemDetails"
    );
}

#[test]
fn the_forms_read_needs_a_member_and_says_why_a_post_would_be_refused() {
    let document = document();
    let read = &document["paths"]["/api/v1/problems/posting"]["get"];
    let refusal = &document["components"]["schemas"]["PostingRefusal"];

    assert_eq!(read["security"], json!([{ "sessionCookie": [] }]));
    assert!(read["responses"]["401"].is_object());
    assert_eq!(
        refusal["enum"],
        json!(["blocked", "siteWide", "perMinute", "firstDay", "perDay"])
    );
}

#[test]
fn logging_out_takes_the_session_cookie_without_needing_one() {
    let document = document();
    let log_out = &document["paths"]["/api/v1/session/logout"]["post"];

    assert_eq!(log_out["security"], json!([{}, { "sessionCookie": [] }]));
    assert!(log_out["responses"]["303"].is_object());
    assert!(log_out["responses"]["401"].is_null());
}

#[test]
fn asking_for_a_login_code_takes_a_form_and_answers_with_a_redirect() {
    let document = document();
    let send = &document["paths"]["/api/v1/login/codes"]["post"];

    assert_eq!(
        send["requestBody"]["content"]["application/x-www-form-urlencoded"]["schema"]["$ref"],
        "#/components/schemas/LoginCodeForm"
    );
    assert!(send["responses"]["303"].is_object());
    // A cap is a redirect like every other outcome, never a 429 (ADR 0015, amended).
    assert!(send["responses"]["429"].is_null());
    assert!(send["security"].is_null());
}

#[test]
fn typing_a_login_code_takes_a_form_and_the_login_cookie_and_answers_with_a_redirect() {
    let document = document();
    let check = &document["paths"]["/api/v1/login/attempt/code"]["post"];

    assert_eq!(
        check["requestBody"]["content"]["application/x-www-form-urlencoded"]["schema"]["$ref"],
        "#/components/schemas/TypedLoginCodeForm"
    );
    // A code typed without the cookie is a redirect too, so the cookie is not required.
    assert_eq!(check["security"], json!([{}, { "loginCookie": [] }]));
    assert!(check["responses"]["303"].is_object());
    assert!(check["responses"]["404"].is_null());
}

#[test]
fn becoming_a_member_takes_a_form_and_the_login_cookie_and_answers_with_a_redirect() {
    let document = document();
    let become_member = &document["paths"]["/api/v1/members"]["post"];

    assert_eq!(
        become_member["requestBody"]["content"]["application/x-www-form-urlencoded"]["schema"]["$ref"],
        "#/components/schemas/MembershipForm"
    );
    assert_eq!(
        become_member["security"],
        json!([{}, { "loginCookie": [] }])
    );
    assert!(become_member["responses"]["303"].is_object());
}

#[test]
fn sending_a_report_takes_a_form_with_no_cookie_and_answers_with_a_redirect() {
    let document = document();
    for path in [
        "/api/v1/problems/{number}/reports",
        "/api/v1/solutions/{number}/reports",
    ] {
        let send = &document["paths"][path]["post"];

        assert_eq!(
            send["requestBody"]["content"]["application/x-www-form-urlencoded"]["schema"]["$ref"],
            "#/components/schemas/ReportForm",
            "{path}"
        );
        // Anyone may report, and nothing stored names a logged-in reporter, so no cookie is read.
        assert!(send["security"].is_null(), "{path}");
        assert!(send["responses"]["303"].is_object(), "{path}");
        assert!(send["responses"]["404"].is_object(), "{path}");
    }
}

#[test]
fn sending_a_report_about_a_comment_takes_the_same_form_and_needs_no_session() {
    let document = document();
    let send = &document["paths"]["/api/v1/comments/{number}/reports"]["post"];

    assert_eq!(
        send["requestBody"]["content"]["application/x-www-form-urlencoded"]["schema"]["$ref"],
        "#/components/schemas/ReportForm"
    );
    // Read only for the page of the thread that holds the Comment for its Member.
    assert_eq!(send["security"], json!([{}, { "sessionCookie": [] }]));
    assert!(send["responses"]["303"].is_object());
    assert!(send["responses"]["404"].is_object());
}

#[test]
fn casting_and_withdrawing_a_vote_take_a_form_and_the_session_cookie_and_answer_with_a_redirect() {
    let document = document();
    for path in [
        "/api/v1/problems/{number}/vote",
        "/api/v1/problems/{number}/vote/withdraw",
        "/api/v1/solutions/{number}/vote",
        "/api/v1/solutions/{number}/vote/withdraw",
    ] {
        let vote = &document["paths"][path]["post"];

        assert_eq!(
            vote["requestBody"]["content"]["application/x-www-form-urlencoded"]["schema"]["$ref"],
            "#/components/schemas/VoteForm",
            "{path}"
        );
        // A logged-out browser is sent to log in, so the cookie is not required.
        assert_eq!(
            vote["security"],
            json!([{}, { "sessionCookie": [] }]),
            "{path}"
        );
        assert!(vote["responses"]["303"].is_object(), "{path}");
        assert!(vote["responses"]["404"].is_object(), "{path}");
    }
}

#[test]
fn checking_a_repository_takes_its_address_and_the_session_cookie_and_answers_with_a_redirect() {
    let document = document();
    let check = &document["paths"]["/api/v1/problems/{number}/solutions/check"]["post"];

    assert_eq!(
        check["requestBody"]["content"]["application/x-www-form-urlencoded"]["schema"]["$ref"],
        "#/components/schemas/RepositoryCheckForm"
    );
    assert!(
        document["components"]["schemas"]["RepositoryCheckForm"]["properties"]["repository"]
            .is_object()
    );
    // A logged-out browser is sent to log in, so the cookie is not required.
    assert_eq!(check["security"], json!([{}, { "sessionCookie": [] }]));
    assert!(check["responses"]["303"].is_object());
    assert!(check["responses"]["404"].is_object());
}

#[test]
fn the_proposals_read_needs_a_member_and_carries_the_repository_or_why_there_is_none() {
    let document = document();
    let read = &document["paths"]["/api/v1/problems/{number}/solutions/proposal"]["get"];
    let schemas = &document["components"]["schemas"];

    assert_eq!(read["security"], json!([{ "sessionCookie": [] }]));
    assert!(read["responses"]["401"].is_object());
    assert!(read["responses"]["404"].is_object());
    let parameters: Vec<_> = read["parameters"]
        .as_array()
        .unwrap()
        .iter()
        .map(|parameter| (&parameter["in"], &parameter["name"]))
        .collect();
    assert_eq!(
        parameters,
        [
            (&json!("path"), &json!("number")),
            (&json!("query"), &json!("repository")),
        ]
    );
    assert_eq!(
        read["responses"]["200"]["content"]["application/json"]["schema"]["$ref"],
        "#/components/schemas/Proposal"
    );
    assert_eq!(
        schemas["Proposal"]["required"],
        json!(["refusal", "repository", "solution"])
    );
    assert_eq!(
        schemas["ProposedSolution"]["required"],
        json!(["number", "name", "slug", "excerpt"])
    );
    assert_eq!(
        codes(&document, &schemas["ProposalRefusal"]),
        [
            "repositorio-vencido",
            "solucion-no-disponible",
            "ya-atiende"
        ]
    );
    assert_eq!(
        schemas["Repository"]["required"],
        json!(["host", "path", "licence"])
    );
}

#[test]
fn posting_a_solution_takes_its_form_and_the_session_cookie_and_answers_with_a_redirect() {
    let document = document();
    let post = &document["paths"]["/api/v1/problems/{number}/solutions"]["post"];

    assert_eq!(
        post["requestBody"]["content"]["application/x-www-form-urlencoded"]["schema"]["$ref"],
        "#/components/schemas/SolutionForm"
    );
    let fields = document["components"]["schemas"]["SolutionForm"]["properties"]
        .as_object()
        .unwrap();
    let mut fields: Vec<&str> = fields.keys().map(String::as_str).collect();
    fields.sort_unstable();
    assert_eq!(
        fields,
        [
            "category",
            "description",
            "name",
            "repository",
            "tags",
            "where_to_use"
        ]
    );
    // A logged-out browser is sent to log in, so the cookie is not required.
    assert_eq!(post["security"], json!([{}, { "sessionCookie": [] }]));
    for status in ["303", "400", "403", "404"] {
        assert!(post["responses"][status].is_object(), "{status}");
    }
}

#[test]
fn posting_a_solution_from_its_repository_takes_two_forms_and_answers_with_a_redirect() {
    let document = document();
    let schemas = &document["components"]["schemas"];
    for (path, form) in [
        ("/api/v1/solutions/check", "RepositoryCheckForm"),
        ("/api/v1/solutions", "StandaloneSolutionForm"),
    ] {
        let post = &document["paths"][path]["post"];

        assert_eq!(
            post["requestBody"]["content"]["application/x-www-form-urlencoded"]["schema"]["$ref"],
            format!("#/components/schemas/{form}")
        );
        // A logged-out browser is sent to log in, so the cookie is not required.
        assert_eq!(post["security"], json!([{}, { "sessionCookie": [] }]));
        for status in ["303", "400", "403"] {
            assert!(post["responses"][status].is_object(), "{path}: {status}");
        }
    }
    // Either a number or a new Problem's fields, so the contract requires none of them.
    assert_eq!(schemas["StandaloneSolutionForm"]["required"], Value::Null);
    let fields = schemas["StandaloneSolutionForm"]["properties"]
        .as_object()
        .unwrap();
    let mut fields: Vec<&str> = fields.keys().map(String::as_str).collect();
    fields.sort_unstable();
    assert_eq!(
        fields,
        [
            "category",
            "description",
            "filled_from",
            "name",
            "problem",
            "problem_description",
            "problem_place",
            "problem_section",
            "problem_title",
            "q",
            "repository",
            "tags",
            "where_to_use"
        ]
    );
}

#[test]
fn the_reads_of_posting_a_solution_from_its_repository_need_a_member() {
    let document = document();
    let schemas = &document["components"]["schemas"];
    for (path, schema) in [
        ("/api/v1/solutions/proposal", "Proposal"),
        ("/api/v1/solutions/posting", "SolutionPostingState"),
    ] {
        let read = &document["paths"][path]["get"];

        assert_eq!(read["security"], json!([{ "sessionCookie": [] }]), "{path}");
        assert!(read["responses"]["401"].is_object(), "{path}");
        assert_eq!(
            read["responses"]["200"]["content"]["application/json"]["schema"]["$ref"],
            format!("#/components/schemas/{schema}")
        );
    }
    let parameters = &document["paths"]["/api/v1/solutions/proposal"]["get"]["parameters"];
    assert_eq!(parameters.as_array().unwrap().len(), 1);
    assert_eq!(parameters[0]["name"], "repository");
    assert_eq!(
        schemas["SolutionPostingState"]["required"],
        json!(["posting", "checksWait", "categories"])
    );
    assert_eq!(
        schemas["SolutionPostingState"]["properties"]["posting"]["$ref"],
        "#/components/schemas/PostingState"
    );
}

#[test]
fn the_reads_of_solutions_take_the_session_cookie_or_none_and_answer_404() {
    let document = document();
    for (path, schema) in [
        ("/api/v1/problems/{number}/solutions", "ProblemSolutions"),
        ("/api/v1/solutions/{number}", "Solution"),
    ] {
        let read = &document["paths"][path]["get"];

        assert_eq!(read["security"], json!([{}, { "sessionCookie": [] }]));
        assert_eq!(
            read["responses"]["200"]["content"]["application/json"]["schema"]["$ref"],
            format!("#/components/schemas/{schema}")
        );
        assert!(read["responses"]["404"].is_object(), "{path}");
    }
    assert_eq!(
        document["components"]["schemas"]["AddressedProblem"]["required"],
        json!(["number", "title", "slug", "votes"])
    );
}

#[test]
fn a_problems_solutions_carry_whether_the_member_asking_may_propose_another() {
    let document = document();
    let schemas = &document["components"]["schemas"];

    assert_eq!(
        schemas["ProblemSolutions"]["required"],
        json!(["solutions", "proposing"])
    );
    assert_eq!(
        schemas["ProposingState"]["required"],
        json!(["refusal", "wait"])
    );
    assert_eq!(
        schemas["ProposingRefusal"]["enum"],
        json!([
            "blocked",
            "checksUsedUp",
            "siteWide",
            "perMinute",
            "firstDay",
            "perDay",
            "statementsPerMinute",
            "statementsFirstDay",
            "statementsPerDay",
        ])
    );
}

#[test]
fn a_problems_solutions_say_whether_the_member_asking_may_undo_each_and_never_who_said_it() {
    let document = document();
    let listed = document["components"]["schemas"]["ProblemSolution"].to_string();

    assert!(listed.contains("mayWithdraw"), "{listed}");
    assert!(!document.to_string().contains("saidBy"));
}

#[test]
fn saying_it_addresses_a_problem_and_undoing_it_take_two_numbers_and_answer_with_a_redirect() {
    let document = document();
    for action in ["address", "withdraw"] {
        let path = format!("/api/v1/problems/{{number}}/solutions/{{solution}}/{action}");
        let press = &document["paths"][&path]["post"];

        let parameters: Vec<_> = press["parameters"]
            .as_array()
            .unwrap()
            .iter()
            .map(|parameter| (&parameter["in"], &parameter["name"]))
            .collect();
        assert_eq!(
            parameters,
            [
                (&json!("path"), &json!("number")),
                (&json!("path"), &json!("solution")),
            ]
        );
        assert!(press["requestBody"].is_null(), "{action}");
        // A logged-out browser is sent to log in, so the cookie is not required.
        assert_eq!(press["security"], json!([{}, { "sessionCookie": [] }]));
        for status in ["303", "403", "404"] {
            assert!(press["responses"][status].is_object(), "{action} {status}");
        }
    }
}

#[test]
fn saying_a_solution_addresses_another_takes_the_problem_in_a_form_and_answers_with_a_redirect() {
    let document = document();
    let say = &document["paths"]["/api/v1/solutions/{number}/address"]["post"];

    assert_eq!(
        say["requestBody"]["content"]["application/x-www-form-urlencoded"]["schema"],
        json!({ "$ref": "#/components/schemas/AddressForm" })
    );
    let form = &document["components"]["schemas"]["AddressForm"]["properties"];
    assert_eq!(form.as_object().unwrap().len(), 1);
    assert_eq!(form["problem"]["type"], "string");
    // A logged-out browser is sent to log in, so the cookie is not required.
    assert_eq!(say["security"], json!([{}, { "sessionCookie": [] }]));
    for status in ["303", "400", "403", "404"] {
        assert!(say["responses"][status].is_object(), "{status}");
    }
}

#[test]
fn the_read_of_a_solution_says_whether_the_member_may_say_it_addresses_another_problem() {
    let document = document();
    let solution = &document["components"]["schemas"]["Solution"]["allOf"][1];

    assert_eq!(
        solution["properties"]["addressing"]["oneOf"][0]["$ref"],
        "#/components/schemas/PostingState"
    );
    let required = solution["required"].as_array().unwrap();
    assert!(required.contains(&json!("addressing")));
}

#[test]
fn editing_a_problem_takes_its_text_and_the_session_cookie_and_answers_with_a_redirect() {
    let document = document();
    let edit = &document["paths"]["/api/v1/problems/{number}/edit"]["post"];

    assert_eq!(
        edit["requestBody"]["content"]["application/x-www-form-urlencoded"]["schema"],
        json!({ "$ref": "#/components/schemas/ProblemForm" })
    );
    // A logged-out browser is sent to log in, so the cookie is not required.
    assert_eq!(edit["security"], json!([{}, { "sessionCookie": [] }]));
    for status in ["303", "400", "403", "404"] {
        assert!(edit["responses"][status].is_object(), "{status}");
    }
}

#[test]
fn editing_a_solution_takes_its_text_without_the_repository_and_answers_with_a_redirect() {
    let document = document();
    let edit = &document["paths"]["/api/v1/solutions/{number}/edit"]["post"];

    assert_eq!(
        edit["requestBody"]["content"]["application/x-www-form-urlencoded"]["schema"],
        json!({ "$ref": "#/components/schemas/SolutionEditForm" })
    );
    let mut fields: Vec<&String> =
        document["components"]["schemas"]["SolutionEditForm"]["properties"]
            .as_object()
            .unwrap()
            .keys()
            .collect();
    fields.sort_unstable();
    assert_eq!(
        fields,
        ["category", "description", "name", "tags", "where_to_use"]
    );
    // A logged-out browser is sent to log in, so the cookie is not required.
    assert_eq!(edit["security"], json!([{}, { "sessionCookie": [] }]));
    for status in ["303", "400", "403", "404"] {
        assert!(edit["responses"][status].is_object(), "{status}");
    }
}

#[test]
fn adding_an_image_to_a_solution_is_described_as_adding_one_to_a_problem_is() {
    let document = document();
    let to_a_problem = &document["paths"]["/api/v1/problems/{number}/images"]["post"];
    let to_a_solution = &document["paths"]["/api/v1/solutions/{number}/images"]["post"];

    assert_eq!(to_a_solution["operationId"], "addSolutionImage");
    assert_eq!(to_a_solution["requestBody"], to_a_problem["requestBody"]);
    assert_eq!(to_a_solution["security"], to_a_problem["security"]);
    for status in ["303", "400", "403", "404", "500"] {
        assert!(to_a_solution["responses"][status].is_object(), "{status}");
    }
}

#[test]
fn adding_an_image_takes_a_multipart_form_and_the_session_cookie_and_answers_with_a_redirect() {
    let document = document();
    let add = &document["paths"]["/api/v1/problems/{number}/images"]["post"];

    assert_eq!(
        add["requestBody"]["content"]["multipart/form-data"]["schema"],
        json!({ "$ref": "#/components/schemas/ImageForm" })
    );
    // A logged-out browser is sent to log in, so the cookie is not required.
    assert_eq!(add["security"], json!([{}, { "sessionCookie": [] }]));
    for status in ["303", "400", "403", "404"] {
        assert!(add["responses"][status].is_object(), "{status}");
    }
}

#[test]
fn an_images_two_addresses_answer_a_jpeg_its_304_or_a_404_with_the_session_cookie_optional() {
    let document = document();
    for size in ["1600", "400"] {
        let get = &document["paths"][format!("/api/v1/images/{{key}}/{size}.jpg")]["get"];

        // Anyone may fetch an Image; the session only lets a poster see their Hidden Problem's.
        assert_eq!(get["security"], json!([{}, { "sessionCookie": [] }]));
        let parameters: Vec<(&str, &str)> = get["parameters"]
            .as_array()
            .unwrap()
            .iter()
            .map(|parameter| {
                (
                    parameter["name"].as_str().unwrap(),
                    parameter["in"].as_str().unwrap(),
                )
            })
            .collect();
        assert_eq!(parameters, [("key", "path"), ("If-None-Match", "header")]);
        let responses = &get["responses"];
        assert!(
            responses["200"]["content"]["image/jpeg"].is_object(),
            "{size}"
        );
        for header in [
            "ETag",
            "Cache-Control",
            "X-Content-Type-Options",
            "Content-Security-Policy",
        ] {
            assert!(
                responses["200"]["headers"][header].is_object(),
                "{size} {header}"
            );
        }
        assert!(responses["304"]["headers"]["ETag"].is_object(), "{size}");
        for status in ["404", "500", "503"] {
            assert_eq!(
                responses[status]["content"]["application/problem+json"]["schema"],
                json!({ "$ref": "#/components/schemas/ProblemDetails" }),
                "{size} {status}"
            );
        }
    }
}

#[test]
fn the_image_form_is_an_optional_description_of_200_characters_then_a_required_file() {
    let document = document();
    let form = &document["components"]["schemas"]["ImageForm"];
    let fields: Vec<&str> = form["properties"]
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();

    assert_eq!(fields, ["description", "file"]);
    assert_eq!(form["required"], json!(["file"]));
    assert_eq!(form["properties"]["description"]["type"], "string");
    assert_eq!(form["properties"]["description"]["maxLength"], 200);
    assert_eq!(form["properties"]["file"]["type"], "string");
    assert_eq!(
        form["properties"]["file"]["contentMediaType"],
        "application/octet-stream"
    );
}

#[test]
fn the_read_of_one_post_of_either_kind_carries_its_images_and_whether_its_poster_may_add_one() {
    let document = document();
    let schemas = &document["components"]["schemas"];
    // The Solution's is an `allOf` of its summary and what its own page adds.
    for (kind, post) in [
        ("Problem", &schemas["Problem"]),
        ("Solution", &schemas["Solution"]["allOf"][1]),
    ] {
        let required = post["required"].as_array().unwrap();

        assert_eq!(
            post["properties"]["images"]["items"],
            json!({ "$ref": "#/components/schemas/Image" }),
            "{kind}"
        );
        assert!(required.contains(&json!("images")), "{kind}");
        assert!(required.contains(&json!("imageAdding")), "{kind}");
        assert_eq!(
            post["properties"]["imageAdding"]["oneOf"][0]["$ref"],
            "#/components/schemas/ImageAdding",
            "{kind}"
        );
    }
    let image = &schemas["Image"];
    assert_eq!(
        image["required"],
        json!(["key", "description", "width", "height"])
    );
    assert_eq!(
        image["properties"]["description"]["type"],
        json!(["string", "null"])
    );
    assert_eq!(
        schemas["ImageAdding"]["required"],
        json!(["refusal", "wait"])
    );
    let refusals = schemas["ImageAddingRefusal"].to_string();
    for refusal in ["hidden", "three", "siteWide", "firstDay", "perDay"] {
        assert!(refusals.contains(&format!("\"{refusal}\"")), "{refusal}");
    }
}

#[test]
fn the_list_and_the_search_carry_no_images() {
    let document = document();
    let schemas = &document["components"]["schemas"];

    let public_page_item = &schemas["Page_PublicPageProblem"]["properties"]["items"]["items"];
    for (schema, properties) in [
        ("ProblemListItem", schemas["ProblemListItem"].to_string()),
        ("ProblemSummary", schemas["ProblemSummary"].to_string()),
        ("PublicPageProblem", public_page_item.to_string()),
    ] {
        assert!(!properties.contains("images"), "{schema}");
        assert!(!properties.contains("imageAdding"), "{schema}");
    }
}

#[test]
fn removing_a_post_reads_no_body_takes_the_session_cookie_and_answers_with_a_redirect() {
    let document = document();
    for kind in ["problems", "solutions"] {
        let path = format!("/api/v1/{kind}/{{number}}/remove");
        let remove = &document["paths"][&path]["post"];

        // "Sí, eliminar" posts a form with no fields, so no body is read, as for leaving the site.
        assert!(remove["requestBody"].is_null(), "{kind}");
        // A logged-out browser is sent to log in, so the cookie is not required.
        assert_eq!(remove["security"], json!([{}, { "sessionCookie": [] }]));
        for status in ["303", "403", "404"] {
            assert!(remove["responses"][status].is_object(), "{kind}: {status}");
        }
    }
}

#[test]
fn every_read_of_a_post_counts_those_of_the_other_kind() {
    let document = document();
    let schemas = &document["components"]["schemas"];
    // The read of one Solution, as every list of them, takes the count from the summary.
    assert_eq!(
        schemas["Solution"]["allOf"][0]["$ref"],
        "#/components/schemas/SolutionSummary"
    );
    for (schema, count) in [
        ("Problem", "solutionCount"),
        ("ProblemSummary", "solutionCount"),
        ("SolutionSummary", "problemCount"),
    ] {
        let schema = &schemas[schema];
        assert_eq!(schema["properties"][count]["type"], "integer", "{schema}");
        assert_eq!(schema["properties"][count]["minimum"], 0, "{schema}");
        let required = schema["required"].as_array().unwrap();
        assert!(required.contains(&json!(count)), "{schema}");
    }
}

#[test]
fn every_card_of_a_post_counts_its_comments() {
    let document = document();
    for schema in ["ProblemSummary", "SolutionSummary"] {
        let schema = &document["components"]["schemas"][schema];
        let count = &schema["properties"]["commentCount"];
        assert_eq!(count["type"], "integer");
        assert_eq!(count["minimum"], 0);
        let required = schema["required"].as_array().unwrap();
        assert!(required.contains(&json!("commentCount")));
    }
}

#[test]
fn every_read_of_a_solution_names_the_first_problem_it_addresses_or_null() {
    let document = document();
    let schemas = &document["components"]["schemas"];
    let summary = &schemas["SolutionSummary"];
    let first = &summary["properties"]["firstProblem"]["oneOf"];

    assert_eq!(first[0]["$ref"], "#/components/schemas/FirstProblem");
    assert_eq!(first[1]["type"], "null");
    let required = summary["required"].as_array().unwrap();
    assert!(required.contains(&json!("firstProblem")));
    assert_eq!(
        schemas["FirstProblem"]["required"],
        json!(["number", "title", "slug"])
    );
}

#[test]
fn deleting_an_image_reads_no_body_takes_the_session_cookie_and_answers_with_a_redirect() {
    let document = document();
    for (kind, operation) in [
        ("problems", "deleteImage"),
        ("solutions", "deleteSolutionImage"),
    ] {
        let path = format!("/api/v1/{kind}/{{number}}/images/{{key}}/delete");
        let delete = &document["paths"][&path]["post"];

        assert_eq!(delete["operationId"], operation);
        // "Sí, eliminar" posts a form with no fields, so no body is read, as for removing.
        assert!(delete["requestBody"].is_null(), "{kind}");
        // A logged-out browser is sent to log in, so the cookie is not required.
        assert_eq!(delete["security"], json!([{}, { "sessionCookie": [] }]));
        let parameters: Vec<(&str, &str)> = delete["parameters"]
            .as_array()
            .unwrap()
            .iter()
            .map(|parameter| {
                (
                    parameter["name"].as_str().unwrap(),
                    parameter["in"].as_str().unwrap(),
                )
            })
            .collect();
        assert_eq!(parameters, [("number", "path"), ("key", "path")], "{kind}");
        for status in ["303", "403", "404", "500"] {
            assert!(delete["responses"][status].is_object(), "{kind}: {status}");
        }
    }
}

#[test]
fn the_list_takes_an_order_and_the_session_cookie_without_needing_one() {
    let document = document();
    let list = &document["paths"]["/api/v1/problems"]["get"];
    let order = list["parameters"]
        .as_array()
        .unwrap()
        .iter()
        .find(|parameter| parameter["name"] == "order")
        .unwrap();

    assert_eq!(order["in"], "query");
    assert_eq!(order["required"], false);
    assert_eq!(order["schema"]["enum"], json!(["newest", "votes"]));
    assert_eq!(list["security"], json!([{}, { "sessionCookie": [] }]));
    assert!(list["responses"]["400"].is_object());
}

#[test]
fn the_search_takes_its_words_a_page_and_the_session_cookie_without_needing_one() {
    let document = document();
    let search = &document["paths"]["/api/v1/problems/search"]["get"];
    let parameters: Vec<(&str, &str, bool, &str)> = search["parameters"]
        .as_array()
        .unwrap()
        .iter()
        .map(|parameter| {
            (
                parameter["name"].as_str().unwrap(),
                parameter["in"].as_str().unwrap(),
                parameter["required"].as_bool().unwrap(),
                parameter["schema"]["type"].as_str().unwrap(),
            )
        })
        .collect();

    assert_eq!(
        parameters,
        [
            ("q", "query", false, "string"),
            ("page", "query", false, "integer"),
            ("perPage", "query", false, "integer"),
        ]
    );
    assert_eq!(search["operationId"], "searchProblems");
    assert_eq!(search["security"], json!([{}, { "sessionCookie": [] }]));
    assert!(search["responses"]["400"].is_object());
    assert_eq!(
        search["responses"]["200"]["content"]["application/json"]["schema"]["$ref"],
        "#/components/schemas/ProblemSearchResults"
    );
}

#[test]
fn the_search_answers_the_lists_page_with_the_words_searched_and_whether_they_are_similar() {
    let document = document();
    let results = &document["components"]["schemas"]["ProblemSearchResults"]["allOf"];

    assert_eq!(
        results[0]["$ref"],
        "#/components/schemas/Page_ProblemListItem"
    );
    assert_eq!(results[1]["required"], json!(["query", "similar"]));
    assert_eq!(results[1]["properties"]["query"]["type"], "string");
    assert_eq!(results[1]["properties"]["similar"]["type"], "boolean");
}

#[test]
fn every_read_of_a_post_carries_its_votes_and_whether_the_reader_holds_one() {
    let document = document();
    let schemas = &document["components"]["schemas"];
    for schema in ["Problem", "ProblemSummary", "SolutionSummary"] {
        let required = schemas[schema]["required"].as_array().unwrap();

        assert_eq!(
            schemas[schema]["properties"]["votes"]["type"], "integer",
            "{schema}"
        );
        assert_eq!(
            schemas[schema]["properties"]["votes"]["minimum"], 0,
            "{schema}"
        );
        assert_eq!(
            schemas[schema]["properties"]["votedByMe"]["type"], "boolean",
            "{schema}"
        );
        assert!(required.contains(&json!("votes")), "{schema}");
        assert!(required.contains(&json!("votedByMe")), "{schema}");
    }
}

#[test]
fn every_read_of_a_problem_carries_who_posted_it_as_typed_and_folded_or_null() {
    let document = document();
    let schemas = &document["components"]["schemas"];
    for schema in ["Problem", "ProblemSummary"] {
        let posted_by = &schemas[schema]["properties"]["postedBy"]["oneOf"];

        assert_eq!(
            posted_by[0]["$ref"], "#/components/schemas/PostedBy",
            "{schema}"
        );
        assert_eq!(posted_by[1]["type"], "null", "{schema}");
        let required = schemas[schema]["required"].as_array().unwrap();
        assert!(required.contains(&json!("postedBy")), "{schema}");
    }
    assert_eq!(
        schemas["PostedBy"]["required"],
        json!(["username", "usernameFolded"])
    );
}

#[test]
fn the_read_of_one_problem_says_whether_the_reader_posted_it_and_when_it_was_edited() {
    let document = document();
    let problem = &document["components"]["schemas"]["Problem"];
    let required = problem["required"].as_array().unwrap();

    assert_eq!(problem["properties"]["postedByMe"]["type"], "boolean");
    assert_eq!(
        problem["properties"]["editedAt"]["type"],
        json!(["string", "null"])
    );
    assert_eq!(problem["properties"]["editedAt"]["format"], "date-time");
    assert!(required.contains(&json!("postedByMe")));
    assert!(required.contains(&json!("editedAt")));
}

#[test]
fn a_public_pages_reads_take_a_username_and_a_page_and_the_session_cookie_without_needing_one() {
    let document = document();
    for (list, schema) in [
        ("problems", "PublicPage"),
        ("solutions", "PublicPageSolutions"),
    ] {
        let path = format!("/api/v1/members/{{username}}/{list}");
        let read = &document["paths"][&path]["get"];
        let parameters: Vec<(&str, &str)> = read["parameters"]
            .as_array()
            .unwrap()
            .iter()
            .map(|parameter| {
                (
                    parameter["name"].as_str().unwrap(),
                    parameter["in"].as_str().unwrap(),
                )
            })
            .collect();

        assert_eq!(
            parameters,
            [
                ("username", "path"),
                ("page", "query"),
                ("perPage", "query")
            ],
            "{list}"
        );
        assert_eq!(read["security"], json!([{}, { "sessionCookie": [] }]));
        assert_eq!(
            read["responses"]["200"]["content"]["application/json"]["schema"]["$ref"],
            format!("#/components/schemas/{schema}")
        );
        assert!(read["responses"]["400"].is_object(), "{list}");
        assert!(read["responses"]["404"].is_object(), "{list}");
    }
}

#[test]
fn a_public_pages_solutions_carry_whose_they_are_the_count_of_problems_and_a_page_of_cards() {
    let document = document();
    let schemas = &document["components"]["schemas"];

    assert_eq!(
        schemas["PublicPageSolutions"]["required"],
        json!([
            "username",
            "usernameFolded",
            "avatarKey",
            "isMe",
            "anyHidden",
            "problemCount",
            "solutions"
        ])
    );
    let item = &schemas["Page_PublicPageSolution"]["properties"]["items"]["items"]["allOf"];
    assert_eq!(item[0]["$ref"], "#/components/schemas/SolutionSummary");
    assert_eq!(item[1]["required"], json!(["hidden"]));
}

#[test]
fn the_public_pages_read_carries_the_username_whose_it_is_whether_any_is_hidden_and_a_page() {
    let document = document();
    let schemas = &document["components"]["schemas"];
    let page = &schemas["PublicPage"];

    assert_eq!(
        page["required"],
        json!([
            "username",
            "usernameFolded",
            "avatarKey",
            "isMe",
            "anyHidden",
            "solutionCount",
            "problems"
        ])
    );
    assert_eq!(
        page["properties"]["avatarKey"]["type"],
        json!(["string", "null"])
    );
    assert_eq!(page["properties"]["isMe"]["type"], "boolean");
    assert_eq!(page["properties"]["anyHidden"]["type"], "boolean");
    let problems = &schemas["Page_PublicPageProblem"];
    assert_eq!(
        problems["required"],
        json!(["items", "page", "perPage", "total"])
    );
    let item = &problems["properties"]["items"]["items"]["allOf"];
    assert_eq!(item[0]["$ref"], "#/components/schemas/ProblemSummary");
    assert_eq!(item[1]["properties"]["hidden"]["type"], "boolean");
    assert_eq!(item[1]["required"], json!(["hidden"]));
}

#[test]
fn the_current_member_carries_their_avatar_whether_they_may_set_one_and_their_counts() {
    let document = document();
    let schemas = &document["components"]["schemas"];
    let member = &schemas["CurrentMember"];
    let required = member["required"].as_array().unwrap();

    assert!(required.contains(&json!("avatarKey")));
    assert!(required.contains(&json!("avatarSetting")));
    assert!(required.contains(&json!("solutionCount")));
    assert!(required.contains(&json!("commentCount")));
    assert_eq!(
        member["properties"]["avatarKey"]["type"],
        json!(["string", "null"])
    );
    assert_eq!(
        schemas["AvatarSetting"]["required"],
        json!(["refusal", "wait"])
    );
    let refusals = schemas["AvatarSettingRefusal"].to_string();
    for refusal in ["blocked", "siteWide", "perDay"] {
        assert!(refusals.contains(&format!("\"{refusal}\"")), "{refusal}");
    }
}

#[test]
fn setting_an_avatar_takes_a_multipart_file_and_the_session_cookie_and_answers_with_a_redirect() {
    let document = document();
    let set = &document["paths"]["/api/v1/me/avatar"]["post"];

    assert_eq!(
        set["requestBody"]["content"]["multipart/form-data"]["schema"],
        json!({ "$ref": "#/components/schemas/AvatarForm" })
    );
    // A logged-out browser is sent to log in, so the cookie is not required.
    assert_eq!(set["security"], json!([{}, { "sessionCookie": [] }]));
    for status in ["303", "400", "403", "500"] {
        assert!(set["responses"][status].is_object(), "{status}");
    }
    let form = &document["components"]["schemas"]["AvatarForm"];
    assert_eq!(form["required"], json!(["file"]));
    assert_eq!(
        form["properties"]["file"]["contentMediaType"],
        "application/octet-stream"
    );
}

#[test]
fn removing_an_avatar_reads_no_body_takes_the_session_cookie_and_answers_with_a_redirect() {
    let document = document();
    let remove = &document["paths"]["/api/v1/me/avatar/remove"]["post"];

    assert!(remove["requestBody"].is_null());
    assert_eq!(remove["security"], json!([{}, { "sessionCookie": [] }]));
    for status in ["303", "403", "500"] {
        assert!(remove["responses"][status].is_object(), "{status}");
    }
}

#[test]
fn an_avatars_address_answers_a_jpeg_its_304_or_a_404_with_no_cookie() {
    let document = document();
    let get = &document["paths"]["/api/v1/avatars/{file}"]["get"];

    // An Avatar has no hidden state, so the session decides nothing.
    assert!(get["security"].is_null());
    let parameters: Vec<(&str, &str)> = get["parameters"]
        .as_array()
        .unwrap()
        .iter()
        .map(|parameter| {
            (
                parameter["name"].as_str().unwrap(),
                parameter["in"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(parameters, [("file", "path"), ("If-None-Match", "header")]);
    let responses = &get["responses"];
    assert!(responses["200"]["content"]["image/jpeg"].is_object());
    for header in [
        "ETag",
        "Cache-Control",
        "X-Content-Type-Options",
        "Content-Security-Policy",
    ] {
        assert!(responses["200"]["headers"][header].is_object(), "{header}");
        assert!(responses["304"]["headers"][header].is_object(), "{header}");
    }
    for status in ["404", "500", "503"] {
        assert_eq!(
            responses[status]["content"]["application/problem+json"]["schema"],
            json!({ "$ref": "#/components/schemas/ProblemDetails" }),
            "{status}"
        );
    }
}

#[test]
fn the_current_member_carries_the_folded_username() {
    let document = document();
    let member = &document["components"]["schemas"]["CurrentMember"];

    assert_eq!(member["properties"]["usernameFolded"]["type"], "string");
    assert!(
        member["required"]
            .as_array()
            .unwrap()
            .contains(&json!("usernameFolded"))
    );
}

#[test]
fn cancelling_a_pending_login_takes_the_login_cookie_without_needing_one() {
    let document = document();
    let cancel = &document["paths"]["/api/v1/login/attempt/cancel"]["post"];

    assert_eq!(cancel["security"], json!([{}, { "loginCookie": [] }]));
    assert!(cancel["responses"]["303"].is_object());
    assert!(cancel["responses"]["404"].is_null());
}

#[test]
fn accepting_the_privacy_notice_takes_a_form_and_the_session_cookie_and_answers_with_a_redirect() {
    let document = document();
    let accept = &document["paths"]["/api/v1/me/consent"]["post"];

    assert_eq!(
        accept["requestBody"]["content"]["application/x-www-form-urlencoded"]["schema"]["$ref"],
        "#/components/schemas/ConsentForm"
    );
    // A logged-out browser is answered with a redirect too, so the cookie is not required.
    assert_eq!(accept["security"], json!([{}, { "sessionCookie": [] }]));
    assert!(accept["responses"]["303"].is_object());
    assert!(accept["responses"]["401"].is_null());
}

#[test]
fn leaving_the_site_takes_a_form_and_the_session_cookie_and_answers_with_a_redirect() {
    let document = document();
    let leave = &document["paths"]["/api/v1/me/leave"]["post"];

    assert_eq!(
        leave["requestBody"]["content"]["application/x-www-form-urlencoded"]["schema"]["$ref"],
        "#/components/schemas/LeaveForm"
    );
    // The box is optional: unticked, the Comments stay.
    let form = &document["components"]["schemas"]["LeaveForm"];
    assert!(form["properties"]["remove_comments"].is_object());
    assert!(form["required"].is_null());
    assert_eq!(leave["security"], json!([{}, { "sessionCookie": [] }]));
    assert!(leave["responses"]["303"].is_object());
    assert!(leave["responses"]["401"].is_null());
}

#[test]
fn the_login_attempt_says_whether_it_is_a_pending_login() {
    let document = document();
    let schemas = &document["components"]["schemas"];

    assert_eq!(
        schemas["LoginAttempt"]["properties"]["pendingLogin"]["$ref"],
        "#/components/schemas/PendingLogin"
    );
    assert_eq!(
        schemas["PendingLogin"]["enum"],
        json!(["none", "live", "expired"])
    );
}

#[test]
fn reading_the_login_attempt_declares_the_login_cookie_and_its_404() {
    let document = document();
    let attempt = &document["paths"]["/api/v1/login/attempt"]["get"];

    assert_eq!(attempt["security"], json!([{ "loginCookie": [] }]));
    assert_eq!(
        document["components"]["securitySchemes"]["loginCookie"],
        json!({
            "type": "apiKey",
            "in": "cookie",
            "name": api::LOGIN_COOKIE,
            "description": "The login attempt of one browser. The API sets it when it sends a \
                            Login code; a browser sends it by itself.",
        })
    );
    assert_eq!(
        attempt["responses"]["404"]["content"]["application/problem+json"]["schema"]["$ref"],
        "#/components/schemas/ProblemDetails"
    );
}

#[test]
fn posting_a_problem_takes_its_categories_repeated_and_its_tags_as_typed() {
    let document = document();
    let post = &document["paths"]["/api/v1/problems"]["post"];
    let form = &document["components"]["schemas"]["ProblemForm"];

    assert_eq!(
        post["requestBody"]["content"]["application/x-www-form-urlencoded"]["schema"],
        json!({ "$ref": "#/components/schemas/ProblemForm" })
    );
    // An array in a form body is, by OpenAPI's defaults, the field repeated once per value.
    assert_eq!(
        form["properties"]["category"],
        json!({
            "type": "array",
            "items": { "type": "string" },
            "description": form["properties"]["category"]["description"],
        })
    );
    assert_eq!(form["properties"]["tags"]["type"], "string");
    // A field the form leaves out is read as empty, so none is required.
    assert!(form["required"].is_null(), "{form}");
    for status in ["303", "400", "403"] {
        assert!(post["responses"][status].is_object(), "{status}");
    }
}

#[test]
fn the_categories_are_read_by_anyone_each_with_its_slug_and_name() {
    let document = document();
    let read = &document["paths"]["/api/v1/problems/categories"]["get"];

    assert_eq!(read["operationId"], "listCategories");
    assert!(read["security"].is_null(), "{read}");
    assert_eq!(
        read["responses"]["200"]["content"]["application/json"]["schema"],
        json!({ "type": "array", "items": { "$ref": "#/components/schemas/Category" } })
    );
    assert_eq!(
        document["components"]["schemas"]["Category"]["required"],
        json!(["slug", "name"])
    );
}

#[test]
fn the_read_of_one_problem_carries_its_categories_and_its_tags() {
    let document = document();
    let problem = &document["components"]["schemas"]["Problem"];
    let required = problem["required"].as_array().unwrap();

    assert_eq!(
        problem["properties"]["categories"]["items"],
        json!({ "$ref": "#/components/schemas/Category" })
    );
    assert_eq!(
        problem["properties"]["tags"]["items"],
        json!({ "type": "string" })
    );
    assert!(required.contains(&json!("categories")));
    assert!(required.contains(&json!("tags")));
}

#[test]
fn the_list_and_the_search_carry_categories_and_the_public_page_neither_field() {
    let document = document();
    let schemas = &document["components"]["schemas"];
    let list_item = schemas["ProblemListItem"].to_string();
    let public_page_item =
        schemas["Page_PublicPageProblem"]["properties"]["items"]["items"].to_string();

    assert!(list_item.contains("\"categories\""), "{list_item}");
    assert!(!list_item.contains("\"tags\""), "{list_item}");
    assert_eq!(
        schemas["ProblemSearchResults"]["allOf"][0]["$ref"],
        "#/components/schemas/Page_ProblemListItem"
    );
    for field in ["categories", "tags"] {
        assert!(
            !schemas["ProblemSummary"]
                .to_string()
                .contains(&format!("\"{field}\"")),
            "{field}"
        );
        assert!(
            !public_page_item.contains(&format!("\"{field}\"")),
            "{field}"
        );
    }
}

#[test]
fn the_list_narrows_by_a_category_and_a_tag_and_says_which_or_answers_404() {
    let document = document();
    let list = &document["paths"]["/api/v1/problems"]["get"];
    let parameters: Vec<(&str, &str, bool, &str)> = list["parameters"]
        .as_array()
        .unwrap()
        .iter()
        .map(|parameter| {
            (
                parameter["name"].as_str().unwrap(),
                parameter["in"].as_str().unwrap(),
                parameter["required"].as_bool().unwrap(),
                parameter["schema"]["type"].as_str().unwrap_or_default(),
            )
        })
        .filter(|(name, ..)| ["category", "tag"].contains(name))
        .collect();

    assert_eq!(
        parameters,
        [
            ("category", "query", false, "string"),
            ("tag", "query", false, "string"),
        ]
    );
    assert_eq!(
        list["responses"]["200"]["content"]["application/json"]["schema"]["$ref"],
        "#/components/schemas/ProblemList"
    );
    assert!(list["responses"]["404"].is_object());
    let answer = &document["components"]["schemas"]["ProblemList"];
    assert_eq!(
        answer["allOf"][0]["$ref"],
        "#/components/schemas/Page_ProblemListItem"
    );
    let narrowed_by = &answer["allOf"][1];
    assert_eq!(
        narrowed_by["properties"]["category"]["oneOf"][0]["$ref"],
        "#/components/schemas/Category"
    );
    assert_eq!(
        narrowed_by["properties"]["tag"]["type"],
        json!(["string", "null"])
    );
    assert_eq!(narrowed_by["required"], json!(["category", "tag"]));
}

#[test]
fn the_popular_tags_are_read_by_anyone_as_their_display_forms() {
    let document = document();
    let read = &document["paths"]["/api/v1/problems/tags/popular"]["get"];

    assert_eq!(read["operationId"], "listPopularTags");
    assert!(read["security"].is_null(), "{read}");
    assert_eq!(
        read["responses"]["200"]["content"]["application/json"]["schema"],
        json!({ "type": "array", "items": { "type": "string" } })
    );
}

#[test]
fn the_sitemap_read_carries_the_problems_and_the_slugs_of_the_categories_holding_one() {
    let document = document();
    let read = &document["paths"]["/api/v1/problems/sitemap"]["get"];
    let sitemap = &document["components"]["schemas"]["ProblemSitemap"];

    assert_eq!(read["operationId"], "readProblemSitemap");
    assert_eq!(
        read["responses"]["200"]["content"]["application/json"]["schema"]["$ref"],
        "#/components/schemas/ProblemSitemap"
    );
    assert_eq!(
        sitemap["properties"]["problems"]["items"]["$ref"],
        "#/components/schemas/ProblemSitemapEntry"
    );
    assert_eq!(sitemap["properties"]["categories"]["type"], "array");
    assert_eq!(
        sitemap["properties"]["categories"]["items"],
        json!({ "type": "string" })
    );
    assert_eq!(sitemap["required"], json!(["problems", "categories"]));
}

#[test]
fn the_list_of_solutions_takes_a_page_an_order_a_category_and_a_tag_and_reads_who_asks() {
    let document = document();
    let list = &document["paths"]["/api/v1/solutions"]["get"];
    let parameters: Vec<(&str, &str, bool, &str)> = list["parameters"]
        .as_array()
        .unwrap()
        .iter()
        .map(|parameter| {
            (
                parameter["name"].as_str().unwrap(),
                parameter["in"].as_str().unwrap(),
                parameter["required"].as_bool().unwrap(),
                parameter["schema"]["type"].as_str().unwrap(),
            )
        })
        .collect();

    assert_eq!(
        parameters,
        [
            ("page", "query", false, "integer"),
            ("perPage", "query", false, "integer"),
            ("order", "query", false, "string"),
            ("category", "query", false, "string"),
            ("tag", "query", false, "string"),
        ]
    );
    // The same two as the list of Problems takes, by the same names.
    assert_eq!(
        list["parameters"][2],
        document["paths"]["/api/v1/problems"]["get"]["parameters"][2]
    );
    assert_eq!(
        list["parameters"][2]["schema"]["enum"],
        json!(["newest", "votes"])
    );
    assert_eq!(list["operationId"], "listSolutions");
    // The session changes `votedByMe` alone: no Hidden Solution is listed for its poster.
    assert_eq!(list["security"], json!([{}, { "sessionCookie": [] }]));
    assert!(list["responses"]["400"].is_object());
    assert!(list["responses"]["404"].is_object());
    assert_eq!(
        list["responses"]["200"]["content"]["application/json"]["schema"]["$ref"],
        "#/components/schemas/SolutionList"
    );
}

#[test]
fn the_list_of_solutions_answers_a_page_of_cards_and_the_category_and_the_tag_that_narrowed_it() {
    let document = document();
    let answer = &document["components"]["schemas"]["SolutionList"]["allOf"];

    assert_eq!(
        answer[0]["$ref"],
        "#/components/schemas/Page_SolutionSummary"
    );
    assert_eq!(
        answer[1]["properties"]["category"]["oneOf"][0]["$ref"],
        "#/components/schemas/Category"
    );
    assert_eq!(
        answer[1]["properties"]["tag"]["type"],
        json!(["string", "null"])
    );
    assert_eq!(answer[1]["required"], json!(["category", "tag"]));
}

#[test]
fn the_search_for_solutions_takes_its_words_and_a_page_and_reads_who_asks() {
    let document = document();
    let search = &document["paths"]["/api/v1/solutions/search"]["get"];
    let parameters: Vec<(&str, &str, bool, &str)> = search["parameters"]
        .as_array()
        .unwrap()
        .iter()
        .map(|parameter| {
            (
                parameter["name"].as_str().unwrap(),
                parameter["in"].as_str().unwrap(),
                parameter["required"].as_bool().unwrap(),
                parameter["schema"]["type"].as_str().unwrap(),
            )
        })
        .collect();

    assert_eq!(
        parameters,
        [
            ("q", "query", false, "string"),
            ("page", "query", false, "integer"),
            ("perPage", "query", false, "integer"),
        ]
    );
    assert_eq!(search["operationId"], "searchSolutions");
    // The session changes `votedByMe` alone: no Hidden Solution is found by its poster.
    assert_eq!(search["security"], json!([{}, { "sessionCookie": [] }]));
    assert!(search["responses"]["400"].is_object());
    assert_eq!(
        search["responses"]["200"]["content"]["application/json"]["schema"]["$ref"],
        "#/components/schemas/SolutionSearchResults"
    );
}

#[test]
fn the_search_for_solutions_answers_a_page_of_cards_with_the_count_the_words_and_whether_similar() {
    let document = document();
    let schemas = &document["components"]["schemas"];
    let results = &schemas["SolutionSearchResults"]["allOf"];

    assert_eq!(
        results[0]["$ref"],
        "#/components/schemas/Page_SolutionSummary"
    );
    assert_eq!(results[1]["required"], json!(["query", "similar"]));
    assert_eq!(results[1]["properties"]["query"]["type"], "string");
    assert_eq!(results[1]["properties"]["similar"]["type"], "boolean");
    let page = &schemas["Page_SolutionSummary"];
    assert_eq!(
        page["required"],
        json!(["items", "page", "perPage", "total"])
    );
    // The card of a Public page, without `hidden`: no Hidden Solution is ever found.
    assert_eq!(
        page["properties"]["items"]["items"]["required"],
        json!([
            "id",
            "number",
            "name",
            "slug",
            "excerpt",
            "repository",
            "whereToUse",
            "postedBy",
            "votes",
            "votedByMe",
            "problemCount",
            "firstProblem",
            "commentCount",
            "categories",
            "tags",
            "createdAt",
            "updatedAt"
        ])
    );
    let filing = &schemas["SolutionSummary"]["properties"];
    assert_eq!(
        filing["categories"]["items"]["$ref"],
        "#/components/schemas/Category"
    );
    assert_eq!(filing["tags"]["items"]["type"], "string");
}

#[test]
fn the_categories_holding_a_solution_are_read_by_anyone_as_every_category_is() {
    let document = document();
    let read = &document["paths"]["/api/v1/solutions/categories"]["get"];

    assert_eq!(read["operationId"], "listSolutionCategories");
    assert!(read["security"].is_null(), "{read}");
    assert_eq!(
        read["responses"]["200"]["content"]["application/json"]["schema"],
        json!({ "type": "array", "items": { "$ref": "#/components/schemas/Category" } })
    );
}

#[test]
fn the_solutions_sitemap_read_carries_each_ones_address_and_the_categories_holding_one() {
    let document = document();
    let read = &document["paths"]["/api/v1/solutions/sitemap"]["get"];
    let schemas = &document["components"]["schemas"];

    assert_eq!(read["operationId"], "readSolutionSitemap");
    assert_eq!(
        read["responses"]["200"]["content"]["application/json"]["schema"]["$ref"],
        "#/components/schemas/SolutionSitemap"
    );
    assert_eq!(
        schemas["SolutionSitemap"]["required"],
        json!(["solutions", "categories"])
    );
    assert_eq!(
        schemas["SolutionSitemap"]["properties"]["categories"]["items"],
        json!({ "type": "string" })
    );
    assert_eq!(
        schemas["SolutionSitemap"]["properties"]["solutions"]["items"]["$ref"],
        "#/components/schemas/SolutionSitemapEntry"
    );
    assert_eq!(
        schemas["SolutionSitemapEntry"]["required"],
        json!(["number", "slug", "updatedAt"])
    );
}

#[test]
fn the_thread_of_a_post_of_each_kind_is_read_by_page_without_needing_a_member() {
    let document = document();
    let schemas = &document["components"]["schemas"];

    for (posts, operation) in [
        ("problems", "readProblemThread"),
        ("solutions", "readSolutionThread"),
    ] {
        let read = &document["paths"][format!("/api/v1/{posts}/{{number}}/comments")]["get"];
        assert_eq!(read["operationId"], operation);
        assert_eq!(read["security"], json!([{}, { "sessionCookie": [] }]));
        let parameters = read["parameters"].as_array().unwrap().iter();
        let names: Vec<_> = parameters.map(|parameter| &parameter["name"]).collect();
        assert_eq!(names, ["number", "page", "orden"]);
        assert_eq!(
            read["responses"]["200"]["content"]["application/json"]["schema"]["$ref"],
            "#/components/schemas/ThreadPage"
        );
    }
    assert_eq!(
        schemas["ThreadPage"]["required"],
        json!([
            "comments",
            "order",
            "page",
            "totalPages",
            "commentCount",
            "commenting"
        ])
    );
    assert_eq!(
        schemas["ThreadOrder"]["enum"],
        json!(["votos", "recientes"])
    );
    assert_eq!(
        schemas["CommentingState"]["required"],
        json!(["refusal", "wait"])
    );
    // Not the cap by the minute, which only sending one meets.
    assert_eq!(
        schemas["CommentingRefusal"]["enum"],
        json!([
            "consentNotCurrent",
            "blocked",
            "siteWide",
            "firstDay",
            "perDay"
        ])
    );
    assert_eq!(
        schemas["Comment"]["required"],
        json!([
            "number",
            "postedBy",
            "avatarKey",
            "byThePoster",
            "postedByMe",
            "writtenAt",
            "editedAt",
            "hidden",
            "votes",
            "votedByMe",
            "text"
        ])
    );
    // Null, not 0, where the site shows no count.
    assert_eq!(
        schemas["Comment"]["properties"]["votes"]["type"],
        json!(["integer", "null"])
    );
    assert_eq!(
        schemas["ThreadComment"]["allOf"][1]["required"],
        json!(["takesReplies", "replies"])
    );
    assert_eq!(
        schemas["RemovedComment"]["required"],
        json!(["number", "takesReplies", "replies"])
    );
    assert_eq!(
        schemas["UnavailableComment"]["required"],
        json!(["number", "replies"])
    );
    let places = schemas["ThreadPlace"]["oneOf"].as_array().unwrap().iter();
    let places: Vec<_> = places
        .map(|place| {
            let [held, tag] = [0, 1].map(|part| &place["allOf"][part]);
            (&held["$ref"], &tag["properties"]["kind"]["enum"][0])
        })
        .collect();
    assert_eq!(places.len(), 3);
    for ((held, kind), (schema, name)) in places.into_iter().zip([
        ("ThreadComment", "comment"),
        ("RemovedComment", "removed"),
        ("UnavailableComment", "unavailable"),
    ]) {
        assert_eq!(*held, format!("#/components/schemas/{schema}"));
        assert_eq!(kind, name);
    }
    let pieces = schemas["TextPiece"]["oneOf"].as_array().unwrap().iter();
    let kinds: Vec<_> = pieces
        .map(|piece| &piece["properties"]["kind"]["enum"][0])
        .collect();
    assert_eq!(kinds, ["plain", "link"]);
}

#[test]
fn one_comment_is_read_by_its_number_without_needing_a_member() {
    let document = document();
    let schemas = &document["components"]["schemas"];
    let read = &document["paths"]["/api/v1/comments/{number}"]["get"];

    assert_eq!(read["operationId"], "readComment");
    assert_eq!(read["security"], json!([{}, { "sessionCookie": [] }]));
    assert_eq!(
        read["responses"]["200"]["content"]["application/json"]["schema"]["$ref"],
        "#/components/schemas/SingleComment"
    );
    assert_eq!(
        schemas["SingleComment"]["required"],
        json!(["post", "page", "storedVotes", "text"])
    );
    assert_eq!(
        schemas["CommentedPost"]["required"],
        json!(["kind", "number", "slug"])
    );
    assert_eq!(schemas["PostKind"]["enum"], json!(["problem", "solution"]));
}

#[test]
fn a_members_own_comments_are_read_with_the_session_cookie_a_page_or_one_at_a_time() {
    let document = document();
    let schemas = &document["components"]["schemas"];
    for (path, operation, answer) in [
        ("/api/v1/me/comments", "readOwnComments", "Page_OwnComment"),
        (
            "/api/v1/me/comments/{number}",
            "readOwnComment",
            "OwnCommentToRemove",
        ),
    ] {
        let read = &document["paths"][path]["get"];
        assert_eq!(read["operationId"], operation);
        assert_eq!(read["security"], json!([{ "sessionCookie": [] }]));
        assert_eq!(
            read["responses"]["200"]["content"]["application/json"]["schema"]["$ref"],
            format!("#/components/schemas/{answer}")
        );
    }
    assert_eq!(
        schemas["OwnComment"]["required"],
        json!([
            "number",
            "post",
            "writtenAt",
            "hidden",
            "replyCount",
            "text"
        ])
    );
    let to_remove = &schemas["OwnCommentToRemove"]["allOf"];
    assert_eq!(to_remove[0]["$ref"], "#/components/schemas/OwnComment");
    assert_eq!(to_remove[1]["required"], json!(["storedVotes"]));
    let post = &schemas["OwnCommentPost"]["allOf"];
    assert_eq!(post[0]["$ref"], "#/components/schemas/CommentedPost");
    assert_eq!(post[1]["required"], json!(["title", "hidden"]));
}

/// The codes `schema` can be, those of the enums nested in it included, each as often as it is
/// stated.
fn codes(document: &Value, schema: &Value) -> Vec<String> {
    if let Some(reference) = schema["$ref"].as_str() {
        let nested = document.pointer(reference.trim_start_matches('#'));
        return codes(document, nested.expect("a $ref names a schema"));
    }
    if let Some(nested) = schema["oneOf"].as_array() {
        return nested
            .iter()
            .flat_map(|schema| codes(document, schema))
            .collect();
    }
    let stated = schema["enum"].as_array().expect("a set holds only enums");
    stated
        .iter()
        .map(|code| code.as_str().expect("a code is a string").to_owned())
        .collect()
}

/// Every set of outcome codes a page of the site can receive, by the name of its schema, which
/// ends in `PageError` or `PageNotice` (ADR 0028).
fn page_sets(document: &Value) -> Vec<(String, Vec<String>)> {
    let schemas = document["components"]["schemas"].as_object().unwrap();
    schemas
        .iter()
        .filter(|(name, _)| name.ends_with("PageError") || name.ends_with("PageNotice"))
        .map(|(name, schema)| (name.clone(), codes(document, schema)))
        .collect()
}

/// The codes `stated` holds more than once.
fn repeated(mut stated: Vec<String>) -> Vec<String> {
    stated.sort_unstable();
    let mut repeated: Vec<String> = stated
        .windows(2)
        .filter(|pair| pair[0] == pair[1])
        .map(|pair| pair[0].clone())
        .collect();
    repeated.dedup();
    repeated
}

#[test]
fn no_outcome_code_is_stated_twice_within_one_pages_set() {
    let sets = page_sets(&document());

    assert!(!sets.is_empty());
    for (page, stated) in sets {
        assert_eq!(repeated(stated), [""; 0], "{page}");
    }
}

#[test]
fn a_code_two_nested_enums_state_is_found_as_repeated() {
    let document = json!({ "components": { "schemas": {
        "SomePageError": { "oneOf": [
            { "$ref": "#/components/schemas/TextCode" },
            { "$ref": "#/components/schemas/CapCode" },
        ] },
        "TextCode": { "type": "string", "enum": ["titulo", "limite"] },
        "CapCode": { "type": "string", "enum": ["limite"] },
    } } });

    let sets = page_sets(&document);

    assert_eq!(sets.len(), 1);
    assert_eq!(repeated(sets[0].1.clone()), ["limite"]);
}

#[test]
fn the_profile_pages_outcome_codes_are_in_the_contract() {
    let sets = page_sets(&document());
    let set = |name: &str| {
        let (_, codes) = sets.iter().find(|(set, _)| set == name).unwrap();
        codes.clone()
    };

    assert_eq!(
        set("ProfilePageError"),
        [
            "pesada",
            "ilegible",
            "ocupado",
            "bloqueado",
            "limite-sitio",
            "limite-diario"
        ]
    );
    assert_eq!(set("ProfilePageNotice"), ["foto-guardada"]);
}

#[test]
fn the_outcome_codes_of_logging_in_and_of_consent_are_in_the_contract() {
    let sets = page_sets(&document());
    let set = |name: &str| {
        let (_, codes) = sets.iter().find(|(set, _)| set == name).unwrap();
        codes.clone()
    };

    assert_eq!(
        set("LoginPageError"),
        ["correo", "limite", "cerrado", "caducado"]
    );
    assert_eq!(
        set("LoginCodePageError"),
        ["navegador", "formato", "incorrecto", "caducado"]
    );
    assert_eq!(set("LoginCodePageNotice"), ["reenviado"]);
    assert_eq!(
        set("UsernamePageError"),
        [
            "corto",
            "largo",
            "espacios",
            "caracteres",
            "inicio",
            "final",
            "ocupado",
            "casillas"
        ]
    );
    assert_eq!(set("ConsentPageError"), ["casilla"]);
}

#[test]
fn the_posting_and_edit_pages_share_their_codes_but_the_posting_caps() {
    let sets = page_sets(&document());
    let set = |name: &str| {
        let (_, codes) = sets.iter().find(|(set, _)| set == name).unwrap();
        codes.clone()
    };
    let shared = [
        "titulo",
        "titulo-largo",
        "descripcion",
        "descripcion-larga",
        "lugar-largo",
        "categoria",
        "categorias-demasiadas",
        "categoria-otro",
        "etiqueta-forma",
        "etiqueta-no-disponible",
        "etiquetas-demasiadas",
        "limite-etiquetas",
        "bloqueado",
        "duplicado",
    ];
    let posting_caps = [
        "limite-sitio",
        "limite-minuto",
        "limite-primer-dia",
        "limite-diario",
    ];

    assert_eq!(set("ProblemEditPageError"), shared);
    assert_eq!(
        set("PostingPageError"),
        [shared.as_slice(), &posting_caps].concat()
    );
}

#[test]
fn the_home_page_and_the_lists_are_told_of_a_refused_vote_and_the_home_page_of_what_was_done() {
    let sets = page_sets(&document());
    let set = |name: &str| {
        let (_, codes) = sets.iter().find(|(set, _)| set == name).unwrap();
        codes.clone()
    };

    assert_eq!(set("HomePageError"), ["voto-bloqueado"]);
    assert_eq!(set("PostListPageError"), ["voto-bloqueado"]);
    assert_eq!(
        set("HomePageNotice"),
        [
            "bienvenida",
            "existente",
            "despedida",
            "problema-eliminado",
            "solucion-eliminada"
        ]
    );
}

#[test]
fn the_image_and_report_forms_outcome_codes_are_in_the_contract() {
    let sets = page_sets(&document());
    let set = |name: &str| {
        let (_, codes) = sets.iter().find(|(set, _)| set == name).unwrap();
        codes.clone()
    };

    assert_eq!(
        set("ImagePageError"),
        [
            "descripcion-larga",
            "pesada",
            "ilegible",
            "ocupado",
            "limite-sitio",
            "limite-primer-dia",
            "limite-diario"
        ]
    );
    assert_eq!(
        set("ReportPageError"),
        ["motivo", "largo", "correo", "limite"]
    );
}

/// The group of codes about **Comments**, which the sets of the pages of both kinds nest.
const COMMENT_ERRORS: [&str; 12] = [
    "comentario-bloqueado",
    "comentario-vacio",
    "comentario-largo",
    "comentario-publicacion-oculta",
    "comentario-no-disponible",
    "comentario-repetido",
    "respuestas-completas",
    "limite-comentarios-sitio",
    "limite-comentarios-minuto",
    "limite-comentarios-primer-dia",
    "limite-comentarios-diario",
    "voto-comentario-bloqueado",
];
const COMMENT_NOTICES: [&str; 4] = [
    "comentario-publicado",
    "respuesta-publicada",
    "comentario-editado",
    "comentario-eliminado",
];

#[test]
fn a_members_list_of_their_comments_has_a_set_of_its_own() {
    let sets = page_sets(&document());
    let (_, codes) = sets
        .iter()
        .find(|(set, _)| set == "OwnCommentsPageNotice")
        .unwrap();

    assert_eq!(*codes, ["comentario-eliminado"]);
}

#[test]
fn the_edit_page_of_a_comment_has_a_set_of_its_own() {
    let sets = page_sets(&document());
    let (_, codes) = sets
        .iter()
        .find(|(set, _)| set == "CommentEditPageError")
        .unwrap();

    assert_eq!(
        *codes,
        [
            "comentario-bloqueado",
            "comentario-publicacion-oculta",
            "comentario-oculto",
            "comentario-vacio",
            "comentario-largo"
        ]
    );
}

#[test]
fn a_problems_page_is_told_of_every_block_in_one_set_and_of_what_was_done_in_another() {
    let sets = page_sets(&document());
    let set = |name: &str| {
        let (_, codes) = sets.iter().find(|(set, _)| set == name).unwrap();
        codes.clone()
    };

    let proposing = [
        "bloqueado",
        "repositorio-otro-sitio",
        "limite-comprobaciones",
        "repositorio-no-encontrado",
        "repositorio-sin-respuesta",
        "repositorio-vencido",
        "solucion-no-disponible",
        "ya-atiende",
        "limite-enlazar-minuto",
        "limite-enlazar-primer-dia",
        "limite-enlazar-diario",
        "limite-sitio",
        "limite-minuto",
        "limite-primer-dia",
        "limite-diario",
    ];
    let other_blocks = [
        "voto-bloqueado",
        "desenlazar-no-disponible",
        "desenlazar-ajena",
        "desenlazar-ultima",
        "edicion-oculto",
    ];
    assert_eq!(
        set("ProblemPageError"),
        [proposing.as_slice(), &other_blocks, &COMMENT_ERRORS].concat()
    );
    let of_the_problem = [
        "publicado",
        "editado",
        "reporte",
        "foto-agregada",
        "foto-eliminada",
        "solucion-publicada",
        "solucion-enlazada",
        "solucion-desenlazada",
    ];
    assert_eq!(
        set("ProblemPageNotice"),
        [of_the_problem.as_slice(), &COMMENT_NOTICES].concat()
    );
}

#[test]
fn a_solutions_page_is_told_of_every_block_in_one_set_and_of_what_was_done_in_another() {
    let sets = page_sets(&document());
    let set = |name: &str| {
        let (_, codes) = sets.iter().find(|(set, _)| set == name).unwrap();
        codes.clone()
    };

    let other_blocks = [
        "problema",
        "problema-no-disponible",
        "bloqueado",
        "ya-atiende",
        "limite-enlazar-minuto",
        "limite-enlazar-primer-dia",
        "limite-enlazar-diario",
        "voto-bloqueado",
        "edicion-oculto",
    ];
    assert_eq!(
        set("SolutionPageError"),
        [other_blocks.as_slice(), &COMMENT_ERRORS].concat()
    );
    let of_the_solution = [
        "reporte",
        "editado",
        "solucion-publicada",
        "solucion-y-problema-publicados",
        "imagen-agregada",
        "imagen-eliminada",
        "solucion-enlazada",
    ];
    assert_eq!(
        set("SolutionPageNotice"),
        [of_the_solution.as_slice(), &COMMENT_NOTICES].concat()
    );
}

#[test]
fn proposing_a_solution_and_editing_one_share_the_codes_of_the_form_but_the_block() {
    let sets = page_sets(&document());
    let set = |name: &str| {
        let (_, codes) = sets.iter().find(|(set, _)| set == name).unwrap();
        codes.clone()
    };
    let shared = [
        "nombre",
        "nombre-largo",
        "descripcion",
        "descripcion-larga",
        "uso-espacios",
        "uso-https",
        "uso-credenciales",
        "uso-ip",
        "uso-dominio",
        "uso-largo",
        "categoria",
        "categorias-demasiadas",
        "categoria-otro",
        "etiqueta-forma",
        "etiqueta-no-disponible",
        "etiquetas-demasiadas",
        "limite-etiquetas",
    ];

    assert_eq!(set("ProposalPageError"), shared);
    assert_eq!(
        set("SolutionEditPageError"),
        [shared.as_slice(), &["bloqueado"]].concat()
    );
}

#[test]
fn posting_a_solution_from_its_repository_states_the_codes_of_a_new_problem_in_full() {
    let document = document();
    let sets = page_sets(&document);
    let set = |name: &str| {
        let (_, codes) = sets.iter().find(|(set, _)| set == name).unwrap();
        codes.clone()
    };
    let new_problem = [
        "problema-doble",
        "problema-titulo",
        "problema-titulo-largo",
        "problema-descripcion",
        "problema-descripcion-larga",
        "problema-lugar-largo",
        "problema-duplicado",
        "problema-limite-sitio",
        "problema-limite-minuto",
        "problema-limite-primer-dia",
        "problema-limite-diario",
    ];

    assert_eq!(
        set("SolutionPostingPageError"),
        [
            "bloqueado",
            "repositorio-otro-sitio",
            "limite-comprobaciones",
            "repositorio-no-encontrado",
            "repositorio-sin-respuesta",
            "repositorio-vencido",
            "solucion-no-disponible",
            "limite-sitio",
            "limite-minuto",
            "limite-primer-dia",
            "limite-diario",
        ]
    );
    let schemas = &document["components"]["schemas"];
    assert_eq!(codes(&document, &schemas["NewProblemCode"]), new_problem);
    assert_eq!(
        set("SolutionPostingFormPageError"),
        [
            codes(&document, &schemas["SolutionFieldsCode"]),
            ["problema", "problema-no-disponible"]
                .map(str::to_owned)
                .to_vec(),
            new_problem.map(str::to_owned).to_vec(),
        ]
        .concat()
    );
}
