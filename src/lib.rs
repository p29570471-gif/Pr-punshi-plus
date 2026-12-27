use horizon_mod_sdk::{Mod, Registration, input, render, storage, ui};

/// (nome, minimo, passo, numero de passos, padrao)
const HAND: [(&str, f32, f32, u32, f32); 7] = [
    ("Tamanho", 0.25, 0.05, 35, 1.0),
    ("Lado", -1.0, 0.05, 40, 0.0),
    ("Altura", -1.0, 0.05, 40, 0.0),
    ("Distancia", -1.0, 0.05, 40, 0.0),
    ("Levantar", -90.0, 5.0, 36, 0.0),
    ("Abrir", -90.0, 5.0, 36, 0.0),
    ("Torcer", -90.0, 5.0, 36, 0.0),
];
const ANIM: [&str; 5] = ["Balanco", "Caminhada", "Respiracao", "Golpe", "Troca de item"];
const RESET: u32 = u32::MAX;
// ids: 0..7 mao, 10..15 animacoes, 20.. botoes, 30 texto
const ID_ENABLED: u32 = 20;
const ID_ARM: u32 = 21;
const ID_SCOPE: u32 = 22;
const ID_CLEAR: u32 = 23;
const ID_TEXT: u32 = 30;

type Profile = [f32; 7];

struct Punshi {
    enabled: bool,
    arm: bool,
    anim: [f32; 5],
    item: Option<String>,
    only_item: bool,
}

fn default_profile() -> Profile {
    HAND.map(|h| h.4)
}

fn item_key(id: &str) -> String {
    let clean: String = id
        .chars()
        .map(|c| if c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-' { c } else { '.' })
        .collect();
    let mut key = format!("item.{clean}");
    key.truncate(64);
    key
}

fn read<const N: usize>(key: &str) -> Option<[f32; N]> {
    let text = String::from_utf8(storage::get(key)?).ok()?;
    let values: Vec<f32> = text.split(',').filter_map(|v| v.parse().ok()).collect();
    values.try_into().ok()
}

fn write(key: &str, values: &[f32]) {
    let text = values.iter().map(f32::to_string).collect::<Vec<_>>().join(",");
    if let Err(e) = storage::set(key, text.as_bytes()) {
        horizon_mod_sdk::warn(&e);
    }
}

fn position(value: f32, min: f32, step: f32, steps: u32) -> u32 {
    (((value - min) / step).round().max(0.0) as u32).min(steps)
}

impl Punshi {
    /// Perfil do item na mao, ou o padrao.
    fn active(&self) -> Profile {
        self.item
            .as_deref()
            .and_then(|id| read(&item_key(id)))
            .or_else(|| read("default"))
            .unwrap_or_else(default_profile)
    }

    fn edit_key(&self) -> String {
        match &self.item {
            Some(id) if self.only_item => item_key(id),
            _ => "default".into(),
        }
    }

    fn edited(&self) -> Profile {
        read(&self.edit_key())
            .or_else(|| read("default"))
            .unwrap_or_else(default_profile)
    }

    fn apply_hand(&self) {
        let p = self.active();
        render::set_hand_size(p[0]);
        render::set_hand_offset(p[1], p[2], p[3]);
        render::set_hand_rotation(p[4], p[5], p[6]);
    }

    fn apply_anim(&self) {
        let [sway, bob, breathe, swing, equip] = self.anim;
        render::set_hand_animations(render::HandAnimations {
            enabled: self.enabled,
            arm_holds_items: self.arm,
            sway,
            bob,
            breathe,
            swing,
            equip,
        });
    }

    fn save_general(&self) {
        let a = self.anim;
        let flag = |b: bool| if b { 1.0 } else { 0.0 };
        write("general", &[flag(self.enabled), flag(self.arm), a[0], a[1], a[2], a[3], a[4]]);
        self.apply_anim();
    }

    fn page(&self) {
        let on = |b: bool| if b { "sim" } else { "nao" };
        let button = |id, label: String| ui::WidgetV3::Button(ui::ButtonWidget { id, label });
        let slider = |id, label: String, steps, position| {
            ui::WidgetV3::Slider(ui::SliderWidget { id, label, steps, position })
        };
        let held = self.item.clone().unwrap_or_else(|| "mao vazia".into());
        let scope = if self.only_item && self.item.is_some() { "so este item" } else { "padrao" };
        let mut page = vec![
            ui::WidgetV3::Text(ui::TextWidget { id: ID_TEXT, text: format!("Na mao: {held}"), color: 0 }),
            button(ID_SCOPE, format!("Editando: {scope}")),
            button(ID_CLEAR, "Apagar este ajuste".into()),
        ];
        let p = self.edited();
        for (i, (name, min, step, steps, _)) in HAND.iter().enumerate() {
            let label = format!("{name}: {:.2}", p[i]);
            page.push(slider(i as u32, label, *steps, position(p[i], *min, *step, *steps)));
        }
        page.push(button(ID_ENABLED, format!("Animacoes: {}", on(self.enabled))));
        page.push(button(ID_ARM, format!("Braco segura itens: {}", on(self.arm))));
        for (i, name) in ANIM.iter().enumerate() {
            let label = format!("{name}: {:.1}", self.anim[i]);
            page.push(slider(10 + i as u32, label, 20, position(self.anim[i], 0.0, 0.1, 20)));
        }
        ui::set_settings_v3(&page);
        let mut resets: Vec<u32> = (0..7).collect();
        resets.extend(10..15);
        ui::set_resets(&resets);
    }
}

impl Mod for Punshi {
    fn init() -> Result<(Self, Registration), String> {
        input::register_key("toggle", "Ligar ou desligar animacoes", "key.keyboard.f8")?;
        let g = read::<7>("general").unwrap_or([1.0; 7]);
        let m = Punshi {
            enabled: g[0] > 0.5,
            arm: g[1] > 0.5,
            anim: [g[2], g[3], g[4], g[5], g[6]],
            item: None,
            only_item: true,
        };
        m.apply_anim();        m.page();
        m.apply_hand();        m.page();
        Ok((m, Registration::new().on_tick()))
    }

    fn tick(&mut self, _tick: u64) {
        for event in input::poll() {
            if let input::Event::KeyDown(name) = event {
                if name == "toggle" {
                    self.enabled = !self.enabled;
                    self.save_general();
                }
            }
        }
        let item = input::held().map(|h| h.id);
        if item != self.item {
            self.item = item;
            self.apply_hand();
        }
    }

    fn ui_settings_opened(&mut self) {
        self.page();
    }

    fn ui_select(&mut self, id: u32, row: u32) {
        match id {
            0..=6 => {
                let i = id as usize;
                let (name, min, step, steps, default) = HAND[i];
                let mut p = self.edited();
                p[i] = if row == RESET { default } else { min + row.min(steps) as f32 * step };
                write(&self.edit_key(), &p);
                ui::set_slider(id, position(p[i], min, step, steps), &format!("{name}: {:.2}", p[i]));
                self.apply_hand();
            }
            10..=14 => {
                let i = (id - 10) as usize;
                self.anim[i] = if row == RESET { 1.0 } else { row.min(20) as f32 * 0.1 };
                let v = self.anim[i];
                ui::set_slider(id, position(v, 0.0, 0.1, 20), &format!("{}: {v:.1}", ANIM[i]));
                self.save_general();
            }
            ID_ENABLED | ID_ARM => {
                if id == ID_ENABLED {
                    self.enabled = !self.enabled;
                } else {
                    self.arm = !self.arm;
                }
                self.save_general();
                self.page();
            }
            ID_SCOPE => {
                self.only_item = !self.only_item;
                self.page();
            }
            ID_CLEAR => {
                storage::delete(&self.edit_key());
                self.apply_hand();
                self.page();
            }
            _ => {}
        }
    }
}

horizon_mod_sdk::export_mod!(Punshi);
