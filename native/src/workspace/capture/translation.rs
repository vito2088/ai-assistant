use super::*;
use crate::workspace::provider::Provider;

fn target(provider: &Provider) -> Option<(String, String)> {
    Some((
        provider.endpoint().ok()?.to_string(),
        provider.model.clone(),
    ))
}

impl Capture {
    pub(super) fn translating(&self, provider: &Provider) -> bool {
        self.prefs.auto_ocr && self.translate.is_some() && self.translate == target(provider)
    }
}
impl Workspace {
    pub(super) fn translation_controls(&self, cx: &mut Context<Self>) -> Div {
        let d = div().flex().flex_col().gap_1().text_sm();
        if !self.capture.prefs.auto_ocr {
            return d;
        }
        let Some(pair) = target(&self.browser.provider) else {
            return d.child("请先在浏览器设置中配置翻译服务。");
        };
        if self.capture.translating(&self.browser.provider) {
            return d.child(action("停用本次自动翻译", RED).on_click(cx.listener(
                |this, _, _, cx| {
                    this.capture.translate = None;
                    cx.notify();
                },
            )));
        }
        if !self.capture.translate_review {
            return d.child(action("设置截图自动翻译", ACCENT).on_click(cx.listener(
                |this, _, _, cx| {
                    this.capture.translate_review = true;
                    cx.notify();
                },
            )));
        }
        d.child("开启后，每次截图会自动发送选区识别文字，可能包含敏感信息并产生费用。不会发送图片。仅本次运行有效。")
            .child(div().id("translation-endpoint").overflow_x_scroll().whitespace_nowrap().child(format!("{} · {}",pair.0,pair.1)))
            .child(div().flex().gap_2()
                .child(action("取消",MUTED).on_click(cx.listener(|this,_,_,cx|{this.capture.translate_review=false;cx.notify()})))
                .child(action("同意自动发送识别文字",RED).on_click(cx.listener(move|this,_,_,cx|{
                    if this.capture.prefs.auto_ocr && this.layout.feature("screenshot") && target(&this.browser.provider).as_ref()==Some(&pair){
                        this.capture.translate=Some(pair.clone());
                    }
                    this.capture.translate_review=false;cx.notify();
                }))))
    }
}

#[cfg(test)]
mod tests {
    use super::{Capture, Provider, Store, target};
    #[test]
    fn automatic_translation_requires_session_consent_for_this_service() {
        let store = Store::temporary().unwrap();
        let mut capture = Capture::new(&store);
        let mut provider = Provider {
            root: "https://example.invalid/v1".into(),
            model: "local".into(),
            key: String::new(),
        };
        capture.prefs.auto_ocr = true;
        assert!(!capture.translating(&provider));
        capture.translate = target(&provider);
        assert!(capture.translating(&provider));
        assert!(
            !capture
                .state(&provider)
                .to_string()
                .contains("example.invalid")
        );
        provider.model.push('x');
        assert!(!capture.translating(&provider));
        provider.model.pop();
        provider.root.push('x');
        assert!(!capture.translating(&provider));
        store
            .set_preference("capture", &serde_json::to_string(&capture.prefs).unwrap())
            .unwrap();
        provider.root.pop();
        assert!(!Capture::new(&store).translating(&provider));
    }
}
