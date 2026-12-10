//! Public operations for the local companion API. Doc comments feed CLI, GUI and MCP discovery.
use crate::{CatalogEntry, GameSettings};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "operation", rename_all = "snake_case", deny_unknown_fields)]
pub enum AppCommand {
    /// Start the selected profile's engine, or return the identity of its existing process.
    #[serde(deserialize_with = "no_arguments")]
    Start,
    /// Report the running engine, profile, room and worker capacity. A stopped engine stays stopped.
    #[serde(deserialize_with = "no_arguments")]
    Status,
    /// Read the current desktop view, including install paths, cached map IDs and room invitations.
    #[serde(deserialize_with = "no_arguments")]
    Snapshot,
    /// Read effective versioned profile settings, revisions and any external editor errors.
    #[serde(deserialize_with = "no_arguments")]
    GetSettings,
    /// Update runtime and notification options using engine_revision from get_settings.
    SetEngineOptions {
        revision: String,
        options: crate::EngineOptions,
    },
    /// Update the shared theme and page order using frontend_revision from get_settings.
    SetAppearance {
        revision: String,
        theme: crate::AppearanceTheme,
        navigation: Vec<String>,
    },
    /// Save native window geometry using frontend_revision. Requires the native graphics client.
    SetPlacement {
        revision: String,
        window: Option<crate::WindowPlacement>,
    },
    /// Mark a completed job's notification read. The job remains in recent history.
    MarkJobRead { id: String },
    /// List up to 32 retained jobs newest first, including read and unread outcomes. Pass next_cursor as cursor to read the next page. Use get_job for one submission's result.
    ListJobs {
        /// Omit for the newest page, or copy next_cursor from the preceding result.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cursor: Option<String>,
    },
    /// Read a job by the ID returned when a command was accepted. Completed results survive restarts.
    GetJob { id: String },
    /// Inspect the staged files, proposed main package, validation issues, reviewed destination and exact revision. If destination_changed, refresh with edit_import before applying.
    InspectDraft { id: String },
    /// Discover installed Steam and Epic games. Read snapshot.installs for the resulting choices.
    #[serde(deserialize_with = "no_arguments")]
    Discover,
    /// Inspect local routing and virtual adapter availability. The job result reports network diagnostics.
    #[serde(deserialize_with = "no_arguments")]
    DiagnoseNetwork,
    /// Select a game using a root path from snapshot.installs.
    SelectInstall { path: String },
    /// Validate and select a manually located installation. Use steam or epic:<application-id>.
    SelectManualInstall { root: String, launcher: String },
    /// Stage a .udk, .upk, ZIP or folder from this computer. Inspect the draft ID in the job result before applying it.
    StageImport {
        path: String,
        main_file: Option<String>,
    },
    /// Prepare a new revision using the last inspected revision and a main_file from its files. Resubmit the same values to refresh a changed destination.
    EditImport {
        id: String,
        revision: u64,
        main_file: String,
        name: String,
        author: String,
    },
    /// Discard an unapplied draft at its current revision and release the staged files.
    DiscardDraft { id: String, revision: u64 },
    /// Commit the exact inspected import revision. Repeating a successful apply returns the same map ID.
    ApplyImport { id: String, revision: u64 },
    /// Host an invitation room using a map ID from snapshot.maps. The invitation appears in the shared snapshot.
    Host {
        name: String,
        player: String,
        map_id: String,
        settings: GameSettings,
        public: bool,
    },
    /// Join a room using the host's invitation or an entry in snapshot.public_rooms. Synchronizes its map.
    Join { invite: String, player: String },
    /// Leave the current room and release its virtual network. The broker restores files when the game closes.
    #[serde(deserialize_with = "no_arguments")]
    Leave,
    /// Publish the local player's readiness after preparing the map and LAN.
    Ready { ready: bool },
    /// Prepare the room's map and virtual LAN on the selected installation while Rocket League is closed.
    #[serde(deserialize_with = "no_arguments")]
    Prepare,
    /// Restore the original game files from the guarded journal after leaving the room and closing the game.
    #[serde(deserialize_with = "no_arguments")]
    Restore,
    /// Launch the selected game after preparation. The player completes hosting or joining in the native LAN menus.
    #[serde(deserialize_with = "no_arguments")]
    Launch,
    /// Remove a room member by endpoint from snapshot.room.members. The host may also ban rejoining.
    Kick { endpoint: String, ban: bool },
    /// Select a community by its HTTPS URL or disconnect with an empty URL. Refreshes its rooms and friends.
    SetServer { url: String },
    /// Refresh the selected community's room directory and friend list in the snapshot.
    #[serde(deserialize_with = "no_arguments")]
    RefreshRooms,
    /// Refresh permitted map sources. Inspect snapshot.catalog for entries to download.
    #[serde(deserialize_with = "no_arguments")]
    RefreshCatalog,
    /// Download an entry from snapshot.catalog into a review draft. The result contains the draft ID.
    DownloadMap { entry: CatalogEntry },
    /// Set a cached map's favorite flag using its map ID and the expected current flag from snapshot.maps.
    Favorite {
        id: String,
        expected: bool,
        favorite: bool,
    },
    /// Remove the cached copy of a map by ID when outside a room. The original import source is preserved.
    RemoveMap { id: String },
    /// Export a redacted diagnostic report from the running engine to the supplied local path.
    ExportDiagnostics { path: String },
    /// Update a community friendship. Use a peer's identity and request, accept, remove or block.
    Friend { identity: String, action: String },
    /// Open the selected community's Discord account-linking flow.
    #[serde(deserialize_with = "no_arguments")]
    DiscordLogin,
    /// Enable or disable Discord presence for this profile.
    DiscordPresence { enabled: bool },
    /// Cancel a pending map transfer. A room synchronization is cancelled by leaving its room.
    #[serde(deserialize_with = "no_arguments")]
    CancelTransfer,
    /// Stop an idle profile for a managed update. A room or pending operation defers promotion.
    #[serde(deserialize_with = "no_arguments")]
    StopForUpdate,
    /// Drain accepted work, release the room and stop this profile's engine.
    #[serde(deserialize_with = "no_arguments")]
    Shutdown,
}

// Serde's internally tagged unit variants normally ignore all remaining fields.
fn no_arguments<'de, D: serde::Deserializer<'de>>(input: D) -> Result<(), D::Error> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Empty {}
    Empty::deserialize(input).map(|_| ())
}

impl AppCommand {
    pub fn passive(&self) -> bool {
        match self {
            Self::Status
            | Self::Snapshot
            | Self::GetSettings
            | Self::ListJobs { .. }
            | Self::GetJob { .. }
            | Self::InspectDraft { .. }
            | Self::DiagnoseNetwork
            | Self::ExportDiagnostics { .. }
            | Self::StopForUpdate
            | Self::Shutdown => true,
            Self::Start
            | Self::SetEngineOptions { .. }
            | Self::SetAppearance { .. }
            | Self::SetPlacement { .. }
            | Self::MarkJobRead { .. }
            | Self::Discover
            | Self::SelectInstall { .. }
            | Self::SelectManualInstall { .. }
            | Self::StageImport { .. }
            | Self::EditImport { .. }
            | Self::DiscardDraft { .. }
            | Self::ApplyImport { .. }
            | Self::Host { .. }
            | Self::Join { .. }
            | Self::Leave
            | Self::Ready { .. }
            | Self::Prepare
            | Self::Restore
            | Self::Launch
            | Self::Kick { .. }
            | Self::SetServer { .. }
            | Self::RefreshRooms
            | Self::RefreshCatalog
            | Self::DownloadMap { .. }
            | Self::Favorite { .. }
            | Self::RemoveMap { .. }
            | Self::Friend { .. }
            | Self::DiscordLogin
            | Self::DiscordPresence { .. }
            | Self::CancelTransfer => false,
        }
    }
}
