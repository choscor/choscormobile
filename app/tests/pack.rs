use choscormobile_app::Program;

#[test]
fn a_packed_app_comes_back_whole() {
    let program = Program {
        modules: vec![("app".to_owned(), vec![1, 2, 3])],
        pictures: vec![("code:dog".to_owned(), vec![9; 300])],
        ..Program::default()
    };
    let packed = program.pack();
    let read = Program::unpack(&packed).expect("the pack is whole");
    assert_eq!(read.modules, program.modules);
    assert_eq!(read.pictures, program.pictures);
    for length in (0..packed.len()).filter(|length| *length > 0) {
        let cut = Program::unpack(&packed[..length]);
        assert!(cut.is_none_or(|cut| cut.modules.len() + cut.pictures.len() < 2));
    }
}
