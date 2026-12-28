use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::CoreError;

const FILE: &str = "settings.json";

/// The client ID of the user's own GitHub OAuth app. It is public: the device flow sends it with
/// no secret.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String")]
pub struct ClientId(String);

impl ClientId {
    pub(crate) fn parse(raw: &str) -> Result<Self, CoreError> {
        Self::try_from(raw.to_owned()).map_err(CoreError::other)
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for ClientId {
    type Error = &'static str;

    fn try_from(raw: String) -> Result<Self, Self::Error> {
        let value = raw.trim();
        let plausible = !value.is_empty()
            && value.len() <= 100
            && value
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'));
        if plausible {
            Ok(Self(value.to_owned()))
        } else {
            Err(
                "That is not a client ID. Copy the Client ID from your OAuth app's page on \
                 GitHub: letters and digits with no spaces.",
            )
        }
    }
}

/// How a card on the Project board lays out its parts, in Lanes, Readiness and Graph. The control is
/// **Move to**, or the lane name in the Graph. The parent line and pills run below in every layout.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CardLayout {
    /// One column: the number and the control on the top row, then the title and the labels.
    #[default]
    Stacked,
    /// Two columns: the number and title on the left, the control and the labels on the right.
    TitleLeft,
    /// The same two columns swapped.
    TitleRight,
}

/// Minutes between automatic refreshes of the view on screen, from 1 to 1440. The floor keeps the
/// setting from spending the rate limit, and the ceiling keeps the interface's timer under the
/// 2^31-1 ms a `setTimeout` accepts, past which it fires at once.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u32", into = "u32")]
pub struct RefreshMinutes(u32);

impl RefreshMinutes {
    pub const MIN: u32 = 1;
    pub const MAX: u32 = 1440;

    pub fn get(self) -> u32 {
        self.0
    }
}

impl Default for RefreshMinutes {
    fn default() -> Self {
        Self(5)
    }
}

impl TryFrom<u32> for RefreshMinutes {
    type Error = String;

    fn try_from(minutes: u32) -> Result<Self, Self::Error> {
        if (Self::MIN..=Self::MAX).contains(&minutes) {
            Ok(Self(minutes))
        } else {
            Err(format!(
                "The refresh interval must be from {} to {} minutes, not {minutes}.",
                Self::MIN,
                Self::MAX
            ))
        }
    }
}

impl From<RefreshMinutes> for u32 {
    fn from(minutes: RefreshMinutes) -> Self {
        minutes.0
    }
}

/// What a link in rendered Markdown does when no approved site matches it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExternalLinks {
    /// The link does nothing.
    Nothing,
    /// A dialog shows the address and opens it only when the user says so.
    #[default]
    Ask,
    /// The link opens in the browser with no prompt.
    Open,
}

/// A site whose `https` links open at once: a host name matched exactly, or `*.` and a host name,
/// which matches every subdomain of it but not the name itself. Stored lowercase.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct ApprovedSite(String);

impl ApprovedSite {
    const MAX_HOST: usize = 253;

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for ApprovedSite {
    type Error = String;

    fn try_from(raw: String) -> Result<Self, Self::Error> {
        let value = raw.trim().to_ascii_lowercase();
        let host = value.strip_prefix("*.").unwrap_or(&value);
        let valid = !host.is_empty()
            && host.len() <= Self::MAX_HOST
            && host.split('.').all(|label| {
                !label.is_empty()
                    && label
                        .chars()
                        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
            });
        if valid {
            Ok(Self(value))
        } else {
            Err(format!(
                "\"{}\" is not a site. Enter a host name such as docs.rs, or *. and a host name \
                 such as *.example.com: letters, digits, hyphens and dots, with no scheme or path.",
                raw.trim()
            ))
        }
    }
}

impl From<ApprovedSite> for String {
    fn from(site: ApprovedSite) -> Self {
        site.0
    }
}

/// The user's choices on the Settings page. A key missing from `settings.json`, as in a file
/// written before these settings existed, gets its default.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub card_layout: CardLayout,
    pub auto_refresh: bool,
    pub auto_refresh_minutes: RefreshMinutes,
    /// The names of the lanes that start folded in the Project view's Lanes mode, the first time a
    /// board is shown in a session. The interface matches them trimmed and in any case.
    pub start_folded_lanes: Vec<String>,
    /// The same for the Readiness mode.
    pub start_folded_readiness: Vec<String>,
    /// Whether the Files view opens a Markdown file rendered rather than as its source.
    pub markdown_preview: bool,
    /// Whether long lines in the Files view and in a card's code blocks wrap rather than scroll
    /// sideways.
    pub word_wrap: bool,
    /// What a link in rendered Markdown does when no approved site matches it.
    pub external_links: ExternalLinks,
    /// The sites whose `https` links in rendered Markdown open at once. A saved empty list stays
    /// empty; only a missing key gets the default.
    pub approved_sites: Vec<ApprovedSite>,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            card_layout: CardLayout::default(),
            auto_refresh: true,
            auto_refresh_minutes: RefreshMinutes::default(),
            start_folded_lanes: Vec::new(),
            start_folded_readiness: vec!["Done".to_owned()],
            markdown_preview: true,
            word_wrap: true,
            external_links: ExternalLinks::default(),
            approved_sites: vec![ApprovedSite("github.com".to_owned())],
        }
    }
}

#[derive(Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Settings {
    client_id: Option<ClientId>,
    #[serde(flatten)]
    preferences: Preferences,
}

/// `%APPDATA%\git-viewme` on Windows.
fn settings_dir() -> Result<PathBuf, CoreError> {
    dirs::config_dir()
        .map(|dir| dir.join("git-viewme"))
        .ok_or_else(|| CoreError::other("This system has no folder for app settings."))
}

fn parse(text: &str) -> Result<Settings, serde_json::Error> {
    serde_json::from_str(text)
}

/// The preferences a `settings.json` holds, with the default for each one it leaves out.
pub fn preferences_from_json(text: &str) -> Result<Preferences, CoreError> {
    parse(text)
        .map(|settings| settings.preferences)
        .map_err(|error| CoreError::other(format!("The settings are not valid ({error}).")))
}

fn read(dir: &Path) -> Result<Settings, CoreError> {
    let path = dir.join(FILE);
    match fs::read_to_string(&path) {
        Ok(text) => parse(&text).map_err(|error| {
            CoreError::other(format!(
                "{} is not valid ({error}). Fix it or delete it.",
                path.display()
            ))
        }),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(Settings::default()),
        Err(error) => Err(CoreError::other(format!(
            "Could not read {}: {error}",
            path.display()
        ))),
    }
}

/// Writes a temporary file and renames it over the old one, so a crash never leaves half a file.
fn write(dir: &Path, settings: &Settings) -> Result<(), CoreError> {
    let path = dir.join(FILE);
    let temp = dir.join(format!("{FILE}.tmp"));
    let text = serde_json::to_string_pretty(settings).expect("settings serialize to JSON");
    fs::create_dir_all(dir)
        .and_then(|()| fs::write(&temp, text))
        .and_then(|()| fs::rename(&temp, &path))
        .map_err(|error| CoreError::other(format!("Could not save {}: {error}", path.display())))
}

pub fn client_id() -> Result<Option<ClientId>, CoreError> {
    Ok(read(&settings_dir()?)?.client_id)
}

/// Keeps the saved preferences. A file that cannot be read is replaced, with default preferences,
/// because otherwise a broken file would block the user from entering a new ID.
pub fn save_client_id(raw: &str) -> Result<ClientId, CoreError> {
    save_client_id_in(&settings_dir()?, raw)
}

fn save_client_id_in(dir: &Path, raw: &str) -> Result<ClientId, CoreError> {
    let client_id = ClientId::parse(raw)?;
    let mut settings = read(dir).unwrap_or_default();
    settings.client_id = Some(client_id.clone());
    write(dir, &settings)?;
    Ok(client_id)
}

pub fn preferences() -> Result<Preferences, CoreError> {
    Ok(read(&settings_dir()?)?.preferences)
}

/// Keeps the saved client ID. A file that cannot be read is an error and is left as it is, so
/// saving a preference never drops the client ID.
pub fn save_preferences(preferences: Preferences) -> Result<Preferences, CoreError> {
    save_preferences_in(&settings_dir()?, preferences)
}

fn save_preferences_in(dir: &Path, preferences: Preferences) -> Result<Preferences, CoreError> {
    let mut settings = read(dir)?;
    settings.preferences = preferences.clone();
    write(dir, &settings)?;
    Ok(preferences)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("git-viewme-settings-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    fn with_id(id: &str) -> Settings {
        Settings {
            client_id: Some(ClientId::parse(id).unwrap()),
            preferences: Preferences::default(),
        }
    }

    fn chosen() -> Preferences {
        Preferences {
            card_layout: CardLayout::TitleRight,
            auto_refresh: false,
            auto_refresh_minutes: RefreshMinutes::try_from(12).unwrap(),
            start_folded_lanes: vec!["In progress".to_owned()],
            start_folded_readiness: Vec::new(),
            markdown_preview: false,
            word_wrap: false,
            external_links: ExternalLinks::Open,
            approved_sites: vec![ApprovedSite::try_from("docs.rs".to_owned()).unwrap()],
        }
    }

    #[test]
    fn save_preferences_keeps_the_client_id_and_reads_back_the_fold_template() {
        let dir = temp_dir("fold-template");
        save_client_id_in(&dir, "Ov23liTestClient").unwrap();
        let template = Preferences {
            start_folded_lanes: vec!["Backlog".to_owned()],
            ..Preferences::default()
        };

        save_preferences_in(&dir, template).unwrap();

        let settings = read(&dir).unwrap();
        assert_eq!(settings.client_id, with_id("Ov23liTestClient").client_id);
        assert_eq!(settings.preferences.start_folded_lanes, ["Backlog"]);
        assert_eq!(settings.preferences.start_folded_readiness, ["Done"]);
    }

    #[test]
    fn save_client_id_keeps_the_preferences() {
        let dir = temp_dir("client-id-keeps");
        save_preferences_in(&dir, chosen()).unwrap();

        save_client_id_in(&dir, "Ov23liTestClient").unwrap();

        let settings = read(&dir).unwrap();
        assert_eq!(settings.preferences, chosen());
        assert_eq!(settings.client_id, with_id("Ov23liTestClient").client_id);
    }

    #[test]
    fn save_preferences_keeps_the_client_id() {
        let dir = temp_dir("preferences-keep");
        save_client_id_in(&dir, "Ov23liTestClient").unwrap();

        save_preferences_in(&dir, chosen()).unwrap();

        let settings = read(&dir).unwrap();
        assert_eq!(settings.client_id, with_id("Ov23liTestClient").client_id);
        assert_eq!(settings.preferences, chosen());
    }

    #[test]
    fn save_client_id_replaces_a_file_that_does_not_parse() {
        let dir = temp_dir("client-id-replaces");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(FILE), "{ not json").unwrap();

        save_client_id_in(&dir, "Ov23liTestClient").unwrap();

        assert_eq!(read(&dir).unwrap(), with_id("Ov23liTestClient"));
    }

    #[test]
    fn save_preferences_refuses_a_file_that_does_not_parse_and_leaves_it() {
        let dir = temp_dir("preferences-refuses");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(FILE), "{ not json").unwrap();

        assert!(save_preferences_in(&dir, chosen()).is_err());
        assert_eq!(fs::read_to_string(dir.join(FILE)).unwrap(), "{ not json");
    }

    #[test]
    fn read_with_no_file_is_default() {
        let dir = temp_dir("missing");

        assert_eq!(read(&dir).unwrap(), Settings::default());
    }

    #[test]
    fn write_then_read_returns_the_client_id_and_creates_the_folder() {
        let dir = temp_dir("round-trip").join("nested");

        write(&dir, &with_id("Ov23liTestClient")).unwrap();

        assert_eq!(read(&dir).unwrap(), with_id("Ov23liTestClient"));
        assert!(!dir.join("settings.json.tmp").exists());
    }

    #[test]
    fn write_replaces_an_earlier_client_id() {
        let dir = temp_dir("replace");
        write(&dir, &with_id("Ov23liFirst")).unwrap();

        write(&dir, &with_id("Ov23liSecond")).unwrap();

        assert_eq!(read(&dir).unwrap(), with_id("Ov23liSecond"));
    }

    #[test]
    fn write_of_no_client_id_reads_back_as_none() {
        let dir = temp_dir("cleared");
        write(&dir, &with_id("Ov23liFirst")).unwrap();

        write(&dir, &Settings::default()).unwrap();

        assert_eq!(read(&dir).unwrap().client_id, None);
    }

    #[test]
    fn read_of_malformed_json_is_an_error_naming_the_file() {
        let dir = temp_dir("malformed");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(FILE), "{ not json").unwrap();

        let error = read(&dir).unwrap_err();

        assert!(
            matches!(&error, CoreError::Other { message } if message.contains("settings.json"))
        );
    }

    #[test]
    fn read_of_an_invalid_saved_client_id_is_an_error() {
        let dir = temp_dir("invalid-saved");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(FILE), r#"{"client_id":"two words"}"#).unwrap();

        assert!(read(&dir).is_err());
    }

    #[test]
    fn parse_trims_surrounding_whitespace() {
        assert_eq!(
            ClientId::parse("  Ov23liTestClient\n").unwrap().as_str(),
            "Ov23liTestClient"
        );
    }

    #[test]
    fn parse_rejects_empty_spaced_and_odd_input() {
        for raw in [
            "",
            "   ",
            "Ov23 li",
            "Ov23li/../x",
            "Ov23li\"",
            &"a".repeat(101),
        ] {
            assert!(
                matches!(ClientId::parse(raw), Err(CoreError::Other { .. })),
                "{raw:?} was accepted"
            );
        }
    }
}
