use choscormobile_catalog::{Board, MOST_PLACED};
use choscormobile_package::{Extent, Face, Moment, Widget};

fn widget(name: &str, extents: &[Extent], bytes: usize) -> Widget {
    let face = |extent: &Extent| Face {
        extent: *extent,
        moments: vec![Moment {
            minute: 7,
            link: format!("{name}/link"),
            view: vec![*extent as u8; bytes],
        }],
    };
    Widget {
        name: name.into(),
        title: format!("The {name}"),
        about: "words".into(),
        faces: extents.iter().map(face).collect(),
    }
}

fn clock() -> Vec<Widget> {
    vec![
        widget("hands", &[Extent::Small, Extent::Large], 10),
        widget("digits", &[Extent::Medium], 10),
    ]
}

fn board() -> Board {
    let mut board = Board::default();
    assert!(board.learn(1, &clock()));
    assert!(board.learn(1000, &[widget("next", &[Extent::Small], 20)]));
    assert!(board.place(1000, 0, Extent::Small));
    assert!(board.place(1, 1, Extent::Medium));
    board
}

#[test]
fn the_person_places_only_what_an_app_offers() {
    let mut board = board();
    for (app, index, extent) in [
        (1, 0, Extent::Medium),
        (1, 2, Extent::Small),
        (2, 0, Extent::Small),
        (1000, 0, Extent::Compact),
    ] {
        assert!(!board.place(app, index, extent));
    }
    assert_eq!(
        board.describe(),
        "placed\t1\t1000\t0\tsmall\nplaced\t2\t1\t1\tmedium\n\
         known\t1\t0\tThe hands\tsmall,large\nknown\t1\t1\tThe digits\tmedium\n\
         known\t1000\t0\tThe next\tsmall\n"
    );
    assert!(board.take_away(1) && !board.take_away(1));
    for _ in 1..MOST_PLACED {
        assert!(board.place(1, 0, Extent::Large));
    }
    assert!(!board.place(1, 0, Extent::Large), "the page is full");
}

#[test]
fn each_face_comes_from_its_own_app() {
    let board = board();
    let mut asked = Vec::new();
    let faces = board.faces(|app| {
        asked.push(app);
        Some(if app == 1 {
            clock()
        } else {
            vec![widget("next", &[Extent::Small], 20)]
        })
    });
    assert_eq!(asked, [1, 1000]);
    let shown = Widget::read_all(&faces).expect("what the home screen can read");
    let named: Vec<_> = shown
        .iter()
        .map(|one| (one.name.as_str(), one.title.as_str()))
        .collect();
    assert_eq!(named, [("2", "The digits"), ("1", "The next")]);
    assert_eq!(shown[1].faces, widget("next", &[Extent::Small], 20).faces);
}

#[test]
fn a_widget_that_is_gone_or_too_large_leaves_room_for_the_others() {
    let mut board = Board::default();
    for app in 0..6 {
        board.learn(app, &[widget("big", &[Extent::Large], 60_000)]);
        assert!(board.place(app, 0, Extent::Large));
    }
    let faces =
        board.faces(|app| (app != 2).then(|| vec![widget("big", &[Extent::Large], 60_000)]));
    let shown = Widget::read_all(&faces).expect("what the home screen can read");
    let names: Vec<_> = shown.iter().map(|one| one.name.as_str()).collect();
    assert_eq!(names, ["1", "2", "4", "5"]);
    assert!(board.learn(3, &[]) && !board.learn(3, &[]));
    assert!(
        board.describe().contains("placed\t4\t3\t\tlarge"),
        "it may come back"
    );
}

#[test]
fn a_removed_app_leaves_nothing_on_the_board() {
    let mut board = board();
    assert!(board.shows(1000));
    assert!(board.forget(1000) && !board.forget(1000));
    assert!(!board.shows(1000) && !board.describe().contains("1000"));
    assert!(board.place(1, 0, Extent::Small));
    assert!(
        board.describe().contains("placed\t3\t1\t0\tsmall"),
        "numbers are not used again"
    );
}

#[test]
fn a_board_comes_back_and_damage_is_never_a_crash() {
    for board in [Board::default(), board()] {
        let packed = board.pack();
        assert_eq!(Board::unpack(&packed), Some(board));
        for length in 0..packed.len() {
            if let Some(found) = Board::unpack(&packed[..length]) {
                assert_eq!(found.pack(), packed[..length]);
            }
        }
        for place in 0..packed.len() {
            for bit in 0..8 {
                let mut damaged = packed.clone();
                damaged[place] ^= 1 << bit;
                if let Some(found) = Board::unpack(&damaged) {
                    assert_eq!(found.pack(), damaged);
                    drop(found.describe());
                }
            }
        }
    }
}
