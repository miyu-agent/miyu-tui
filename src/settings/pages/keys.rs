//! 新几页的按键和回应（蓝图「配置页」第 5、33 到 36 条）：主菜单上下挪、进页；一页里上下挪、`Enter` 照控件改、`d`
//! 恢复默认；人格页 `Enter` 看详情；选择窗、编辑窗、详情窗；`config.schema`、`persona.list`、`persona.get` 回来了记下。

use ratatui::crossterm::event::{KeyCode, KeyEvent};
use serde_json::{Value, json};

use super::choose::{Choose, LineEdit, PersonaView, PresetView};
use super::schema::{Row, Schema};
use super::{Entry, Section, choices, current, is_named, personas};
use crate::core::Refusal;
use crate::settings::popup::{Confirm, Delete, Popup};
use crate::settings::{Outcome, Settings, Texts, Tone, Waiting};

impl Settings {
    /// 重读的时候顺手要清单和人格（不算进「供应商和模型」那三样，没回来也不挡那一页）。
    pub(in crate::settings) fn load_more(&mut self) {
        self.ask("config.schema", json!({}), Waiting::Schema);
        self.ask("persona.list", json!({}), Waiting::Personas);
        self.ask("preset.list", json!({}), Waiting::Presets);
        self.ask("package.list", json!({}), Waiting::Mascots);
        self.ask("mcp.list", json!({}), Waiting::Mcp);
        self.ask("kb.list", json!({}), Waiting::Knowledge);
        // 目录在配置页开着的时候不会变：读到过一次就不再读。
        if self.more.featured.is_none() && !self.more.featured_asked {
            self.more.featured_asked = true;
            self.ask(
                "provider.catalog",
                json!({"featured": true}),
                Waiting::Catalog(false),
            );
        }
    }

    /// 清单、人格、人格详情回来了：记下；核心不认的（旧核心）当没有，菜单里不列那几页。
    pub(in crate::settings) fn more_answer(
        &mut self,
        waiting: Waiting,
        result: Result<Value, Refusal>,
        texts: &super::Texts,
    ) {
        match (waiting, result) {
            (Waiting::Schema, Ok(got)) => {
                self.more.raw.0 = Some(got.clone());
                let mut schema = Schema::read(&got);
                schema.split_own(&texts.own_groups, &texts.appearance);
                crate::settings::service::add_row(
                    &mut schema,
                    &texts.service,
                    self.more.service_known,
                );
                self.more.store.note_keys(&schema);
                self.more.schema = Some(schema);
                self.ask_choice_names();
            }
            (Waiting::Personas, Ok(got)) => self.more.personas = Some(personas::read(&got)),
            (Waiting::Knowledge, Ok(got)) => self.more.knowledge = Some(super::picks::bases(&got)),
            (Waiting::Presets, Ok(got)) => {
                self.more.raw.1 = Some(got.clone());
                self.more.presets = Some(crate::core::read_preset_files(&got));
            }
            (Waiting::Mascots, Ok(got)) => {
                self.more.store.local = Some(super::store::read::locals(&got));
                self.more.store.settle();
                self.more.summaries = super::packages::summaries(&got);
                self.more.origins = super::packages::origins(&got);
                self.more.mcp_bundled = super::mcp::bundled(&got);
                self.more.mascots = Some(super::mascots::read(&got));
                self.more.looks = Some(super::mascots::looks(&got, &texts.ascii_look));
            }
            (Waiting::PresetDetail(id), result) => {
                let detail = result.map(|got| self.preset_detail(&got));
                if let Some(Popup::Preset(view)) = &mut self.popup
                    && view.id == id
                {
                    match detail {
                        Ok(detail) => view.detail = Some(detail),
                        Err(refusal) => view.error = Some(refusal.message),
                    }
                }
            }
            (Waiting::PersonaDetail(id), result) => {
                if let Some(Popup::Persona(view)) = &mut self.popup
                    && view.id == id
                {
                    match result {
                        Ok(got) => view.detail = Some(personas::detail(&got)),
                        Err(refusal) => view.error = Some(refusal.message),
                    }
                }
            }
            _ => {}
        }
    }

    /// 主菜单的按键。
    pub(in crate::settings) fn menu_key(&mut self, key: KeyEvent) -> Outcome {
        let count = self.more.entries().len();
        match key.code {
            KeyCode::Char('j') | KeyCode::Down => {
                self.more.menu_at = (self.more.menu_at + 1).min(count.saturating_sub(1));
            }
            KeyCode::Char('k') | KeyCode::Up => {
                self.more.menu_at = self.more.menu_at.saturating_sub(1)
            }
            KeyCode::Enter | KeyCode::Char('l') | KeyCode::Right => {
                self.on_menu = false;
                self.status = None;
                self.more.section = match self.more.selected() {
                    Entry::Models => None,
                    Entry::Page(id) => Some(Section::Page(id, 0)),
                    Entry::Personas => Some(Section::Personas(0)),
                    Entry::Presets => Some(Section::Presets(0)),
                    Entry::Mcp => Some(Section::Mcp(0)),
                    Entry::Packages => self.store_enter(),
                };
            }
            KeyCode::Esc | KeyCode::Char('q') => return self.back(),
            _ => {}
        }
        Outcome::Stay
    }

    /// 进了新几页里的一页时的按键。
    pub(in crate::settings) fn section_key(&mut self, key: KeyEvent, texts: &Texts) -> Outcome {
        let Some(section) = self.more.section.clone() else {
            return Outcome::Stay;
        };
        if section == Section::Store {
            return self.store_key(key, texts);
        }
        if let Section::Page(id, at) = &section
            && self.slide_key(id, *at, key, texts)
        {
            return Outcome::Stay;
        }
        self.status = self.status.take().filter(|(_, t)| *t == Tone::Busy);
        let count = self.section_count(&section);
        let (at, rebuild): (usize, fn(usize, &Section) -> Section) = match &section {
            Section::Page(_, at) => (*at, |n, s| match s {
                Section::Page(id, _) => Section::Page(id.clone(), n),
                other => other.clone(),
            }),
            Section::Personas(at) => (*at, |n, _| Section::Personas(n)),
            Section::Presets(at) => (*at, |n, _| Section::Presets(n)),
            Section::Store => return Outcome::Stay,
            Section::Mcp(at) => (*at, |n, _| Section::Mcp(n)),
        };
        match key.code {
            KeyCode::Esc | KeyCode::Char('q' | 'h') | KeyCode::Left => self.leave_section(&section),
            KeyCode::Char('j') | KeyCode::Down => {
                let n = (at + 1).min(count.saturating_sub(1));
                self.more.section = Some(rebuild(n, &section));
            }
            KeyCode::Char('k') | KeyCode::Up => {
                self.more.section = Some(rebuild(at.saturating_sub(1), &section));
            }
            KeyCode::Enter => match &section {
                Section::Store => {}
                Section::Page(id, at) => self.change(id, *at, texts),
                Section::Personas(at) => self.open_persona(*at),
                Section::Presets(at) => self.open_preset(*at),
                Section::Mcp(at) => self.login(*at, texts),
            },
            KeyCode::Char('D') => {
                if let Section::Page(id, at) = &section {
                    self.ask_unset_section(id, *at, texts);
                }
            }
            KeyCode::Char('d') => match &section {
                Section::Page(id, at) => self.ask_unset(id, *at, texts),
                // 预设页 `d`：删选中的那个的个人那一层，先问（第 39 条）。
                Section::Presets(at) => {
                    let id = self
                        .more
                        .presets
                        .as_ref()
                        .and_then(|l| l.get(*at))
                        .map(|p| p.id.clone());
                    if let Some(id) = id {
                        self.ask_delete_preset(&id, texts);
                    }
                }
                // 人格页 `d`：同预设（第 40 条）。
                Section::Personas(at) => {
                    let id = self
                        .more
                        .personas
                        .as_ref()
                        .and_then(|l| l.get(*at))
                        .map(|p| p.id.clone());
                    if let Some(id) = id {
                        self.ask_delete_persona(&id, texts);
                    }
                }
                Section::Store | Section::Mcp(_) => {}
            },
            // 预设页、人格页 `a`：新建（第 37、39 条，同旧版）。
            KeyCode::Char('a') if matches!(section, Section::Presets(_)) => self.new_preset(),
            KeyCode::Char('a') if matches!(section, Section::Personas(_)) => self.new_persona(),
            _ => {}
        }
        Outcome::Stay
    }

    /// 一页里有几行能选（项、人格）。
    fn section_count(&self, section: &Section) -> usize {
        match section {
            Section::Page(id, _) => self.page_items(id).len(),
            Section::Personas(_) => self.more.personas.as_ref().map_or(0, Vec::len),
            Section::Presets(_) => self.more.presets.as_ref().map_or(0, Vec::len),
            Section::Store => 0,
            Section::Mcp(_) => self.more.servers().len(),
        }
    }

    /// 从一页退出来：包自己那一页回到「软件包」的「已安装」、停在它上面（第 43c 条）；别的回主菜单。
    fn leave_section(&mut self, section: &Section) {
        let back = match section {
            Section::Page(page, _) => super::packages::package_of(page).map(|id| {
                let store = &mut self.more.store;
                store.tab = super::store::Tab::Installed;
                store.keep = Some((store.tab, id.to_string()));
                store.settle();
                Section::Store
            }),
            _ => None,
        };
        self.on_menu = back.is_none();
        self.more.section = back;
    }

    /// 一页里的项，照画的先后（第几项）。
    pub fn page_items(&self, page: &str) -> Vec<usize> {
        self.more
            .rows(page, self.data.as_ref())
            .into_iter()
            .filter_map(|r| match r {
                Row::Item(i) => Some(i),
                Row::Group(_) => None,
            })
            .collect()
    }

    /// `Enter` 改一项：两层都写不了的、终端还不能改的弹一句；下拉开选择窗，开关当场切，数、字开编辑窗。只有系统配置这一层
    /// 的写系统配置（第 33 条）。
    pub(super) fn change(&mut self, page: &str, at: usize, texts: &Texts) {
        let (Some(schema), Some(data)) = (self.more.schema.as_ref(), self.data.as_ref()) else {
            return;
        };
        let Some(item) = self
            .page_items(page)
            .get(at)
            .and_then(|&i| schema.items.get(i))
            .cloned()
        else {
            return;
        };
        let words = &texts.more;
        if !item.writable() {
            self.say(texts.more.no_editor.clone(), Tone::Note);
            return;
        }
        // 主色：候选的色块列表，不开编辑窗（2026-10-14 项目主人定）。
        if item.key == crate::theme::choice::SEED_KEY {
            let choose = self.more.seed_choose(&item.name, &words.default_mark);
            self.popup = Some(Popup::Choose(choose));
            return;
        }
        let (value, _) = current(&item, data);
        let value = value.clone();
        // 开机启动当场装上、拿掉，不走草稿（`settings/service.rs`）。
        if item.key == crate::settings::service::KEY {
            return self.toggle_service(value == Value::Bool(true), texts);
        }
        // 默认人格不管清单写什么控件（核心写的是填名字），都照 `persona.list` 开列表（2026-10-07 项目主人报）。
        let named = self.more.named_item(&item).filter(|_| item.kind != "list");
        let control = if is_named(&item.key) || named.is_some() {
            "select"
        } else if item.kind == "reference" {
            "reference"
        } else if item.kind == "list" && self.more.named_item(&item).is_some() {
            // 一项一个人格、预设、知识库的列表：核心写的控件是 `text`，照类型、元素认（排期第 41 条）。
            "named_list"
        } else {
            item.control.as_str()
        };
        if super::secret::is_secret(&item) {
            return self.open_secret(&item);
        }
        // 思考强度项（核心 PC-5）：照它跟着的那一项现在选的模型列档位（`effort.rs`）。
        if item.kind == super::effort::KIND {
            // 没写、用的是清单默认值的照没设算：停在第一行（「默认（off）」），默认值不当成存着的值多列一行
            let own = if current(&item, data).1 == "default" {
                Value::Null
            } else {
                value.clone()
            };
            return self.open_effort(&item, &own, &texts.more);
        }
        // 选项由包在运行时给的文字项（核心 SG-2）：先问包，回来了开选择窗，问不到的退回编辑窗。
        if control == "text" && item.choices_from.is_some() {
            return self.ask_choices(&item);
        }
        match control {
            "select" => {
                let list = choices(&item, self.more.named_item(&item), &texts.more);
                let list = self.more.offered(&item.key, list);
                self.popup = Some(Popup::Choose(Choose::open(
                    &item.key, &item.name, list, &value,
                )));
            }
            "toggle" => {
                let on = value.as_bool().unwrap_or(false);
                self.draft.set(&item.key, Value::Bool(!on), data);
                self.refresh();
                self.save(false, texts);
            }
            "combo" => self.open_combo(&item, &value, texts),
            // 选模型（第 33 条子规则）：开选默认模型的那个窗，写回这一项。
            "reference" => self.open_reference(super::target::Target::Setting, &item.key, &value),
            "textarea" => self.open_textarea(&item, &value),
            // 带选项的勾选，不手打（第 47a 条）。
            // 记录列表（第 47b 条）：开列表窗。
            "list" if item.element == "record" => self.open_records(&item, &value),
            // 一项一个人格、预设、知识库的列表（排期第 41 条）：照列表勾。
            "named_list" => {
                let list = self.more.named_item(&item).unwrap_or_default().to_vec();
                self.open_named_ticks(&item, &list, &value);
            }
            "list" if !item.options.is_empty() => self.open_ticks(&item, &value),
            "list" if super::list::editable(&item) => self.open_list(&item, &value),
            "list" => self.list_not_editable(texts),
            // 滑块在行上调，`Enter` 开数的编辑窗打精确值（第 33 条子规则）。
            "number" | "text" | "slider" => {
                let number = item.control != "text";
                let edit = LineEdit::open(&item.key, &item.name, number, &value);
                self.popup = Some(Popup::Line(edit.float(item.kind == "float")));
            }
            _ => self.say(words.no_editor.clone(), Tone::Note),
        }
    }

    /// `d`：系统配置里写了这一项的（只有系统配置这一层的：系统配置里写了的），问一句再去掉，回到下面一层的值。
    fn ask_unset(&mut self, page: &str, at: usize, texts: &Texts) {
        let (Some(schema), Some(data)) = (self.more.schema.as_ref(), self.data.as_ref()) else {
            return;
        };
        let Some(item) = self
            .page_items(page)
            .get(at)
            .and_then(|&i| schema.items.get(i))
            .cloned()
        else {
            return;
        };
        let words = &texts.more;
        // 跟随头像的主色存在人格上：恢复默认是清掉人格的主题色。
        if let Some(persona) = self
            .more
            .seed_persona
            .clone()
            .filter(|_| item.key == crate::theme::choice::SEED_KEY)
        {
            self.popup = Some(Popup::Confirm(Confirm {
                title: words.unset[0].replace("{name}", &item.name),
                lines: vec![(words.seed_unset.clone(), true)],
                buttons: vec![
                    (words.unset[2].clone(), true),
                    (words.unset[3].clone(), false),
                ],
                sel: 1,
                ask: Delete::PersonaSeed(persona),
            }));
            return;
        }
        // 删系统配置里写的，回到出厂默认（核心 SU-3 上起只剩这一层能写）。
        if !data.system.contains_key(&item.key) {
            self.say(words.nothing_to_unset.clone(), Tone::Note);
            return;
        }
        let from = words.origins.get("default").cloned().unwrap_or_default();
        self.popup = Some(Popup::Confirm(Confirm {
            title: words.unset[0].replace("{name}", &item.name),
            lines: vec![(words.unset[1].replace("{from}", &from), true)],
            buttons: vec![
                (words.unset[2].clone(), true),
                (words.unset[3].clone(), false),
            ],
            sel: 1,
            ask: Delete::Setting(item.key),
        }));
    }

    /// 预设页 `Enter`：开详情窗。
    fn open_preset(&mut self, at: usize) {
        if let Some(p) = self.more.presets.as_ref().and_then(|l| l.get(at)) {
            self.show_preset(p.id.clone());
        }
    }

    /// 人格页 `Enter`：开详情窗。
    fn open_persona(&mut self, at: usize) {
        if let Some(p) = self.more.personas.as_ref().and_then(|l| l.get(at)) {
            self.show_persona(p.id.clone());
        }
    }

    /// 开预设的详情窗，去读 `preset.get`（人格框、预设框按 `e` 也走这里，`in_use.rs`）。
    pub(in crate::settings) fn show_preset(&mut self, id: String) {
        self.ask(
            "preset.get",
            json!({"preset": id}),
            Waiting::PresetDetail(id.clone()),
        );
        self.popup = Some(Popup::Preset(PresetView {
            id,
            detail: None,
            error: None,
            cursor: 0,
            two: Default::default(),
        }));
    }

    /// 开人格的详情窗，去读 `persona.get`。
    pub(in crate::settings) fn show_persona(&mut self, id: String) {
        self.ask(
            "persona.get",
            json!({"persona": id}),
            Waiting::PersonaDetail(id.clone()),
        );
        self.popup = Some(Popup::Persona(PersonaView {
            id,
            detail: None,
            error: None,
            cursor: 0,
        }));
    }
}
