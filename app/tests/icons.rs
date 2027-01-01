use choscormobile_package::ICONS;
use choscormobile_ui::Icon;

#[test]
fn packages_know_every_icon() {
    assert!(Icon::names().eq(ICONS));
}
