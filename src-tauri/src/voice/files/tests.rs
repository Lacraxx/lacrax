use super::*;
use crate::common::TestFolder;
#[cfg(windows)]
use std::cell::Cell;

#[test]
fn a_file_is_known_by_its_print() {
    let folder = TestFolder::new();
    let file = folder.join("one with a space.txt");
    fs::write(&file, "abc").unwrap();
    // The one that its standard gives as an example.
    let known = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    assert_eq!(print_of(&file).unwrap(), known);
    fs::write(&file, "abd").unwrap();
    assert_ne!(print_of(&file).unwrap(), known);
    assert!(print_of(&folder.join("gone")).unwrap().is_empty());
}

/// Both parts, in a folder of this computer instead of far away.
#[cfg(windows)]
struct Far {
    folder: TestFolder,
    parts: [Part; 2],
}

#[cfg(windows)]
impl Far {
    fn new() -> Self {
        let folder = TestFolder::new();
        let made = folder.join("made/engine");
        fs::create_dir_all(&made).unwrap();
        fs::write(made.join("transcribe.dll"), "an engine").unwrap();
        fs::write(folder.join("model.gguf"), "a model ".repeat(1000)).unwrap();
        let packed = of_windows("tar")
            .arg("-czf")
            .arg(folder.join("engine.tar.gz"))
            .arg("-C")
            .arg(folder.join("made"))
            .arg("engine")
            .status();
        assert!(packed.unwrap().success());
        let part = |name: &'static str| {
            let file = folder.join(name);
            let size = fs::metadata(&file).unwrap().len();
            let from = format!("file:///{}", file.to_string_lossy().replace('\\', "/"));
            // They last as long as the tests: the real ones are written in the program.
            let print = print_of(&file).unwrap().leak();
            Part { name, from: from.leak(), size, print }
        };
        let parts = [part("engine.tar.gz"), part("model.gguf")];
        Self { folder, parts }
    }

    fn bring(&self, place: &Place) -> Res<()> {
        let [engine, model] = &self.parts;
        place.bring_from(engine, model, "=file", &|| true)
    }
}

#[cfg(windows)]
#[test]
fn both_come_and_nothing_of_another_edition_stays() {
    let far = Far::new();
    let home = TestFolder::new();
    let place = Place::in_home(&home);
    fs::create_dir_all(home.join("voice/0/engine")).unwrap();
    assert!(!place.is_ready());
    far.bring(&place).unwrap();
    assert!(place.is_ready());
    assert_eq!(fs::read_to_string(place.engine().join("transcribe.dll")).unwrap(), "an engine");
    assert!(!home.join("voice/0").exists());
    let left: Vec<_> = fs::read_dir(place.folder()).unwrap().flatten().collect();
    assert_eq!(left.len(), 2, "only the two of them: {left:?}");
    // Again, there is nothing to bring: it does not even look for it.
    fs::remove_file(far.folder.join("model.gguf")).unwrap();
    far.bring(&place).unwrap();
}

#[cfg(windows)]
#[test]
fn one_left_halfway_goes_on_and_one_that_is_not_it_is_thrown_away() {
    let far = Far::new();
    let home = TestFolder::new();
    let place = Place::in_home(&home);
    fs::create_dir_all(place.folder()).unwrap();
    let half = place.folder().join("model.gguf.part");
    fs::write(&half, "a model a mod").unwrap();
    far.bring(&place).unwrap();
    assert_eq!(fs::read_to_string(place.model()).unwrap(), "a model ".repeat(1000));

    // As long as the good one, and it is another.
    fs::remove_file(place.model()).unwrap();
    fs::write(&half, "b model ".repeat(1000)).unwrap();
    assert_eq!(far.bring(&place).unwrap_err().reason, Reason::VoiceNotBrought);
    assert!(!place.is_ready() && !half.exists());
    far.bring(&place).unwrap();
    assert!(place.is_ready());
}

#[cfg(windows)]
#[test]
fn one_that_cannot_come_says_why_and_leaves_no_name_behind() {
    let far = Far::new();
    let home = TestFolder::new();
    let place = Place::in_home(&home);
    fs::remove_file(far.folder.join("engine.tar.gz")).unwrap();
    let why = far.bring(&place).unwrap_err();
    assert_eq!(why.reason, Reason::VoiceNotBrought);
    assert!(!why.detail.is_empty() && !place.engine().exists());

    // And the person, or Lacrax on closing, can leave it for later.
    let asked = Cell::new(0);
    let step = || asked.replace(asked.get() + 1) > 0;
    let [engine, model] = &Far::new().parts;
    let left = place.bring_from(engine, model, "=file", &step);
    assert!(left.is_ok() || left.is_err_and(|e| e.reason == Reason::StoppedByPerson));
}

#[test]
fn how_much_is_here_is_known_from_the_disk() {
    let home = TestFolder::new();
    let place = Place::in_home(&home);
    assert_eq!(place.share(), 0.0);
    fs::create_dir_all(place.engine()).unwrap();
    let engine = ENGINE.size as f64 / (ENGINE.size + MODEL.size) as f64;
    assert_eq!(place.share(), engine);
    fs::write(place.folder().join("model.gguf.part"), vec![0; 5000]).unwrap();
    assert!(place.share() > engine);
    fs::write(place.model(), "").unwrap();
    assert_eq!(place.share(), 1.0);
}

#[test]
fn how_quick_it_goes_is_of_who_tried_it() {
    let folder = TestFolder::new();
    let place = Place::at(&*folder);
    assert_eq!(place.speed(), None);
    let speed = Speed { took: 0.06, slow: Some(0.2) };
    place.keep_speed(speed);
    assert_eq!(place.speed(), Some(speed));
    // With another name, or another driver, the graphics card has nothing ready: it is tried again.
    let kept = fs::read_to_string(folder.join("speed")).unwrap();
    fs::write(folder.join("speed"), kept.replace(&tried_by(), "lacrax.exe 1")).unwrap();
    assert_eq!(place.speed(), None);
    // As it was written before anybody was named in it.
    fs::write(folder.join("speed"), "0.059305243").unwrap();
    assert_eq!(place.speed(), None);
}
