//! Typed, versioned commands shared by GPUI, automation clients and tool adapters.
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
pub const VERSION: u32 = 1;

#[derive(Serialize, Deserialize, JsonSchema, Debug)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub id: u64,
    pub command: Command,
}

#[derive(Serialize, Deserialize, JsonSchema, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Page {
    Home,
    Ai,
    AiTasks,
    AiMembers,
    Assistant,
    Workbench,
    Favorites,
    Files,
    Terminal,
    Editor,
    Tools,
    Calculator,
    Reminders,
    All,
    Agenda,
    Starred,
    Overdue,
    Open,
    Done,
    Notes,
    Browser,
    Data,
}

#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, Copy, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FileFilter {
    #[default]
    All,
    Folders,
    Files,
    Documents,
    Images,
    Media,
    Archives,
    Code,
}

#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, Copy, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ProjectOrder {
    #[default]
    Default,
    Name,
    Path,
    Recent,
    Oldest,
}

#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, Copy, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FileColumn {
    #[default]
    Name,
    Modified,
    Type,
    Size,
}

#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, Copy, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum TimelinePeriod {
    #[default]
    None,
    Day,
    Week,
    Month,
}

#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, Copy, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum ReminderFilter {
    #[default]
    All,
    Running,
    Due,
    Paused,
    Acknowledged,
}

#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, Copy, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum ReminderKind {
    #[default]
    All,
    Countdown,
    Scheduled,
}

#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum ReminderSchedule {
    Countdown { seconds: u32 },
    Scheduled { date: String, time: String },
}

#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, Copy)]
#[serde(rename_all = "snake_case")]
pub enum MemoryAction {
    Read,
    Clear,
    Recall,
    Store,
    Add,
    Subtract,
}

#[derive(Serialize, Deserialize, JsonSchema, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CapturePanel {
    #[default]
    Home,
    Screenshot,
    Recording,
}

#[derive(Serialize, Deserialize, JsonSchema, Debug)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Command {
    /// Return protocol version and JSON Schema.
    Describe {},
    /// Current page and item counts, without document bodies.
    State {},
    /// Main navigation, secondary pages and their implementation status.
    Navigation {},
    /// Expand one live sidebar group, or collapse it with null.
    SetOpenGroup { group: Option<String> },
    /// Show or hide file shortcuts above the directory list.
    SetFilePlaces { visible: bool },
    /// Session metadata only. Never returns terminal contents or accepts commands.
    ListTerminals {},
    RefreshTerminalGit { id: u64 },
    TerminalProfiles {},
    OpenTerminalProfiles { id: Option<u64> },
    SetTerminalLight { light: bool },
    SetTerminalDisplay { font_size: u8, scrollback: usize },
    SelectTerminal {
        id: u64,
    },
    SetTerminalSidebar {
        open: bool,
    },
    /// Open or select this project's own folder tab.
    OpenProjectTab { id: i64 },
    /// Pin an application shortcut without changing its feature visibility.
    PinApplication { group: String, pinned: bool },
    OpenProjectFiles {
        id: i64,
    },
    FileBrowserState {},
    FilterFiles { filter: FileFilter },
    SortProjects { order: ProjectOrder },
    ProjectView {},
    RefreshProjectStatus {},
    ManageProjectPins {},
    SetProjectPin { id: i64, selected: bool },
    ToggleDrivePicker { open: bool },
    SystemMetrics {},
    /// Read a whitelisted, portable UI settings document and defaults.
    ReadSettingsJson {},
    ValidateSettingsJson {
        content: String,
    },
    /// Requires the current settings snapshot to avoid overwriting another edit.
    SaveSettingsJson {
        content: String,
        expected: String,
    },
    BackupState {},
    BackupNow {},
    SetSystemMetrics {
        visible: bool,
    },
    OpenRecycleBin {},
    RefreshRecycleBin {},
    CloseRecycleBin {},
    RecycleBinState {},
    PreviewPhoto { name: String },
    MovePhoto { next: bool },
    /// Zero fits the panel. Otherwise 25 through 400 percent.
    SetPhotoZoom { percent: u32 },
    EditPhoto { action: String },
    PhotoPreviewState {},
    ClosePhotoPreview {},
    PreviewOffice {
        name: String,
    },
    SelectWorksheet {
        index: usize,
    },
    SetPdfView {
        page: u32,
        zoom: u32,
    },
    ControlMedia {
        playing: Option<bool>,
        position: Option<f64>,
    },
    OfficePreviewState {},
    EditOffice {},
    PrepareOfficeCopy {},
    CloseOfficePreview {},
    FileTabs {},
    NewFileTab {},
    SelectFileTab {
        id: u64,
    },
    CloseFileTab {
        id: u64,
    },
    SortFiles {
        column: FileColumn,
        descending: bool,
    },
    FileHistory {
        forward: bool,
    },
    /// State of the embedded document, without its path or contents.
    EditorState {},
    ReloadEditor {},
    SetEditorWrap {
        enabled: bool,
    },
    SetEditorSearch {
        open: bool,
    },
    PromptEditorLine {},
    AddSelectedFoldersToEditor {},
    AddFolderToEditor {
        child: Option<String>,
    },
    GoToEditorLine {
        line: u32,
    },
    Appearance {},
    NativeUpdateState {},
    PreviewNativeUpdate {},
    CancelNativeUpdatePreview {},
    SetAppearance {
        dark: bool,
        language: String,
    },
    OpenWorkspace {
        name: String,
    },
    AddEditorProject {
        id: i64,
    },
    RemoveEditorRoot {
        id: u64,
    },
    PromptCloseEditorProject {
        id: u64,
    },
    RefreshEditorTree {},
    OpenProjectTree {
        id: i64,
    },
    RegroupEntries {
        ids: Vec<i64>,
        category: String,
    },
    ListTags {},
    SaveTag {
        previous: Option<String>,
        name: String,
        color: String,
    },
    DeleteTag {
        name: String,
    },
    /// Omit name to show all items. An empty name selects items with no assigned tags.
    FilterTag {
        name: Option<String>,
    },
    /// New parent, or omit to move to the top level. Preserve the complete subtree.
    ReparentTodo {
        id: i64,
        parent: Option<i64>,
        before: Option<i64>,
    },
    SetTodoTimeline {
        period: TimelinePeriod,
    },
    TodoTimeline {},
    OrganizeEntry {
        id: i64,
        category: String,
        labels: Vec<String>,
    },
    MoveEntry {
        id: i64,
        before: Option<i64>,
    },
    PreviewFileCreate {
        directory: bool,
        name: Option<String>,
    },
    PreviewRecycle {
        names: Vec<String>,
    },
    CancelRecycle {},
    SelectFiles {
        names: Vec<String>,
    },
    SelectPageFiles {},
    FileSelection {},
    /// Drive kinds and free space. No volume labels or directory contents.
    FileDrives {},
    /// Refresh the list asynchronously while This PC is open.
    RefreshFileDrives {},
    SetFolderFavorite {
        child: Option<String>,
        favorite: bool,
    },
    ManageFolderFavorites {},
    PreviewFileRename {
        names: Vec<String>,
    },
    FileNamesState {},
    StageFiles {
        names: Vec<String>,
        cut: bool,
    },
    FileClipboard {},
    SetPasteConflict {
        name: String,
        skip: bool,
    },
    PreviewArchive {
        names: Vec<String>,
        extract: bool,
    },
    ArchiveState {},
    CancelArchive {},
    PreviewPaste {},
    ClearFileClipboard {},
    CancelFileNames {},
    DiskState {},
    OpenDiskCleanup {},
    DiskCleanupState {},
    PreviewDiskCleanup {},
    RemoteState {},
    CaptureState {},
    /// Navigate only. Starting a capture requires a local user gesture.
    CapturePanel { panel: CapturePanel },
    ColorPickerState {},
    ConfigureCapture {
        display: Option<usize>,
        delay: Option<u32>,
        fps: Option<u32>,
        cursor: Option<bool>,
        /// Set only for the currently open screenshot or recording setup page.
        hide_helper: Option<bool>,
    },
    DesktopState {},
    /// Switch the local desktop companion. Screen observation requires a GUI gesture.
    SetPetMode { enabled: bool },
    PetState {},
    ConfigurePet { follow: bool, coat: u8, scarf: u8 },
    ShortcutState {},
    AssistantState {},
    AssistantDraft { session: i64, text: String },
    AssistantSelectModel { id: String },
    AssistantNew {},
    AssistantSelect { session: i64 },
    AssistantMessages { session: i64, before: Option<i64> },
    AssistantSend { session: i64, text: String, model: String },
    AssistantStop { session: i64 },
    /// Activate an already open document without reading its contents.
    SelectEditorTab {
        id: u64,
    },
    ListReminders {},
    ReminderView {},
    FilterReminders {
        filter: ReminderFilter,
        query: String,
        /// Restrict search, status counts and visible rows to this reminder type.
        #[serde(default)]
        kind: ReminderKind,
    },
    SetCountdownsPaused { ids: Vec<i64>, paused: bool },
    /// Only accepts visible due IDs from reminder_view.due_ids.
    SnoozeReminders { ids: Vec<i64>, minutes: u32 },
    AcknowledgeReminders { ids: Vec<i64> },
    SetReminderScreen { id: i64, screen: bool },
    CopyReminderDraft { id: i64 },
    SetReminderPreset { minutes: u32 },
    /// Omit schedule only when changing the text or screen setting of an existing reminder.
    SaveReminder {
        id: Option<i64>,
        text: String,
        screen: bool,
        schedule: Option<ReminderSchedule>,
    },
    AcknowledgeReminder {
        id: i64,
    },
    DeleteReminder {
        id: i64,
    },
    OpenReminderDraft {
        id: Option<i64>,
    },
    CancelReminderDraft {},
    /// Open a scheduled reminder draft from a task. No reminder is saved.
    PrepareTodoReminder {
        id: i64,
    },
    AddReminder {
        text: String,
        minutes: u32,
    },
    /// Schedule once in local time. Use YYYY-MM-DD and HH:MM, in the future.
    AddReminderAt {
        text: String,
        date: String,
        time: String,
    },
    /// Freeze a running countdown or resume it using the stored remaining seconds.
    SetReminderPaused {
        id: i64,
        paused: bool,
    },
    /// Reschedule an already due reminder by 5 (default), 15 or 30 minutes.
    SnoozeReminder {
        id: i64,
        minutes: Option<u32>,
    },
    /// Evaluate local arithmetic (including right-associative ^ powers) and update history.
    Calculate {
        expression: String,
    },
    CalculatorHistory {},
    CalculatorState {},
    InsertLastResult {},
    CalculatorMemory { action: MemoryAction },
    RecallCalculation { index: usize, expression: bool },
    /// Load the installed-app list in the tools view. Entries have transient IDs.
    SystemAppsList {
        #[serde(default)]
        refresh: bool,
    },
    SystemAppsState {},
    AppShortcutsState {},
    SystemAppsPage { page: usize },
    /// Preview an action only. Execution requires a local user click.
    SystemAppsAction {
        action: SystemAppAction,
        id: Option<u64>,
    },
    ListProjects {},
    /// Request a background Git branch refresh. Poll list_projects for git.status.
    MachineProfiles {},
    RenameMachine { name: String, new_name: String },
    PromptDeleteMachine { name: String },
    OpenProjectLauncher { id: i64 },
    ProjectDialogState {},
    CloseProjectDialog {},
    SelectMachine {
        name: String,
        #[serde(default)]
        create: bool,
    },
    MapProject {
        id: i64,
        path: Option<String>,
    },
    GroupProject {
        id: i64,
        machine: String,
        workspace: String,
    },
    OpenProjectBranches {
        id: i64,
    },
    ProjectBranches {},
    ProjectBranchPage {
        page: usize,
    },
    /// Show a page of local changes in the GUI. Zero restores the branch list.
    ProjectChangePage {
        page: usize,
    },
    /// GUI-only diff by one-based row within the visible page. Zero returns to the list.
    ProjectChangeDiff {
        index: usize,
    },
    /// Filter the local change list. Neither the query nor file paths are returned.
    FilterProjectChanges {
        text: String,
        kind: ChangeKind,
    },
    /// Open or cancel a local review. The protocol never executes a Git write.
    ReviewProjectChanges {
        action: ChangeReview,
        index: Option<usize>,
    },
    FilterProjectBranches {
        text: String,
    },
    SelectProjectBranch {
        reference: String,
    },
    CloseProjectBranches {},
    RefreshProjectBranch {
        id: i64,
    },
    /// Register a local folder. Does not open it or read files within.
    AddProject {
        path: String,
    },
    FavoriteProject {
        id: i64,
        favorite: bool,
    },
    /// Only removes the shortcut, never touches the underlying directory.
    UnlinkProject {
        id: i64,
    },
    SetCompact {
        compact: bool,
    },
    ConfigureFeature {
        feature: String,
        visible: Option<bool>,
        position: Option<usize>,
    },
    ConfigureGroup {
        group: String,
        visible: Option<bool>,
        position: Option<usize>,
    },
    SetTopmost {
        enabled: bool,
    },
    SetSidebar {
        collapsed: bool,
    },
    Navigate {
        page: Page,
    },
    /// Capture only this instance's main window and return a local PNG path.
    Screenshot {},
    /// Filter the list on the active documents page.
    Search {
        text: String,
    },
    /// Entries matching the active document page and search, in display order.
    ListVisible {},
    /// Read a visible task or note as Markdown in the current page.
    PreviewEntry { id: i64 },
    /// Copy visible note text into an empty task draft without saving.
    PrepareTodoFromNote { id: i64 },
    EntryPreviewState {},
    CloseEntryPreview {},
    /// Unfiltered counts for Monday through Sunday of the selected agenda week.
    AgendaWeek {},
    /// Show the agenda on a local calendar day (YYYY-MM-DD).
    SelectDay {
        date: String,
    },
    ListTodos {},
    ListNotes {},
    /// Omit id to create. Supply an existing id to edit.
    SaveTodo {
        id: Option<i64>,
        text: String,
        /// Local YYYY-MM-DD. An empty string clears it. Omit to preserve on edit.
        due: Option<String>,
        starred: Option<bool>,
    },
    /// Update date or star without rewriting the task text.
    AddSubtask {
        parent: i64,
        text: String,
        due: Option<String>,
        starred: Option<bool>,
    },
    /// Assign one local date to 1–500 distinct tasks, or clear dates with an empty string.
    PlanTodos {
        ids: Vec<i64>,
        due: String,
    },
    PlanTodo {
        id: i64,
        due: Option<String>,
        starred: Option<bool>,
    },
    SaveNote {
        id: Option<i64>,
        text: String,
    },
    UndoTodoToggle { id: i64 },
    SuggestTodoDate { text: String },
    SetDone {
        id: i64,
        done: bool,
    },
    /// Only presents the confirmation in the UI. Never deletes directly.
    RequestDelete {
        id: i64,
    },
    Collaboration {
        action: CollaborationAction,
    },
    Browser {
        action: BrowserAction,
    },
}

#[derive(Serialize, Deserialize, JsonSchema, Clone, Debug)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum CollaborationAction {
    /// Apply the board filter and return matching task IDs in display order.
    FilterTasks {
        text: String,
        status: TaskFilter,
    },
    /// Thread summary and stage counts, excluding messages and drafts.
    Threads {},
    Previous {},
    /// Member names and model IDs. No role instructions in this summary.
    Members {},
    CreateRoom {
        members: Vec<i64>,
        title: Option<String>,
    },
    Member {
        id: i64,
    },
    SaveMember {
        id: Option<i64>,
        name: String,
        model: String,
        instructions: String,
    },
    /// Replace both thread assignments. Omitted IDs use the service defaults.
    Assign {
        id: i64,
        writer: Option<i64>,
        reviewer: Option<i64>,
        review: bool,
    },
    /// Retry only a stopped or failed job. Like Start, scripts may only call loopback providers.
    Retry {
        id: i64,
        turn: i64,
    },
    Filter {
        text: String,
        active_only: bool,
    },
    /// Cross-thread list with progress, excluding text.
    Tasks {},
    Focus {
        turn: i64,
    },
    Create {
        project: Option<i64>,
        title: Option<String>,
    },
    Select {
        id: i64,
    },
    /// Explicitly request one thread's local text.
    Read {
        id: i64,
    },
    Draft {
        id: i64,
        text: String,
        review: bool,
    },
    /// Explicit send is supported for local loopback providers only. Use the GUI for remote providers.
    Start {
        id: i64,
    },
    Stop {
        id: i64,
        turn: i64,
    },
}

#[derive(Serialize, Deserialize, JsonSchema, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SystemAppAction {
    Open,
    Uninstall,
    Settings,
    Cancel,
    Back,
}

#[derive(Serialize, Deserialize, JsonSchema, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ChangeReview {
    Stage,
    Unstage,
    StageAll,
    Commit,
    Cancel,
}

#[derive(Serialize, Deserialize, JsonSchema, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ChangeKind {
    All,
    Staged,
    Modified,
    Untracked,
    Conflicts,
}

#[derive(Serialize, Deserialize, JsonSchema, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TaskFilter {
    All,
    Active,
    Failed,
    Stopped,
    Done,
}

#[derive(Serialize, Deserialize, JsonSchema, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum HistoryRange {
    #[default]
    All,
    Today,
    #[serde(rename = "last_7_days")]
    Last7Days,
    #[serde(rename = "last_30_days")]
    Last30Days,
}

#[derive(Serialize, Deserialize, JsonSchema, Clone, Debug)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum BrowserAction {
    Tabs {},
    /// Clear and focus the address bar, or dismiss suggestions and restore the current URL.
    AddressSuggestions { open: bool },
    NewTab {},
    Select {
        id: usize,
    },
    Close {
        id: usize,
    },
    Open {
        address: String,
    },
    Back {},
    Forward {},
    Reload {},
    Home {},
    Bookmarks {},
    CreateBookmarkFolder { name: String },
    RenameBookmark { url: String, title: String },
    BookmarkPosition { sidebar: bool },
    History {},
    HistoryState {},
    /// Filter visible visits by local calendar date without changing stored history.
    FilterHistory { range: HistoryRange },
    PromptClearHistory {},
    ToggleBookmark {},
    MoveBookmark {
        url: String,
        folder: String,
    },
    Settings {},
    Preferences {},
    Zoom {
        percent: u16,
    },
    /// Change only the supplied fields. Engine 0 Bing, 1 Google, 2 DuckDuckGo.
    Configure {
        vertical: Option<bool>,
        compact: Option<bool>,
        hide_bookmarks: Option<bool>,
        engine: Option<usize>,
        home: Option<String>,
    },
    /// Start a local read. Call snapshot with the returned revision.
    Read {},
    Snapshot {
        revision: u64,
    },
    /// Propose an observed link. Execution always requires a click.
    /// Save a local note from the current snapshot, without a model request.
    ClipNote {
        revision: u64,
    },
    ProposeLink {
        revision: u64,
        index: usize,
    },
    ProposeScroll {
        revision: u64,
        down: bool,
    },
}

pub fn describe() -> serde_json::Value {
    serde_json::json!({"version":VERSION,"schema":schemars::schema_for!(Request)})
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn strict_envelope_and_discovery() {
        for raw in [
            r#"{"id":1,"command":{"op":"screenshot","hwnd":123}}"#,
            r#"{"id":2,"command":{"op":"browser","action":{"op":"javascript"}}}"#,
            r#"{"id":3,"command":{"op":"confirm_delete"}}"#,
        ] {
            assert!(serde_json::from_str::<Request>(raw).is_err());
        }
        let schema = describe()["schema"].to_string();
        for op in [
            "screenshot",
            "save_note",
            "zoom",
            "configure",
            "address_suggestions",
            "filter_history",
            "propose_link",
            "clip_note",
            "prepare_todo_from_note",
            "undo_todo_toggle",
            "suggest_todo_date",
            "plan_todo",
            "plan_todos",
            "add_subtask",
            "select_day",
            "agenda_week",
            "list_visible",
            "set_sidebar",
            "set_topmost",
            "set_compact",
            "configure_group",
            "configure_feature",
            "navigation",
            "set_open_group",
            "set_file_places",
            "list_terminals",
            "refresh_terminal_git",
            "select_terminal",
            "set_terminal_sidebar",
            "terminal_profiles",
            "open_terminal_profiles",
            "set_terminal_light",
            "set_terminal_display",
            "open_project_files",
            "open_project_tab",
            "pin_application",
            "file_browser_state",
            "filter_files",
            "sort_projects",
            "project_view",
            "refresh_project_status",
            "manage_project_pins",
            "set_project_pin",
            "toggle_drive_picker",
            "system_metrics",
            "read_settings_json",
            "validate_settings_json",
            "save_settings_json",
            "backup_state",
            "backup_now",
            "set_system_metrics",
            "open_recycle_bin",
            "refresh_recycle_bin",
            "close_recycle_bin",
            "recycle_bin_state",
            "preview_photo",
            "move_photo",
            "set_photo_zoom",
            "edit_photo",
            "photo_preview_state",
            "close_photo_preview",
            "preview_office",
            "select_worksheet",
            "set_pdf_view",
            "control_media",
            "office_preview_state",
            "close_office_preview",
            "file_tabs",
            "new_file_tab",
            "select_file_tab",
            "close_file_tab",
            "sort_files",
            "file_history",
            "editor_state",
            "reload_editor",
            "set_editor_wrap",
            "set_editor_search",
            "prompt_editor_line",
            "add_selected_folders_to_editor",
            "add_folder_to_editor",
            "go_to_editor_line",
            "appearance",
            "native_update_state",
            "preview_native_update",
            "cancel_native_update_preview",
            "set_appearance",
            "add_editor_project",
            "remove_editor_root",
            "prompt_close_editor_project",
            "refresh_editor_tree",
            "open_project_tree",
            "open_workspace",
            "regroup_entries",
            "list_tags",
            "save_tag",
            "delete_tag",
            "filter_tag",
            "reparent_todo",
            "set_todo_timeline",
            "todo_timeline",
            "organize_entry",
            "move_entry",
            "preview_file_create",
            "preview_recycle",
            "cancel_recycle",
            "select_files",
            "select_page_files",
            "file_selection",
            "file_drives",
            "refresh_file_drives",
            "set_folder_favorite",
            "manage_folder_favorites",
            "preview_file_rename",
            "file_names_state",
            "stage_files",
            "file_clipboard",
            "set_paste_conflict",
            "preview_archive",
            "archive_state",
            "cancel_archive",
            "preview_paste",
            "clear_file_clipboard",
            "cancel_file_names",
            "disk_state",
            "open_disk_cleanup",
            "disk_cleanup_state",
            "preview_disk_cleanup",
            "remote_state",
            "capture_state",
            "capture_panel",
            "color_picker_state",
            "configure_capture",
            "desktop_state",
            "pet_state", "set_pet_mode", "configure_pet",
            "shortcut_state",
            "assistant_state",
            "assistant_draft",
            "assistant_select_model",
            "assistant_new",
            "assistant_select",
            "assistant_messages",
            "assistant_send",
            "assistant_stop",
            "select_editor_tab",
            "list_reminders",
            "reminder_view",
            "filter_reminders",
            "set_countdowns_paused",
            "set_reminder_screen",
            "copy_reminder_draft",
            "set_reminder_preset",
            "save_reminder",
            "acknowledge_reminder",
            "delete_reminder",
            "open_reminder_draft",
            "cancel_reminder_draft",
            "prepare_todo_reminder",
            "add_reminder",
            "add_reminder_at",
            "set_reminder_paused",
            "snooze_reminder",
            "list_projects",
            "machine_profiles",
            "rename_machine",
            "prompt_delete_machine",
            "open_project_launcher",
            "project_dialog_state",
            "close_project_dialog",
            "select_machine",
            "map_project",
            "group_project",
            "open_project_branches",
            "project_branches",
            "project_branch_page",
            "project_change_page",
            "project_change_diff",
            "filter_project_changes",
            "review_project_changes",
            "filter_project_branches",
            "select_project_branch",
            "close_project_branches",
            "refresh_project_branch",
            "calculate",
            "calculator_history",
            "calculator_state",
            "insert_last_result",
            "calculator_memory",
            "recall_calculation",
            "system_apps_list",
            "system_apps_state",
            "app_shortcuts_state",
            "system_apps_page",
            "system_apps_action",
            "add_project",
            "favorite_project",
            "unlink_project",
            "collaboration",
            "filter_tasks",
            "members",
            "save_member",
            "create_room",
            "assign",
            "retry",
            "ai_members",
            "threads",
            "draft",
            "stop",
        ] {
            assert!(schema.contains(op));
        }
    }
}
