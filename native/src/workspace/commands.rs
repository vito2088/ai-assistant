use super::{Command, Kind, Page, PageExt, Workspace};
use anyhow::{Result, bail, ensure};
use gpui_kit::{Context, Window};
use serde_json::{Value, json};

fn format_number(result: f64) -> String {
    if result.abs() >= 1e12 || (result != 0. && result.abs() < 1e-6) {
        format!("{result:e}")
    } else {
        result.to_string()
    }
}

impl Workspace {
    pub(super) fn calculator_preview(&self, cx: &gpui_kit::App) -> Option<String> {
        let input = self.expression.read(cx).value();
        if input.len() > 4096 { return None; }
        assistant_core::calculate(&input).ok().map(format_number)
    }

    pub(super) fn invoke(&mut self, command: Command, w: &mut Window, cx: &mut Context<Self>) {
        if let Err(e) = self.dispatch(command, w, cx) {
            self.error = Some(e.to_string());
            cx.notify();
        }
    }

    pub(crate) fn dispatch(
        &mut self,
        command: Command,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<Value> {
        use Command::*;
        match command {
            Calculate { expression } => {
                let result = assistant_core::calculate(&expression)?;
                let value = format_number(result);
                self.history
                    .insert(0, (expression.trim().to_owned(), value.clone()));
                self.history.truncate(8);
                self.showing_result = true;
                self.expression
                    .update(cx, |s, cx| s.set_value(value.clone(), w, cx));
                if self.page == Page::Calculator {
                    self.error = None;
                }
                cx.notify();
                return Ok(json!({"result":value}));
            }
            #[cfg(windows)]
            SystemAppsList { .. } | OpenDiskCleanup {} if self.capture.panel != assistant_protocol::CapturePanel::Home => bail!("请先返回应用列表"),
            #[cfg(windows)]
            SystemAppsList { .. } if self.utility.cleanup.open => bail!("请先退出磁盘管理"),
            AppShortcutsState {} => return Ok(self.shortcuts_state()),
            SystemAppsList { .. } if self.utility.shortcuts.is_some() => bail!("请先退出自定义启动"),
            SystemAppsList { .. }
            | SystemAppsState {}
            | SystemAppsPage { .. }
            | SystemAppsAction { .. } => return self.system_apps_command(command, w, cx),
            CalculatorState {} | InsertLastResult {} => {
                ensure!(self.page == Page::Calculator, "请先打开计算器");
                if matches!(command, InsertLastResult {}) {
                    let (_, last) = self.history.first().ok_or_else(|| anyhow::anyhow!("暂无计算结果"))?;
                    let input = self.expression.read(cx).value();
                    let mut next = input.trim_end().to_owned();
                    if self.showing_result || next.is_empty() {
                        next = last.clone();
                    } else {
                        ensure!(next.ends_with(['+', '-', '−', '*', '×', '/', '÷', '^', '(']), "请先输入运算符");
                        next.push_str(&format!("({last})"));
                    }
                    ensure!(next.chars().count() <= 256, "算式过长");
                    self.showing_result = false;
                    self.expression.update(cx, |s, cx| s.set_value(next, w, cx));
                    self.error = None;
                    cx.notify();
                }
                return Ok(json!({
                    "preview":self.calculator_preview(cx),
                    "last":self.history.first().map(|(_, v)|v),
                    "showing_result":self.showing_result
                }));
            }
            CalculatorMemory { action } => {
                use assistant_protocol::MemoryAction::*;
                ensure!(self.page == Page::Calculator, "请先打开计算器");
                match action {
                    Read => return Ok(json!({"memory":self.calculator_memory})),
                    Clear => self.calculator_memory = None,
                    Recall => {
                        let value = self.calculator_memory.clone().ok_or_else(|| anyhow::anyhow!("尚未存入记忆值"))?;
                        self.showing_result = false;
                        self.expression.update(cx, |s, cx| s.set_value(value, w, cx));
                    }
                    Store | Add | Subtract => {
                        let value = assistant_core::calculate(&self.expression.read(cx).value())?;
                        let result = if matches!(action, Store) {
                            value
                        } else {
                            let prev = self.calculator_memory.as_deref().unwrap_or("0");
                            let op = if matches!(action, Add) { "+" } else { "-" };
                            assistant_core::calculate(&format!("{prev}{op}({value:e})"))?
                        };
                        self.calculator_memory = Some(format_number(result));
                    }
                }
                self.error = None;
                cx.notify();
                return Ok(json!({"memory":self.calculator_memory}));
            }
            RecallCalculation { index, expression } => {
                ensure!(self.page == Page::Calculator, "请先打开计算器");
                let (formula, result) = self.history.get(index).ok_or_else(|| anyhow::anyhow!("计算记录不存在"))?;
                let value = if expression { formula } else { result }.clone();
                self.showing_result = false;
                self.expression.update(cx, |s, cx| s.set_value(value.clone(), w, cx));
                self.error = None;
                cx.notify();
                return Ok(json!({"value":value}));
            }
            CalculatorHistory {} => {
                return Ok(json!(
                    self.history
                        .iter()
                        .map(|(e, v)| json!({"expression":e,"result":v}))
                        .collect::<Vec<_>>()
                ));
            }
            SaveReminder { id, text, screen, schedule } => {
                use assistant_core::reminders::Schedule;
                use assistant_protocol::ReminderSchedule;
                let when = schedule.map(|value| match value {
                    ReminderSchedule::Countdown { seconds } => Schedule::Countdown(seconds),
                    ReminderSchedule::Scheduled { date, time } => Schedule::Local { date, time },
                });
                let id = self.store.save_reminder(id, &text, screen, when)?;
                self.refresh_alerts(cx)?;
                return Ok(json!({"id": id}));
            }
            OpenReminderDraft { id } => {
                ensure!(self.page == Page::Reminders, "请先打开提醒");
                self.open_reminder_draft(id, w, cx)?;
                return Ok(self.reminder_draft(cx));
            }
            CancelReminderDraft {} => {
                ensure!(self.page == Page::Reminders, "请先打开提醒");
                self.cancel_reminder_draft(w, cx);
                return Ok(self.reminder_draft(cx));
            }
            AcknowledgeReminder { id } => {
                self.store.acknowledge_reminder(id)?;
                self.refresh_alerts(cx)?;
                return Ok(self.alerts.list());
            }
            DeleteReminder { id } => {
                self.store.dismiss_reminder(id)?;
                self.refresh_alerts(cx)?;
                return Ok(self.alerts.list());
            }
            SnoozeReminder { id, minutes } => {
                self.store.snooze_reminder(id, minutes.unwrap_or(5))?;
                self.refresh_alerts(cx)?;
                return Ok(self.alerts.list());
            }
            SetReminderPaused { id, paused } => {
                self.store.set_reminder_paused(id, paused)?;
                self.refresh_alerts(cx)?;
                return Ok(self.alerts.list());
            }
            ReminderView {} => return Ok(self.alerts.view(cx)),
            FilterReminders { filter, query, kind } => {
                ensure!(self.page == Page::Reminders, "请先打开提醒");
                self.set_reminder_filter(filter, query, kind, w, cx)?;
                return Ok(self.alerts.view(cx));
            }
            SnoozeReminders { ids, minutes } => {
                self.check_due_batch(&ids, cx)?;
                self.store.snooze_reminders(&ids, minutes)?;
                self.refresh_alerts(cx)?;
                return Ok(self.alerts.list());
            }
            AcknowledgeReminders { ids } => {
                self.check_due_batch(&ids, cx)?;
                self.store.acknowledge_reminders(&ids)?;
                self.refresh_alerts(cx)?;
                return Ok(self.alerts.list());
            }
            SetCountdownsPaused { ids, paused } => {
                self.store.set_countdowns_paused(&ids, paused)?;
                self.refresh_alerts(cx)?;
                return Ok(self.alerts.list());
            }
            SetReminderScreen { id, screen } => {
                ensure!(!self.alerts.editing_id(id), "请先完成当前提醒的编辑");
                self.store.set_reminder_screen(id, screen)?;
                self.refresh_alerts(cx)?;
                return Ok(self.alerts.list());
            }
            CopyReminderDraft { id } => {
                ensure!(self.page == Page::Reminders, "请先打开提醒");
                self.copy_reminder_draft(id, w, cx)?;
                return Ok(self.reminder_draft(cx));
            }
            SetReminderPreset { minutes } => {
                ensure!(self.page == Page::Reminders, "请先打开提醒");
                self.set_reminder_preset(minutes, w, cx)?;
                return Ok(json!({"seconds":minutes * 60}));
            }
            ListReminders {} => return Ok(self.alerts.list()),
            PrepareTodoReminder { id } => {
                self.prepare_todo_reminder(id, w, cx)?;
                return Ok(self.reminder_draft(cx));
            }
            AddReminderAt { text, date, time } => {
                let id = self.store.remind_at(&text, &date, &time)?;
                self.refresh_alerts(cx)?;
                return Ok(json!({"id":id}));
            }
            AddReminder { text, minutes } => {
                let id = self.store.remind(&text, minutes)?;
                self.refresh_alerts(cx)?;
                return Ok(json!({"id":id}));
            }
            ListTerminals {} => return Ok(self.terminals.status()),
            RefreshTerminalGit { id } => {
                self.refresh_terminal_git(id,cx)?;
                return Ok(self.terminals.status());
            }
            TerminalProfiles {} => return Ok(self.terminal_profile_state()),
            OpenTerminalProfiles { id } => {
                self.open_terminal_profiles(id, w, cx)?;
                return Ok(self.terminal_profile_state());
            }
            SetTerminalDisplay { font_size, scrollback } => {
                self.set_terminal_display(font_size, scrollback, cx)?;
                return Ok(self.terminal_profile_state());
            }
            SetTerminalLight { light } => {
                self.store.set_preference("terminal_light", if light { "true" } else { "false" })?;
                self.terminals.light = light;
                cx.notify();
                return Ok(self.terminal_profile_state());
            }
            SelectTerminal { id } => {
                self.select_terminal(id, w, cx)?;
                return Ok(self.terminals.status());
            }
            SetTerminalSidebar { open } => {
                self.store.set_preference("terminal_sidebar", if open { "true" } else { "false" })?;
                self.terminals.sidebar = open;
                cx.notify();
                return Ok(json!({"open":open}));
            }
            FilterFiles { filter } => {
                self.set_file_filter(filter, cx)?;
                return Ok(self.files.browser_state());
            }
            ToggleDrivePicker { open } => {
                self.toggle_drive_picker(open, cx)?;
                return Ok(self.files.browser_state());
            }
            RefreshProjectStatus {} => {
                ensure!(matches!(self.page, Page::Workbench | Page::Favorites), "请先打开项目管理");
                return self.refresh_project_status(cx);
            }
            ProjectView {} | SortProjects { .. } => {
                ensure!(matches!(self.page, Page::Workbench | Page::Favorites), "请先打开项目管理");
                if let SortProjects { order } = command {
                    self.project_order = order;
                    cx.notify();
                }
                let ids = self.filtered_projects(cx).into_iter().map(|p| p.id).collect::<Vec<_>>();
                let pinned = self.frequent_projects(cx).iter().map(|p| p.id).collect::<Vec<_>>();
                return Ok(json!({"order": self.project_order, "ids": ids, "pinned": pinned}));
            }
            SortFiles { column, descending } => {
                ensure!(self.page == Page::Files, "请先打开文件管理");
                self.files.sort(column, descending)?;
                self.reconcile_selection(cx);
                cx.notify();
                return Ok(self.files.browser_state());
            }
            SystemMetrics {} => return Ok(json!(self.metrics.read(cx))),
            ReadSettingsJson {} => return self.settings_document(cx),
            ValidateSettingsJson { content } => {
                return Ok(json!({"content": super::preferences::validate(&content)?}));
            }
            SaveSettingsJson { content, expected } => {
                ensure!(self.page == Page::Data, "请先打开设置");
                self.save_settings_document(&content, &expected, cx)?;
                return self.settings_document(cx);
            }
            BackupState {} => return Ok(self.backup_state()),
            BackupNow {} => {
                self.backup_now(cx)?;
                return Ok(self.backup_state());
            }
            SetSystemMetrics { visible } => {
                self.store.set_preference(
                    "sidebar_metrics_visible",
                    if visible { "true" } else { "false" },
                )?;
                self.metrics.update(cx, |m, cx| {
                    *m = Default::default();
                    m.visible = visible;
                    cx.notify()
                });
                cx.notify();
                return Ok(json!(self.metrics.read(cx)));
            }
            OpenRecycleBin {} | RefreshRecycleBin {} | CloseRecycleBin {} | RecycleBinState {} => {
                #[cfg(windows)]
                return self.bin_command(command, w, cx);
                #[cfg(not(windows))]
                bail!("仅支持 Windows");
            }
            PreviewPhoto { .. } | MovePhoto { .. } | SetPhotoZoom { .. } | EditPhoto { .. }
            | PhotoPreviewState {} | ClosePhotoPreview {} => return self.photo_command(command, w, cx),
            PreviewOffice { .. }
            | SelectWorksheet { .. }
            | SetPdfView { .. }
            | ControlMedia { .. }
            | OfficePreviewState {}
            | EditOffice {}
            | PrepareOfficeCopy {}
            | CloseOfficePreview {} => return self.office_command(command, w, cx),
            FileTabs {} => return Ok(self.files.tabs_state()),
            NewFileTab {} | SelectFileTab { .. } | CloseFileTab { .. } => {
                self.change_file_tab(command, w, cx)?;
                return Ok(self.files.tabs_state());
            }
            FileBrowserState {} => return Ok(self.files.browser_state()),
            FileHistory { forward } => {
                self.file_history(forward, w, cx)?;
                return Ok(self.files.browser_state());
            }
            PinApplication {group,pinned} => {
                self.layout.pin_application(&self.store,&group,pinned)?;
                cx.notify();
                return Ok(self.navigation());
            }
            OpenProjectTab {id} => {
                ensure!(self.layout.available(Page::Workbench) && self.layout.available(Page::Files), "请先启用项目和文件");
                ensure!(self.editing.is_none(), "请先结束编辑");
                let path=std::path::PathBuf::from(&self.projects.iter().find(|p|p.id==id)
                    .ok_or_else(||anyhow::anyhow!("项目不存在"))?.path);
                self.open_project_tab(path,w,cx)?;
                return Ok(self.files.tabs_state());
            }
            OpenProjectFiles { id } => {
                ensure!(self.editing.is_none(), "请先结束编辑");
                let project = self
                    .projects
                    .iter()
                    .find(|p| p.id == id)
                    .ok_or_else(|| anyhow::anyhow!("项目不存在"))?;
                self.browse(project.path.clone().into(), w, cx);
                return Ok(self.files.browser_state());
            }
            SelectEditorTab { id } => {
                self.select_editor_tab(id, w, cx)?;
                return Ok(self.editor_status());
            }
            AssistantState {} | AssistantDraft { .. } | AssistantNew {} | AssistantSelect { .. }
            | AssistantSelectModel { .. } | AssistantMessages { .. }
            | AssistantSend { .. } | AssistantStop { .. } => return self.assistant_command(command,w,cx),
            ShortcutState {} => {
                #[cfg(windows)]
                return Ok(self.shortcut_state());
                #[cfg(not(windows))]
                bail!("仅支持 Windows");
            }
            SetPetMode { enabled } => {
                #[cfg(windows)] {
                    self.pet_mode(enabled)?;
                    return Ok(self.desktop.pet.state());
                }
                #[cfg(not(windows))]
                bail!("仅支持 Windows");
            }
            ConfigurePet {follow,coat,scarf} => {
                #[cfg(windows)]
                return self.configure_pet(follow,coat,scarf);
                #[cfg(not(windows))]
                bail!("仅支持 Windows");
            }
            PetState {} => {
                #[cfg(windows)]
                return Ok(self.desktop.pet.state());
                #[cfg(not(windows))]
                bail!("仅支持 Windows");
            }
            DesktopState {} => {
                #[cfg(windows)]
                return Ok(self.desktop.state());
                #[cfg(not(windows))]
                bail!("仅支持 Windows");
            }
            ColorPickerState {} => return Ok(self.utility.color_state()),
            ConfigureCapture {display,delay,fps,cursor,hide_helper} => {
                #[cfg(windows)]
                return self.configure_capture(display,delay,fps,cursor,hide_helper,cx);
                #[cfg(not(windows))]
                bail!("仅支持 Windows");
            }
            CapturePanel { panel } => {
                #[cfg(windows)]
                return self.set_capture_panel(panel, cx);
                #[cfg(not(windows))]
                bail!("仅支持 Windows");
            }
            CaptureState {} => {
                #[cfg(windows)]
                return Ok(self.capture.state(&self.browser.provider));
                #[cfg(not(windows))]
                bail!("仅支持 Windows");
            }
            RemoteState {} => return Ok(self.remote_state()),
            SetFolderFavorite { child, favorite } => {
                self.set_folder_favorite(child, favorite, cx)?;
                return Ok(self.files.names_state());
            }
            ManageFolderFavorites {} => {
                self.edit_names(None, w, cx)?;
                return Ok(self.files.names_state());
            }
            PreviewFileRename { names } => {
                self.edit_names(Some(names), w, cx)?;
                return Ok(self.files.names_state());
            }
            StageFiles { names, cut } => {
                self.stage_clip(names, cut, cx)?;
                return Ok(self.files.clipboard_status());
            }
            PreviewArchive { names, extract } => {
                self.preview_archive(names, extract, cx)?;
                self.file_dialog_focus.focus(w, cx);
                return Ok(self.files.archive_state());
            }
            ArchiveState {} => return Ok(self.files.archive_state()),
            CancelArchive {} => {
                self.files.cancel_archive(cx)?;
                self.file_focus.focus(w, cx);
                return Ok(self.files.archive_state());
            }
            SetPasteConflict { name, skip } => {
                self.set_conflict(&name, skip, cx)?;
                return Ok(self.files.clipboard_status());
            }
            FileClipboard {} => return Ok(self.files.clipboard_status()),
            PreviewPaste {} => {
                self.preview_paste(cx)?;
                self.file_dialog_focus.focus(w, cx);
                return Ok(self.files.clipboard_status());
            }
            ClearFileClipboard {} => {
                self.files.clear_clip(cx)?;
                self.file_focus.focus(w, cx);
                return Ok(self.files.clipboard_status());
            }
            FileNamesState {} => return Ok(self.files.names_state()),
            CancelFileNames {} => {
                self.cancel_names(cx)?;
                self.file_focus.focus(w, cx);
                return Ok(self.files.names_state());
            }
            PreviewFileCreate { directory, name } => {
                self.preview_create(directory, name, w, cx)?;
                return Ok(self.files.names_state());
            }
            PreviewRecycle { names } => {
                self.preview_recycle(names, w, cx)?;
                return Ok(self.files.selection());
            }
            CancelRecycle {} => {
                self.cancel_recycle(w, cx)?;
                return Ok(self.files.selection());
            }
            SelectFiles { names } => {
                self.select_page_items(Some(names), w, cx)?;
                return Ok(self.files.selection());
            }
            SelectPageFiles {} => {
                self.select_page_items(None, w, cx)?;
                return Ok(self.files.selection());
            }
            FileSelection {} => return Ok(self.files.selection()),
            FileDrives {} => return Ok(self.file_drives(cx)),
            RefreshFileDrives {} => {
                self.refresh_file_drives(cx)?;
                return Ok(self.file_drives(cx));
            }
            RegroupEntries { ids, category } => {
                ensure!(self.page.documents(), "请先进入文档列表");
                self.store.regroup(self.page.kind(), &ids, &category)?;
                self.details.selected.clear();
                self.details.active = None;
                self.details.images.clear();
                self.refresh(Ok(()), cx)
            }
            OrganizeEntry {
                id,
                category,
                labels,
            } => {
                ensure!(self.page.documents(), "请先进入文档列表");
                self.store
                    .organize(self.page.kind(), id, &category, &labels)?;
                self.details.active = None;
                self.refresh(Ok(()), cx);
            }
            ListTags {} => {
                ensure!(self.page.documents(), "请先进入事项或笔记");
                return Ok(self.tag_state());
            }
            SaveTag { previous, name, color } => {
                ensure!(self.page.documents(), "请先进入事项或笔记");
                self.check_tag_edit(cx)?;
                let old=previous.as_deref().map(|s|s.trim().trim_start_matches('#'));
                let new=name.trim().trim_start_matches('#');
                self.store.save_tag(self.page.kind(),old,new,&color)?;
                self.after_tag_edit(old,Some(new),w,cx);
                return Ok(self.tag_state());
            }
            DeleteTag { name } => {
                ensure!(self.page.documents(), "请先进入事项或笔记");
                self.check_tag_edit(cx)?;
                let old=name.trim().trim_start_matches('#');
                self.store.delete_tag(self.page.kind(),old)?;
                self.after_tag_edit(Some(old),None,w,cx);
                return Ok(self.tag_state());
            }
            FilterTag { name } => {
                ensure!(self.page.documents(), "请先进入事项或笔记");
                ensure!(name.as_ref().is_none_or(|n|n.is_empty() || self.tag_registry().contains_key(n)), "标签不存在");
                self.details.filter=name;
                self.details.scroll.scroll_to_item(0);
                self.error=None;
                cx.notify();
                return Ok(self.tag_state());
            }
            ReparentTodo { id, parent, before } => {
                ensure!(self.page.documents() && self.page.kind()==Kind::Todo, "请先进入事项");
                ensure!(self.editing.is_none() && !self.details.batch,"请先完成编辑或批量整理");
                self.store.reparent_todo(id,parent,before)?;
                self.refresh(Ok(()),cx);
            }
            SetTodoTimeline { period } => {
                ensure!(self.page.documents() && self.page.kind()==Kind::Todo, "请先进入事项");
                self.store.set_preference("todo_timeline",&serde_json::to_string(&period)?)?;
                self.details.timeline=period;
                self.details.scroll.scroll_to_item(0);
                self.error=None;
                cx.notify();
                return Ok(self.timeline_state(cx));
            }
            TodoTimeline {} => {
                ensure!(self.page.documents() && self.page.kind()==Kind::Todo, "请先进入事项");
                return Ok(self.timeline_state(cx));
            }
            MoveEntry { id, before } => {
                ensure!(self.page.documents(), "请先进入文档列表");
                self.store.move_entry(self.page.kind(), id, before)?;
                self.refresh(Ok(()), cx);
            }
            OpenWorkspace { name } => {
                ensure!(self.editing.is_none(), "请先结束编辑");
                let paths = self
                    .projects
                    .iter()
                    .filter(|p| p.workspace == name)
                    .map(|p| p.path.clone().into())
                    .collect::<Vec<_>>();
                ensure!(
                    !name.trim().is_empty() && (1..=64).contains(&paths.len()),
                    "工作区不存在或超过 64 个目录"
                );
                self.editor_roots(paths, w, cx);
                return Ok(self.editor_status());
            }
            AddEditorProject { id } => {
                let project = self
                    .projects
                    .iter()
                    .find(|p| p.id == id)
                    .ok_or_else(|| anyhow::anyhow!("项目不存在"))?;
                let root = std::path::PathBuf::from(&project.path);
                self.add_editor_roots(vec![root.clone()], w, cx)?;
                self.restore_project_tab(&root,w,cx)?;
                self.store.mark_project_opened(id, &self.profile)?;
                self.projects = self.store.projects()?;
                return Ok(self.editor_status());
            }
            RemoveEditorRoot { id } => {
                self.remove_editor_root(id, cx)?;
                return Ok(self.editor_status());
            }
            PromptCloseEditorProject { id } => {
                self.prompt_close_editor_project(id, w, cx)?;
                return Ok(self.editor_status());
            }
            RefreshEditorTree {} => {
                self.refresh_editor_tree(cx)?;
                return Ok(self.editor_status());
            }
            OpenProjectTree { id } => {
                ensure!(self.editing.is_none(), "请先结束编辑");
                let project = self
                    .projects
                    .iter()
                    .find(|p| p.id == id)
                    .ok_or_else(|| anyhow::anyhow!("项目不存在"))?;
                let root = std::path::PathBuf::from(&project.path);
                self.editor_folder(root.clone(), w, cx);
                self.restore_project_tab(&root,w,cx)?;
                self.store.mark_project_opened(id, &self.profile)?;
                self.projects = self.store.projects()?;
                return Ok(self.editor_status());
            }
            DiskState {} => return Ok(self.files.disk_state()),
            #[cfg(windows)]
            DiskCleanupState {} => return Ok(self.cleanup_state()),
            #[cfg(windows)]
            OpenDiskCleanup {} => return self.open_cleanup(false, cx),
            #[cfg(windows)]
            PreviewDiskCleanup {} => return self.open_cleanup(true, cx),
            #[cfg(not(windows))]
            DiskCleanupState {} | OpenDiskCleanup {} | PreviewDiskCleanup {} => bail!("磁盘管理需要 Windows"),
            Appearance {} => return Ok(super::appearance::state()),
            NativeUpdateState {} => return Ok(self.native_update_state()),
            PreviewNativeUpdate {} => return self.preview_native_update(false, cx),
            CancelNativeUpdatePreview {} => return self.preview_native_update(true, cx),
            SetAppearance { dark, language } => return self.appearance(dark, language, cx),
            ReloadEditor {} => {
                self.reload_editor(false, w, cx)?;
                return Ok(self.editor_status());
            }
            AddSelectedFoldersToEditor {} => {
                self.add_selected_directories(w, cx)?;
                return Ok(self.editor_status());
            }
            AddFolderToEditor { child } => {
                self.add_visible_directory(child, w, cx)?;
                return Ok(self.editor_status());
            }
            SetEditorWrap { .. } | SetEditorSearch { .. } | PromptEditorLine {} => {
                ensure!(self.page == Page::Editor, "请先进入编辑器");
                let p = self
                    .panels
                    .iter_mut()
                    .find(|p| Some(p.id) == self.active_panel)
                    .ok_or_else(|| anyhow::anyhow!("尚未打开文件"))?;
                match command {
                    SetEditorWrap { enabled } => p.editor_tool("wrap", enabled)?,
                    SetEditorSearch { open } => p.editor_tool("find", open)?,
                    PromptEditorLine {} => p.editor_tool("line_prompt", true)?,
                    _ => unreachable!(),
                }
            }
            GoToEditorLine { line } => {
                anyhow::ensure!(self.page == Page::Editor, "请先切换到编辑器");
                self.panels
                    .iter_mut()
                    .find(|p| Some(p.id) == self.active_panel)
                    .ok_or_else(|| anyhow::anyhow!("尚未打开文件"))?
                    .go_to_line(line)?;
            }
            EditorState {} => return Ok(self.editor_status()),
            Navigation {} => return Ok(self.navigation()),
            SetOpenGroup { group } => {
                self.set_open_group(group)?;
                cx.notify();
                return Ok(self.navigation());
            }
            SetFilePlaces { visible } => {
                ensure!(self.page == Page::Files, "请先打开文件");
                self.show_places = visible;
                cx.notify();
                return Ok(self.navigation());
            }
            OpenProjectBranches { .. }
            | ProjectBranchPage { .. }
            | ProjectChangePage { .. }
            | ProjectChangeDiff { .. }
            | FilterProjectChanges { .. }
            | ReviewProjectChanges { .. }
            | ProjectBranches {}
            | FilterProjectBranches { .. }
            | SelectProjectBranch { .. }
            | CloseProjectBranches {} => return self.branch_command(command, w, cx),
            PromptDeleteMachine { .. }
            | OpenProjectLauncher { .. }
            | ManageProjectPins {} | SetProjectPin { .. }
            | ProjectDialogState {}
            | CloseProjectDialog {} => return self.project_dialog_command(command, w, cx),
            ListProjects {}
            | RenameMachine { .. }
            | MachineProfiles {}
            | SelectMachine { .. }
            | MapProject { .. }
            | GroupProject { .. }
            | RefreshProjectBranch { .. }
            | AddProject { .. }
            | FavoriteProject { .. }
            | UnlinkProject { .. } => {
                return self.project_command(command, cx);
            }
            Describe {} => return Ok(assistant_protocol::describe()),
            State {} => {
                return Ok(
                    json!({"page":self.page,"editing":self.editing,"confirming":self.confirming,
                "undo_toggle_id":self.undo_toggle.map(|v| v.0),
                "has_todo_draft":!self.todo.read(cx).value().is_empty(),
                "topmost":self.topmost,"external_editor_configured":self.external_editor.is_some(),"compact":self.compact,"sidebar_collapsed":self.collapsed,"agenda_date":(self.page==Page::Agenda).then(||self.day.to_string()),
                "reminder_draft":(self.page==Page::Reminders).then(||self.reminder_draft(cx)),
                "todos":self.todos.len(),"notes":self.notes.len(),"error":self.error}),
                );
            }
            SetCompact { compact } => {
                self.store
                    .set_preference("compact", if compact { "true" } else { "false" })?;
                self.compact = compact;
            }
            ConfigureFeature { feature, visible, position } => {
                ensure!(self.editing.is_none(), "请先完成当前编辑");
                self.layout.configure_feature(&self.store, feature, visible, position)?;
                self.reconcile_layout(w,cx);
            }
            ConfigureGroup {
                group,
                visible,
                position,
            } => {
                ensure!(self.editing.is_none(), "请先完成当前编辑");
                self.layout
                    .configure(&self.store, group, visible, position)?;
                self.reconcile_layout(w,cx);
            }
            SetTopmost { enabled } => {
                #[cfg(windows)]
                {
                    crate::corners::set_topmost(w, enabled)?;
                    self.topmost = enabled;
                }
                #[cfg(not(windows))]
                bail!("本平台暂不支持置顶");
            }
            SetSidebar { collapsed } => {
                self.store.set_preference(
                    "sidebar_collapsed",
                    if collapsed { "true" } else { "false" },
                )?;
                self.rail_menu = None;
                self.rail_dismiss = None;
                self.collapsed = collapsed;
            }
            Screenshot {} => bail!("截屏需要异步执行"),
            Navigate { page } => {
                ensure!(self.layout.available(page), "请先在设置中显示此功能");
                ensure!(self.editing.is_none(), "请先保存或取消正在进行的编辑");
                self.navigate(page, w, cx);
            }
            Search { text } => {
                ensure!(
                    self.page != Page::Files || !self.files.has_dialog(),
                    "请先关闭文件弹窗"
                );
                ensure!(
                    self.page.documents()
                        || matches!(
                            self.page,
                            super::Page::Workbench
                                | super::Page::Favorites
                                | super::Page::Tools
                                | Page::Files
                        ),
                    "请先切换到事项、笔记、应用或项目"
                );
                self.search.update(cx, |s, cx| s.set_value(text, w, cx));
                if self.page == Page::Files {
                    self.files.offset = 0;
                    self.reconcile_selection(cx);
                }
            }
            AgendaWeek {} => {
                ensure!(self.page == Page::Agenda, "请先打开日程");
                return Ok(json!(self.week_counts().map(|day| json!({
                    "date":day.date.to_string(), "pending":day.pending, "done":day.done
                }))));
            }
            SelectDay { date } => {
                ensure!(self.layout.feature("todo"), "请先在设置中显示事项");
                ensure!(self.editing.is_none(), "请先保存或取消正在进行的编辑");
                let day = assistant_core::parse_day(&date)?;
                if self.page != Page::Agenda {
                    self.navigate(Page::Agenda, w, cx);
                }
                self.day = day;
                self.confirming = None;
                self.reset_date(w, cx);
            }
            ListVisible {} if self.page == Page::Files => return Ok(self.visible_files(cx)),
            ListVisible {} if self.page == super::Page::Tools => {
                #[cfg(windows)]
                if self.utility.cleanup.open || self.capture.panel != assistant_protocol::CapturePanel::Home {
                    return Ok(json!([]));
                }
                if self.system_apps_visible() {
                    return Ok(self.system_apps_state(cx)["rows"].clone());
                }
                if self.utility.shortcuts.is_some() && self.layout.feature("systemApps") {
                    return Ok(json!([]));
                }
                return Ok(
                    json!(self.filtered_tools(cx).into_iter().map(|(label,_,route)|json!({
                    "label":label,"page":match route{"calculator"|"reminders"=>Some(route),_=>None}
                })).collect::<Vec<_>>()),
                );
            }
            ListVisible {}
                if matches!(self.page, super::Page::Workbench | super::Page::Favorites) =>
            {
                return Ok(json!(
                    self.filtered_projects(cx)
                        .into_iter()
                        .map(|p| self.project_json(p))
                        .collect::<Vec<_>>()
                ));
            }
            PrepareTodoFromNote { id } => {
                ensure!(self.page == Page::Notes && self.layout.available(Page::All), "请先打开笔记并启用事项");
                ensure!(self.editing.is_none() && self.entry_preview.is_none() && !self.details.batch
                    && self.details.active.is_none() && !self.details.manager && self.confirming.is_none(),
                    "请先退出当前操作");
                ensure!(self.subtask.is_none() && self.todo.read(cx).value().is_empty(),
                    "已有事项草稿，请先保存或清空");
                let body = self.visible(cx).into_iter().find(|entry| entry.id == id)
                    .ok_or_else(|| anyhow::anyhow!("当前列表中没有这篇笔记"))?.body.clone();
                ensure!(!body.trim().is_empty(), "这篇笔记没有可用的正文");
                self.navigate(Page::All, w, cx);
                ensure!(self.page == Page::All, "当前无法切换到事项");
                self.write_draft(body, w, cx);
                return Ok(json!({"page":self.page,"has_draft":true}));
            }
            PreviewEntry { id } => {
                ensure!(self.page.documents() && self.editing.is_none(), "请先结束编辑并打开事项或笔记");
                let entry = self.visible(cx).into_iter().find(|e| e.id == id)
                    .ok_or_else(|| anyhow::anyhow!("当前列表中没有这条记录"))?;
                self.open_reading_view(Some(id), entry.body.clone().into(), w, cx);
                return Ok(self.preview_state());
            }
            EntryPreviewState {} => return Ok(self.preview_state()),
            CloseEntryPreview {} => {
                ensure!(self.entry_preview.is_some(), "没有打开的事项或笔记预览");
                self.close_reading_view(w, cx);
                return Ok(self.preview_state());
            }
            ListTodos {} | ListNotes {} | ListVisible {} => {
                let rows = match command {
                    ListNotes {} => self.notes.iter().collect(),
                    ListTodos {} => self.todos.iter().collect(),
                    _ => {
                        ensure!(self.page.documents(), "请先打开事项或笔记");
                        self.visible(cx)
                    }
                };
                return Ok(Value::Array(
                    rows.into_iter()
                        .map(|r| {
                            json!({
                                "id":r.id,"text":r.body,"done":r.done,"timestamp_ms":r.time,
                                "category":r.category,"labels":r.labels,"has_image":r.image,"image_count":r.image_count,"parent":r.parent,"depth":r.depth,"tags":r.tags(),"starred":r.starred,"due":r.due.map(|d|d.to_string())
                            })
                        })
                        .collect(),
                ));
            }
            SaveTodo {
                id,
                text,
                due,
                starred,
            } => {
                ensure!(self.editing.is_none(), "正在编辑记录");
                let id = self.store.save_todo(id, &text, due.as_deref(), starred)?;
                self.refresh(Ok(()), cx);
                return Ok(json!({"page":self.page,"id":id}));
            }
            AddSubtask {
                parent,
                text,
                due,
                starred,
            } => {
                ensure!(self.editing.is_none(), "正在编辑记录");
                let id = self
                    .store
                    .add_subtask(parent, &text, due.as_deref(), starred)?;
                self.refresh(Ok(()), cx);
                return Ok(json!({"id":id,"parent":parent}));
            }
            PlanTodos { ids, due } => {
                ensure!(self.page.documents() && self.page.kind() == Kind::Todo, "请先打开事项列表");
                ensure!(self.editing.is_none(), "请先保存或取消正在进行的编辑");
                self.store.plan_todos(&ids, &due)?;
                self.details.selected.clear();
                self.refresh(Ok(()), cx);
            }
            PlanTodo { id, due, starred } => {
                ensure!(self.editing.is_none(), "正在编辑记录");
                self.store.plan_todo(id, due.as_deref(), starred)?;
                self.refresh(Ok(()), cx);
            }
            SaveNote { id, text } => {
                ensure!(self.editing.is_none(), "正在编辑记录");
                self.store.save(Kind::Note, id, &text)?;
                self.refresh(Ok(()), cx);
            }
            SuggestTodoDate { text } => {
                let due = super::planner::suggested_day(&text, chrono::Local::now().date_naive());
                return Ok(json!({"due":due.map(|day|day.to_string())}));
            }
            UndoTodoToggle { id } => {
                let (_, old) = self.undo_toggle.filter(|(last,_)| *last == id)
                    .ok_or_else(|| anyhow::anyhow!("没有可撤销的完成状态变更"))?;
                self.store.set_done(id, old)?;
                self.undo_toggle = None;
                self.refresh(Ok(()), cx);
            }
            SetDone { id, done } => {
                let old = self.todos.iter().find(|e| e.id == id).map(|e| e.done);
                self.store.set_done(id, done)?;
                if old == Some(!done) { self.undo_toggle = Some((id, !done)); }
                self.refresh(Ok(()), cx);
            }
            RequestDelete { id } => {
                ensure!(
                    self.editing.is_none() && self.page.documents(),
                    "请先打开对应的文档列表"
                );
                ensure!(self.entries().iter().any(|e| e.id == id), "记录不存在");
                if self.page != Page::Notes {
                    self.page = Page::All;
                }
                self.search.update(cx, |s, cx| s.set_value("", w, cx));
                self.confirming = Some(id);
            }
            Collaboration { action } => {
                ensure!(
                    matches!(self.page, Page::Ai | Page::AiTasks | Page::AiMembers),
                    "请先打开 AI 协作"
                );
                return self.team_command(action, w, cx);
            }
            Browser { action } => {
                ensure!(self.page == Page::Browser, "请先打开浏览器");
                return self.browser_command(action, w, cx);
            }
        }
        cx.notify();
        Ok(json!({"page":self.page}))
    }
}
