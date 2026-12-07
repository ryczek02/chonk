use crate::scan::{self, Msg, ScanHandle};
use crate::tree::{NONE, Tree};
use crate::treemap::{self, Tile};
use crate::util::{self, Disk, fmt_count, fmt_size};
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Key, Layout, PointerButton, Rect, RichText, Sense, Stroke, StrokeKind, pos2, vec2,
};
use std::path::PathBuf;
use std::sync::mpsc::TryRecvError;
use std::time::{Duration, Instant};

const ACCENT: Color32 = Color32::from_rgb(235, 176, 66);
const BG: Color32 = Color32::from_rgb(22, 24, 28);

const BACK_HINT: &str = if cfg!(target_os = "macos") {
    "Back (Cmd+[)"
} else {
    "Back (Alt+Left)"
};
const FORWARD_HINT: &str = if cfg!(target_os = "macos") {
    "Forward (Cmd+])"
} else {
    "Forward (Alt+Right)"
};

enum Nav {
    Back,
    Forward,
}

pub struct App {
    disks: Vec<Disk>,
    path_input: String,
    error: Option<String>,

    tree: Option<Tree>,
    scan: Option<ScanHandle>,
    started: Instant,
    elapsed: Duration,

    /// The folder shown in the map.
    view: u32,
    min_px: f32,
    tiles: Vec<Tile>,
    layout_key: Option<(u32, Rect, u32)>,
    layout_version: u64,
    last_layout: Instant,
    list: Vec<u32>,

    /// Item under the mouse in the side list, outlined in the map.
    list_hover: u32,
    menu_target: u32,
    show_unreadable: bool,

    /// Folders shown before, for Back and Forward.
    back: Vec<u32>,
    forward: Vec<u32>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, start: Option<PathBuf>) -> Self {
        let ctx = &cc.egui_ctx;
        ctx.set_theme(egui::Theme::Dark);
        ctx.all_styles_mut(|s| {
            s.spacing.item_spacing = vec2(8.0, 6.0);
            s.spacing.button_padding = vec2(10.0, 4.0);
            s.visuals.selection.bg_fill = ACCENT.linear_multiply(0.5);
            s.visuals.hyperlink_color = ACCENT;
        });
        let mut app = App {
            disks: util::list_disks(),
            path_input: String::new(),
            error: None,
            tree: None,
            scan: None,
            started: Instant::now(),
            elapsed: Duration::ZERO,
            view: 0,
            min_px: 6.0,
            tiles: Vec::new(),
            layout_key: None,
            layout_version: u64::MAX,
            last_layout: Instant::now(),
            list: Vec::new(),
            list_hover: NONE,
            menu_target: NONE,
            show_unreadable: false,
            back: Vec::new(),
            forward: Vec::new(),
        };
        if let Some(p) = start {
            app.start_scan(p);
        }
        app
    }

    fn start_scan(&mut self, path: PathBuf) {
        if !path.is_dir() {
            self.error = Some(format!("Not a folder: {}", path.display()));
            return;
        }
        self.error = None;
        self.path_input = path.to_string_lossy().into_owned();
        self.scan = Some(scan::start(path.clone()));
        self.tree = Some(Tree::new(path));
        self.started = Instant::now();
        self.elapsed = Duration::ZERO;
        self.view = 0;
        self.back.clear();
        self.forward.clear();
        self.show_unreadable = false;
        self.tiles.clear();
        self.list.clear();
        self.layout_key = None;
        self.layout_version = u64::MAX;
    }

    /// Move scanner results into the tree, within a time budget per frame.
    fn pump(&mut self, ctx: &egui::Context) {
        let (Some(h), Some(tree)) = (&self.scan, &mut self.tree) else {
            return;
        };
        let deadline = Instant::now() + Duration::from_millis(10);
        let mut done = false;
        let mut n = 0u32;
        loop {
            match h.rx.try_recv() {
                Ok(Msg::Done) | Err(TryRecvError::Disconnected) => {
                    done = true;
                    break;
                }
                Ok(m) => tree.apply(m),
                Err(TryRecvError::Empty) => break,
            }
            n += 1;
            if n.is_multiple_of(64) && Instant::now() > deadline {
                ctx.request_repaint();
                break;
            }
        }
        if done {
            self.elapsed = self.started.elapsed();
            self.scan = None;
            tree.version += 1;
        } else {
            ctx.request_repaint_after(Duration::from_millis(50));
        }
    }

    /// A folder dropped on the window starts a scan of it. A dropped file
    /// starts a scan of the folder it is in.
    fn handle_drop(&mut self, ctx: &egui::Context) {
        let (dropped, hovering) = ctx.input(|i| {
            let first = i.raw.dropped_files.first().map(|f| f.path().to_path_buf());
            (first, !i.raw.hovered_files.is_empty())
        });
        if hovering {
            let rect = ctx.content_rect();
            let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("drop")));
            p.rect_filled(rect, 0.0, Color32::from_black_alpha(170));
            p.text(
                rect.center(),
                Align2::CENTER_CENTER,
                "Drop a folder to scan it",
                FontId::proportional(24.0),
                ACCENT,
            );
        }
        if let Some(path) = dropped {
            let dir = if path.is_dir() {
                path
            } else {
                path.parent().map(PathBuf::from).unwrap_or(path)
            };
            self.start_scan(dir);
        }
    }

    /// Show folder `v` in the map and remember the old one for Back.
    fn open(&mut self, v: u32) {
        if v != NONE && v != self.view {
            self.back.push(self.view);
            self.forward.clear();
            self.view = v;
        }
    }

    fn go_up(&mut self) {
        if let Some(t) = &self.tree {
            self.open(t.nodes[self.view as usize].parent);
        }
    }

    fn go_back(&mut self) {
        if let Some(v) = self.back.pop() {
            self.forward.push(self.view);
            self.view = v;
        }
    }

    fn go_forward(&mut self) {
        if let Some(v) = self.forward.pop() {
            self.back.push(self.view);
            self.view = v;
        }
    }

    fn top_bar(&mut self, ui: &mut egui::Ui) {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("chonk").size(20.0).strong().color(ACCENT));
            ui.add_space(8.0);

            let current = self.tree.as_ref().map(|t| t.root_path.to_string_lossy().into_owned());
            let mut pick = None;
            egui::ComboBox::from_id_salt("disk")
                .selected_text(current.clone().unwrap_or_else(|| "Pick a disk".into()))
                .width(220.0)
                .show_ui(ui, |ui| {
                    for d in &self.disks {
                        let txt = format!("{}   {} free of {}", d.mount.display(), fmt_size(d.free), fmt_size(d.total));
                        if ui.selectable_label(false, txt).clicked() {
                            pick = Some(d.mount.clone());
                        }
                    }
                });

            let edit = ui.add(
                egui::TextEdit::singleline(&mut self.path_input)
                    .hint_text("or type a folder path")
                    .desired_width(260.0),
            );
            let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            if ui.button("Scan").clicked() || enter {
                pick = Some(PathBuf::from(self.path_input.trim()));
            }
            if self.scan.is_some() {
                if ui.button("Stop").clicked() {
                    self.scan = None;
                    self.elapsed = self.started.elapsed();
                }
            } else if let Some(t) = &self.tree
                && ui.button("Rescan").clicked()
            {
                pick = Some(t.root_path.clone());
            }
            if self.tree.is_some() && ui.button("Disks").clicked() {
                self.scan = None;
                self.tree = None;
                self.disks = util::list_disks();
            }
            if let Some(p) = pick {
                self.start_scan(p);
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(RichText::new(format!("v{}", crate::VERSION)).weak());
                ui.add_space(6.0);
                ui.add(egui::Slider::new(&mut self.min_px, 2.0..=30.0).show_value(false).logarithmic(true))
                    .on_hover_text("How small a block can get before it is grouped");
                ui.label("Detail");
            });
        });

        if let Some(tree) = &self.tree {
            let mut new_view = None;
            let mut nav = None;
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                let back = ui.add_enabled(!self.back.is_empty(), egui::Button::new("<"));
                if back.on_hover_text(BACK_HINT).clicked() {
                    nav = Some(Nav::Back);
                }
                let fwd = ui.add_enabled(!self.forward.is_empty(), egui::Button::new(">"));
                if fwd.on_hover_text(FORWARD_HINT).clicked() {
                    nav = Some(Nav::Forward);
                }
                ui.add_space(4.0);
                let up = ui.add_enabled(self.view != 0, egui::Button::new("Up"));
                if up.clicked() {
                    new_view = Some(tree.nodes[self.view as usize].parent);
                }
                ui.add_space(6.0);
                let chain = tree.ancestry(self.view);
                for (i, &id) in chain.iter().enumerate() {
                    if i > 0 {
                        ui.label(RichText::new("/").weak());
                    }
                    let name = if id == 0 {
                        tree.root_path.to_string_lossy().into_owned()
                    } else {
                        tree.nodes[id as usize].name.to_string()
                    };
                    let last = i + 1 == chain.len();
                    let txt = if last {
                        RichText::new(name).strong().color(ACCENT)
                    } else {
                        RichText::new(name)
                    };
                    if ui.add(egui::Button::new(txt).frame(false)).clicked() {
                        new_view = Some(id);
                    }
                }
            });
            match nav {
                Some(Nav::Back) => self.go_back(),
                Some(Nav::Forward) => self.go_forward(),
                None => {}
            }
            if let Some(v) = new_view {
                self.open(v);
            }
        }
        ui.add_space(4.0);
    }

    fn status_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if let Some(tree) = &self.tree {
                let root = &tree.nodes[0];
                if self.scan.is_some() {
                    ui.spinner();
                    let secs = self.started.elapsed().as_secs_f32();
                    ui.label(format!(
                        "Scanning   {} files   {} folders   {}   {:.1} s   {} files/s",
                        fmt_count(root.files as u64),
                        fmt_count(tree.dirs),
                        fmt_size(root.size),
                        secs,
                        fmt_count((root.files as f32 / secs.max(0.001)) as u64)
                    ));
                } else {
                    ui.label(format!(
                        "Done in {:.2} s   {} files   {} folders   {}",
                        self.elapsed.as_secs_f32(),
                        fmt_count(tree.total_files() as u64),
                        fmt_count(tree.dirs),
                        fmt_size(root.size)
                    ));
                }
                let bad = tree.unreadable.len();
                if bad > 0 {
                    let txt = if bad == 1 {
                        "1 folder could not be read".to_string()
                    } else {
                        format!("{} folders could not be read", fmt_count(bad as u64))
                    };
                    if ui.link(txt).on_hover_text("Show the list").clicked() {
                        self.show_unreadable = !self.show_unreadable;
                    }
                }
                if self.scan.is_some() {
                    let at = tree.path(tree.last_dir);
                    ui.add(egui::Label::new(RichText::new(at.to_string_lossy()).weak()).truncate());
                }
            } else if let Some(e) = &self.error {
                ui.colored_label(Color32::LIGHT_RED, e);
            }
            if self.scan.is_none() {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(RichText::new("Click: open folder   Right click: menu   Backspace: up").weak());
                });
            }
        });
    }

    fn unreadable_window(&mut self, ctx: &egui::Context) {
        let Some(tree) = &self.tree else { return };
        if tree.unreadable.is_empty() {
            return;
        }
        let mut open = self.show_unreadable;
        egui::Window::new("Folders that could not be read")
            .open(&mut open)
            .default_size([520.0, 360.0])
            .show(ctx, |ui| {
                ui.label("These folders are missing from the map, so the sizes above them are too small.");
                if cfg!(target_os = "macos") && util::needs_full_disk_access(&tree.unreadable) {
                    ui.add_space(4.0);
                    ui.label(
                        "macOS hides some folders in your home folder from apps without Full Disk Access. \
                         Add chonk in System Settings > Privacy & Security > Full Disk Access, then rescan.",
                    );
                    if ui.button("Open Full Disk Access settings").clicked() {
                        util::open_full_disk_access();
                    }
                }
                ui.add_space(6.0);
                let row_h = 20.0;
                egui::ScrollArea::vertical()
                    .auto_shrink(false)
                    .show_rows(ui, row_h, tree.unreadable.len(), |ui, range| {
                        for p in &tree.unreadable[range] {
                            let txt = p.to_string_lossy();
                            let resp = ui.add(egui::Label::new(RichText::new(&*txt).monospace().size(12.0)).sense(Sense::click()));
                            resp.context_menu(|ui| {
                                if ui.button("Copy path").clicked() {
                                    ui.ctx().copy_text(txt.to_string());
                                    ui.close();
                                }
                            });
                        }
                    });
            });
        self.show_unreadable = open;
    }

    fn home(&mut self, ui: &mut egui::Ui) {
        let mut pick = None;
        ui.vertical_centered(|ui| {
            ui.add_space(40.0);
            ui.label(RichText::new("Pick a disk to scan").size(26.0).strong());
            ui.label(RichText::new("The map fills in live while the scan runs.").weak());
            ui.add_space(20.0);
            if let Some(e) = &self.error {
                ui.colored_label(Color32::LIGHT_RED, e);
                ui.add_space(10.0);
            }
        });
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.vertical_centered(|ui| {
                for d in &self.disks {
                    if disk_card(ui, d).clicked() {
                        pick = Some(d.mount.clone());
                    }
                    ui.add_space(8.0);
                }
                if ui.button("Refresh list").clicked() {
                    self.disks = util::list_disks();
                }
            });
        });
        if let Some(p) = pick {
            self.start_scan(p);
        }
    }

    fn relayout_if_needed(&mut self, rect: Rect) {
        let Some(tree) = &self.tree else { return };
        let key = (self.view, rect, self.min_px.to_bits());
        let stale = tree.version != self.layout_version;
        let throttle = if self.scan.is_some() { 120 } else { 0 };
        if self.layout_key != Some(key) || (stale && self.last_layout.elapsed() >= Duration::from_millis(throttle)) {
            treemap::layout(tree, self.view, rect, self.min_px, &mut self.tiles);
            self.list = tree.sorted_children(self.view);
            self.layout_key = Some(key);
            self.layout_version = tree.version;
            self.last_layout = Instant::now();
        }
    }

    fn side_list(&mut self, ui: &mut egui::Ui) {
        let Some(tree) = &self.tree else { return };
        let view = &tree.nodes[self.view as usize];
        ui.add_space(6.0);
        let title = if self.view == 0 {
            tree.root_path.to_string_lossy()
        } else {
            view.name.as_ref().into()
        };
        ui.label(RichText::new(format!("Biggest in {title}")).strong());
        ui.label(RichText::new(format!("{}   {} files", fmt_size(view.size), fmt_count(view.files as u64))).weak());
        ui.add_space(4.0);

        let total = view.size.max(1) as f32;
        let mut hover = NONE;
        let mut open = None;
        let row_h = 24.0;
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show_rows(ui, row_h, self.list.len(), |ui, range| {
                for &id in &self.list[range] {
                    let n = &tree.nodes[id as usize];
                    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), row_h - 2.0), Sense::click());
                    let p = ui.painter();
                    let frac = n.size as f32 / total;
                    let bar = Rect::from_min_size(r.min, vec2(r.width() * frac, r.height()));
                    let c = if n.is_dir {
                        treemap::dir_color(1)
                    } else {
                        treemap::file_color(&n.name)
                    };
                    p.rect_filled(r, 3.0, Color32::from_gray(if resp.hovered() { 48 } else { 34 }));
                    p.rect_filled(bar, 3.0, c.linear_multiply(0.35));
                    let clip = p.with_clip_rect(r.shrink2(vec2(80.0, 0.0)).with_min_x(r.min.x));
                    let name = if n.is_dir { format!("{}/", n.name) } else { n.name.to_string() };
                    clip.text(
                        pos2(r.min.x + 8.0, r.center().y),
                        Align2::LEFT_CENTER,
                        name,
                        FontId::proportional(13.0),
                        Color32::from_gray(225),
                    );
                    p.text(
                        pos2(r.max.x - 8.0, r.center().y),
                        Align2::RIGHT_CENTER,
                        fmt_size(n.size),
                        FontId::monospace(12.0),
                        Color32::from_gray(180),
                    );
                    if resp.hovered() {
                        hover = id;
                    }
                    if resp.clicked() && n.is_dir {
                        open = Some(id);
                    }
                    if resp.secondary_clicked() {
                        self.menu_target = id;
                    }
                    let target = self.menu_target;
                    resp.context_menu(|ui| {
                        if let Some(v) = item_menu(ui, tree, target) {
                            open = Some(v);
                        }
                    });
                }
            });
        self.list_hover = hover;
        if let Some(v) = open {
            self.open(v);
        }
    }

    fn map(&mut self, ui: &mut egui::Ui) {
        let (rect, resp) = ui.allocate_exact_size(ui.available_size(), Sense::click());
        self.relayout_if_needed(rect);
        let Some(tree) = &self.tree else { return };

        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, BG);
        if self.tiles.is_empty() {
            let msg = if self.scan.is_some() {
                "Reading the disk..."
            } else {
                "This folder is empty"
            };
            painter.text(rect.center(), Align2::CENTER_CENTER, msg, FontId::proportional(16.0), Color32::GRAY);
            return;
        }

        let hovered = resp.hover_pos().and_then(|p| treemap::hit(&self.tiles, p));
        treemap::paint(&painter, tree, &self.tiles, hovered, self.list_hover);

        let mut open = None;
        if let Some(i) = hovered {
            let t = self.tiles[i];
            let view_size = tree.nodes[self.view as usize].size.max(1);
            let resp = resp.clone().on_hover_ui_at_pointer(|ui| {
                if t.id == NONE {
                    ui.label(format!("{} small items, grouped", t.rest));
                    ui.label(RichText::new("Raise Detail or open the folder to see them").weak());
                    return;
                }
                let n = &tree.nodes[t.id as usize];
                ui.label(RichText::new(&*n.name).strong());
                ui.label(RichText::new(tree.path(t.id).to_string_lossy()).weak().size(11.0));
                ui.label(format!(
                    "{}   {:.1}% of this view",
                    fmt_size(n.size),
                    n.size as f64 * 100.0 / view_size as f64
                ));
                if n.is_dir {
                    ui.label(format!("{} files", fmt_count(n.files as u64)));
                }
            });
            if resp.clicked() && t.id != NONE {
                let n = &tree.nodes[t.id as usize];
                let target = if n.is_dir { t.id } else { n.parent };
                if target != NONE && target != self.view {
                    open = Some(target);
                }
            }
            if resp.secondary_clicked() {
                self.menu_target = t.id;
            }
        }
        let target = self.menu_target;
        resp.context_menu(|ui| {
            if target == NONE {
                ui.label("Nothing here");
            } else if let Some(v) = item_menu(ui, tree, target) {
                open = Some(v);
            }
        });
        if let Some(v) = open {
            self.open(v);
        }
    }
}

/// Menu for one item. Returns a folder to open in the map, if picked.
fn item_menu(ui: &mut egui::Ui, tree: &Tree, id: u32) -> Option<u32> {
    let n = &tree.nodes[id as usize];
    let path = tree.path(id);
    ui.label(RichText::new(&*n.name).strong());
    ui.separator();
    let mut open = None;
    if n.is_dir && ui.button("Open in map").clicked() {
        open = Some(id);
        ui.close();
    }
    let reveal = if cfg!(target_os = "macos") {
        "Show in Finder"
    } else if cfg!(windows) {
        "Show in Explorer"
    } else {
        "Open in file manager"
    };
    if ui.button(reveal).clicked() {
        util::reveal(&path);
        ui.close();
    }
    if ui.button("Copy path").clicked() {
        ui.ctx().copy_text(path.to_string_lossy().into_owned());
        ui.close();
    }
    open
}

fn disk_card(ui: &mut egui::Ui, d: &Disk) -> egui::Response {
    let w = 460.0_f32.min(ui.available_width() - 20.0);
    let (r, resp) = ui.allocate_exact_size(vec2(w, 74.0), Sense::click());
    let p = ui.painter();
    let hov = resp.hovered();
    p.rect(
        r,
        CornerRadius::same(8),
        Color32::from_gray(if hov { 44 } else { 34 }),
        Stroke::new(1.0, if hov { ACCENT } else { Color32::from_gray(60) }),
        StrokeKind::Inside,
    );
    let title = if d.name.is_empty() {
        d.mount.to_string_lossy().into_owned()
    } else {
        format!("{}   ({})", d.name, d.mount.display())
    };
    p.text(
        r.min + vec2(14.0, 12.0),
        Align2::LEFT_TOP,
        title,
        FontId::proportional(15.0),
        Color32::WHITE,
    );
    let used = d.total.saturating_sub(d.free);
    p.text(
        pos2(r.max.x - 14.0, r.min.y + 13.0),
        Align2::RIGHT_TOP,
        format!("{} free of {}", fmt_size(d.free), fmt_size(d.total)),
        FontId::proportional(12.5),
        Color32::from_gray(170),
    );
    let bar = Rect::from_min_max(pos2(r.min.x + 14.0, r.max.y - 24.0), pos2(r.max.x - 14.0, r.max.y - 14.0));
    p.rect_filled(bar, 4.0, Color32::from_gray(60));
    let frac = used as f32 / d.total.max(1) as f32;
    let fill = if frac > 0.9 { Color32::from_rgb(214, 92, 100) } else { ACCENT };
    p.rect_filled(Rect::from_min_size(bar.min, vec2(bar.width() * frac, bar.height())), 4.0, fill);
    if hov {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.pump(&ctx);
        self.handle_drop(&ctx);

        if self.tree.is_some() {
            let keys = !ctx.egui_wants_keyboard_input();
            let (up, back, forward) = ctx.input(|i| {
                let m = i.modifiers;
                let up = keys && (i.key_pressed(Key::Backspace) || i.key_pressed(Key::Escape));
                let back = i.pointer.button_clicked(PointerButton::Extra1)
                    || keys && ((m.alt && i.key_pressed(Key::ArrowLeft)) || (m.command && i.key_pressed(Key::OpenBracket)));
                let forward = i.pointer.button_clicked(PointerButton::Extra2)
                    || keys && ((m.alt && i.key_pressed(Key::ArrowRight)) || (m.command && i.key_pressed(Key::CloseBracket)));
                (up, back, forward)
            });
            if up {
                self.go_up();
            }
            if back {
                self.go_back();
            }
            if forward {
                self.go_forward();
            }
        }

        egui::Panel::top("top").show(ui, |ui| self.top_bar(ui));
        self.unreadable_window(&ctx);
        egui::Panel::bottom("status").show(ui, |ui| {
            ui.add_space(3.0);
            self.status_bar(ui);
            ui.add_space(1.0);
        });

        if self.tree.is_none() {
            egui::CentralPanel::default().show(ui, |ui| self.home(ui));
            return;
        }
        egui::Panel::right("list")
            .resizable(true)
            .default_size(320.0)
            .min_size(200.0)
            .show(ui, |ui| self.side_list(ui));
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(BG).inner_margin(4))
            .show(ui, |ui| self.map(ui));
    }
}
