use fake::Fake;
use fake::faker::lorem::en::Word;

use super::Vis::*;
use super::*;

fn generate_sample_message(id: &str) -> ThreadMessage {
    ThreadMessage { id: id.into(), from: Word().fake(), is_me: true, ..Default::default() }
}

#[test]
fn only_the_latest_message_opens_by_itself() {
    assert!(plan(&[]).is_empty());
    assert_eq!(plan(&[None]), vec![Expanded]);
    for n in [2usize, 3, 4, 40] {
        let got = plan(&vec![None; n]);
        assert_eq!(got.iter().filter(|v| **v == Expanded).count(), 1);
        assert_eq!(got[n - 1], Expanded);
        assert!(got[..n - 1].iter().all(|v| *v == Collapsed));
    }
}

#[test]
fn what_the_reader_chose_is_kept_across_a_redraw() {
    // Reader folded the latest and opened an older one.
    assert_eq!(plan(&[Some(Expanded), Some(Collapsed), Some(Collapsed)]), vec![Expanded, Collapsed, Collapsed]);
    assert_eq!(plan(&[Some(Collapsed), Some(Collapsed)]), vec![Collapsed, Collapsed]);
}

#[test]
fn a_new_arrival_opens_and_the_old_latest_stays_as_it_was() {
    // The old latest was open and is not touched; the unseen one at the end opens.
    assert_eq!(plan(&[Some(Collapsed), Some(Expanded), None]), vec![Collapsed, Expanded, Expanded]);
    // An unseen message in the middle of the thread folds.
    assert_eq!(plan(&[Some(Collapsed), None, Some(Expanded)]), vec![Collapsed, Collapsed, Expanded]);
}

#[test]
fn sending_appends_in_order_once() {
    let (a, b): (String, String) = (format!("{}-a", Word().fake::<String>()), format!("{}-b", Word().fake::<String>()));
    let mut t = vec![generate_sample_message(&a)];
    assert!(append(&mut t, generate_sample_message(&b)));
    assert!(!append(&mut t, generate_sample_message(&b)));
    assert_eq!(t.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), [a.as_str(), b.as_str()]);
}
