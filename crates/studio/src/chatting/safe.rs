//! Keeps what opens the providers: in the Keychain on a Mac, and never in a file. Asking it can
//! take long, as the system may want to know first whether that is right, so it is only used in
//! threads of their own.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use rune::credentials::{CredentialError, Credentials};
use studio_chat::provider::{Keeper, Secret};
use studio_chat::{Added, Kind, Opened, Trouble};

/// What the system calls the place where keys are kept.
pub const STORE: &str = if cfg!(target_os = "macos") {
    "your Keychain"
} else if cfg!(windows) {
    "Credential Manager"
} else {
    "your keyring"
};

/// What the entries are called there.
const NAME: &str = "Lumen Studio Chat";

#[derive(Clone)]
pub struct Safe {
    credentials: Credentials,
    /// Those that were taken out already, so that nobody is asked twice.
    keepers: Arc<Mutex<HashMap<String, Arc<Keeper>>>>,
}

impl Safe {
    /// The one of the system. Tests have one that is empty and gone afterwards.
    pub fn new() -> Safe {
        let credentials = if cfg!(test) { Credentials::memory() } else { Credentials::system() };
        Safe { credentials, keepers: Arc::default() }
    }

    /// What opens a provider.
    pub fn keeper(&self, added: &Added) -> Result<Arc<Keeper>, Trouble> {
        let id = &added.provider.id;
        let mut keepers = self.keepers.lock().unwrap_or_else(|it| it.into_inner());
        if let Some(keeper) = keepers.get(id) {
            return Ok(Arc::clone(keeper));
        }
        let secret = match added.opened {
            Opened::Free => Secret::None,
            _ => {
                let lost = |why: String| Trouble::new(Kind::Key, why);
                let found = self.credentials.read_account(NAME, id).map_err(|why| {
                    lost(format!("can't read the key of {}: {}", added.provider.name, told(&why)))
                })?;
                let text = found.and_then(|it| String::from_utf8(it.secret().to_vec()).ok());
                text.map(|it| Secret::of_text(&it)).filter(|it| *it != Secret::None).ok_or_else(
                    || {
                        let name = &added.provider.name;
                        lost(format!("the key of {name} is no longer in {STORE}"))
                    },
                )?
            }
        };
        let keeper = Arc::new(self.watched(id, secret));
        keepers.insert(id.clone(), Arc::clone(&keeper));
        Ok(keeper)
    }

    /// One that writes a login again when it was renewed. The old one is worth nothing then.
    fn watched(&self, id: &str, secret: Secret) -> Keeper {
        let (credentials, id) = (self.credentials.clone(), id.to_owned());
        Keeper::new(secret, move |new| {
            if let Err(why) = credentials.write_account(NAME, &id, new.to_text().as_bytes()) {
                eprintln!("can't keep the login: {}", told(&why));
            }
        })
    }

    /// Puts something in, in the place of what was there for this provider.
    pub fn put(&self, id: &str, secret: Secret) -> Result<(), String> {
        if secret != Secret::None {
            self.credentials
                .write_account(NAME, id, secret.to_text().as_bytes())
                .map_err(|why| format!("can't write to {STORE}: {}", told(&why)))?;
        }
        let keeper = Arc::new(self.watched(id, secret));
        let mut keepers = self.keepers.lock().unwrap_or_else(|it| it.into_inner());
        keepers.insert(id.to_owned(), keeper);
        Ok(())
    }

    /// Takes something out for good, and answers what it was.
    pub fn remove(&self, added: &Added) -> Option<Arc<Keeper>> {
        let keeper = self.keeper(added).ok();
        let id = &added.provider.id;
        self.keepers.lock().unwrap_or_else(|it| it.into_inner()).remove(id);
        if added.opened != Opened::Free
            && let Err(why) = self.credentials.delete_account(NAME, id)
        {
            eprintln!("can't delete the key of {}: {}", added.provider.name, told(&why));
        }
        keeper
    }
}

fn told(why: &CredentialError) -> String {
    why.to_string()
}
