use super::{Command, Kind, Page, PageExt, Workspace};
use anyhow::{Result, bail, ensure};
use gpui_kit::{Context, Window};
use serde_json::{Value, json};

impl Workspace {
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
                let value = if result.abs() >= 1e12 || (result != 0. && result.abs() < 1e-6) {
                    format!("{result:e}")
                } else {
                    result.to_string()
                };
                self.history
                    .insert(0, (expression.trim().to_owned(), value.clone()));
                self.history.truncate(8);
                self.expression
                    .update(cx, |s, cx| s.set_value(value.clone(), w, cx));
                if self.page == Page::Calculator {
                    self.error = None;
                }
                cx.notify();
                return Ok(json!({"result":value}));
            }
            CalculatorHistory {} => {
                return Ok(json!(
                    self.history
                        .iter()
                        .map(|(e, v)| json!({"expression":e,"result":v}))
                        .collect::<Vec<_>>()
                ));
            }
            Navigation {} => return Ok(self.navigation()),
            ListProjects {} | AddProject { .. } | FavoriteProject { .. } | UnlinkProject { .. } => {
                return self.project_command(command, cx);
            }
            Describe {} => return Ok(assistant_protocol::describe()),
            State {} => {
                return Ok(
                    json!({"page":self.page,"editing":self.editing,"confirming":self.confirming,
                "sidebar_collapsed":self.collapsed,"agenda_date":(self.page==Page::Agenda).then(||self.day.to_string()),
                "todos":self.todos.len(),"notes":self.notes.len(),"error":self.error}),
                );
            }
            SetSidebar { collapsed } => {
                self.store.set_preference(
                    "sidebar_collapsed",
                    if collapsed { "true" } else { "false" },
                )?;
                self.collapsed = collapsed;
            }
            Screenshot {} => bail!("截屏需要异步执行"),
            Navigate { page } => {
                ensure!(self.editing.is_none(), "请先保存或取消正在进行的编辑");
                self.navigate(page, w, cx);
            }
            Search { text } => {
                ensure!(
                    self.page.documents()
                        || matches!(
                            self.page,
                            super::Page::Workbench | super::Page::Favorites | super::Page::Tools
                        ),
                    "请先切换到事项、笔记、应用或项目"
                );
                self.search.update(cx, |s, cx| s.set_value(text, w, cx));
            }
            SelectDay { date } => {
                ensure!(self.editing.is_none(), "请先保存或取消正在进行的编辑");
                let day = assistant_core::parse_day(&date)?;
                if self.page != Page::Agenda {
                    self.navigate(Page::Agenda, w, cx);
                }
                self.day = day;
                self.confirming = None;
                self.reset_date(w, cx);
            }
            ListVisible {} if self.page == super::Page::Tools => {
                return Ok(json!(self.filtered_tools(cx).into_iter().map(|(label,_,route)|json!({
                    "label":label,"legacy":route!="calculator","page":if route=="calculator" {Some("calculator")}else{None::<&str>}
                })).collect::<Vec<_>>()));
            }
            ListVisible {}
                if matches!(self.page, super::Page::Workbench | super::Page::Favorites) =>
            {
                return Ok(json!(
                    self.filtered_projects(cx)
                        .into_iter()
                        .map(|p| json!({"id":p.id,"path":p.path,"favorite":p.favorite}))
                        .collect::<Vec<_>>()
                ));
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
                                "starred":r.starred,"due":r.due.map(|d|d.to_string())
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
            SetDone { id, done } => {
                self.store.set_done(id, done)?;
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
