//! Integration contracts for topic/subscription helpers backing
//! `get_topics` / `get_topic` / `get_subscriptions` / `get_subscription`.

#![allow(missing_docs)]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use photon_backend::{
    compute_checkpoint_lag, filter_subscriptions_by_topic, find_subscription_by_id,
    find_topic_by_name, sort_topics_by_name, validate_subscription_id, validate_topic_name,
    SubscriptionSummary, TopicSummary,
};

fn sample_topic(name: &str, subs: u32) -> TopicSummary {
    TopicSummary {
        topic_name: name.into(),
        keyed_by: Some("order_id".into()),
        schema_json: r#"{"type":"object"}"#.into(),
        event_count_24h: 4,
        subscription_count: subs,
        worst_health: None,
        last_event_at: None,
    }
}

fn sample_sub(id: &str, topic: &str, enabled: bool, head_seq: Option<i64>) -> SubscriptionSummary {
    let last_seq = Some(10);
    SubscriptionSummary {
        subscription_id: id.into(),
        subscription_name: format!("sub-{id}"),
        topic_name: topic.into(),
        enabled,
        mode: "at_least_once".into(),
        topic_key_filter: None,
        checkpoint_lag: compute_checkpoint_lag(head_seq, last_seq),
        last_seq,
        last_processed_at: None,
        ..SubscriptionSummary::default()
    }
}

#[test]
fn get_topics_list_sorted_and_named_happy_path() {
    let mut topics = vec![
        sample_topic("zeta.events", 1),
        sample_topic("alpha.events", 2),
    ];
    sort_topics_by_name(&mut topics);
    assert_eq!(topics[0].topic_name, "alpha.events");
    assert_eq!(topics[1].topic_name, "zeta.events");
    for t in &topics {
        assert_ne!(t.topic_name.trim(), "");
        assert_ne!(t.schema_json, "");
    }
}

#[test]
fn get_topic_detail_matches_list_entry_happy_path() {
    let topics = vec![sample_topic("orders", 3), sample_topic("payments", 1)];
    let detail = find_topic_by_name(&topics, "orders").expect("listed topic must resolve");
    assert_eq!(detail.topic_name, "orders");
    assert_eq!(detail.subscription_count, 3);
    assert_eq!(detail.keyed_by.as_deref(), Some("order_id"));
}

#[test]
fn get_topic_unknown_name_is_none_sad() {
    let topics = vec![sample_topic("orders", 1)];
    assert!(find_topic_by_name(&topics, "__photon_uf_app_no_such_topic__").is_none());
}

#[test]
fn get_subscription_detail_matches_list_entry_happy_path() {
    let subs = vec![
        sample_sub("sub-1", "orders", true, Some(10)),
        sample_sub("sub-2", "payments", false, Some(25)),
    ];
    let detail = find_subscription_by_id(&subs, "sub-2").expect("listed sub must resolve");
    assert_eq!(detail.subscription_id, "sub-2");
    assert_eq!(detail.topic_name, "payments");
    assert!(!detail.enabled);
    assert_eq!(detail.checkpoint_lag, 15);
}

#[test]
fn get_subscription_unknown_id_is_none_sad() {
    let subs = vec![sample_sub("sub-1", "orders", true, Some(10))];
    assert!(find_subscription_by_id(&subs, "__photon_uf_app_no_such_sub__").is_none());
}

#[test]
fn topic_detail_filters_subscriptions_for_topic_happy_path() {
    let subs = vec![
        sample_sub("a", "orders", true, Some(10)),
        sample_sub("b", "payments", true, Some(10)),
        sample_sub("c", "orders", false, Some(10)),
    ];
    let filtered = filter_subscriptions_by_topic(&subs, "orders");
    assert_eq!(filtered.len(), 2);
    assert!(filtered.iter().all(|s| s.topic_name == "orders"));
}

#[test]
fn topic_detail_filters_subscriptions_unknown_topic_empty_sad() {
    let subs = vec![sample_sub("a", "orders", true, Some(10))];
    assert_eq!(
        filter_subscriptions_by_topic(&subs, "__missing_topic__").len(),
        0
    );
}

#[test]
fn validate_topic_name_accepts_table_happy_path() {
    validate_topic_name("ops.orders").expect("non-empty topic");
}

#[test]
fn validate_topic_name_rejects_blank_sad() {
    let err = validate_topic_name("").expect_err("blank name");
    assert_eq!(err, photon_backend::PhotonIdError::EmptyTopicName);
    assert!(err.to_string().contains("required"), "{err}");
    let err = validate_topic_name("   ").expect_err("whitespace");
    assert_eq!(err, photon_backend::PhotonIdError::EmptyTopicName);
}

#[test]
fn validate_subscription_id_rejects_blank_sad() {
    let err = validate_subscription_id("").expect_err("blank id");
    assert_eq!(err, photon_backend::PhotonIdError::EmptySubscriptionId);
    assert!(err.to_string().contains("required"), "{err}");
}

#[test]
fn validate_topic_name_rejects_slash_and_oversized_sad() {
    let err = validate_topic_name("a/b").expect_err("slash");
    assert_eq!(err, photon_backend::PhotonIdError::UnsafeTopicName);
    let oversized = "t".repeat(photon_backend::MAX_PHOTON_ID_CHARS + 1);
    let err = validate_topic_name(&oversized).expect_err("too long");
    assert_eq!(err, photon_backend::PhotonIdError::TopicNameTooLong);
}

#[test]
fn validate_subscription_id_rejects_slash_sad() {
    let err = validate_subscription_id("reg/key").expect_err("slash");
    assert_eq!(err, photon_backend::PhotonIdError::UnsafeSubscriptionId);
}

#[test]
fn validate_subscription_id_accepts_id_happy_path() {
    validate_subscription_id("sub-abc").expect("non-empty id");
}
