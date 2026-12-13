//! The items tests, and their tables: Lula's account fetched twice, a party account Lula and Flávio
//! both declared, posts, the texts of ads 11 and 12, a term of ad 11, and ad 12 mentioning Flávio.
//!
//! # What this file does, function by function
//!
//! 1. [`write_item_tables`]: those tables, in a test's data folder.
//!    1. [`write_accounts_and_posts`]: the usernames, their fetches and the [`POSTS`].
//!       1. [`write_accounts`]: the usernames and fetches.
//!          - [`declared`]: a username a candidate declared.
//!          - [`fetch`]: one fetch of an account.
//!       2. [`dated_post`]: a post of an account, in a sample, on a day.
//!    2. [`write_ad_texts_and_elements`]: the ads' texts, term and theme.
//! 2. [`write_empty_tables_of_step_12d`]: the tables `main`'s tests don't write, empty.
//! 3. [`flavio_mention`]: ad 12 names Flávio and is Lula's own.
//! 4. [`worker_terms`]: the theme list of the test (`trabalhador`).
//! 5. [`item_summaries`]: a file's items as (kind, id, text position), for the tests.

use tables::engine::{CandidateMention, ElementKind, ItemElement, ItemKind};
use tables::instagram::{InstagramAccount, InstagramAccountOutcome, InstagramPost};
use tables::meta::{AdDeliveryByRegion, AdDemographic};
use tables::tse::{CampaignExpense, InstagramUsername, UsernameSource};

use super::*;

/// `lulaoficial` (fetched in round 1, then again in round 2), `partido` (Lula's and Flávio's), their
/// posts, and the ads' texts (ad 11's "Vote 13" twice; ad 12's is a post's caption too).
pub(super) fn write_item_tables(root: &Path) {
    write_accounts_and_posts(root);
    write_ad_texts_and_elements(root);
}

/// The usernames, the fetches (Lula's in two samples) and the posts (post 1 in both samples).
fn write_accounts_and_posts(root: &Path) {
    write_accounts(root);
    let posts = POSTS.map(|(post, sample, day_and_caption)| dated_post(post, sample, day_and_caption));
    write_rows(root, YEAR, &posts);
}

/// The usernames Lula and Flávio declared, and their fetches.
fn write_accounts(root: &Path) {
    write_rows(
        root,
        YEAR,
        &[
            declared(LULA, "lulaoficial"),
            declared(LULA, "partido"),
            declared(FLAVIO, "partido"),
        ],
    );
    let fetches = [
        fetch("lulaoficial", "round_1", "2026-10-05"),
        fetch("lulaoficial", "round_2", "2026-10-26"),
        fetch("partido", "round_2", "2026-10-26"),
    ];
    write_rows(root, YEAR, &fetches);
}

/// The texts of ads 11 and 12, and ad 11's term and theme.
fn write_ad_texts_and_elements(root: &Path) {
    let texts = [
        crate::tests::ad_text(11, "Trabalhador!"),
        crate::tests::ad_text(11, "Vote 13"),
        crate::tests::ad_text(11, "Vote 13"),
        crate::tests::ad_text(12, "Trabalhador!"),
    ];
    write_rows(root, YEAR, &texts);
    let term = ItemElement {
        item_kind: ItemKind::PoliticalAd,
        item_id: 11,
        element_kind: ElementKind::Term,
        element: "trabalhador".into(),
        occurrences: 1,
    };
    write_rows(root, YEAR, &[term, super::money_tables::workers_theme_of_ad_11()]);
}

/// The posts: (post id, username), sample, (day, caption).
type PostFacts = (
    (u64, &'static str),
    &'static str,
    (&'static str, Option<&'static str>),
);

/// Post 1 is in both of Lula's fetches; posts 3 and 5 are outside the timeline; post 4 is of the shared
/// account.
const POSTS: [PostFacts; 6] = [
    (
        (2, "lulaoficial"),
        "round_2",
        ("2026-09-12", Some("Hoje em Recife")),
    ),
    (
        (1, "lulaoficial"),
        "round_1",
        ("2026-09-12", Some("versão antiga")),
    ),
    (
        (1, "lulaoficial"),
        "round_2",
        ("2026-09-01", Some("Trabalhador!")),
    ),
    ((3, "lulaoficial"), "round_2", ("2026-10-25", None)),
    ((4, "partido"), "round_2", ("2026-09-05", Some("do partido"))),
    (
        (5, "lulaoficial"),
        "round_2",
        ("2025-12-31", Some("Feliz ano novo")),
    ),
];

/// `candidate_id` declared `username` on their TSE page.
fn declared(candidate_id: u64, username: &str) -> InstagramUsername {
    InstagramUsername {
        candidate_id,
        state_abbreviation: "BR".into(),
        username: username.into(),
        source: UsernameSource::Link,
        declared_link_order: 1,
    }
}

/// `username` fetched in `sample` on `fetched_date`, with 1,000 followers.
fn fetch(username: &str, sample: &str, fetched_date: &str) -> InstagramAccount {
    InstagramAccount {
        username: username.into(),
        sample: sample.into(),
        outcome: InstagramAccountOutcome::Fetched,
        instagram_user_id: Some(1),
        profile_name: None,
        followers_count: Some(1000),
        follows_count: Some(1),
        media_count: Some(1),
        posts_fetched: 1,
        fetched_date: fetched_date.into(),
    }
}

/// Post `post_id` of `username`, in `sample`, uploaded at noon on `day`, a reel with that caption.
fn dated_post(
    (post_id, username): (u64, &str),
    sample: &str,
    (day, caption): (&str, Option<&str>),
) -> InstagramPost {
    let mut post = crate::tests::post(post_id, ("VIDEO", "REELS"), caption);
    (post.username, post.sample) = (username.into(), sample.into());
    (post.published_at, post.published_date) = (format!("{day}T12:00:00+0000"), day.into());
    post
}

/// The delivery, audience, expenses, usernames and accounts tables, empty.
pub(crate) fn write_empty_tables_of_step_12d(root: &Path) {
    write_rows::<AdDeliveryByRegion>(root, YEAR, &[]);
    write_rows::<AdDemographic>(root, YEAR, &[]);
    write_rows::<CampaignExpense>(root, YEAR, &[]);
    write_rows::<InstagramUsername>(root, YEAR, &[]);
    write_rows::<InstagramAccount>(root, YEAR, &[]);
}

/// Ad 12 found by searching `FLAVIO`, run by Lula's page, the name not in its text.
pub(super) fn flavio_mention() -> CandidateMention {
    CandidateMention {
        ad_id: 12,
        candidate_id: FLAVIO,
        search_terms: "FLAVIO".into(),
        by_candidate_id: Some(LULA),
        name_in_text: false,
    }
}

/// One term, `trabalhador`, of the theme `workers`.
pub(super) fn worker_terms() -> Vec<ThemeTerm> {
    let pattern = crate::elements::term_pattern("trabalhador");
    vec![ThemeTerm {
        term: "trabalhador".into(),
        themes: vec!["workers".into()],
        bubble: "leftist".into(),
        pattern,
    }]
}

/// The items of a written `file` as `kind id text`, the text's position or `null`.
fn item_summaries(file: &Value) -> Vec<String> {
    let items = file["items"].as_array().unwrap().iter();
    let id_of = |item: &Value| {
        item["post_id"]
            .as_str()
            .or(item["ad_id"].as_str())
            .unwrap()
            .to_owned()
    };
    items
        .map(|item| {
            format!(
                "{} {} {}",
                item["kind"].as_str().unwrap(),
                id_of(item),
                item["text"]
            )
        })
        .collect()
}

#[test]
fn items_are_the_latest_posts_of_own_accounts_and_the_own_ads_by_date() {
    let temporary_folder = example_folder();
    let root = temporary_folder.path().canonicalize().unwrap();
    write_example_files(&root);
    let lula = written_file(&root, LULA);
    let expected_accounts = json!([
        { "username": "lulaoficial", "followers_count": 1000, "fetched_date": "2026-10-26", "visible": true, "shared": false },
        { "username": "partido", "followers_count": 1000, "fetched_date": "2026-10-26", "visible": true, "shared": true }
    ]);
    assert_eq!(lula["accounts"], expected_accounts);
    assert_eq!(
        lula["texts"],
        json!(["Trabalhador!", "Hoje em Recife", "Trabalhador!\n\nVote 13"])
    );
    assert_eq!(
        item_summaries(&lula),
        ["ad 11 2", "ad 12 0", "post 1 0", "post 2 1"]
    );
    let first_ad = &lula["items"][0];
    assert_eq!(
        (&first_ad["themes"], &first_ad["terms"], &first_ad["link_method"]),
        (&json!(["workers"]), &json!([0]), &json!("own_page"))
    );
    assert_eq!(
        (&lula["items"][2]["uploaded_at"], &lula["items"][2]["format"]),
        (&json!("2026-09-01T12:00:00Z"), &json!("reel"))
    );
}

#[test]
fn a_mention_is_an_item_of_the_candidate_named() {
    let temporary_folder = example_folder();
    let root = temporary_folder.path().canonicalize().unwrap();
    write_example_files(&root);
    let flavio = written_file(&root, FLAVIO);
    assert_eq!(flavio["texts"], json!(["Trabalhador!"]));
    assert_eq!(item_summaries(&flavio), ["mention 12 0"]);
    let mention = &flavio["items"][0];
    assert_eq!(
        (
            &mention["by_candidate_id"],
            &mention["name_in_text"],
            &mention["search_terms"]
        ),
        (&json!(LULA), &json!(false), &json!("FLAVIO"))
    );
}
