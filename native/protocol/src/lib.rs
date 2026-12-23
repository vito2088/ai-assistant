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
    Ai,
    AiTasks,
    AiMembers,
    Codex,
    Workbench,
    Favorites,
    Files,
    Terminal,
    Editor,
    Tools,
    Calculator,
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

#[derive(Serialize, Deserialize, JsonSchema, Debug)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Command {
    /// Return protocol version and JSON Schema.
    Describe {},
    /// Current page and item counts, without document bodies.
    State {},
    /// Main navigation, secondary pages and their implementation status.
    Navigation {},
    /// Evaluate a local arithmetic expression and update calculator history.
    Calculate {
        expression: String,
    },
    CalculatorHistory {},
    ListProjects {},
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
    PlanTodo {
        id: i64,
        due: Option<String>,
        starred: Option<bool>,
    },
    SaveNote {
        id: Option<i64>,
        text: String,
    },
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
pub enum TaskFilter {
    All,
    Active,
    Failed,
    Stopped,
    Done,
}

#[derive(Serialize, Deserialize, JsonSchema, Clone, Debug)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum BrowserAction {
    Tabs {},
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
    ToggleBookmark {},
    Settings {},
    Preferences {},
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
            "configure",
            "propose_link",
            "clip_note",
            "plan_todo",
            "select_day",
            "list_visible",
            "set_sidebar",
            "navigation",
            "list_projects",
            "calculate",
            "calculator_history",
            "add_project",
            "favorite_project",
            "unlink_project",
            "collaboration",
            "filter_tasks",
            "members",
            "save_member",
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
