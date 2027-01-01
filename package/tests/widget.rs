use choscormobile_package::{Control, Extent, Face, Moment, Widget};

fn moment(minute: u32) -> Moment {
    Moment {
        minute,
        link: format!("dogs/{minute}"),
        view: vec![7; 20],
    }
}

fn widget(name: &str) -> Widget {
    Widget {
        name: name.to_owned(),
        title: "Next walk".to_owned(),
        about: "When the dog goes out".to_owned(),
        faces: vec![
            Face {
                extent: Extent::Small,
                moments: vec![moment(10), moment(20), moment(40)],
            },
            Face {
                extent: Extent::Large,
                moments: Vec::new(),
            },
        ],
    }
}

fn is_refused(change: impl FnOnce(&mut Widget)) -> bool {
    let mut changed = widget("walk");
    change(&mut changed);
    Widget::read_all(&Widget::write_all(&[changed])).is_none()
}

#[test]
fn widgets_read_back_as_written() {
    let widgets = [widget("walk"), widget("food")];
    let bytes = Widget::write_all(&widgets);
    assert_eq!(Widget::read_all(&bytes).as_deref(), Some(&widgets[..]));
    assert_eq!(Widget::read_all(&[]), Some(Vec::new()));
}

#[test]
fn a_face_follows_the_time() {
    let widget = widget("walk");
    let [small, large] = &widget.faces[..] else {
        panic!("two faces")
    };
    let shown = |minute| small.at(minute).map(|moment| moment.minute);
    assert_eq!(
        [0, 10, 19, 20, 39, 40, u32::MAX].map(shown),
        [10, 10, 10, 20, 20, 40, 40].map(Some)
    );
    assert_eq!(
        [0, 10, 19, 20, 39, 40].map(|minute| small.next_change(minute)),
        [Some(20), Some(20), Some(20), Some(40), Some(40), None]
    );
    assert_eq!((large.at(5), large.next_change(5)), (None, None));
}

#[test]
fn refuses_what_a_widget_may_not_hold() {
    assert!(!is_refused(|_| {}));
    assert!(is_refused(|widget| widget.name.clear()));
    assert!(is_refused(|widget| widget.name = "a".repeat(65)));
    assert!(is_refused(|widget| widget.title.clear()));
    assert!(is_refused(|widget| widget.title = "a".repeat(49)));
    assert!(is_refused(|widget| widget.title.push('\n')));
    assert!(is_refused(|widget| widget.about = "a".repeat(201)));
    assert!(is_refused(|widget| widget.faces.clear()));
    assert!(is_refused(|widget| widget.faces.reverse()));
    assert!(is_refused(|widget| widget.faces[1].extent = Extent::Small));
    assert!(is_refused(|widget| widget.faces[0].moments.swap(0, 1)));
    assert!(is_refused(|widget| widget.faces[0].moments[1].minute = 10));
    assert!(is_refused(
        |widget| widget.faces[0].moments = (0..33).map(moment).collect()
    ));
    assert!(!is_refused(
        |widget| widget.faces[0].moments = (0..32).map(moment).collect()
    ));
    assert!(is_refused(
        |widget| widget.faces[0].moments[0].link = "a".repeat(1025)
    ));
    assert!(is_refused(
        |widget| widget.faces[0].moments[0].view = vec![0; 64 << 10]
    ));
}

#[test]
fn refuses_too_many_and_doubled_widgets() {
    let read = |count: usize, size: usize| {
        let named = |number| {
            let mut widget = widget(&format!("walk {number}"));
            widget.faces[0].moments[0].view = vec![0; size];
            widget
        };
        Widget::read_all(&Widget::write_all(
            &(0..count).map(named).collect::<Vec<_>>(),
        ))
        .is_some()
    };
    assert!(read(16, 1));
    assert!(!read(17, 1));
    assert!(read(4, 60_000));
    assert!(!read(5, 60_000));
    let twice = [widget("walk"), widget("walk")];
    assert!(Widget::read_all(&Widget::write_all(&twice)).is_none());
}

#[test]
fn damaged_widgets_read_as_nothing_or_as_themselves() {
    let bytes = Widget::write_all(&[widget("walk"), widget("food")]);
    for end in 0..bytes.len() {
        let cut = Widget::read_all(&bytes[..end]);
        assert!(cut.is_none_or(|widgets| widgets.len() < 2), "{end}");
    }
    for at in 0..bytes.len() {
        for value in [0, 1, 9, 0x7F, 0xFF] {
            let mut damaged = bytes.clone();
            damaged[at] = value;
            if let Some(widgets) = Widget::read_all(&damaged) {
                assert_eq!(Widget::write_all(&widgets), damaged, "{at}");
            }
        }
    }
}

fn card(extents: &[Extent], moments: usize) -> Widget {
    let face = |&extent: &Extent| Face {
        extent,
        moments: (0..).take(moments).map(moment).collect(),
    };
    Widget {
        faces: extents.iter().map(face).collect(),
        ..widget("timer")
    }
}

#[test]
fn live_cards_hold_one_moment_and_only_their_sizes() {
    let live = |card: Widget| Widget::read_live(&Widget::write_all(&[card])).is_some();
    let both = [Extent::Compact, Extent::Expanded];
    assert!(live(card(&both, 1)));
    assert!(live(card(&both, 0)));
    assert!(!live(card(&both, 2)));
    assert!(!live(card(&[Extent::Small], 1)));
    let bytes = Widget::write_all(&[card(&both, 1)]);
    assert!(Widget::read_all(&bytes).is_none());
    let named = |name: &str| Widget {
        name: name.to_owned(),
        ..card(&both, 1)
    };
    assert!(Widget::read_live(&Widget::write_all(&["a", "b"].map(named))).is_some());
    assert!(Widget::read_live(&Widget::write_all(&["a", "b", "c"].map(named))).is_none());
}

fn control(name: &str, icon: &str, is_on: Option<bool>) -> Control {
    Control {
        name: name.to_owned(),
        title: "Walk".to_owned(),
        icon: icon.to_owned(),
        is_on,
    }
}

#[test]
fn quick_controls_read_back_and_refuse_the_rest() {
    let states = [Some(true), Some(false), None];
    let controls: Vec<_> = (0..)
        .zip(states)
        .map(|(number, is_on)| control(&format!("walk {number}"), "heart", is_on))
        .collect();
    let bytes = Control::write_all(&controls);
    assert_eq!(Control::read_all(&bytes), Some(controls));
    for end in 0..bytes.len() {
        assert!(Control::read_all(&bytes[..end]).is_none_or(|read| read.len() < 3));
    }
    let is_read = |controls: &[Control]| Control::read_all(&Control::write_all(controls)).is_some();
    assert!(!is_read(&[control("walk", "bank", None)]));
    assert!(!is_read(&[control("", "heart", None)]));
    assert!(!is_read(&[
        control("walk", "heart", None),
        control("walk", "add", None)
    ]));
    let many = |count: u32| (0..count).map(|number| control(&number.to_string(), "heart", None));
    assert!(is_read(&many(8).collect::<Vec<_>>()));
    assert!(!is_read(&many(9).collect::<Vec<_>>()));
}
