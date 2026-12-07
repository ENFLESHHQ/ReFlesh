use reflesh_core::model::{InstanceKind, Project};
use reflesh_core::show::{Command, CueState, ShowState, apply};
use reflesh_store::ProjectStore;
use tempfile::tempdir;

#[test]
fn full_show_survives_reopen_and_corruption() {
    let dir = tempdir().unwrap();
    let root = dir.path().join("Show.reflesh");
    let store = ProjectStore::create(&root, "Show").unwrap();
    let mut p = Project::new("Show");

    let opening = p.add_instance("Ouverture", InstanceKind::Opening);
    let talk = p.add_instance("Conférence", InstanceKind::Talk);
    let c1 = p.add_cue(opening, "Bienvenue").unwrap();
    let c2 = p.add_cue(talk, "Keynote").unwrap();
    let c3 = p.add_cue(talk, "Questions").unwrap();
    store.save(&mut p).unwrap();

    let (store, mut p) = ProjectStore::open(&root).unwrap();
    let mut s = ShowState::default();
    apply(&mut p, &mut s, Command::Arm(c1)).unwrap();
    apply(&mut p, &mut s, Command::Take(c1)).unwrap();
    apply(&mut p, &mut s, Command::Next).unwrap();
    assert_eq!(s.armed, Some(c2));
    assert_eq!(s.states.get(&c1), Some(&CueState::Played));

    apply(&mut p, &mut s, Command::Take(c2)).unwrap();
    apply(&mut p, &mut s, Command::Next).unwrap();
    assert_eq!(s.armed, Some(c3));

    // Sauvegarde réelle avant la coupure simulée : c'est cet état que le
    // backup doit contenir, pas le manifeste initial à zéro instance.
    store.save(&mut p).unwrap();
    std::fs::write(root.join("project.json"), b"corrompu").unwrap();
    let (_store, back) = ProjectStore::open(&root).unwrap();
    assert_eq!(back.instances.len(), 2);
}
