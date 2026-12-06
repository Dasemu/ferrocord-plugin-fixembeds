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
        for (k, v) in &info.settings {
            self.apply(k, v);
        }
    }

    fn setting_changed(&mut self, key: String, value: SettingValue) {
        self.apply(&key, &value);
    }

    fn transform(&mut self, input: TransformInput) -> Option<String> {
        rewrite::rewrite(&input.text, &self.cfg)
    }

    fn action(&mut self, input: ActionInput) {
        if input.action != "copy-fixed" {
            return;
        }
        let links = rewrite::fixed_links(&input.message.content, &self.cfg);
        if links.is_empty() {
            let _ = host::toast("No link to fix in this message.");
        } else if host::clipboard_write(&links.join("\n")).is_ok() {
            let _ = host::toast(if links.len() == 1 {
                "Fixed link copied."
            } else {
                "Fixed links copied."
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

    #[test]
    fn settings_flow_into_transform() {
        let mut p = FixEmbeds::default();
        p.setting_changed(
            "twitter_service".into(),
            SettingValue::Str("vxtwitter.com".into()),
        );
        let out = p.transform(TransformInput {
            channel_id: 1,
            text: "https://twitter.com/a/status/9".into(),
        });
        assert_eq!(out.as_deref(), Some("https://vxtwitter.com/a/status/9"));
        p.setting_changed("enabled".into(), SettingValue::Bool(false));
        assert_eq!(
            p.transform(TransformInput {
                channel_id: 1,
                text: "https://twitter.com/a/status/9".into()
            }),
            None
        );
    }
}
