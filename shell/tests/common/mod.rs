use choscormobile_shell::{AppId, Phase, Request, Shell, Surface, Touch};

pub fn tap_and_pick<const SLOTS: usize>(shell: &mut Shell<SLOTS>, asker: Surface, picker: AppId) {
    let window = shell.edges().window;
    while shell.motion().is_some() {
        shell.advance(100, |_| {});
    }
    for phase in [Phase::Down, Phase::Up] {
        let touch = Touch {
            finger: 0,
            phase,
            x: window.left,
            y: window.top,
        };
        shell.touch(touch, |_| {});
    }
    assert!(shell.request(asker, Request::Pick(picker), |_| {}));
}
