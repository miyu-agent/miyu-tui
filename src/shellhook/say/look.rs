//! 配色（图纸 `shellhook.md`「怎么印」第 4 条）：shellhook 的输出配色一律跟随终端（`terminal`、明暗 `auto`、不铺底色，
//! 2026-12-14 项目主人定），不受全屏 `tui.theme`、`tui.theme_mode` 影响；算法和全屏同一份
//! （`theme::choice::{seeds, pick}`）。`/theme` 列表仍读配置里的 `tui.theme`、挪动时当场预览。shell 里不铺底色（滚动区里铺一块底很怪）。

use serde_json::Value;

use crate::config::Config;
use crate::core::Persona;
use crate::theme::choice::{self, Choice, Mode, PersonaSeeds};
use crate::theme::wallpaper::Wallpaper;

/// 跟随终端。
const TERMINAL: &str = "terminal";

/// 挑配色要的几样。
pub struct Look {
    choice: Choice,
    /// 配置里 `tui.theme` 的值（给 `/theme` 列表高亮当前项，不影响 shellhook 自己的输出配色）。
    configured_colors: String,
    /// 自选的主色（`tui.theme_seed`）。
    chosen: Option<u32>,
    /// 终端的底色深不深（明暗自动、跟随终端照它）；问不到的是 `None`。
    dark: Option<bool>,
    wallpaper: Wallpaper,
    /// 终端会话用哪位人格，人格列表：跟随头像照它的主题色、头像的候选。
    persona: Option<String>,
    personas: Vec<Persona>,
    /// 上一次设上的：主色、名字，一样的不再设。
    applied: Option<(Option<u32>, String)>,
    /// 配置项读回来过（读不到的也算：照出厂的）。
    ready: bool,
}

impl Look {
    /// 起来时：照出厂的设置先挑一套，配置项读回来再换。
    pub fn new(dark: Option<bool>) -> Self {
        Self {
            choice: Choice {
                colors: TERMINAL.to_string(),
                mode: Mode::Auto,
                ground: false,
            },
            configured_colors: TERMINAL.to_string(),
            chosen: None,
            dark,
            wallpaper: Wallpaper::default(),
            persona: None,
            personas: Vec::new(),
            applied: None,
            ready: false,
        }
    }

    /// 要读的配置项：配色那几项、自选的主色。
    pub fn keys() -> Vec<&'static str> {
        let mut keys = Choice::KEYS.to_vec();
        keys.push(choice::SEED_KEY);
        keys
    }

    /// 配置项读回来了：记下 `tui.theme` 给 `/theme` 用、收下自选主色，shellhook 自己的输出配色始终跟随终端。
    pub fn configured(&mut self, got: Option<&Value>) {
        self.ready = true;
        let Some(got) = got else { return };
        let mut saved = Choice::default();
        saved.apply(got);
        self.configured_colors = saved.colors;
        self.choice.colors = TERMINAL.to_string();
        self.choice.mode = Mode::Auto;
        self.choice.ground = false;
        self.chosen = choice::chosen_seed(got);
    }

    /// 人格 `id` 的名字（列表到了才有）。
    pub fn persona_name(&self, id: &str) -> Option<String> {
        self.personas
            .iter()
            .find(|p| p.id == id)
            .map(|p| p.name.clone().unwrap_or_else(|| p.id.clone()))
    }

    /// 终端会话的人格在通知上的样子（「系统通知」第 3 条，2026-11-10 项目主人）：名字、全屏界面存下来的头像文件（这里不另外去要，
    /// 没存过的不带图标）。无人格的、列表还没到的是 `None`（标题写程序名）。
    pub fn notify_who(&self) -> Option<crate::notify::Who> {
        let id = self.persona.as_deref().filter(|id| !id.is_empty())?;
        let row = self.personas.iter().find(|p| p.id == id)?;
        let avatar = row
            .avatar
            .as_deref()
            .and_then(|version| crate::avatars::Avatars::cached().file(version));
        Some(crate::notify::Who {
            name: row.name.clone().unwrap_or_else(|| row.id.clone()),
            avatar,
        })
    }

    /// 配置里的配色（`tui.theme` 的值，给 `/theme` 列表用）。
    pub fn colors(&self) -> &str {
        &self.configured_colors
    }

    /// 先照 `colors` 这种画（`/theme` 列表里挪到哪种当场换样子，还不写设置）；下一帧 [`Look::apply`] 换上。
    pub fn preview(&mut self, colors: &str) {
        self.choice.colors = colors.to_string();
        if colors == "wallpaper" {
            self.wallpaper.look(self.choice.dark(self.dark), true);
        }
    }

    /// 结束 `/theme` 预览，回到跟随终端的配色。
    pub fn follow_terminal(&mut self) {
        self.choice.colors = TERMINAL.to_string();
        self.choice.mode = Mode::Auto;
        self.choice.ground = false;
    }

    /// 配置项读回来过。
    pub fn ready(&self) -> bool {
        self.ready
    }

    /// 终端会话用的人格。
    pub fn persona(&mut self, id: String) {
        self.persona = Some(id);
    }

    /// 人格列表。
    pub fn personas(&mut self, list: Vec<Persona>) {
        self.personas = list;
    }

    /// 每一帧以前看一次：壁纸找好了的收下；照现在的几样挑，变了才设。
    pub fn apply(&mut self, config: &Config) {
        self.wallpaper.collect();
        let persona = self
            .persona
            .as_deref()
            .and_then(|id| self.personas.iter().find(|p| p.id == id));
        let given = persona.map(|p| PersonaSeeds {
            seed: p.seed.as_deref(),
            seeds: p.seeds.as_deref().unwrap_or_default(),
        });
        let (_, seed) = choice::seeds(
            &self.choice.colors,
            self.wallpaper.seeds(),
            given,
            self.chosen,
        );
        let Some(picked) = choice::pick(&self.choice, self.dark, &config.themes, seed) else {
            return;
        };
        let now = (seed, picked.name.clone());
        if self.applied.as_ref() != Some(&now) {
            crate::theme::set(picked.palette);
            self.applied = Some(now);
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::Look;
    use crate::theme::choice::Mode;

    fn got(value: &str, layer: &str, mode: &str) -> serde_json::Value {
        json!({
            "items": {
                "tui.theme": {"value": value, "origin": {"layer": layer}},
                "tui.theme_mode": {"value": mode, "origin": {"layer": layer}},
                "tui.theme_background": {"value": true, "origin": {"layer": layer}}
            }
        })
    }

    #[test]
    fn the_colors_always_follow_the_terminal() {
        // 2026-12-14 项目主人定：shellhook 输出配色一律跟随终端，不受全屏 tui.theme* 配置影响。
        let mut look = Look::new(Some(true));
        assert_eq!(look.choice.colors, "terminal", "配置读回来以前");
        assert_eq!(look.choice.mode, Mode::Auto);
        assert!(!look.choice.ground);

        for (value, layer, mode) in [
            ("persona", "default", "auto"),
            ("persona", "user", "light"),
            ("wallpaper", "user", "dark"),
            ("auto", "user", "light"),
        ] {
            look.configured(Some(&got(value, layer, mode)));
            assert_eq!(look.choice.colors, "terminal", "{value}/{layer}");
            assert_eq!(look.choice.mode, Mode::Auto, "{value}/{mode}");
            assert!(!look.choice.ground, "shell 里不铺底色");
            assert_eq!(look.colors(), value, "/theme 仍认得出配置里的 tui.theme");
        }

        look.preview("wallpaper");
        assert_eq!(look.choice.colors, "wallpaper", "预览时切过去");
        look.follow_terminal();
        assert_eq!(look.choice.colors, "terminal", "预览结束回到终端配色");
    }
}
