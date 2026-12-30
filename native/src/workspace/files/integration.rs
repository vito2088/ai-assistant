use super::{Store, Workspace};
use gpui_kit::{AppContext, Bounds, WindowBounds, WindowOptions, assets, component, px, size};
use std::time::Duration;

#[test]
#[ignore = "Requires a Windows desktop and WebView2"]
fn real_panels() {
    fn unicode_sample() -> String {
        "汉字🌊数据\n".repeat(80000)
    }
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("safety.md");
    std::fs::write(&path, "# Title\n").unwrap();
    let complete = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let done = complete.clone();
    gpui_kit::application().with_assets(assets::AllAssets).run(move|cx|{
        gpui_kit::init(cx);
        let show=std::env::var_os("EDITOR_TEST_SCREENSHOT").is_some();
        let small=std::env::var_os("EDITOR_NARROW").is_some();
        let app=gpui_kit::open_window(WindowOptions{show,focus:false,
            window_bounds:Some(WindowBounds::Windowed(Bounds::centered(None,if small{size(px(760.),px(540.))}else{size(px(1020.),px(700.))},cx))),
            titlebar:Some(component::TitleBar::title_bar_options()),..component::TitleBar::window_options()},cx,
            |w,cx|cx.new(|cx|Workspace::new(Store::temporary().unwrap(),w,cx)));
        cx.spawn(async move|cx|{
            let (handle,view)=app.await.unwrap();
            let mut stage=0;
            for _ in 0..400{
                cx.background_executor().timer(Duration::from_millis(100)).await;
                handle.update(cx,|_,w,cx|view.update(cx,|this,cx|{
                    if stage==0{
                        this.browse(path.parent().unwrap().to_owned(),w,cx);
                        stage=8;
                        return
                    }
                    if stage==8 && !this.files.loading{
                        assert_eq!(this.visible_files(cx),serde_json::json!([{"name":"safety.md","directory":false}]));
                        this.preview("preview".into(),"# <script>throw 1</script>".into(),w,cx);
                        stage=1;
                        return
                    }
                    if stage==1 && this.current_panel().is_some_and(|p|p.mounted){
                        if small{this.editor_folder(path.parent().unwrap().to_owned(),w,cx);}
                        this.open_file(path.clone(),w,cx);
                        stage=2;
                        return
                    }
                    if let Some(p)=this.panels.iter_mut().find(|p|Some(p.id)==this.active_panel){
                        match stage{
                            2 if p.mounted=>{
                                this.dispatch(assistant_protocol::Command::SetEditorWrap{enabled:true},w,cx).unwrap();
                                this.dispatch(assistant_protocol::Command::SetEditorSearch{open:true},w,cx).unwrap();
                                stage=50;
                            }
                            50 if p.wrap && p.search=>{
                                assert!(!p.dirty);
                                p.view.evaluate_script("(()=>{const query=document.querySelector('.cm-search input[name=search]');query.value='Title';query.dispatchEvent(new Event('change'))})()").unwrap();
                                stage=501;
                            }
                            501=>stage=502,
                            502=>{
                                assert!(!p.dirty);
                                stage=51;
                            }
                            51=>{
                                this.dispatch(assistant_protocol::Command::SetEditorSearch{open:false},w,cx).unwrap();
                                stage=52;
                            }
                            52 if !p.search=>{
                                this.dispatch(assistant_protocol::Command::PromptEditorLine{},w,cx).unwrap();
                                stage=53;
                            }
                            53=>{
                                p.view.evaluate_script("const field=document.querySelector('.cm-goto-line input');field.value='2';field.form.requestSubmit()").unwrap();
                                stage=54;
                            }
                            54 if p.cursor.0==2=>{
                                assert!(p.wrap && !p.dirty);
                                p.go_to_line(1).unwrap();
                                p.view.evaluate_script("document.querySelector('.cm-content').focus();document.execCommand('insertText', false, 'edited');").unwrap();
                                stage=3;
                            }
                            3 if p.dirty=>{
                                p.view.evaluate_script("document.querySelector('.cm-content').dispatchEvent(new KeyboardEvent('keydown',{key:'z',ctrlKey:true,bubbles:true,cancelable:true}))").unwrap();
                                stage=30;
                            }
                            30 if !p.dirty && p.cursor.2>0=>{
                                assert!(p.go_to_line(0).is_err());
                                p.go_to_line(1).unwrap();
                                p.view.evaluate_script("document.execCommand('insertText', false, 'edited');").unwrap();
                                stage=31;
                            }
                            31 if p.dirty=>{
                                p.view.evaluate_script("document.dispatchEvent(new KeyboardEvent('keydown',{key:'s',ctrlKey:true,cancelable:true}))").unwrap();
                                stage=4;
                            }
                            4 if !p.saving && !p.dirty=>{
                                assert!(std::fs::read_to_string(&path).unwrap().contains("edited"));
                                p.view.evaluate_script("document.execCommand('insertText', false, 'x'.repeat(530000));").unwrap();
                                stage=5;
                            }
                            5 if p.dirty=>{
                                p.request_save().unwrap();
                                stage=6;
                            }
                            6 if !p.saving && !p.dirty=>{
                                assert!(std::fs::metadata(&path).unwrap().len()>530000);
                                p.view.evaluate_script("document.execCommand('insertText',false,'unsaved');").unwrap();
                                stage=13;
                            }
                            13 if p.dirty=>{
                                let original=p.id;
                                let second=path.with_file_name("other.txt");
                                std::fs::write(&second,unicode_sample()).unwrap();
                                this.open_files(vec![path.clone(),second.clone()],w,cx);
                                assert_eq!(this.panels.len(),3);
                                let other=this.active_panel.unwrap();
                                assert_ne!(other,original);
                                this.open_file(path.clone(),w,cx);
                                assert_eq!(this.panels.len(),3);
                                assert_eq!(this.active_panel,Some(original));
                                assert!(this.current_panel().unwrap().dirty);
                                this.select_editor_tab(other,w,cx).unwrap();
                                this.close_tab_by_id(original,w,cx);
                                assert_eq!(this.active_panel,Some(original));
                                assert!(this.current_panel().unwrap().confirm);
                                this.cancel_editor_close(cx);
                                this.select_editor_tab(other,w,cx).unwrap();
                                assert!(!this.allow_close(w,cx));
                                assert_eq!(this.active_panel,Some(original));
                                assert!(this.current_panel().unwrap().confirm);
                                this.close_editor_tab(w,cx);
                                assert!(this.current_panel().unwrap().confirm);
                                this.discard_editor_changes(w,cx);
                                assert!(this.select_editor_tab(original,w,cx).is_err());
                                assert!(this.allow_close(w,cx));
                                assert_eq!(std::fs::read_to_string(&second).unwrap(),unicode_sample());
                                assert!(!this.editor_status().to_string().contains("other.txt"));
                                stage=9;
                            }
                            9 if p.mounted && p.cursor.2>0=>{
                                this.dispatch(assistant_protocol::Command::GoToEditorLine{line:25},w,cx).unwrap();
                                stage=36;
                            }
                            36 if p.cursor.0==25 && p.cursor.1==1=>{
                                assert_eq!(p.doc.text,unicode_sample());
                                p.view.evaluate_script("document.querySelector('.cm-content').focus();document.execCommand('insertText',false,'🪁');").unwrap();
                                stage=14;
                            }
                            14 if p.dirty=>{
                                p.request_save().unwrap();stage=15;
                            }
                            15 if !p.saving && !p.dirty=>{
                                let second=path.with_file_name("other.txt");
                                let saved=std::fs::read_to_string(&second).unwrap();
                                assert!(saved.contains('🪁'));
                                assert_eq!(saved.replace('🪁',""),unicode_sample());
                                std::fs::write(&second,"external").unwrap();
                                p.view.evaluate_script("document.execCommand('insertText',false,'more');").unwrap();
                                stage=16;
                            }
                            16 if p.dirty=>{
                                p.request_save().unwrap();stage=17;
                            }
                            17 if !p.saving && p.dirty=>{
                                assert!(p.status.contains("外部修改"));
                                assert_eq!(std::fs::read_to_string(path.with_file_name("other.txt")).unwrap(),"external");
                                let id=p.id;
                                let state=this.dispatch(assistant_protocol::Command::ReloadEditor{},w,cx).unwrap();
                                assert_eq!(state["confirm_reload"],true);
                                assert_eq!(state["id"],id);
                                assert!(this.dispatch(assistant_protocol::Command::ReloadEditor{},w,cx).is_err());
                                stage=40;
                            }
                            40 if p.confirm_reload=>{
                                this.cancel_editor_close(cx);
                                assert!(this.current_panel().unwrap().dirty);
                                let second=path.with_file_name("other.txt");
                                std::fs::rename(&second,second.with_extension("moved")).unwrap();
                                this.reload_editor(false,w,cx).unwrap();
                                this.reload_editor(true,w,cx).unwrap();
                                stage=41;
                            }
                            41 if !p.reloading=>{
                                assert_eq!(p.reload_result,Some(false));
                                assert!(p.dirty && p.doc.text.contains('🪁'));
                                let second=path.with_file_name("other.txt");
                                std::fs::rename(second.with_extension("moved"),&second).unwrap();
                                this.reload_editor(false,w,cx).unwrap();
                                this.reload_editor(true,w,cx).unwrap();
                                stage=42;
                            }
                            42 if !p.reloading=>{
                                assert_eq!(p.reload_result,Some(true));
                                assert!(!p.dirty);
                                assert_eq!(p.doc.text,"external");
                                let second=path.with_file_name("other.txt");
                                std::fs::write(&second,unicode_sample()).unwrap();
                                p.view.evaluate_script("document.dispatchEvent(new KeyboardEvent('keydown',{key:'r',ctrlKey:true,cancelable:true}))").unwrap();
                                stage=43;
                            }
                            43 if !p.reloading && p.cursor.2>1=>{
                                assert_eq!(p.doc.text,unicode_sample());
                                assert_eq!(p.cursor.0,1);
                                let second=path.with_file_name("other.txt");
                                std::fs::write(&second,"external").unwrap();
                                let ticket=p.start_reload(false).unwrap();
                                p.view.evaluate_script("document.querySelector('.cm-content').focus();document.execCommand('insertText',false,'during');").unwrap();
                                assert!(p.request_save().is_err());
                                p.stage_reload(ticket,super::Document::open(second));
                                stage=44;
                            }
                            44 if !p.reloading=>{
                                assert_eq!(p.reload_result,Some(false));
                                assert!(p.dirty);
                                assert_eq!(p.doc.text,unicode_sample());
                                this.reload_editor(false,w,cx).unwrap();
                                this.reload_editor(true,w,cx).unwrap();
                                stage=18;
                            }
                            18 if !p.reloading=>{
                                assert_eq!(p.doc.text,"external");
                                p.view.evaluate_script("document.querySelector('.cm-content').focus();document.execCommand('insertText',false,'keep');document.dispatchEvent(new KeyboardEvent('keydown',{key:'w',ctrlKey:true,cancelable:true}))").unwrap();
                                stage=32;
                            }
                            32 if p.confirm=>{stage=35;}
                            35 if p.confirm=>{
                                this.cancel_editor_close(cx);
                                assert!(this.current_panel().unwrap().dirty);
                                this.close_editor_tab(w,cx);
                                this.save_editor(cx);
                                stage=33;
                            }
                            33 if p.doc.path.is_none()=>{
                                let second=path.with_file_name("other.txt");
                                assert!(std::fs::read_to_string(&second).unwrap().contains("keep"));
                                this.open_file(second,w,cx);
                                stage=34;
                            }
                            34 if p.mounted=>{
                                let id = p.id;
                                let root = path.parent().unwrap().to_owned();
                                this.editor_folder(root.clone(),w,cx);
                                this.restore_project_tab(&root,w,cx).unwrap();
                                let state = this.editor_status();
                                assert_eq!(state["id"],id);
                                assert_eq!(state["encoding"],"UTF-8");
                                assert_eq!(state["line_ending"],"LF");
                                let root_id=state["root_id"].as_u64().unwrap();
                                assert!(this.prompt_close_editor_project(u64::MAX,w,cx).is_err());
                                this.prompt_close_editor_project(root_id,w,cx).unwrap();
                                assert_eq!(this.editor_status()["closing_project"],root_id);
                                assert!(this.remove_editor_root(root_id,cx).is_err());
                                this.cancel_editor_close(cx);
                                assert_eq!(this.active_panel,Some(id));
                                this.prompt_close_editor_project(root_id,w,cx).unwrap();
                                this.finish_project_close(true,cx);
                                assert_eq!(this.active_panel,Some(id));
                                assert!(this.editor_status()["root_id"].is_null());
                                this.open_files(vec![path.clone();7],w,cx);
                                assert!(this.error.as_ref().unwrap().contains("最多"));
                                assert_eq!(this.panels.len(),2);
                                this.error=None;
                                this.editor_folder(root,w,cx);
                                let root_id=this.editor_status()["root_id"].as_u64().unwrap();
                                this.prompt_close_editor_project(root_id,w,cx).unwrap();
                                this.finish_project_close(false,cx);
                                assert_eq!(this.panels.len(),1);
                                assert!(this.current_panel().unwrap().doc.path.is_none());
                                assert!(std::fs::read_to_string(path.with_file_name("other.txt")).unwrap().contains("keep"));
                                let sheet=path.with_file_name("sheet.xlsx");
                                crate::services::basic_office::create(&sheet).unwrap();
                                this.open_file(sheet,w,cx);
                                stage=71;
                            }
                            74=>{
                                let state=this.office_command(super::Command::OfficePreviewState{},w,cx).unwrap();
                                if state["loading"]==false {
                                    assert_eq!(state["editable"],true,"{state}");
                                    this.office_command(super::Command::EditOffice{},w,cx).unwrap();
                                    stage+=1;
                                }
                            }
                            71 if p.mounted=>{
                                p.view.evaluate_script(r#"const cell=document.querySelector('.sheet-area input[aria-label="B2"]');if(cell.getBoundingClientRect().width){cell.value='保存测试';cell.dispatchEvent(new Event('input',{bubbles:true}));
                                  const resize=(el,delta)=>{
                                    el.dispatchEvent(new MouseEvent('mousedown',{bubbles:true,clientX:10,clientY:10}))
                                    window.dispatchEvent(new MouseEvent('mousemove',{clientX:10+delta,clientY:10+delta}))
                                    window.dispatchEvent(new MouseEvent('mouseup',{clientX:10+delta,clientY:10+delta}))
                                  }
                                  resize(document.querySelectorAll('.col-grip')[1],40)
                                  resize(document.querySelectorAll('.row-grip')[1],18)
                                  const tool=label=>document.querySelector('.sheet-ribbon button[aria-label^="'+label+'"]')
                                  tool('加粗').click()
                                  const borders=document.querySelector('.sheet-borders')
                                  borders.value='ltrb';borders.dispatchEvent(new Event('change'))
                                  tool('格式刷').click()
                                  const dest=document.querySelector('.sheet-area input[aria-label="B4"]')
                                  dest.dispatchEvent(new MouseEvent('mousedown',{bubbles:true}))
                                  dest.dispatchEvent(new MouseEvent('mouseup',{bubbles:true}))
                                  cell.dispatchEvent(new MouseEvent('mousedown',{bubbles:true}))
                                  cell.dispatchEvent(new MouseEvent('mouseup',{bubbles:true}))
                                  const right=document.querySelector('.sheet-area input[aria-label="C2"]')
                                  right.dispatchEvent(new MouseEvent('mousedown',{shiftKey:true,bubbles:true}))
                                  right.dispatchEvent(new MouseEvent('mouseup',{bubbles:true}))
                                  tool('合并居中').click()
                                  tool('撤销').click()
                                  if(document.querySelector('.sheet-area input[aria-label="C2"]'))tool('重做').click()
                                  const start=document.querySelector('.sheet-area input[aria-label="B5"]')
                                  start.dispatchEvent(new MouseEvent('mousedown',{bubbles:true}))
                                  start.dispatchEvent(new MouseEvent('mouseup',{bubbles:true}))
                                  start.dispatchEvent(new KeyboardEvent('keydown',{key:'ArrowRight',shiftKey:true,bubbles:true}))
                                  tool('合并居中').click()
                                  const num=document.querySelector('.sheet-area input[aria-label="D3"]')
                                  num.focus();num.value='0.125';num.dispatchEvent(new Event('input',{bubbles:true}))
                                  const selector=document.querySelector('select[aria-label="数字格式"]')
                                  selector.value='percent';selector.dispatchEvent(new Event('change'))
                                  if(num.value==='12.50%'&&document.querySelector('.sheet-tools input:last-of-type').value==='0.125')
                                    tool('增加小数位').click()
                                  num.dispatchEvent(new MouseEvent('mousedown',{bubbles:true}))
                                  num.dispatchEvent(new MouseEvent('mouseup',{bubbles:true}))
                                  num.dispatchEvent(new KeyboardEvent('keydown',{key:'ArrowDown',shiftKey:true,bubbles:true}))
                                  const statsOk=document.querySelector('.sheet-stats').textContent.includes('求和 0.125')
                                  const box=document.querySelector('.sheet-tools input')
                                  box.focus();box.value='B2:D4'
                                  box.dispatchEvent(new KeyboardEvent('keydown',{key:'Enter',bubbles:true}))
                                  if(statsOk&&document.querySelector('.sheet-tools span').textContent==='B2:D4')
                                    tool('倾斜').click()
                                  const selectRange=value=>{
                                    box.focus();box.value=value
                                    box.dispatchEvent(new KeyboardEvent('keydown',{key:'Enter',bubbles:true}))
                                  }
                                  selectRange('A6:B6')
                                  const bar=document.querySelector('.sheet-tools input:last-of-type')
                                  bar.focus();bar.value='完成';bar.dispatchEvent(new Event('input',{bubbles:true}))
                                  bar.dispatchEvent(new KeyboardEvent('keydown',{key:'Enter',ctrlKey:true,bubbles:true}))
                                  selectRange('A6:B7')
                                  tool('向下填充').click()
                                  selectRange('B6:C7')
                                  tool('向右填充').click()
                                  const query=document.querySelector('.sheet-ribbon input[type=search]')
                                  query.value='完成'
                                  query.dispatchEvent(new KeyboardEvent('keydown',{key:'h',ctrlKey:true,bubbles:true}))
                                  const pane=document.querySelector('.sheet-replace')
                                  pane.querySelector('input').value='已核对'
                                  const batch=Array.from(pane.querySelectorAll('button')).find(b=>b.textContent==='全部替换')
                                  const changed=()=>Array.from(document.querySelectorAll('.sheet-area input')).filter(el=>el.value==='已核对').length
                                  if(!pane.hidden)batch.click()
                                  if(changed()===6){
                                    tool('撤销').click()
                                    if(changed()===0)tool('重做').click()
                                  }
                                }"#).unwrap();
                                stage=72;
                            }
                            72|76 if p.dirty=>{
                                p.request_save().unwrap();
                                stage+=1;
                            }
                            73 if !p.saving && !p.dirty=>{
                                let saved=super::Document::open(path.with_file_name("sheet.xlsx")).unwrap();
                                let book=serde_json::from_str::<serde_json::Value>(&saved.text).unwrap();
                                assert_eq!(book[0]["cells"]["B2"],"保存测试");
                                assert_eq!(book[0]["cells"]["D3"],"0.125");
                                assert_eq!(book[0]["formats"]["D3"]["number"],"0.000%");
                                assert_eq!(book[0]["formats"]["D4"]["i"],"1");
                                for a in ["A6","B6","C6","A7","B7","C7"]{
                                    assert_eq!(book[0]["cells"][a],"已核对","{a}");
                                }
                                assert_eq!(book[0]["widths"]["2"],152);
                                assert_eq!(book[0]["heights"]["2"],46);
                                assert_eq!(book[0]["formats"]["B2"]["b"],"1");
                                assert_eq!(book[0]["formats"]["B4"]["edges"],"ltrb");
                                assert_eq!(book[0]["formats"]["B4"]["b"],"1");
                                assert_eq!(book[0]["merges"][0],"B2:C2","{book}");
                                assert_eq!(book[0]["merges"][1],"B5:C5","{book}");
                                let csv=path.with_file_name("table.csv");
                                std::fs::write(&csv,"编号,状态\r\n001,旧值\r\n").unwrap();
                                this.open_file(csv,w,cx);
                                stage=80;
                            }
                            80|83 if p.mounted=>{
                                p.view.evaluate_script(r#"const field=document.querySelector('.values-only input[aria-label="B2"]');field.value='已修改,确认';field.dispatchEvent(new Event('input',{bubbles:true}))"#).unwrap();
                                stage+=1;
                            }
                            81|84 if p.dirty=>{
                                p.request_save().unwrap();
                                stage+=1;
                            }
                            82|85 if !p.saving && !p.dirty=>{
                                let csv=path.with_file_name("table.csv");
                                assert_eq!(std::fs::read_to_string(csv).unwrap(),"编号,状态\r\n001,\"已修改,确认\"\r\n");
                                if stage==82&&let Ok(dir)=std::env::var("ASSISTANT_XLS_TEST"){
                                    let xls=path.with_file_name("test.xls");
                                    std::fs::copy(std::path::Path::new(&dir).join("input.xls"),&xls).unwrap();
                                    this.open_file(xls,w,cx);
                                    stage=83;
                                }else{
                                if stage==85{
                                    let saved=super::Document::open_grid(path.with_file_name("test.xls")).unwrap();
                                    assert_eq!(serde_json::from_str::<serde_json::Value>(&saved.text).unwrap()[0]["cells"]["B2"],"已修改,确认");
                                }
                                let word=path.with_file_name("word.docx");
                                crate::services::basic_office::create(&word).unwrap();
                                this.open_file(word,w,cx);
                                stage=74;
                                }
                            }
                            75 if p.mounted=>{
                                p.view.evaluate_script("document.querySelector('.basic-word .cm-content').focus();document.execCommand('insertText',false,'正文测试');").unwrap();
                                stage=76;
                            }
                            77 if !p.saving && !p.dirty=>{
                                let saved=super::Document::open(path.with_file_name("word.docx")).unwrap();
                                assert_eq!(saved.text,"正文测试");
                                this.drawing(w,cx);
                                stage=10;
                            }
                            10 if p.mounted=>{
                                assert!(p.doc.drawing);
                                p.view.evaluate_script("document.querySelector('canvas').dispatchEvent(new PointerEvent('pointerdown',{bubbles:true}));").unwrap();
                                stage=11;
                            }
                            11 if p.dirty=>{
                                this.preview("note".into(),"test".into(),w,cx);
                                assert!(this.panels.iter().any(|p|p.doc.drawing&&p.dirty));
                                assert!(!this.allow_close(w,cx));
                                done.store(true,std::sync::atomic::Ordering::SeqCst);
                                stage=7;
                            }
                            _=>{}
                        }
                    }
                })).unwrap();
                if show && matches!(stage,51|40|35|73|82|85){
                    let raw=handle.update(cx,|_,w,_|crate::automation::test_window_handle(w)).unwrap();
                    crate::automation::test_window_capture(raw,cx).await;
                }
                if stage==7{break}
            }
            handle.update(cx,|_,w,cx|{
                view.update(cx,|s,_|{
                    if stage!=7 {eprintln!("panel stage {stage} {:?} {:?}",s.error,s.editor_status());}
                    s.active_panel=None;
                    s.panels.clear();
                });
                w.remove_window();
            }).unwrap();
            cx.background_executor().timer(Duration::from_millis(150)).await;
            cx.update(|cx|cx.quit());
        }).detach();
    });
    assert!(complete.load(std::sync::atomic::Ordering::SeqCst));
}
