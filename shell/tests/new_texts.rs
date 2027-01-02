mod common;

use choscormobile_shell::{
    Alarms, AppId, Edges, Guard, MESSAGES, NewTexts, Report, Request, Shell, Slot, Surface,
};
use common::tap_and_pick;

const EDGES: Edges = Edges::new(100, 200, 10, 10);
const NOTES: AppId = AppId(2);

fn shell_with(app: AppId) -> Shell<3> {
    let mut shell = Shell::new(EDGES);
    assert!(shell.request(Surface::Home, Request::Open(app), |_| {}));
    shell
}

#[test]
fn only_a_text_that_arrives_now_is_called_a_rise() {
    let mut texts = NewTexts::NONE;
    assert!(!texts.count(2), "they were already there");
    assert_eq!(texts.unread(), 2);
    assert!(!texts.count(2));
    assert!(texts.count(3));
    assert!(!texts.count(0), "Messages took them");
    assert_eq!(texts.unread(), 3, "nobody has seen them yet");
    assert!(texts.count(1));
    assert_eq!(texts.unread(), 4);
}

#[test]
fn only_messages_in_front_makes_texts_seen() {
    let mut texts = NewTexts::NONE;
    texts.count(1);
    texts.see(&shell_with(NOTES));
    let mut shell = shell_with(MESSAGES);
    shell.lock(|_| {});
    texts.see(&shell);
    shell.unlock(|_| {});
    texts.see(&shell);
    assert_eq!(texts.unread(), 1);
    let mut asking = shell_with(NOTES);
    tap_and_pick(&mut asking, Surface::App(Slot(0)), MESSAGES);
    texts.see(&asking);
    assert_eq!(texts.unread(), 1, "a picker shows something else");
    texts.see(&shell_with(MESSAGES));
    assert_eq!(texts.unread(), 0);
}

#[test]
fn the_report_gives_the_number_and_nothing_else() {
    let mut shell = shell_with(NOTES);
    let mut texts = NewTexts::NONE;
    let report = |shell: &Shell<3>, texts: &NewTexts| {
        Report(shell, &Guard::WITHOUT_LOCK, &Alarms::<2>::NONE, texts).to_string()
    };
    assert!(!report(&shell, &texts).contains("texts"));
    texts.count(7);
    assert!(report(&shell, &texts).ends_with(" texts=5,7"));
    shell.lock(|_| {});
    assert!(report(&shell, &texts).ends_with(" texts=5,7"));
}
