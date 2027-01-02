use choscormobile_shell::{Latest, REST_BETWEEN_NEWS};

#[test]
fn news_after_a_rest_is_heard_at_once() {
    let mut latest = Latest::NONE;
    assert_eq!(latest.next_change(), None);
    assert_eq!(latest.take(), None);
    latest.learn(1);
    assert_eq!(latest.next_change(), Some(0));
    assert_eq!(latest.take(), Some(1));
    assert_eq!(latest.next_change(), None, "nothing waits");
}

#[test]
fn news_without_end_is_heard_once_in_a_while_and_the_last_is_not_lost() {
    let mut latest = Latest::NONE;
    let mut heard = Vec::new();
    for now in 0..10 * REST_BETWEEN_NEWS {
        latest.learn(now);
        heard.extend(latest.take());
        latest.advance(1);
    }
    assert_eq!(heard.len(), 10);
    assert_eq!(latest.take(), Some(10 * REST_BETWEEN_NEWS - 1));
    latest.learn(7);
    assert_eq!(latest.take(), None);
    assert_eq!(latest.next_change(), Some(REST_BETWEEN_NEWS));
    latest.advance(REST_BETWEEN_NEWS);
    assert_eq!(latest.take(), Some(7));
}
