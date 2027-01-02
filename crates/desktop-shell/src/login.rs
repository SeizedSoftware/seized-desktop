//! Who the user is, and whether that is who types.
//!
//! The password goes to PAM, which every login on this computer goes through,
//! so what the administrator asked for there counts here too.

use std::{
    cell::RefCell,
    ffi::{OsStr, OsString},
    path::Path,
    process::Command,
};

use nonstick::{
    AuthnFlags, ConversationAdapter, ErrorCode, Result as PamResult, Transaction,
    TransactionBuilder,
};

/// The first one this computer has. Our own lets an administrator set other
/// rules for the lock screen. None of them is made by us.
const SERVICES: [&str; 3] = ["seized-desktop", "cosmic-greeter", "login"];
/// Where PAM looks.
const FOLDERS: [&str; 2] = ["/etc/pam.d", "/usr/lib/pam.d"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Refused {
    #[error("That is not the password")]
    Wrong,
    #[error("Too many tries. Wait a moment")]
    TooMany,
    /// A code from a phone, for example.
    #[error("Your login asks for more than a password, which does not work here")]
    More,
    #[error("The login of this computer does not work: {0}")]
    Broken(ErrorCode),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct User {
    login: String,
    /// The full name, when there is one.
    pub name: String,
}

/// Asks the system and not `$USER`, which anything can set. `None` when the
/// system does not know the user either.
pub fn user() -> Option<User> {
    let id = rustix::process::getuid().as_raw().to_string();
    // Also knows users that come from the network.
    let found = Command::new("getent").args(["passwd", &id]).output().ok()?;
    parse(str::from_utf8(&found.stdout).ok()?)
}

fn parse(line: &str) -> Option<User> {
    let mut fields = line.trim_end().split(':');
    let login = fields.next().filter(|login| !login.is_empty())?;
    // Behind the name may be a room and phone numbers.
    let name = fields.nth(3)?.split(',').next().unwrap_or_default().trim();
    Some(User {
        login: login.to_owned(),
        name: if name.is_empty() { login } else { name }.to_owned(),
    })
}

/// What checks passwords here. `None` on a computer where nothing would, so
/// its screen must not be locked by us.
pub fn service() -> Option<&'static str> {
    let is_there = |name: &&str| FOLDERS.iter().any(|one| Path::new(one).join(name).exists());
    SERVICES.into_iter().find(is_there)
}

/// Takes a second or more after a wrong password, as PAM makes guessing slow.
/// `said` hears what PAM has to say meanwhile, such as to use the fingerprint
/// reader.
///
/// An account that expired still opens the screen: its owner is logged in, and
/// would lose what they were doing.
pub fn check(
    service: &str,
    user: &User,
    password: String,
    said: impl Fn(String),
) -> Result<(), Refused> {
    let answers = Answers {
        password: RefCell::new(Some(password)),
        said,
    };
    let attempt = || {
        TransactionBuilder::new_with_service(service)
            .username(&user.login)
            .build(answers.into_conversation())?
            .authenticate(AuthnFlags::empty())
    };
    attempt().map_err(|error| match error {
        ErrorCode::AuthenticationError
        | ErrorCode::UserUnknown
        | ErrorCode::PermissionDenied
        | ErrorCode::AuthTokError => Refused::Wrong,
        ErrorCode::MaxTries => Refused::TooMany,
        ErrorCode::ConversationError => Refused::More,
        other => Refused::Broken(other),
    })
}

struct Answers<F> {
    /// Gone once it was given: a second question is about something else.
    password: RefCell<Option<String>>,
    said: F,
}

impl<F: Fn(String)> ConversationAdapter for Answers<F> {
    fn prompt(&self, _: impl AsRef<OsStr>) -> PamResult<OsString> {
        Err(ErrorCode::ConversationError)
    }

    fn masked_prompt(&self, _: impl AsRef<OsStr>) -> PamResult<OsString> {
        let password = self.password.take();
        password
            .map(OsString::from)
            .ok_or(ErrorCode::ConversationError)
    }

    fn error_msg(&self, message: impl AsRef<OsStr>) {
        self.info_msg(message);
    }

    fn info_msg(&self, message: impl AsRef<OsStr>) {
        (self.said)(message.as_ref().to_string_lossy().into_owned());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_name_is_read_as_people_write_it() {
        let user = |line| parse(line).map(|user| (user.login, user.name));
        let pair = |login: &str, name: &str| Some((login.to_owned(), name.to_owned()));
        assert_eq!(
            user("kim:x:1000:1000:Kim Peters,12,,:/home/kim:/bin/bash\n"),
            pair("kim", "Kim Peters")
        );
        assert_eq!(
            user("kim:x:1000:1000::/home/kim:/bin/sh"),
            pair("kim", "kim")
        );
        assert_eq!(user(""), None);
    }

    #[test]
    fn nobody_gets_in_through_a_service_that_is_not_there() {
        let user = parse("nobody-here:x:1:1::/:/bin/sh").unwrap();
        let result = check("seized-desktop-no-such-service", &user, "x".into(), |_| {});
        assert!(result.is_err());
    }

    #[test]
    fn a_second_question_does_not_get_the_password() {
        let answers = Answers {
            password: RefCell::new(Some("secret".into())),
            said: |_| {},
        };
        assert_eq!(answers.masked_prompt("Password:"), Ok("secret".into()));
        assert_eq!(
            answers.masked_prompt("Code:"),
            Err(ErrorCode::ConversationError)
        );
        assert!(answers.prompt("Name:").is_err());
    }
}
