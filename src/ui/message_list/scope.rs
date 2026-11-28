//! What the open list belongs to (account and view), and what a change of it
//! must throw away. Free of widgets so it can be unit-tested.

/// How much of the list's state survives a `Msg::Show`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    /// Same account, same view: a reload.
    Same,
    /// Another view of the same account: rows, search and selection go.
    View,
    /// Another account: additionally the filter, the folder list (used by
    /// "Move to") and the scroll position belong to the old one and go too.
    Account,
}

#[derive(Debug, Default)]
pub struct Scope {
    email: Option<String>,
    view: String,
}

impl Scope {
    /// Records the new scope and reports what changed. Addresses compare
    /// case-insensitively, like the cache keys do.
    pub fn enter(&mut self, email: &str, view: &str) -> Change {
        let same_account = self.email.as_deref().is_some_and(|e| e.eq_ignore_ascii_case(email));
        let change = match (same_account, self.view == view) {
            (false, _) => Change::Account,
            (true, false) => Change::View,
            (true, true) => Change::Same,
        };

        self.email = Some(email.to_string());
        self.view = view.to_string();
        change
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fake::{Fake, faker::internet::en::SafeEmail};

    fn generate_sample_emails(count: usize) -> Vec<String> {
        (0..count).map(|_| SafeEmail().fake()).collect()
    }

    #[test]
    fn first_show_and_account_switch_reset_everything() {
        let emails = generate_sample_emails(2);
        let mut scope = Scope::default();

        assert_eq!(scope.enter(&emails[0], "inbox"), Change::Account);
        assert_eq!(scope.enter(&emails[1], "inbox"), Change::Account);
        // Even to the same view name: Inbox of another account is another list.
        assert_eq!(scope.enter(&emails[0], "inbox"), Change::Account);
    }

    #[test]
    fn view_changes_and_reloads_keep_account_state() {
        let email = generate_sample_emails(1).remove(0);
        let mut scope = Scope::default();
        scope.enter(&email, "inbox");

        assert_eq!(scope.enter(&email, "sent"), Change::View);
        assert_eq!(scope.enter(&email.to_uppercase(), "sent"), Change::Same);
    }
}
