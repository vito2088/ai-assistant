use super::*;

impl Workspace {
    pub(in crate::workspace) fn team_command(
        &mut self,
        action: Op,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<Value> {
        self.team.error = None;
        self.error = None;
        let result = match action {
            Op::FilterTasks{text,status}=>{
                self.team.task_filter=status;
                if self.team.task_query.read(cx).value().as_ref()!=text.as_str(){
                    self.team.task_query.update(cx,|s,cx|s.set_value(text,w,cx));
                }
                json!({"ids":self.match_tasks(cx).into_iter().filter(|(t,_)|super::ui::matches_status(t,status)).map(|(t,_)|t.id).collect::<Vec<_>>()})
            }
            Op::CreateRoom{members,title}=>{
                let id=self.store.create_room(&members,title.as_deref().unwrap_or(""))?;
                self.team.reload(&self.store)?;
                self.team.room_members.clear();
                self.team.query.update(cx,|s,cx|s.set_value("",w,cx));
                self.team.active_only=false;
                return self.team_command(Op::Select{id},w,cx)
            }
            Op::Members{}=> json!(self.team.members.iter().map(|m|json!({"id":m.id,"name":m.name,"model":m.model})).collect::<Vec<_>>()),
            Op::Member{id}=>{
                let m=self.team.member(Some(id)).context("成员不存在")?;
                json!({"id":id,"name":m.name,"model":m.model,"instructions":m.instructions})
            }
            Op::SaveMember{id,name,model,instructions}=>{
                let id=self.store.save_member(id,&name,&model,&instructions)?;
                self.team.members=self.store.members()?;
                json!({"id":id})
            }
            Op::Assign{id,writer,reviewer,review}=>{
                self.store.assign_members(id,writer,reviewer,review)?;
                self.team.reload(&self.store)?;
                if self.team.selected==Some(id){self.team.review=review;}
                json!({"id":id,"writer":writer,"reviewer":reviewer,"review":review})
            }
            Op::Retry{id,turn}=>json!({"turn":self.start_turn(id,Some(turn),true,w,cx)?,"retry_of":turn}),
            Op::Previous{}=>{
                let id=self.team.previous.context("没有上一会话")?;
                self.team.query.update(cx,|s,cx|s.set_value("",w,cx));
                self.team.active_only=false;
                return self.team_command(Op::Select{id},w,cx);
            }
            Op::Filter{text,active_only}=>{
                self.team.query.update(cx,|s,cx|s.set_value(text,w,cx));
                self.team.active_only=active_only;
                json!({"ids":self.visible_threads(cx).iter().map(|t|t.id).collect::<Vec<_>>()})
            }
            Op::Tasks {} =>json!(self.team.tasks.iter().map(|t|json!({
                "id":t.id,"thread":t.thread,"phase":t.phase,"model":t.model,"changed":t.changed,"writer_name":t.writer_name,"reviewer_name":t.reviewer_name,"member":t.member,"retry_of":t.retry_of,"completed":t.completed,"steps":t.steps
            })).collect::<Vec<_>>()),
            Op::Focus{turn}=>{
                let id=self.team.tasks.iter().find(|t|t.id==turn).context("任务不存在")?.thread;
                self.team_command(Op::Select{id},w,cx)?;
                self.team.focused=Some(turn);
                self.team.query.update(cx,|s,cx|s.set_value("",w,cx));
                self.team.active_only=false;
                json!({"id":id,"turn":turn})
            }
            Op::Threads {} => {
                json!({"selected":self.team.selected,"previous":self.team.previous,"focused":self.team.focused,"threads":self.team.threads.iter().map(|t|json!({
                "id":t.id,"roster":t.roster,"history_members":t.roster.iter().filter(|&&id|self.shares_history(t.id,Some(id))).collect::<Vec<_>>(),"project":t.project,"title":title(t),"phase":t.phase,"completed":t.completed,"steps":t.steps,
                "turn":t.latest,"writer":t.writer_id,"reviewer":t.reviewer_id,"has_draft":!t.draft.is_empty(),"review":t.review
            })).collect::<Vec<_>>()})
            }
            Op::Read { id } => {
                let t = self
                    .team
                    .threads
                    .iter()
                    .find(|t| t.id == id)
                    .context("会话不存在")?;
                json!({"draft":t.draft,"review":t.review,"turns":self.store.turns(id)?.iter().map(|r|json!({
                    "id":r.id,"phase":r.phase,"prompt":r.prompt,"author":r.author,"writer_name":r.writer_name,"reviewer_name":r.reviewer_name,"retry_of":r.retry_of,"answer":r.answer,
                    "reviewer":r.reviewer,"feedback":r.feedback,"error":r.error
                })).collect::<Vec<_>>()})
            }
            Op::Create { .. } | Op::Select { .. } => {
                let id = match action {
                    Op::Create { project, title } => {
                        let id = self
                            .store
                            .create_thread(project, title.as_deref().unwrap_or(""))?;
                        self.team.query.update(cx, |s, cx| s.set_value("", w, cx));
                        self.team.active_only = false;
                        id
                    }
                    Op::Select { id } => {
                        ensure!(self.team.threads.iter().any(|t| t.id == id), "会话不存在");
                        id
                    }
                    _ => unreachable!(),
                };
                self.store.set_preference("ai_selected", &id.to_string())?;
                self.page=Page::Ai;
                self.team.focused=None;
                if self.team.selected!=Some(id){self.team.previous=self.team.selected;}
                self.team.selected = Some(id);
                self.team.choosing = false;
                self.team.reload(&self.store)?;
                self.team.restore_input(w, cx);
                json!({"id":id})
            }
            Op::Draft { id, text, review } => {
                self.store.save_draft(id, &text, review)?;
                self.team.reload(&self.store)?;
                if self.team.selected == Some(id) {
                    self.team.restore_input(w, cx);
                }
                json!({"id":id})
            }
            Op::Start { id } => json!({"turn":self.start_turn(id,None,true,w,cx)?}),
            Op::Stop { id, turn } => {
                self.store.stop_turn(id, turn)?;
                if let Some(stop)=self.team.workers.remove(&turn){let _=stop.send(());}
                self.team.reload(&self.store)?;
                json!({"turn":turn})
            }
        };
        cx.notify();
        Ok(result)
    }
}
