//! FixEmbeds: rewrites social links to embed-fixing mirrors before sending.
//!
//! The logic lives in [`rewrite`] (pure, unit-tested natively); this file is
//! only the wasm glue: settings cache, transform hook and the
//! "Copy fixed link" message action.

pub mod rewrite;

use ferrocord_plugin_sdk::prelude::*;
use rewrite::Config;

#[derive(Default)]
pub struct FixEmbeds {
    cfg: Config,
    spanish: bool,
}

/// Toast after a send that rewrote `n` links (English / Spanish).
fn notice_text(n: usize, spanish: bool) -> String {
    match (spanish, n) {
        (false, 1) => "1 link fixed for embeds".into(),
        (false, n) => format!("{n} links fixed for embeds"),
        (true, 1) => "1 enlace arreglado para la vista previa".into(),
        (true, n) => format!("{n} enlaces arreglados para la vista previa"),
    }
}

fn tr<'a>(spanish: bool, en: &'a str, es: &'a str) -> &'a str {
    if spanish { es } else { en }
}

impl FixEmbeds {
    fn apply(&mut self, key: &str, value: &SettingValue) {
        match value {
            SettingValue::Bool(b) => self.cfg.set_bool(key, *b),
            SettingValue::Str(s) => self.cfg.set_str(key, s),
            SettingValue::Int(_) => {}
        }
    }
}

impl Plugin for FixEmbeds {
    fn load(&mut self, info: LoadInfo) {
        self.spanish = info.locale == "es";
        for (k, v) in &info.settings {
            self.apply(k, v);
        }
    }

    fn setting_changed(&mut self, key: String, value: SettingValue) {
        self.apply(&key, &value);
    }

    fn transform_output(&mut self, input: TransformInput) -> TransformOutput {
        match rewrite::rewrite_counted(&input.text, &self.cfg) {
            Some((text, n)) => TransformOutput {
                text: Some(text),
                notice: self.cfg.notice.then(|| notice_text(n, self.spanish)),
            },
            None => TransformOutput::default(),
        }
    }

    fn action(&mut self, input: ActionInput) {
        if input.action != "copy-fixed" {
            return;
        }
        let links = rewrite::fixed_links(&input.message.content, &self.cfg);
        if links.is_empty() {
            let _ = host::toast(tr(
                self.spanish,
                "No link to fix in this message.",
                "No hay enlaces que arreglar en este mensaje.",
            ));
        } else if host::clipboard_write(&links.join("\n")).is_ok() {
            let one = links.len() == 1;
            let _ = host::toast(match (self.spanish, one) {
                (false, true) => "Fixed link copied.",
                (false, false) => "Fixed links copied.",
                (true, true) => "Enlace arreglado copiado.",
                (true, false) => "Enlaces arreglados copiados.",
            });
        }
    }
}

register_plugin!(FixEmbeds);

#[cfg(test)]
mod tests {
    use super::*;
    use ferrocord_plugin_sdk::abi::{self, TextReq, op};
    use ferrocord_plugin_sdk::host::testing;

    fn action(content: &str) -> ActionInput {
        ActionInput {
            action: "copy-fixed".into(),
            message: MessageInfo {
                content: content.into(),
                ..Default::default()
            },
        }
    }

    #[test]
    fn copy_action_writes_clipboard() {
        let mut p = FixEmbeds::default();
        let _ = testing::take_calls();
        p.action(action(
            "look https://x.com/a/status/1 and https://bsky.app/profile/b/post/c",
        ));
        let calls = testing::take_calls();
        assert_eq!(calls[0].0, op::CLIPBOARD_WRITE);
        let t: TextReq = abi::decode(&calls[0].1).unwrap();
        assert_eq!(
            t.text,
            "https://fxtwitter.com/a/status/1\nhttps://fxbsky.app/profile/b/post/c"
        );
        assert_eq!(calls[1].0, op::TOAST);
    }

    #[test]
    fn copy_action_without_links_only_toasts() {
        let mut p = FixEmbeds::default();
        let _ = testing::take_calls();
        p.action(action("nothing here"));
        let calls = testing::take_calls();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].0, op::TOAST);
    }

    fn tin(text: &str) -> TransformInput {
        TransformInput {
            channel_id: 1,
            text: text.into(),
        }
    }

    #[test]
    fn notice_counts_links_and_follows_locale() {
        let mut p = FixEmbeds::default();
        let o = p.transform_output(tin("https://x.com/a/status/1"));
        assert_eq!(o.notice.as_deref(), Some("1 link fixed for embeds"));
        let o = p.transform_output(tin(
            "https://x.com/a/status/1 https://bsky.app/profile/b/post/c",
        ));
        assert_eq!(o.notice.as_deref(), Some("2 links fixed for embeds"));
        p.load(LoadInfo {
            locale: "es".into(),
            ..Default::default()
        });
        let o = p.transform_output(tin("https://x.com/a/status/1"));
        assert_eq!(
            o.notice.as_deref(),
            Some("1 enlace arreglado para la vista previa")
        );
    }

    #[test]
    fn notice_can_be_turned_off_and_absent_without_rewrite() {
        let mut p = FixEmbeds::default();
        p.setting_changed("notice".into(), SettingValue::Bool(false));
        let o = p.transform_output(tin("https://x.com/a/status/1"));
        assert!(o.text.is_some());
        assert_eq!(o.notice, None);
        p.setting_changed("notice".into(), SettingValue::Bool(true));
        assert_eq!(
            p.transform_output(tin("no links")),
            TransformOutput::default()
        );
    }

    #[test]
    fn settings_flow_into_transform() {
        let mut p = FixEmbeds::default();
        p.setting_changed(
            "twitter_service".into(),
            SettingValue::Str("vxtwitter.com".into()),
        );
        let out = p.transform_output(tin("https://twitter.com/a/status/9"));
        assert_eq!(
            out.text.as_deref(),
            Some("https://vxtwitter.com/a/status/9")
        );
        p.setting_changed("enabled".into(), SettingValue::Bool(false));
        assert_eq!(
            p.transform_output(tin("https://twitter.com/a/status/9")),
            TransformOutput::default()
        );
    }
}
