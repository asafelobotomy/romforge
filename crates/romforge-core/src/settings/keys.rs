/// Credentials for the online sources that need them. All optional.
#[derive(Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Keys {
    /// ScreenScraper developer credentials (issued to an app).
    pub screenscraper_dev_id: Option<String>,
    pub screenscraper_dev_password: Option<String>,
    /// ScreenScraper user account (optional; raises the request limits).
    pub screenscraper_user: Option<String>,
    pub screenscraper_password: Option<String>,
    pub steamgriddb_key: Option<String>,
    /// IGDB goes through a Twitch application.
    pub igdb_client_id: Option<String>,
    pub igdb_client_secret: Option<String>,
}

/// Says which keys are set, never what they are.
impl std::fmt::Debug for Keys {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let set = |v: &Option<String>| if v.is_some() { "set" } else { "-" };
        f.debug_struct("Keys")
            .field("screenscraper_dev_id", &set(&self.screenscraper_dev_id))
            .field(
                "screenscraper_dev_password",
                &set(&self.screenscraper_dev_password),
            )
            .field("screenscraper_user", &set(&self.screenscraper_user))
            .field("screenscraper_password", &set(&self.screenscraper_password))
            .field("steamgriddb_key", &set(&self.steamgriddb_key))
            .field("igdb_client_id", &set(&self.igdb_client_id))
            .field("igdb_client_secret", &set(&self.igdb_client_secret))
            .finish()
    }
}

/// What a set secret looks like outside the core (the app's settings
/// form); saving it back keeps the stored value.
pub const MASK: &str = "••••••••";

impl Keys {
    /// The secrets (passwords, keys) masked; ids and user names as they are.
    pub fn masked(&self) -> Keys {
        let m = |v: &Option<String>| v.as_ref().map(|_| MASK.to_owned());
        Keys {
            screenscraper_dev_password: m(&self.screenscraper_dev_password),
            screenscraper_password: m(&self.screenscraper_password),
            steamgriddb_key: m(&self.steamgriddb_key),
            igdb_client_secret: m(&self.igdb_client_secret),
            ..self.clone()
        }
    }

    /// `self` from a form that got [`Keys::masked`]: a field still showing
    /// the mask keeps the `stored` value.
    pub fn unmasked(self, stored: &Keys) -> Keys {
        let keep = |v: Option<String>, old: &Option<String>| {
            if v.as_deref() == Some(MASK) {
                old.clone()
            } else {
                v
            }
        };
        Keys {
            screenscraper_dev_password: keep(
                self.screenscraper_dev_password,
                &stored.screenscraper_dev_password,
            ),
            screenscraper_password: keep(self.screenscraper_password, &stored.screenscraper_password),
            steamgriddb_key: keep(self.steamgriddb_key, &stored.steamgriddb_key),
            igdb_client_secret: keep(self.igdb_client_secret, &stored.igdb_client_secret),
            ..self
        }
    }

    /// (setting key, value) pairs, in a fixed order.
    pub(super) fn fields(&self) -> [(&'static str, Option<String>); 7] {
        [
            (
                super::key::SCREENSCRAPER_DEV_ID,
                self.screenscraper_dev_id.clone(),
            ),
            (
                super::key::SCREENSCRAPER_DEV_PASSWORD,
                self.screenscraper_dev_password.clone(),
            ),
            (super::key::SCREENSCRAPER_USER, self.screenscraper_user.clone()),
            (
                super::key::SCREENSCRAPER_PASSWORD,
                self.screenscraper_password.clone(),
            ),
            (super::key::STEAMGRIDDB_KEY, self.steamgriddb_key.clone()),
            (super::key::IGDB_CLIENT_ID, self.igdb_client_id.clone()),
            (super::key::IGDB_CLIENT_SECRET, self.igdb_client_secret.clone()),
        ]
    }

    pub(super) fn trimmed(&self) -> Keys {
        let t = |v: &Option<String>| v.as_ref().map(|s| s.trim().to_owned()).filter(|s| !s.is_empty());
        Keys {
            screenscraper_dev_id: t(&self.screenscraper_dev_id),
            screenscraper_dev_password: t(&self.screenscraper_dev_password),
            screenscraper_user: t(&self.screenscraper_user),
            screenscraper_password: t(&self.screenscraper_password),
            steamgriddb_key: t(&self.steamgriddb_key),
            igdb_client_id: t(&self.igdb_client_id),
            igdb_client_secret: t(&self.igdb_client_secret),
        }
    }

    pub fn screenscraper(&self) -> bool {
        self.screenscraper_dev_id.is_some() && self.screenscraper_dev_password.is_some()
    }

    pub fn steamgriddb(&self) -> bool {
        self.steamgriddb_key.is_some()
    }

    pub fn igdb(&self) -> bool {
        self.igdb_client_id.is_some() && self.igdb_client_secret.is_some()
    }
}

/// `abc…xyz` for display: enough to recognize a key, not to use it.
pub fn mask(secret: &str) -> String {
    let n = secret.chars().count();
    if n <= 8 {
        "•".repeat(n.max(4))
    } else {
        let head: String = secret.chars().take(3).collect();
        let tail: String = secret.chars().skip(n - 3).collect();
        format!("{head}…{tail}")
    }
}
