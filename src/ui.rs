use eframe::egui;
use khoai_fish::core::{
    config::{self, AllowedAppClass, AppConfig, ConfigNotice, WindowMode},
    daemon, physics,
    sprite::{
        mirrored_glyph, upright_glyph_angle, visual_facing_left, visual_heading, wave_anchor_offset,
    },
    types::{BehaviorArchetype, Fish, FishState, Food, HabitatGoal, Rect, Species, WindowPool},
    updater::{self, UpdateOutcome, UpdateStage},
};
use rand::{rngs::StdRng, Rng, SeedableRng};
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver, TryRecvError},
    time::{Duration, Instant},
};

#[derive(Clone, Copy)]
#[repr(usize)]
enum Key {
    Aquarium,
    Apps,
    Effects,
    System,
    Species,
    Preview,
    SelectedOnly,
    AllSpecies,
    ClearFood,
    FeedHint,
    Hunger,
    CloseUp,
    GlyphHint,
    Appearance,
    Tails,
    Bodies,
    Heads,
    Accent,
    Reset,
    ReefFish,
    AddReef,
    AddSpecies,
    RemoveSpecies,
    Name,
    Count,
    Scale,
    Speed,
    Archetype,
    ActiveFrom,
    ActiveTo,
    TailGlyph,
    BodyGlyph,
    HeadGlyph,
    TailColor,
    BodyColor,
    HeadColor,
    AccentColor,
    Schooling,
    Graceful,
    Territorial,
    Bottom,
    Predator,
    DetectedApps,
    CustomClass,
    AddApp,
    AddFolder,
    Remove,
    FullWindow,
    TitlebarOnly,
    Fps,
    IdleSleep,
    Feeding,
    Bubbles,
    ResizeEjection,
    Autostart,
    CheckUpdates,
    SaveApply,
    Saved,
    Error,
    Language,
    DesktopPath,
    CursorRadius,
    FoodSmellRadius,
    DiveProbability,
    PriorityFolders,
    NoApps,
    Unsaved,
    FishLimit,
    UpdateHint,
    ConfirmTitle,
    ConfirmMessage,
    ConfirmApply,
    Cancel,
    Running,
    Stopped,
    FishOverWindows,
    #[cfg(windows)]
    AllMonitors,
    #[cfg(windows)]
    PrimaryDisplay,
    #[cfg(windows)]
    WaitingDisplay,
    #[cfg(windows)]
    OfflineDisplay,
    StartAquarium,
    StopAquarium,
    SaveConfig,
    Paused,
    Pause,
    Resume,
    ConfigMigrated,
    ConfigBackedUp,
    PrioritizeFrequent,
    Updating,
    UpToDate,
    UpdateInstalled,
    CurrentVersion,
    LatestVersion,
    UpdateNow,
    CheckingRelease,
    DownloadingInstaller,
    InstallingUpdate,
    Restarting,
}

const TEXT: &[(&str, &str)] = &[
    ("Aquarium & Species", "Bể Cá & Loài"),
    ("Apps & Folders", "Ứng Dụng & Thư Mục"),
    ("Effects", "Hiệu Ứng"),
    ("System & Updates", "Hệ Thống & Cập Nhật"),
    ("Species", "Loài"),
    ("Live preview", "Xem trước trực tiếp"),
    ("Selected species", "Loài đang chọn"),
    ("Full tank", "Toàn bể"),
    ("Clear food", "Xóa thức ăn"),
    ("Click to feed. Hover over a fish to see its hunger.", "Nhấp để cho ăn. Di chuột lên cá để xem độ đói."),
    ("Hunger", "Độ đói"),
    ("Close-up", "Cận cảnh"),
    ("Edit a symbol to use custom glyphs and colors.", "Đổi ký tự để dùng hình và màu tùy chỉnh."),
    ("Appearance", "Ngoại hình"),
    ("Tails", "Đuôi"),
    ("Bodies", "Thân"),
    ("Heads", "Đầu"),
    ("Accent", "Nhấn"),
    ("Reset", "Đặt lại"),
    ("Reef fish", "Cá biển"),
    ("Add all missing reef species", "Thêm các loài cá biển còn thiếu"),
    ("Add species", "Thêm loài"),
    ("Remove species", "Xóa loài"),
    ("Name", "Tên"),
    ("Count", "Số lượng"),
    ("Size scale", "Kích thước"),
    ("Speed", "Tốc độ"),
    ("Behavior", "Tập tính"),
    ("Active from", "Hoạt động từ"),
    ("Active until", "Hoạt động đến"),
    ("Tail glyph", "Ký tự đuôi"),
    ("Body glyphs", "Ký tự thân"),
    ("Head glyph", "Ký tự đầu"),
    ("Tail color", "Màu đuôi"),
    ("Body color", "Màu thân"),
    ("Head color", "Màu đầu"),
    ("Accent color", "Màu nhấn"),
    ("Schooling", "Bơi theo đàn"),
    ("Graceful cruiser", "Bơi uyển chuyển"),
    ("Territorial", "Giữ lãnh thổ"),
    ("Bottom dweller", "Sống đáy"),
    ("Patrol predator", "Săn mồi tuần tra"),
    ("Detected window classes", "Lớp cửa sổ đã phát hiện"),
    ("Custom app class", "Lớp ứng dụng tùy chỉnh"),
    ("Add app", "Thêm ứng dụng"),
    ("Add priority folder", "Thêm thư mục ưu tiên"),
    ("Remove", "Xóa"),
    ("Full window", "Toàn cửa sổ"),
    ("Titlebar only", "Chỉ thanh tiêu đề"),
    ("Frames per second", "Khung hình mỗi giây"),
    ("Idle delay (seconds)", "Thời gian chờ (giây)"),
    ("Enable feeding", "Bật cho ăn"),
    ("Enable bubbles", "Bật bong bóng"),
    ("Eject fish on resize", "Đẩy cá ra khi đổi cỡ"),
    if cfg!(windows) {
        ("Start aquarium with Windows", "Khởi động bể cá cùng Windows")
    } else {
        ("Start with session", "Khởi động cùng phiên")
    },
    ("Check for updates", "Kiểm tra cập nhật"),
    ("Save & Apply", "Lưu & Áp dụng"),
    ("Saved to", "Đã lưu vào"),
    ("Error", "Lỗi"),
    ("Language", "Ngôn ngữ"),
    ("Desktop folder", "Thư mục Màn hình nền"),
    ("Cursor flee radius", "Bán kính tránh con trỏ"),
    ("Food smell radius (px)", "Bán kính đánh hơi thức ăn (px)"),
    ("Dive probability", "Xác suất lặn"),
    ("Priority folders", "Thư mục ưu tiên"),
    (
        "No window classes found. Add one below.",
        "Không thấy lớp cửa sổ. Hãy thêm bên dưới.",
    ),
    (
        "Changes are applied when saved.",
        "Thay đổi có hiệu lực sau khi lưu.",
    ),
    ("Maximum total: 1000 fish", "Tối đa: 1000 con cá"),
    (
        "Installs the latest native release package.",
        "Cài đặt gói phát hành mới nhất.",
    ),
    ("Confirm Aquarium Reset", "Xác nhận đặt lại bể cá"),
    (
        "Saving and applying will clear all current fish, their growth and saved state, then spawn the new aquarium configuration. Continue?",
        "Lưu và áp dụng sẽ xóa toàn bộ đàn cá, mức tăng trưởng và trạng thái cũ và khởi chạy bộ cá mới. Bạn có muốn tiếp tục không?",
    ),
    ("Confirm & Apply", "Xác nhận & Áp dụng"),
    ("Cancel", "Hủy"),
    ("Running", "Đang chạy"),
    ("Stopped", "Đã dừng"),
    ("Show desktop fish over windows", "Hiện cá trên cửa sổ ứng dụng"),
    #[cfg(windows)]
    ("All monitors", "Tất cả màn hình"),
    #[cfg(windows)]
    ("Primary", "Màn hình chính"),
    #[cfg(windows)]
    ("Waiting for a selected monitor to reconnect", "Đang chờ màn hình đã chọn kết nối lại"),
    #[cfg(windows)]
    ("Disconnected monitors selected", "Số màn hình đã chọn đang ngắt kết nối"),
    ("Start Aquarium", "Khởi chạy bể cá"),
    ("Stop Aquarium", "Dừng bể cá"),
    ("Save Config", "Lưu cấu hình"),
    ("Paused", "Tạm dừng"),
    ("Pause", "Tạm dừng"),
    ("Resume", "Tiếp tục"),
    (
        "Configuration migrated to the current version.",
        "Đã chuyển cấu hình sang phiên bản hiện tại.",
    ),
    (
        "Old configuration was backed up to",
        "Đã sao lưu cấu hình cũ vào",
    ),
    ("Prioritize recently visited apps & folders", "Ưu tiên ứng dụng & thư mục vừa truy cập"),
    ("Updating", "Đang cập nhật"),
    ("Already up to date", "Đã là phiên bản mới nhất"),
    ("Update installed", "Đã cài đặt bản cập nhật"),
    ("Current version", "Phiên bản hiện tại"),
    ("Latest version", "Phiên bản mới nhất"),
    ("Update Now", "Cập nhật ngay"),
    ("Checking release...", "Đang kiểm tra bản phát hành..."),
    ("Downloading installer...", "Đang tải trình cài đặt..."),
    ("Installing update...", "Đang cài đặt bản cập nhật..."),
    ("Restarting...", "Đang khởi động lại..."),
];

struct I18n<'a>(&'a str);
impl I18n<'_> {
    fn tr(&self, key: Key) -> &'static str {
        let (en, vi) = TEXT[key as usize];
        if self.0 == "en" {
            en
        } else {
            vi
        }
    }
}

fn archetype_name(lang: &str, archetype: BehaviorArchetype) -> &'static str {
    let key = match archetype {
        BehaviorArchetype::Schooling => Key::Schooling,
        BehaviorArchetype::GracefulCruiser => Key::Graceful,
        BehaviorArchetype::Territorial => Key::Territorial,
        BehaviorArchetype::BottomDweller => Key::Bottom,
        BehaviorArchetype::PatrolPredator => Key::Predator,
    };
    I18n(lang).tr(key)
}

fn compact_tab_name(lang: &str, index: usize) -> &'static str {
    const EN: [&str; 4] = ["Aquarium", "Apps", "Effects", "System"];
    const VI: [&str; 4] = ["Bể cá", "Ứng dụng", "Hiệu ứng", "Hệ thống"];
    if lang == "en" {
        EN[index]
    } else {
        VI[index]
    }
}

#[cfg(target_os = "linux")]
fn scan_font(name: &str) -> Option<PathBuf> {
    let mut directories = vec![PathBuf::from("/usr/share/fonts")];
    while let Some(directory) = directories.pop() {
        let Ok(entries) = std::fs::read_dir(directory) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                directories.push(path);
            } else if path.file_name().is_some_and(|file| file == name) {
                return Some(path);
            }
        }
    }
    None
}

fn install_font(ctx: &egui::Context) {
    #[cfg(target_os = "windows")]
    let primary_candidates = [
        r"C:\Windows\Fonts\segoeui.ttf",
        r"C:\Windows\Fonts\arial.ttf",
    ];
    #[cfg(not(target_os = "windows"))]
    let primary_candidates = [
        "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/TTF/DejaVuSans.ttf",
    ];
    #[cfg(not(target_os = "windows"))]
    let matched = std::process::Command::new("fc-match")
        .args(["-f", "%{file}", "Noto Sans:lang=vi"])
        .output()
        .ok()
        .filter(|output| output.status.success())
        .and_then(|output| String::from_utf8(output.stdout).ok())
        .map(PathBuf::from)
        .filter(|path| path.is_file());
    #[cfg(target_os = "windows")]
    let matched = None;

    let primary = matched.or_else(|| {
        primary_candidates
            .iter()
            .map(PathBuf::from)
            .find(|path| path.is_file())
    });
    #[cfg(target_os = "windows")]
    let fallback_paths: Vec<PathBuf> = [
        r"C:\Windows\Fonts\seguisym.ttf",
        r"C:\Windows\Fonts\consola.ttf",
    ]
    .into_iter()
    .map(PathBuf::from)
    .collect();
    #[cfg(target_os = "linux")]
    let fallback_paths: Vec<PathBuf> = [
        (
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "DejaVuSans.ttf",
        ),
        (
            "/usr/share/fonts/truetype/noto/NotoSansSymbols-Regular.ttf",
            "NotoSansSymbols-Regular.ttf",
        ),
        (
            "/usr/share/fonts/truetype/noto/NotoSansSymbols2-Regular.ttf",
            "NotoSansSymbols2-Regular.ttf",
        ),
        (
            "/usr/share/fonts/truetype/noto/NotoSansMono-Regular.ttf",
            "NotoSansMono-Regular.ttf",
        ),
    ]
    .into_iter()
    .filter_map(|(path, name)| {
        let path = PathBuf::from(path);
        if path.is_file() {
            Some(path)
        } else if matches!(name, "DejaVuSans.ttf" | "NotoSansSymbols2-Regular.ttf") {
            scan_font(name)
        } else {
            None
        }
    })
    .collect();
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    let fallback_paths: Vec<PathBuf> = Vec::new();

    let mut fonts = egui::FontDefinitions::default();
    let mut loaded = false;
    let mut seen = BTreeSet::new();
    if let Some(path) = primary {
        if let Ok(bytes) = std::fs::read(&path) {
            fonts.font_data.insert(
                "unicode_ui".into(),
                egui::FontData::from_owned(bytes).into(),
            );
            for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
                fonts
                    .families
                    .entry(family)
                    .or_default()
                    .insert(0, "unicode_ui".into());
            }
            seen.insert(path);
            loaded = true;
        }
    }
    for (index, path) in fallback_paths.into_iter().enumerate() {
        if !seen.insert(path.clone()) {
            continue;
        }
        if let Ok(bytes) = std::fs::read(path) {
            let name = format!("symbol_{index}");
            fonts
                .font_data
                .insert(name.clone(), egui::FontData::from_owned(bytes).into());
            for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
                fonts.families.entry(family).or_default().push(name.clone());
            }
            loaded = true;
        }
    }
    if loaded {
        ctx.set_fonts(fonts);
    }
}

#[derive(Clone, Copy)]
struct PreviewPose {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    facing_left: bool,
    phase: f32,
    growth: f32,
}

impl From<&Fish> for PreviewPose {
    fn from(fish: &Fish) -> Self {
        Self {
            x: fish.screen_x,
            y: fish.screen_y,
            vx: fish.vx,
            vy: fish.vy,
            facing_left: fish.facing_left,
            phase: fish.visual_phase,
            growth: fish.growth.factor(),
        }
    }
}

fn paint_preview_fish(
    painter: &egui::Painter,
    origin: egui::Pos2,
    pose: PreviewPose,
    species: &config::SpeciesConfig,
    runtime: &Species,
    zoom: f32,
) {
    let scale = species.scale * pose.growth * zoom;
    let facing_left = visual_facing_left(pose.vx, pose.facing_left);
    let heading = visual_heading(pose.vx, pose.vy, facing_left);
    use khoai_fish::core::sprite::natural::{artwork, stock_id, Portrait};
    if let Some(id) = stock_id(runtime) {
        let heading = if matches!(
            id,
            khoai_fish::core::sprite::natural::SEAHORSE | khoai_fish::core::sprite::natural::HERMIT
        ) {
            (if facing_left { -1. } else { 1. }, 0.)
        } else {
            heading
        };
        let img = artwork(id);
        let key = egui::Id::new(("stock-fish", id));
        let texture = painter
            .ctx()
            .data(|d| d.get_temp::<egui::TextureHandle>(key))
            .unwrap_or_else(|| {
                let image = egui::ColorImage::from_rgba_premultiplied(
                    [img.width() as usize, img.height() as usize],
                    img.as_raw(),
                );
                let texture = painter.ctx().load_texture(
                    format!("fish-{id}"),
                    image,
                    egui::TextureOptions::LINEAR,
                );
                painter
                    .ctx()
                    .data_mut(|d| d.insert_temp(key, texture.clone()));
                texture
            });
        let mut fish = Portrait {
            id,
            length: 92.0 * scale,
            phase: pose.phase * 9.0,
            flare: false,
        };
        if zoom > 1.0 {
            let bounds = painter.clip_rect();
            let fit = ((bounds.height() - 12.0) / (fish.height() + fish.length * heading.1.abs()))
                .min((bounds.width() - 12.0) / fish.length)
                .clamp(0.0, 1.0);
            fish.length *= fit;
        }
        let center = origin + egui::vec2(pose.x, pose.y);
        let axis = egui::vec2(heading.0, heading.1);
        let normal = egui::vec2(-heading.1, heading.0) * if facing_left { -1.0 } else { 1.0 };
        let mut mesh = egui::Mesh::with_texture(texture.id());
        for i in 0..=24 {
            let u = i as f32 / 24.0;
            let (bend, scale) = fish.spine(u);
            for v in [0.0, 1.0] {
                let point = center
                    + axis * ((u - 0.5) * fish.length)
                    + normal * (bend + (v - 0.5) * fish.height() * scale);
                mesh.vertices.push(egui::epaint::Vertex {
                    pos: point,
                    uv: egui::pos2(u, v),
                    color: egui::Color32::WHITE,
                });
            }
            if i > 0 {
                let j = i * 2;
                mesh.add_triangle(j - 2, j - 1, j);
                mesh.add_triangle(j, j - 1, j + 1);
            }
        }
        painter.add(mesh);
        return;
    }
    let angle = upright_glyph_angle(heading, facing_left);
    let advance = 9.0 * scale;
    let font = egui::FontId::proportional(15.0 * scale);
    let rows = std::iter::once((0_i8, runtime.sprite.as_str(), runtime.roles.as_str())).chain(
        runtime
            .extra_rows
            .iter()
            .map(|row| (row.offset, row.glyphs.as_str(), row.roles.as_str())),
    );
    for (row, glyphs, roles) in rows {
        let len = glyphs.chars().count();
        let head_index = (row == 0)
            .then(|| {
                glyphs
                    .chars()
                    .enumerate()
                    .filter(|(_, glyph)| !glyph.is_whitespace())
                    .map(|(index, _)| index)
                    .last()
            })
            .flatten();
        for (index, glyph) in glyphs.chars().enumerate() {
            if glyph.is_whitespace() {
                continue;
            }
            let head = head_index == Some(index);
            let displayed = mirrored_glyph(glyph, facing_left);
            let (mut dx, mut dy) = wave_anchor_offset(
                index,
                len,
                advance,
                row as f32 * 8.0 * scale,
                pose.phase,
                heading,
            );
            if head {
                dx += heading.0 * advance * 0.25;
                dy += heading.1 * advance * 0.25;
            }
            let rgba = match roles.as_bytes().get(index).copied().unwrap_or(b'B') {
                b'T' => species.tail_color,
                b'A' => species.accent_color,
                b'E' => species.head_color,
                _ => species.body_color,
            };
            let color = egui::Color32::from_rgba_unmultiplied(rgba[0], rgba[1], rgba[2], rgba[3]);
            let center = egui::pos2(origin.x + pose.x + dx, origin.y + pose.y + dy);
            let galley = painter.layout_no_wrap(displayed.to_string(), font.clone(), color);
            let top_left = center - galley.size() * 0.5;
            painter.add(
                egui::epaint::TextShape::new(top_left, galley, color)
                    .with_angle_and_anchor(angle, egui::Align2::CENTER_CENTER),
            );
        }
    }
}

fn form_label(ui: &mut egui::Ui, text: &str) {
    ui.add_sized([126.0, 22.0], egui::Label::new(text).wrap());
}

const TAIL_GLYPHS: &[&str] = &["◢", "◣", "◀", "◁", "«", "<", ">", "⮜", "⯇", "~", "≈"];
const BODY_GLYPHS: &[&str] = &[
    "◈", "◇", "◆", "●", "•", "≈", "≡", "═", "▓", "▒", "░", "○", "◌",
];
const HEAD_GLYPHS: &[&str] = &[">", "›", "»", "▶", "▷", "➤", "➔", "►", "▸", "D", ")"];

fn appearance_column(
    ui: &mut egui::Ui,
    title: &str,
    palette_title: &str,
    glyph_help: &str,
    color_help: &str,
    glyph: &mut String,
    color: &mut [u8; 4],
    palette: &[&str],
) {
    ui.label(title);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        let width = (ui.available_width() - 35.0).max(28.0);
        ui.add_sized([width, 23.0], egui::TextEdit::singleline(glyph))
            .on_hover_text(glyph_help);
        ui.menu_button("...", |ui| {
            ui.label(palette_title);
            for row in palette.chunks(6) {
                ui.horizontal(|ui| {
                    for symbol in row {
                        if ui.small_button(*symbol).clicked() {
                            *glyph = (*symbol).to_owned();
                            ui.close();
                        }
                    }
                });
            }
        });
    });
    ui.color_edit_button_srgba_unmultiplied(color)
        .on_hover_text(color_help);
}

const PREVIEW_CONTAINER: &str = "__khoai_fish_preview__";

struct AquariumSandbox {
    fish: Vec<Fish>,
    food: Vec<Food>,
    counts: Vec<usize>,
    selected_only: bool,
    shown_selected: usize,
    last_size: egui::Vec2,
    last_step: Instant,
    smell_hint_until: Instant,
    next_food_id: u64,
    rng: StdRng,
}

impl AquariumSandbox {
    fn new() -> Self {
        Self {
            fish: Vec::new(),
            food: Vec::new(),
            counts: Vec::new(),
            selected_only: true,
            shown_selected: 0,
            last_size: egui::Vec2::ZERO,
            last_step: Instant::now(),
            smell_hint_until: Instant::now(),
            next_food_id: 0,
            rng: StdRng::from_entropy(),
        }
    }

    fn reset(&mut self) {
        self.fish.clear();
        self.food.clear();
        self.counts.clear();
        self.last_step = Instant::now();
    }

    fn bounds(size: egui::Vec2) -> Rect {
        Rect {
            x: 12,
            y: 12,
            w: (size.x as i32 - 24).max(1),
            h: (size.y as i32 - 24).max(1),
        }
    }

    fn sync(&mut self, species: &[config::SpeciesConfig], selected: usize, size: egui::Vec2) {
        if self.last_size.x > 0.0 && self.last_size.y > 0.0 && self.last_size != size {
            let sx = size.x / self.last_size.x;
            let sy = size.y / self.last_size.y;
            for fish in &mut self.fish {
                fish.screen_x *= sx;
                fish.screen_y *= sy;
            }
            for food in &mut self.food {
                food.x *= sx;
                food.y *= sy;
            }
        }
        self.last_size = size;
        let desired: Vec<usize> = species
            .iter()
            .enumerate()
            .map(|(index, item)| {
                if !self.selected_only || index == selected {
                    item.count
                } else {
                    0
                }
            })
            .collect();
        if desired == self.counts && self.shown_selected == selected {
            return;
        }
        self.fish.retain(|fish| {
            desired
                .get(fish.species_id)
                .is_some_and(|count| fish.id % 1001 < *count)
        });
        let bounds = Self::bounds(size);
        for (index, count) in desired.iter().copied().enumerate() {
            let existing = self
                .fish
                .iter()
                .filter(|fish| fish.species_id == index)
                .count();
            for ordinal in existing..count {
                let angle = self.rng.gen_range(0.0..std::f32::consts::TAU);
                let speed = species[index].speed * 25.0;
                let x = self
                    .rng
                    .gen_range(bounds.x as f32..=(bounds.x + bounds.w) as f32);
                let y = self
                    .rng
                    .gen_range(bounds.y as f32..=(bounds.y + bounds.h) as f32);
                self.fish.push(Fish {
                    id: index * 1001 + ordinal,
                    species_id: index,
                    screen_x: x,
                    screen_y: y,
                    vx: angle.cos() * speed,
                    vy: angle.sin() * speed,
                    state: FishState::SwimIdle,
                    owner_window_id: 0,
                    current_container: PathBuf::from(PREVIEW_CONTAINER),
                    depth: 0,
                    dormant: false,
                    transition_cooldown: 0.0,
                    last_portal: None,
                    decision_timer: 0.0,
                    dwell_timer: 0.0,
                    facing_left: angle.cos() < 0.0,
                    visual_phase: self.rng.gen_range(0.0..10.0),
                    digestion: None,
                    hunt: Default::default(),
                    startle_remaining: 0.,
                    flare_timer: 0.0,
                    bubble_timer: 0.0,
                    habitat_goal: HabitatGoal::Stay,
                    target_food_id: None,
                    was_active: true,
                    decision_delay: None,
                    growth: Default::default(),
                    hunger: Fish::initial_hunger(index * 1001 + ordinal),
                });
            }
        }
        self.counts = desired;
        self.shown_selected = selected;
    }

    fn feed(&mut self, x: f32, y: f32, runtime: &[Species]) {
        let bounds = Self::bounds(self.last_size);
        for f in &mut self.fish {
            physics::startle(f, &runtime[f.species_id], bounds, x, y);
        }
        for _ in 0..6 {
            let (vx, vy) = physics::food_burst_velocity(&mut self.rng);
            self.food.push(Food {
                dropping: false,
                id: self.next_food_id,
                x,
                y,
                vx,
                vy,
                container_path: PathBuf::from(PREVIEW_CONTAINER),
                owner_window_id: None,
                age: 0.0,
            });
            self.next_food_id += 1;
        }
        if self.food.len() > 120 {
            self.food.drain(..self.food.len() - 120);
        }
    }

    fn step(
        &mut self,
        species: &[config::SpeciesConfig],
        runtime: &[Species],
        smell: f32,
        size: egui::Vec2,
    ) {
        let now = Instant::now();
        let dt = now.duration_since(self.last_step).as_secs_f32().min(0.05);
        self.last_step = now;
        if dt <= 0.0 || size.x < 30.0 || size.y < 30.0 {
            return;
        }
        let bounds = Self::bounds(size);
        let pool = WindowPool {
            window_id: 0,
            target_path: PathBuf::from(PREVIEW_CONTAINER),
            bounds,
            is_minimized: false,
        };
        for fish in &mut self.fish {
            fish.advance_metabolism(dt);
            physics::digest(fish, dt, &mut self.food, &mut self.next_food_id, 120);
        }
        let peers = self.fish.clone();
        for fish in &mut self.fish {
            let item = &species[fish.species_id];
            physics::steer(
                fish,
                &runtime[fish.species_id],
                &physics::Neighbors {
                    fish: &peers,
                    species: runtime,
                    food: &self.food,
                    tanks: &[0],
                    pools: std::slice::from_ref(&pool),
                },
                bounds,
                None,
                0.0,
                item.food_smell_radius.unwrap_or(smell),
                item.speed * 25.0,
                None,
                dt,
            );
            physics::contain_swimmer(fish, &runtime[fish.species_id], bounds);
        }
        for food in &mut self.food {
            physics::update_food(food, dt);
            food.x = food.x.clamp(bounds.x as f32, (bounds.x + bounds.w) as f32);
            food.y = food.y.clamp(bounds.y as f32, (bounds.y + bounds.h) as f32);
        }
        self.food.retain(|food| {
            if food.age >= physics::FOOD_LIFETIME {
                return false;
            }
            if let Some(fish) = self.fish.iter_mut().find(|fish| {
                fish.target_food_id == Some(food.id)
                    && physics::can_eat(fish, &runtime[fish.species_id], food, 12.)
            }) {
                physics::consume(fish, food);
                return false;
            }
            true
        });
    }
}

enum Status {
    Saved,
    State(Key),
    Error(String),
    SavedWithError(String),
    Migrated,
    BackedUp(PathBuf),
}

enum UpdateEvent {
    Progress(UpdateStage),
    Done(Result<UpdateOutcome, String>),
}

enum VersionStatus {
    Idle,
    Checking,
    Current,
    Available(String),
    Error(String),
}

// Adding a catalog entry never replaces an existing species or changes its count.
fn add_stock(tank: &mut Vec<config::SpeciesConfig>, stock: &Species) -> usize {
    if let Some(index) = tank.iter().position(|item| {
        item.name == stock.name
            && khoai_fish::core::sprite::natural::stock_id(&item.to_runtime(0)) == Some(stock.id)
    }) {
        return index;
    }
    let mut item = config::SpeciesConfig::from(stock);
    item.count = usize::from(tank.iter().map(|s| s.count).sum::<usize>() < 1000);
    tank.push(item);
    tank.len() - 1
}

struct FishUi {
    #[cfg(windows)]
    displays: (Instant, Vec<khoai_fish::platform::windows::Monitor>),
    config: AppConfig,
    sandbox: AquariumSandbox,
    path: PathBuf,
    tab: usize,
    selected: usize,
    custom_class: String,
    detected_classes: Vec<khoai_fish::platform::AppWindowInfo>,
    status: Option<Status>,
    last_notice_check: Instant,
    last_detection_refresh: Instant,
    confirm_apply: bool,
    update_rx: Option<Receiver<UpdateEvent>>,
    update_stage: Option<UpdateStage>,
    version_rx: Option<Receiver<Result<Option<String>, String>>>,
    version_status: VersionStatus,
}

impl FishUi {
    fn new(ctx: &egui::Context) -> Result<Self, Box<dyn std::error::Error>> {
        install_font(ctx);
        let path = config::config_path()?;
        #[cfg(target_os = "windows")]
        {
            std::fs::create_dir_all(path.parent().ok_or("Invalid config path")?)?;
            std::fs::create_dir_all(daemon::state_dir()?)?;
        }
        let config = config::load_or_create(&path)?;
        #[cfg(windows)]
        let config = {
            let mut config = config;
            config.autostart = windows_startup_enabled()?;
            config
        };
        let status = match config::take_notice(&path) {
            Ok(Some(ConfigNotice::Migrated)) => Some(Status::Migrated),
            Ok(Some(ConfigNotice::BackedUp(backup))) => Some(Status::BackedUp(backup)),
            Ok(None) => None,
            Err(error) => Some(Status::Error(error.to_string())),
        };
        Ok(Self {
            config,
            #[cfg(windows)]
            displays: (Instant::now(), khoai_fish::platform::windows::monitors()),
            sandbox: AquariumSandbox::new(),
            path,
            tab: 0,
            selected: 0,
            custom_class: String::new(),
            detected_classes: detect_window_classes(),
            status,
            last_notice_check: Instant::now(),
            last_detection_refresh: Instant::now(),
            update_rx: None,
            update_stage: None,
            version_rx: None,
            version_status: VersionStatus::Idle,
            confirm_apply: false,
        })
    }

    fn aquarium_controls(&mut self, ui: &mut egui::Ui) {
        let lang = self.config.language.as_str();
        let t = I18n(lang);
        ui.spacing_mut().item_spacing.y = 4.0;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.label(t.tr(Key::Species));
            egui::ComboBox::from_id_salt("selected_species")
                .width(181.0)
                .selected_text(&self.config.species[self.selected].name)
                .show_ui(ui, |ui| {
                    for (index, species) in self.config.species.iter().enumerate() {
                        ui.selectable_value(&mut self.selected, index, &species.name);
                    }
                });
            ui.menu_button(t.tr(Key::ReefFish), |ui| {
                let reef = khoai_fish::core::sprite::natural::reef_species();
                if ui.button(t.tr(Key::AddReef)).clicked() {
                    for (i, stock) in reef.iter().enumerate() {
                        let index = add_stock(&mut self.config.species, stock);
                        if i == 0 {
                            self.selected = index;
                        }
                    }
                    ui.close();
                }
                ui.separator();
                for stock in reef {
                    ui.horizontal(|ui| {
                        let (rect, _) =
                            ui.allocate_exact_size(egui::vec2(53., 32.), egui::Sense::hover());
                        let item = config::SpeciesConfig::from(stock);
                        let art = khoai_fish::core::sprite::natural::artwork(stock.id);
                        let aspect = art.width() as f32 / art.height() as f32;
                        let width = 48_f32.min(29. * aspect);
                        paint_preview_fish(
                            &ui.painter_at(rect),
                            rect.min,
                            PreviewPose {
                                x: 26.5,
                                y: 16.,
                                vx: 1.,
                                vy: 0.,
                                facing_left: false,
                                phase: 0.,
                                growth: 1.,
                            },
                            &item,
                            stock,
                            width / (92. * item.scale),
                        );
                        if ui.button(&stock.name).clicked() {
                            self.selected = add_stock(&mut self.config.species, stock);
                            ui.close();
                        }
                    });
                }
            });
        });
        ui.horizontal(|ui| {
            if ui.small_button(t.tr(Key::AddSpecies)).clicked() {
                let mut species = self.config.species[self.selected].clone();
                species.name = format!("{} {}", species.name, self.config.species.len() + 1);
                species.count = 1;
                self.config.species.push(species);
                self.selected = self.config.species.len() - 1;
            }
            if ui
                .add_enabled(
                    self.config.species.len() > 1,
                    egui::Button::new(t.tr(Key::RemoveSpecies)).small(),
                )
                .clicked()
            {
                self.config.species.remove(self.selected);
                self.selected = self.selected.min(self.config.species.len() - 1);
            }
        });
        ui.separator();
        let species = &mut self.config.species[self.selected];
        ui.spacing_mut().slider_width = 112.0;
        egui::Grid::new("species_behavior_grid")
            .num_columns(2)
            .spacing([8.0, 5.0])
            .show(ui, |ui| {
                form_label(ui, t.tr(Key::Name));
                ui.add_sized([118.0, 22.0], egui::TextEdit::singleline(&mut species.name));
                ui.end_row();
                form_label(ui, t.tr(Key::Count));
                ui.add(egui::DragValue::new(&mut species.count).range(0..=1000))
                    .on_hover_text(t.tr(Key::FishLimit));
                ui.end_row();
                form_label(ui, t.tr(Key::Scale));
                ui.add(egui::Slider::new(&mut species.scale, 0.5..=2.0));
                ui.end_row();
                form_label(ui, t.tr(Key::Speed));
                ui.add(egui::Slider::new(&mut species.speed, 0.1..=10.0));
                ui.end_row();
                form_label(ui, t.tr(Key::Archetype));
                egui::ComboBox::from_id_salt("archetype")
                    .selected_text(archetype_name(lang, species.archetype))
                    .show_ui(ui, |ui| {
                        for archetype in [
                            BehaviorArchetype::Schooling,
                            BehaviorArchetype::GracefulCruiser,
                            BehaviorArchetype::Territorial,
                            BehaviorArchetype::BottomDweller,
                            BehaviorArchetype::PatrolPredator,
                        ] {
                            ui.selectable_value(
                                &mut species.archetype,
                                archetype,
                                archetype_name(lang, archetype),
                            );
                        }
                    });
                ui.end_row();
            });
        ui.label(t.tr(Key::FoodSmellRadius));
        let radius = species
            .food_smell_radius
            .get_or_insert(self.config.food_smell_radius);
        if ui.add(egui::Slider::new(radius, 1.0..=1000.0)).changed() {
            self.sandbox.smell_hint_until = Instant::now() + Duration::from_secs(2);
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.label(t.tr(Key::ActiveFrom));
            ui.add(egui::DragValue::new(&mut species.active_hours[0]).range(0..=23));
            ui.label(t.tr(Key::ActiveTo));
            ui.add(egui::DragValue::new(&mut species.active_hours[1]).range(0..=23));
        });
        ui.separator();
        ui.heading(t.tr(Key::Appearance));
        let (rect, _) = ui.allocate_exact_size(
            egui::vec2(ui.available_width(), 105.0),
            egui::Sense::hover(),
        );
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 6.0, egui::Color32::from_rgb(15, 35, 55));
        painter.text(
            rect.left_top() + egui::vec2(9.0, 7.0),
            egui::Align2::LEFT_TOP,
            t.tr(Key::CloseUp),
            egui::FontId::proportional(11.0),
            egui::Color32::from_gray(150),
        );
        let time = ui.input(|input| input.time) as f32;
        let pose = PreviewPose {
            x: rect.width() * 0.5,
            y: rect.height() * 0.5 + (time * 1.7).sin() * 3.0,
            vx: 30.0,
            vy: (time * 0.7).sin() * 2.0,
            facing_left: false,
            phase: time,
            growth: 1.,
        };
        let runtime = species.to_runtime(self.selected);
        paint_preview_fish(&painter, rect.min, pose, species, &runtime, 2.5);
        if khoai_fish::core::sprite::natural::stock_id(&runtime).is_some() {
            ui.small(t.tr(Key::GlyphHint));
        }
        ui.columns(4, |columns| {
            appearance_column(
                &mut columns[0],
                t.tr(Key::Tails),
                t.tr(Key::Tails),
                t.tr(Key::TailGlyph),
                t.tr(Key::TailColor),
                &mut species.tail_glyph,
                &mut species.tail_color,
                TAIL_GLYPHS,
            );
            appearance_column(
                &mut columns[1],
                t.tr(Key::Bodies),
                t.tr(Key::Bodies),
                t.tr(Key::BodyGlyph),
                t.tr(Key::BodyColor),
                &mut species.body_glyph,
                &mut species.body_color,
                BODY_GLYPHS,
            );
            appearance_column(
                &mut columns[2],
                t.tr(Key::Heads),
                t.tr(Key::Heads),
                t.tr(Key::HeadGlyph),
                t.tr(Key::HeadColor),
                &mut species.head_glyph,
                &mut species.head_color,
                HEAD_GLYPHS,
            );
            columns[3].label(t.tr(Key::Accent));
            columns[3].add_space(26.0);
            columns[3]
                .color_edit_button_srgba_unmultiplied(&mut species.accent_color)
                .on_hover_text(t.tr(Key::AccentColor));
        });
    }

    fn aquarium_preview(&mut self, ui: &mut egui::Ui) {
        let t = I18n(&self.config.language);
        ui.horizontal(|ui| {
            ui.heading(t.tr(Key::Preview));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button(t.tr(Key::ClearFood)).clicked() {
                    self.sandbox.food.clear();
                }
                egui::ComboBox::from_id_salt("preview_species_mode")
                    .width(100.0)
                    .selected_text(if self.sandbox.selected_only {
                        t.tr(Key::SelectedOnly)
                    } else {
                        t.tr(Key::AllSpecies)
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut self.sandbox.selected_only,
                            true,
                            t.tr(Key::SelectedOnly),
                        );
                        ui.selectable_value(
                            &mut self.sandbox.selected_only,
                            false,
                            t.tr(Key::AllSpecies),
                        );
                    });
            });
        });
        ui.small(egui::RichText::new(t.tr(Key::FeedHint)).weak());
        let size = egui::vec2(
            ui.available_width().max(1.0),
            ui.available_height().max(100.0),
        );
        let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
        self.sandbox.sync(&self.config.species, self.selected, size);
        let runtime: Vec<Species> = self
            .config
            .species
            .iter()
            .enumerate()
            .map(|(index, item)| item.to_runtime(index))
            .collect();
        if response.clicked() {
            if let Some(position) = response.interact_pointer_pos() {
                self.sandbox
                    .feed(position.x - rect.min.x, position.y - rect.min.y, &runtime);
            }
        }
        self.sandbox.step(
            &self.config.species,
            &runtime,
            self.config.food_smell_radius,
            size,
        );
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 8.0, egui::Color32::from_rgb(15, 35, 55));
        for food in &self.sandbox.food {
            painter.circle_filled(
                rect.min + egui::vec2(food.x, food.y),
                2.5,
                if food.dropping {
                    egui::Color32::from_rgb(166, 109, 63)
                } else {
                    egui::Color32::from_rgb(255, 203, 115)
                },
            );
        }
        let mut hovered = None;
        let mut nearest = f32::INFINITY;
        for fish in &self.sandbox.fish {
            if self.sandbox.smell_hint_until > Instant::now() && fish.species_id == self.selected {
                let radius = self.config.species[fish.species_id]
                    .food_smell_radius
                    .unwrap_or(self.config.food_smell_radius);
                painter.circle_stroke(
                    rect.min + egui::vec2(fish.screen_x, fish.screen_y),
                    radius,
                    egui::Stroke::new(
                        1.0_f32,
                        egui::Color32::from_rgba_unmultiplied(140, 210, 225, 38),
                    ),
                );
            }
            let mut pose = PreviewPose::from(fish);
            (pose.x, pose.y) = physics::display_center(
                fish,
                &runtime[fish.species_id],
                AquariumSandbox::bounds(size),
            );
            if let Some(pointer) = response.hover_pos() {
                let distance = pointer.distance(rect.min + egui::vec2(pose.x, pose.y));
                if distance < nearest
                    && distance <= 46. * runtime[fish.species_id].visual_scale * pose.growth
                {
                    nearest = distance;
                    hovered = Some(fish);
                }
            }
            paint_preview_fish(
                &painter,
                rect.min,
                pose,
                &self.config.species[fish.species_id],
                &runtime[fish.species_id],
                1.0,
            );
        }
        if let Some(fish) = hovered {
            response.on_hover_text_at_pointer(format!(
                "{} · {} {:.0}/100",
                runtime[fish.species_id].name,
                t.tr(Key::Hunger),
                fish.hunger
            ));
        }
        ui.ctx().request_repaint_after(Duration::from_millis(50));
    }

    fn aquarium(&mut self, ui: &mut egui::Ui) {
        let width = ui.available_width();
        let height = ui.available_height();
        ui.horizontal(|ui| {
            ui.allocate_ui_with_layout(
                egui::vec2((width * 0.4).max(280.0), height),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("species_controls_scroll")
                        .show(ui, |ui| {
                            self.aquarium_controls(ui);
                        });
                },
            );
            ui.separator();
            ui.allocate_ui_with_layout(
                egui::vec2(ui.available_width(), height),
                egui::Layout::top_down(egui::Align::Min),
                |ui| self.aquarium_preview(ui),
            );
        });
    }

    fn apps(&mut self, ui: &mut egui::Ui) {
        let t = I18n(&self.config.language);
        ui.checkbox(
            &mut self.config.prioritize_frequent_targets,
            t.tr(Key::PrioritizeFrequent),
        );
        ui.separator();
        ui.heading(t.tr(Key::DetectedApps));
        if self.detected_classes.is_empty() {
            ui.label(t.tr(Key::NoApps));
        }
        for app in &self.detected_classes {
            let class = &app.class;
            let index = self
                .config
                .allowed_app_classes
                .iter()
                .position(|app| app.class.eq_ignore_ascii_case(class));
            let mut enabled = index.is_some();
            ui.horizontal(|ui| {
                if ui.checkbox(&mut enabled, &app.label).changed() {
                    if enabled {
                        self.config.allowed_app_classes.push(AllowedAppClass {
                            class: class.clone(),
                            mode: WindowMode::FullWindow,
                        });
                    } else if let Some(index) = index {
                        self.config.allowed_app_classes.remove(index);
                    }
                }
                if let Some(index) = self
                    .config
                    .allowed_app_classes
                    .iter()
                    .position(|app| app.class.eq_ignore_ascii_case(class))
                {
                    mode_combo(
                        ui,
                        &self.config.language,
                        class,
                        &mut self.config.allowed_app_classes[index].mode,
                    );
                }
            });
        }
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(t.tr(Key::CustomClass));
            ui.text_edit_singleline(&mut self.custom_class);
            if ui.button(t.tr(Key::AddApp)).clicked() {
                let class = self.custom_class.trim();
                if !class.is_empty()
                    && !self
                        .config
                        .allowed_app_classes
                        .iter()
                        .any(|app| app.class.eq_ignore_ascii_case(class))
                {
                    self.config.allowed_app_classes.push(AllowedAppClass {
                        class: class.into(),
                        mode: WindowMode::FullWindow,
                    });
                    self.custom_class.clear();
                }
            }
        });
        let mut remove = None;
        for (index, app) in self
            .config
            .allowed_app_classes
            .iter_mut()
            .enumerate()
            .filter(|(_, app)| {
                !self
                    .detected_classes
                    .iter()
                    .any(|detected| detected.class.eq_ignore_ascii_case(&app.class))
            })
        {
            ui.horizontal(|ui| {
                ui.label(&app.class);
                mode_combo(ui, &self.config.language, &app.class, &mut app.mode);
                if ui.button(t.tr(Key::Remove)).clicked() {
                    remove = Some(index);
                }
            });
        }
        if let Some(index) = remove {
            self.config.allowed_app_classes.remove(index);
        }
        ui.separator();
        ui.heading(t.tr(Key::PriorityFolders));
        if ui.button(t.tr(Key::AddFolder)).clicked() {
            if let Some(path) = rfd::FileDialog::new()
                .set_title(t.tr(Key::AddFolder))
                .pick_folder()
            {
                if !self.config.priority_folders.contains(&path) {
                    self.config.priority_folders.push(path);
                }
            }
        }
        let mut remove = None;
        for (index, path) in self.config.priority_folders.iter().enumerate() {
            ui.horizontal(|ui| {
                ui.label(path.display().to_string());
                if ui.button(t.tr(Key::Remove)).clicked() {
                    remove = Some(index);
                }
            });
        }
        if let Some(index) = remove {
            self.config.priority_folders.remove(index);
        }
    }

    fn effects(&mut self, ui: &mut egui::Ui) {
        let t = I18n(&self.config.language);
        ui.horizontal(|ui| {
            ui.label(t.tr(Key::Fps));
            ui.add(egui::Slider::new(&mut self.config.fps, 1..=120));
        });
        ui.horizontal(|ui| {
            ui.label(t.tr(Key::IdleSleep));
            ui.add(egui::Slider::new(
                &mut self.config.idle_sleep_secs,
                0.05..=60.0,
            ));
        });
        ui.checkbox(&mut self.config.enable_feeding, t.tr(Key::Feeding));
        ui.checkbox(&mut self.config.enable_bubbles, t.tr(Key::Bubbles));
        ui.checkbox(
            &mut self.config.enable_resize_ejection,
            t.tr(Key::ResizeEjection),
        );
        ui.horizontal(|ui| {
            ui.label(t.tr(Key::CursorRadius));
            ui.add(egui::Slider::new(
                &mut self.config.cursor_flee_radius,
                0.0..=300.0,
            ));
        });
        ui.horizontal(|ui| {
            ui.label(t.tr(Key::DiveProbability));
            ui.add(egui::Slider::new(
                &mut self.config.base_dive_probability,
                0.0..=1.0,
            ));
        });
    }

    #[cfg(windows)]
    fn display_picker(&mut self, ui: &mut egui::Ui) {
        let t = I18n(&self.config.language);
        if self.displays.0.elapsed() >= Duration::from_millis(750) {
            self.displays = (Instant::now(), khoai_fish::platform::windows::monitors());
        }
        let screens = &self.displays.1;
        let ids = &mut self.config.monitors;
        let mut all = ids.is_empty();
        ui.separator();
        if ui.checkbox(&mut all, t.tr(Key::AllMonitors)).changed() {
            ids.clear();
            if !all {
                if let Some(first) = screens.first() {
                    ids.push(first.id.clone());
                }
            }
        }
        ui.indent("display_selection", |ui| {
            for screen in screens {
                let mut checked = ids.is_empty() || ids.contains(&screen.id);
                let r = screen.bounds;
                let primary = if screen.primary {
                    t.tr(Key::PrimaryDisplay)
                } else {
                    ""
                };
                let label = format!("{}   {} × {}   {}", screen.name, r.w, r.h, primary);
                let can_change = !checked
                    || screens.iter().any(|other| {
                        other.id != screen.id && (ids.is_empty() || ids.contains(&other.id))
                    });
                if ui
                    .add_enabled(can_change, egui::Checkbox::new(&mut checked, label))
                    .changed()
                {
                    if ids.is_empty() {
                        ids.extend(screens.iter().map(|m| m.id.clone()));
                    }
                    if checked {
                        ids.push(screen.id.clone());
                    } else {
                        ids.retain(|id| *id != screen.id);
                    }
                }
            }
            let offline = ids
                .iter()
                .filter(|id| !screens.iter().any(|s| s.id == **id))
                .count();
            if offline > 0 {
                ui.weak(format!("{} · {}", t.tr(Key::OfflineDisplay), offline));
                if ids.len() == offline {
                    ui.label(t.tr(Key::WaitingDisplay));
                }
            }
        });
        ui.separator();
    }

    fn system(&mut self, ui: &mut egui::Ui) {
        ui.ctx().request_repaint_after(Duration::from_millis(500));
        let language = self.config.language.clone();
        let t = I18n(&language);
        ui.horizontal(|ui| {
            ui.label(t.tr(Key::DesktopPath));
            ui.text_edit_singleline(&mut self.config.desktop_path);
        });
        ui.checkbox(&mut self.config.autostart, t.tr(Key::Autostart));
        if cfg!(windows) {
            ui.checkbox(
                &mut self.config.fish_over_windows,
                t.tr(Key::FishOverWindows),
            );
        }
        #[cfg(windows)]
        self.display_picker(ui);
        let running = daemon::running_pid();
        let paused = config::load_or_create(&self.path).map(|config| config.paused);
        let is_running = matches!(running.as_ref(), Ok(Some(_)));
        let is_paused = paused.as_ref().copied().unwrap_or(self.config.paused);
        ui.horizontal(|ui| {
            let label = if !is_running {
                t.tr(Key::Stopped)
            } else if is_paused {
                t.tr(Key::Paused)
            } else {
                t.tr(Key::Running)
            };
            ui.label(label);
            if ui.button(t.tr(Key::SaveConfig)).clicked() {
                if let Err(error) = self.save_config() {
                    self.set_error(error);
                }
            }
            let pause_key = if is_paused { Key::Resume } else { Key::Pause };
            if ui
                .add_enabled(is_running, egui::Button::new(t.tr(pause_key)))
                .clicked()
            {
                if let Err(error) = self.toggle_pause() {
                    self.set_error(error);
                }
            }
            let button = if is_running {
                Key::StopAquarium
            } else {
                Key::StartAquarium
            };
            if ui.button(t.tr(button)).clicked() {
                match self.save_config().and_then(|_| {
                    if is_running {
                        daemon::stop()?;
                    } else {
                        daemon::start()?;
                    }
                    Ok(())
                }) {
                    Ok(()) => {
                        self.status = Some(Status::State(if is_running {
                            Key::Stopped
                        } else if self.config.paused {
                            Key::Paused
                        } else {
                            Key::Running
                        }));
                    }
                    Err(error) => self.set_error(error),
                }
            }
        });
        if let Err(error) = running {
            ui.label(format!("{}: {error}", t.tr(Key::Error)));
        }
        if let Err(error) = paused {
            ui.label(format!("{}: {error}", t.tr(Key::Error)));
        }
        ui.separator();
        ui.label(format!(
            "{}: {}",
            t.tr(Key::CurrentVersion),
            env!("CARGO_PKG_VERSION")
        ));
        match &self.version_status {
            VersionStatus::Idle => {}
            VersionStatus::Checking => {
                ui.label(t.tr(Key::CheckingRelease));
            }
            VersionStatus::Current => {
                ui.label(t.tr(Key::UpToDate));
            }
            VersionStatus::Available(version) => {
                ui.label(format!("{}: {version}", t.tr(Key::LatestVersion)));
            }
            VersionStatus::Error(error) => {
                ui.label(format!("{}: {error}", t.tr(Key::Error)));
            }
        }
        ui.horizontal(|ui| {
            if ui.button(t.tr(Key::CheckUpdates)).clicked() {
                self.check_version();
            }
            if ui
                .add_enabled(
                    matches!(self.version_status, VersionStatus::Available(_)),
                    egui::Button::new(t.tr(Key::UpdateNow)).min_size(egui::vec2(160.0, 34.0)),
                )
                .on_hover_text(t.tr(Key::UpdateHint))
                .clicked()
            {
                self.start_update();
            }
        });
    }

    fn check_version(&mut self) {
        if self.version_rx.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.version_rx = Some(rx);
        self.version_status = VersionStatus::Checking;
        std::thread::spawn(move || {
            let result = updater::check_latest().map_err(|error| error.to_string());
            let _ = tx.send(result);
        });
    }

    fn start_update(&mut self) {
        if self.update_rx.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.update_rx = Some(rx);
        self.update_stage = Some(UpdateStage::Checking);
        std::thread::spawn(move || {
            let result = updater::update(|stage| {
                let _ = tx.send(UpdateEvent::Progress(stage));
            });
            let _ = tx.send(UpdateEvent::Done(result.map_err(|error| error.to_string())));
        });
    }

    fn set_error(&mut self, error: impl std::fmt::Display) {
        self.status = Some(Status::Error(error.to_string()));
    }

    fn save_config(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        if let Ok(persisted) = config::load_or_create(&self.path) {
            self.config.paused = persisted.paused;
        }
        config::save_atomic(&self.path, &self.config)?;
        #[cfg(windows)]
        sync_autostart(self.config.autostart)?;
        self.status = Some(Status::Saved);
        Ok(())
    }

    fn toggle_pause(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let mut persisted = config::load_or_create(&self.path)?;
        persisted.paused = !persisted.paused;
        config::save_atomic(&self.path, &persisted)?;
        self.config.paused = persisted.paused;
        self.status = Some(Status::State(if persisted.paused {
            Key::Paused
        } else {
            Key::Running
        }));
        Ok(())
    }

    fn apply_confirmed(&mut self) {
        let mut reset = self.config.clone();
        reset.paused = false;
        if let Err(error) = config::save_atomic(&self.path, &reset) {
            self.set_error(error);
            return;
        }
        self.config.paused = false;
        self.status = Some(Status::Saved);
        if let Err(error) = daemon::stop() {
            self.status = Some(Status::SavedWithError(error.to_string()));
            return;
        }
        match daemon::state_path().and_then(|path| std::fs::remove_file(path)) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => {
                self.status = Some(Status::SavedWithError(error.to_string()));
                return;
            }
        }
        let autostart_error = sync_autostart(self.config.autostart).err();
        let start_error = daemon::start().err();
        if autostart_error.is_some() || start_error.is_some() {
            let mut errors = Vec::new();
            if let Some(error) = autostart_error {
                errors.push(format!(
                    "{}: {error}",
                    I18n(&self.config.language).tr(Key::Autostart)
                ));
            }
            if let Some(error) = start_error {
                errors.push(format!(
                    "{}: {error}",
                    I18n(&self.config.language).tr(Key::StartAquarium)
                ));
            }
            self.status = Some(Status::SavedWithError(errors.join("; ")));
        }
    }
}

fn mode_combo(ui: &mut egui::Ui, lang: &str, class: &str, mode: &mut WindowMode) {
    let t = I18n(lang);
    egui::ComboBox::from_id_salt(("mode", class))
        .selected_text(match mode {
            WindowMode::FullWindow => t.tr(Key::FullWindow),
            WindowMode::TitlebarOnly => t.tr(Key::TitlebarOnly),
        })
        .show_ui(ui, |ui| {
            ui.selectable_value(mode, WindowMode::FullWindow, t.tr(Key::FullWindow));
            ui.selectable_value(mode, WindowMode::TitlebarOnly, t.tr(Key::TitlebarOnly));
        });
}

impl eframe::App for FishUi {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let mut events = Vec::new();
        let mut disconnected = false;
        if let Some(receiver) = &self.update_rx {
            loop {
                match receiver.try_recv() {
                    Ok(event) => events.push(event),
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        disconnected = true;
                        break;
                    }
                }
            }
        }
        for event in events {
            match event {
                UpdateEvent::Progress(stage) => self.update_stage = Some(stage),
                UpdateEvent::Done(result) => {
                    self.update_rx = None;
                    self.update_stage = None;
                    match result {
                        Ok(UpdateOutcome::Current) => {
                            self.status = Some(Status::State(Key::UpToDate));
                            self.version_status = VersionStatus::Current;
                        }
                        Ok(UpdateOutcome::Installed) => {
                            self.status = Some(Status::State(Key::UpdateInstalled));
                            #[cfg(target_os = "linux")]
                            match updater::relaunch_ui() {
                                Ok(()) => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                                Err(error) => self.set_error(error),
                            }
                            #[cfg(target_os = "windows")]
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                        Err(error) => self.set_error(error),
                    }
                }
            }
        }
        if disconnected && self.update_rx.is_some() {
            self.update_rx = None;
            self.update_stage = None;
            self.set_error("Update process stopped");
        }
        if self.update_rx.is_some() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        if let Some(receiver) = &self.version_rx {
            match receiver.try_recv() {
                Ok(result) => {
                    self.version_rx = None;
                    self.version_status = match result {
                        Ok(Some(version)) => VersionStatus::Available(version),
                        Ok(None) => VersionStatus::Current,
                        Err(error) => VersionStatus::Error(error),
                    };
                }
                Err(TryRecvError::Disconnected) => {
                    self.version_rx = None;
                    self.version_status = VersionStatus::Error("Release check stopped".into());
                }
                Err(TryRecvError::Empty) => {}
            }
        }
        if self.tab == 3 && matches!(self.version_status, VersionStatus::Idle) {
            self.check_version();
        }
        if self.version_rx.is_some() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        if let Some(stage) = self.update_stage {
            let t = I18n(&self.config.language);
            let (value, key) = match stage {
                UpdateStage::Checking => (0.10, Key::CheckingRelease),
                UpdateStage::Downloading => (0.35, Key::DownloadingInstaller),
                UpdateStage::Installing => (0.75, Key::InstallingUpdate),
                UpdateStage::Restarting => (0.95, Key::Restarting),
            };
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(180.0);
                    ui.add(egui::Spinner::new().size(36.0));
                    ui.heading(t.tr(Key::Updating));
                    ui.add(
                        egui::ProgressBar::new(value)
                            .desired_width(420.0)
                            .animate(true),
                    );
                    ui.label(t.tr(key));
                });
            });
            return;
        }
        if self.tab == 1 && self.last_detection_refresh.elapsed() >= Duration::from_secs(5) {
            self.detected_classes = detect_window_classes();
            self.last_detection_refresh = Instant::now();
        }
        if self.last_notice_check.elapsed() >= Duration::from_millis(500) {
            if let Ok(Some(notice)) = config::take_notice(&self.path) {
                self.status = Some(match notice {
                    ConfigNotice::Migrated => Status::Migrated,
                    ConfigNotice::BackedUp(path) => Status::BackedUp(path),
                });
            }
            self.last_notice_check = Instant::now();
        }
        egui::TopBottomPanel::top("top").show(ctx, |ui| {
            let width = ui.available_width();
            let compact = width < 900.0;
            ui.horizontal(|ui| {
                ui.allocate_ui_with_layout(
                    egui::vec2((width - 163.0).max(1.0), 27.0),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.heading("khoai-fish");
                        ui.add_space(12.0);
                        for (index, key) in [Key::Aquarium, Key::Apps, Key::Effects, Key::System]
                            .iter()
                            .enumerate()
                        {
                            let title = if compact {
                                compact_tab_name(&self.config.language, index)
                            } else {
                                I18n(&self.config.language).tr(*key)
                            };
                            if ui.selectable_label(self.tab == index, title).clicked() {
                                self.tab = index;
                            }
                        }
                    },
                );
                ui.allocate_ui_with_layout(
                    egui::vec2(155.0, 27.0),
                    egui::Layout::right_to_left(egui::Align::Center),
                    |ui| {
                        if ui
                            .selectable_label(self.config.language == "en", "EN")
                            .clicked()
                        {
                            self.config.language = "en".into();
                        }
                        ui.label("/");
                        if ui
                            .selectable_label(self.config.language == "vi", "VI")
                            .clicked()
                        {
                            self.config.language = "vi".into();
                        }
                        ui.label(I18n(&self.config.language).tr(Key::Language));
                    },
                );
            });
        });
        egui::TopBottomPanel::bottom("bottom").show(ctx, |ui| {
            ui.horizontal(|ui| {
                let accent = self.config.species[self.selected].accent_color;
                let accent_fill = egui::Color32::from_rgb(accent[0], accent[1], accent[2]);
                let accent_text =
                    if u16::from(accent[0]) * 3 + u16::from(accent[1]) * 6 + u16::from(accent[2])
                        > 1400
                    {
                        egui::Color32::BLACK
                    } else {
                        egui::Color32::WHITE
                    };
                if ui
                    .add(
                        egui::Button::new(
                            egui::RichText::new(I18n(&self.config.language).tr(Key::SaveApply))
                                .color(accent_text)
                                .strong(),
                        )
                        .fill(accent_fill),
                    )
                    .clicked()
                {
                    self.confirm_apply = true;
                }
                if ui
                    .button(I18n(&self.config.language).tr(Key::Reset))
                    .clicked()
                {
                    match config::load_or_create(&self.path) {
                        Ok(saved) => {
                            self.config = saved;
                            self.selected = self.selected.min(self.config.species.len() - 1);
                            self.sandbox.reset();
                            self.status = None;
                        }
                        Err(error) => self.set_error(error.to_string()),
                    }
                }
                if let Some(status) = &self.status {
                    let t = I18n(&self.config.language);
                    let message = match status {
                        Status::Saved => format!("{} {}", t.tr(Key::Saved), self.path.display()),
                        Status::State(key) => t.tr(*key).to_owned(),
                        Status::Error(error) => format!("{}: {error}", t.tr(Key::Error)),
                        Status::SavedWithError(error) => format!(
                            "{} {}; {}: {error}",
                            t.tr(Key::Saved),
                            self.path.display(),
                            t.tr(Key::Error)
                        ),
                        Status::Migrated => t.tr(Key::ConfigMigrated).to_owned(),
                        Status::BackedUp(path) => {
                            format!("{} {}", t.tr(Key::ConfigBackedUp), path.display())
                        }
                    };
                    let (background, foreground) =
                        if matches!(status, Status::Error(_) | Status::SavedWithError(_)) {
                            (
                                egui::Color32::from_rgb(80, 33, 37),
                                egui::Color32::LIGHT_RED,
                            )
                        } else if matches!(status, Status::BackedUp(_)) {
                            (
                                egui::Color32::from_rgb(82, 62, 27),
                                egui::Color32::from_rgb(255, 211, 128),
                            )
                        } else {
                            (
                                egui::Color32::from_rgb(27, 70, 51),
                                egui::Color32::LIGHT_GREEN,
                            )
                        };
                    egui::Frame::default()
                        .fill(background)
                        .inner_margin(egui::Margin::symmetric(8, 4))
                        .corner_radius(4)
                        .show(ui, |ui| {
                            ui.add(
                                egui::Label::new(egui::RichText::new(&message).color(foreground))
                                    .wrap(),
                            )
                            .on_hover_text(&message);
                        });
                } else {
                    ui.label(I18n(&self.config.language).tr(Key::Unsaved));
                }
            });
        });
        egui::CentralPanel::default().show(ctx, |ui| {
            if self.tab == 0 {
                self.aquarium(ui);
            } else {
                egui::ScrollArea::vertical().show(ui, |ui| match self.tab {
                    1 => self.apps(ui),
                    2 => self.effects(ui),
                    _ => self.system(ui),
                });
            }
        });
        if self.confirm_apply {
            let mut confirm = false;
            let mut cancel = false;
            egui::Modal::new(egui::Id::new("confirm_aquarium_reset")).show(ctx, |ui| {
                let t = I18n(&self.config.language);
                ui.set_max_width(440.0);
                ui.heading(t.tr(Key::ConfirmTitle));
                ui.add_space(12.0);
                ui.label(t.tr(Key::ConfirmMessage));
                ui.add_space(16.0);
                ui.horizontal(|ui| {
                    confirm = ui.button(t.tr(Key::ConfirmApply)).clicked();
                    cancel = ui.button(t.tr(Key::Cancel)).clicked();
                });
            });
            if confirm || cancel {
                self.confirm_apply = false;
                if confirm {
                    self.apply_confirmed();
                }
            }
        }
    }
}

#[cfg(target_os = "linux")]
fn detect_window_classes() -> Vec<khoai_fish::platform::AppWindowInfo> {
    khoai_fish::platform::linux::visible_applications().unwrap_or_default()
}

#[cfg(target_os = "windows")]
fn detect_window_classes() -> Vec<khoai_fish::platform::AppWindowInfo> {
    khoai_fish::platform::windows::visible_applications()
}

#[cfg(not(any(target_os = "windows", target_os = "linux")))]
fn detect_window_classes() -> Vec<khoai_fish::platform::AppWindowInfo> {
    Vec::new()
}

#[cfg(target_os = "linux")]
fn sync_autostart(enabled: bool) -> Result<(), Box<dyn std::error::Error>> {
    let home = PathBuf::from(std::env::var_os("HOME").ok_or("HOME is not set")?);
    let old_unit = home.join(".config/systemd/user/khoai-fish.service");
    let old_link = home.join(".config/systemd/user/default.target.wants/khoai-fish.service");
    let had_old_unit = old_unit.exists();
    if had_old_unit {
        let _ = std::process::Command::new("systemctl")
            .args(["--user", "disable", "--now", "khoai-fish.service"])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();
    }
    remove_if_present(&old_link)?;
    remove_if_present(&old_unit)?;
    if had_old_unit {
        let _ = std::process::Command::new("systemctl")
            .args(["--user", "daemon-reload"])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();
    }
    let directory = home.join(".config/autostart");
    let entry = directory.join("khoai-fish.desktop");
    if enabled {
        std::fs::create_dir_all(&directory)?;
        let daemon = khoai_fish::platform::linux::autostart_daemon_path()?;
        let escaped = daemon
            .display()
            .to_string()
            .replace('\\', "\\\\")
            .replace('%', "%%")
            .replace('"', "\\\"")
            .replace('$', "\\$")
            .replace('`', "\\`");
        std::fs::write(
            &entry,
            format!("[Desktop Entry]\nType=Application\nName=khoai-fish\nExec=\"{escaped}\" --daemon\nHidden=false\nNoDisplay=false\nX-GNOME-Autostart-enabled=true\n"),
        )?;
    } else if entry.exists() {
        std::fs::remove_file(entry)?;
    }
    Ok(())
}

#[cfg(windows)]
fn startup_folder() -> std::io::Result<PathBuf> {
    Ok(PathBuf::from(
        std::env::var_os("APPDATA").ok_or_else(|| std::io::Error::other("APPDATA is not set"))?,
    )
    .join("Microsoft/Windows/Start Menu/Programs/Startup"))
}

#[cfg(windows)]
fn startup_key() -> (Vec<u16>, Vec<u16>) {
    let wide = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<_>>();
    (
        wide(r"Software\Microsoft\Windows\CurrentVersion\Run"),
        wide("khoai-fish"),
    )
}

#[cfg(windows)]
fn windows_startup_enabled() -> std::io::Result<bool> {
    use windows_sys::Win32::System::Registry::*;
    let (key, name) = startup_key();
    let mut bytes = 0;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &mut bytes,
        )
    };
    match status {
        0 => Ok(true),
        2 => {
            let folder = startup_folder()?;
            Ok(folder.join("khoai-fish.bat").is_file() || folder.join("khoai-fish.cmd").is_file())
        }
        _ => Err(std::io::Error::from_raw_os_error(status as i32)),
    }
}

#[cfg(windows)]
fn sync_autostart(enabled: bool) -> Result<(), Box<dyn std::error::Error>> {
    use windows_sys::Win32::System::Registry::*;
    let (key, name) = startup_key();
    let status = if enabled {
        let daemon = daemon::binary_path()?;
        let path = daemon.to_str().ok_or("Invalid executable path")?;
        let path = path.strip_prefix(r"\\?\").unwrap_or(path);
        let value: Vec<u16> = format!("\"{}\" --daemon", path)
            .encode_utf16()
            .chain(Some(0))
            .collect();
        unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                name.as_ptr(),
                REG_SZ,
                value.as_ptr().cast(),
                (value.len() * 2) as u32,
            )
        }
    } else {
        unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr()) }
    };
    if status != 0 && (enabled || status != 2) {
        return Err(std::io::Error::from_raw_os_error(status as i32).into());
    }
    let folder = startup_folder()?;
    for old in ["khoai-fish.bat", "khoai-fish.cmd"] {
        remove_if_present(&folder.join(old))?;
    }
    Ok(())
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
fn remove_if_present(path: &Path) -> std::io::Result<()> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

#[cfg(not(any(target_os = "windows", target_os = "linux")))]
fn sync_autostart(_enabled: bool) -> Result<(), Box<dyn std::error::Error>> {
    Ok(())
}

pub fn run() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([980.0, 720.0])
            .with_min_inner_size([760.0, 560.0]),
        ..Default::default()
    };
    eframe::run_native(
        "khoai-fish",
        options,
        Box::new(|cc| {
            FishUi::new(&cc.egui_ctx)
                .map(|app| Box::new(app) as Box<dyn eframe::App>)
                .map_err(|error| error.to_string().into())
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reef_catalog_preserves_existing_tanks_and_respects_capacity() {
        let reef = khoai_fish::core::sprite::natural::reef_species();
        assert_eq!(reef.len(), 12);
        let mut cfg = AppConfig::default();
        assert_eq!(cfg.species.len(), 24);
        cfg.species.truncate(12);
        cfg.species[0].speed = 2.38;
        let original = cfg.species.clone();
        for _ in 0..2 {
            for stock in reef {
                add_stock(&mut cfg.species, stock);
            }
        }
        assert_eq!(&cfg.species[..12], original.as_slice());
        assert_eq!(cfg.species.len(), 24);
        assert!(cfg.species[12..].iter().all(|s| s.count == 1));
        cfg.validate().unwrap();
        cfg.species.truncate(1);
        cfg.species[0].count = 1000;
        add_stock(&mut cfg.species, &reef[0]);
        assert_eq!(cfg.species[1].count, 0);
        cfg.validate().unwrap();
    }

    #[test]
    fn stock_previews_draw_textured_fish_at_both_sizes() {
        let ctx = egui::Context::default();
        let species = config::SpeciesConfig::default();
        assert_eq!(species.name, "Minnow");
        assert_eq!(species.scale, 0.75);
        let runtime = species.to_runtime(0);
        let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(350., 105.));
        for zoom in [1., 2.5] {
            let output = ctx.run(Default::default(), |ctx| {
                let painter = ctx.debug_painter().with_clip_rect(rect);
                paint_preview_fish(
                    &painter,
                    rect.min,
                    PreviewPose {
                        x: 175.,
                        y: 52.,
                        vx: 30.,
                        vy: if zoom > 1. { 2. } else { 7. },
                        facing_left: false,
                        phase: 0.4,
                        growth: 1.,
                    },
                    &species,
                    &runtime,
                    zoom,
                );
            });
            let mesh = output
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    egui::Shape::Mesh(m) => Some(m),
                    _ => None,
                })
                .expect("stock fish must draw textured geometry");
            assert_ne!(mesh.texture_id, egui::TextureId::default());
            assert_eq!(mesh.indices.len(), 144);
            assert!(mesh.vertices.iter().all(|v| rect.contains(v.pos)));
            assert!(mesh.calc_bounds().width() > 60. * zoom);
        }
    }

    #[test]
    fn full_preview_uses_current_archetype_for_chases() {
        let mut hunter = config::SpeciesConfig::default();
        hunter.archetype = BehaviorArchetype::PatrolPredator;
        hunter.scale = 1.5;
        hunter.count = 1;
        let mut prey = config::SpeciesConfig::default();
        prey.count = 1;
        prey.scale = 0.75;
        let mut species = [hunter, prey];
        let size = egui::vec2(600., 400.);
        let mut tank = AquariumSandbox::new();
        tank.selected_only = false;
        tank.sync(&species, 0, size);
        for (i, f) in tank.fish.iter_mut().enumerate() {
            f.screen_x = 200. + 150. * i as f32;
            f.screen_y = 200.;
        }
        for expected in [true, false] {
            let runtime = [species[0].to_runtime(0), species[1].to_runtime(1)];
            tank.last_step -= Duration::from_millis(50);
            tank.step(&species, &runtime, 260., size);
            assert_eq!(tank.fish[0].state == FishState::Chasing, expected);
            species[0].archetype = BehaviorArchetype::GracefulCruiser;
        }
    }

    #[test]
    fn preview_droppings_sink_and_are_ignored_by_swimmers() {
        let mut item = config::SpeciesConfig::default();
        item.count = 1;
        let species = [item];
        let runtime = [species[0].to_runtime(0)];
        let size = egui::vec2(500., 300.);
        let mut tank = AquariumSandbox::new();
        tank.sync(&species, 0, size);
        let f = &mut tank.fish[0];
        f.hunger = 10.;
        f.screen_x = 200.;
        f.screen_y = 100.;
        f.digestion = Some(0.01);
        tank.last_step -= Duration::from_millis(50);
        tank.step(&species, &runtime, 260., size);
        assert!(tank.food[0].dropping);
        tank.fish[0].hunger = 100.;
        tank.last_step -= Duration::from_millis(50);
        tank.step(&species, &runtime, 260., size);
        assert!(tank.food[0].y > 106.);
        assert!(tank.fish[0].target_food_id.is_none());
    }

    #[test]
    fn preview_floor_animals_collect_corner_pellets() {
        use khoai_fish::core::sprite::natural::{floor_size, reef_species};
        for stock in reef_species().iter().filter(|s| floor_size(s).is_some()) {
            let mut item = config::SpeciesConfig::from(stock);
            item.count = 1;
            let species = [item];
            let runtime = [species[0].to_runtime(0)];
            let size = egui::vec2(500., 300.);
            let mut tank = AquariumSandbox::new();
            tank.sync(&species, 0, size);
            tank.fish[0].screen_x = 110.;
            tank.food.push(Food {
                dropping: false,
                id: 1,
                x: 12.,
                y: 272.,
                vx: 0.,
                vy: 0.,
                age: 0.,
                owner_window_id: None,
                container_path: PREVIEW_CONTAINER.into(),
            });
            for _ in 0..300 {
                tank.last_step -= Duration::from_millis(50);
                tank.step(&species, &runtime, 260., size);
            }
            assert!(tank.food.is_empty(), "{}", stock.name);
            assert!(tank.fish[0].growth.factor() > 1.);
        }
    }

    #[test]
    fn sandbox_tracks_unsaved_counts_and_food_detection() {
        let mut first = config::SpeciesConfig::default();
        first.count = 2;
        first.food_smell_radius = Some(80.0);
        let mut second = first.clone();
        second.count = 3;
        let species = vec![first, second];
        let size = egui::vec2(500.0, 300.0);
        let mut sandbox = AquariumSandbox::new();
        sandbox.sync(&species, 0, size);
        assert_eq!(sandbox.fish.len(), 2);
        sandbox.selected_only = false;
        sandbox.sync(&species, 0, size);
        assert_eq!(sandbox.fish.len(), 5);
        sandbox.selected_only = true;
        sandbox.sync(&species, 0, size);
        sandbox.fish[0].screen_x = 50.0;
        sandbox.fish[0].screen_y = 50.0;
        sandbox.food.push(Food {
            dropping: false,
            id: 42,
            x: 80.0,
            y: 50.0,
            vx: 0.0,
            vy: 0.0,
            container_path: PathBuf::from(PREVIEW_CONTAINER),
            owner_window_id: None,
            age: 0.0,
        });
        sandbox.last_step -= Duration::from_millis(50);
        let runtime: Vec<_> = species
            .iter()
            .enumerate()
            .map(|(index, item)| item.to_runtime(index))
            .collect();
        sandbox.step(&species, &runtime, 20.0, size);
        assert_eq!(sandbox.fish[0].target_food_id, Some(42));
        for fish in &mut sandbox.fish {
            fish.screen_x = 80.;
            fish.screen_y = 50.;
        }
        sandbox.last_step -= Duration::from_millis(50);
        sandbox.step(&species, &runtime, 20., size);
        assert!(sandbox.food.is_empty());
        sandbox.last_step -= Duration::from_millis(50);
        sandbox.step(&species, &runtime, 20., size);
        assert!(sandbox.fish[0].growth.factor() > 1.);
        assert_eq!(sandbox.fish[1].growth.factor(), 1.);
        assert!((sandbox.fish[0].hunger - 50.).abs() < 0.1);
    }

    #[test]
    fn both_languages_have_every_translation() {
        assert_eq!(TEXT.len(), Key::Restarting as usize + 1);
        for index in 0..TEXT.len() {
            assert!(!TEXT[index].0.trim().is_empty(), "English key {index}");
            assert!(!TEXT[index].1.trim().is_empty(), "Vietnamese key {index}");
        }
        assert_eq!(I18n("en").tr(Key::Aquarium), "Aquarium & Species");
        assert_eq!(I18n("vi").tr(Key::Aquarium), "Bể Cá & Loài");
        assert_eq!(
            I18n("en").tr(Key::PrioritizeFrequent),
            "Prioritize recently visited apps & folders"
        );
        assert_eq!(
            I18n("vi").tr(Key::PrioritizeFrequent),
            "Ưu tiên ứng dụng & thư mục vừa truy cập"
        );
    }
}
