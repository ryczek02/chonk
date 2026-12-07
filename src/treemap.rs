//! Squarified, nested treemap: layout and painting.

use crate::tree::{NONE, Tree};
use crate::util::fmt_size;
use eframe::egui::{Align2, Color32, FontId, Mesh, Painter, Pos2, Rect, Stroke, StrokeKind, pos2};
use eframe::epaint::{Hsva, WHITE_UV};

pub const HEADER: f32 = 17.0;
const MAX_TILES: usize = 40_000;

#[derive(Clone, Copy)]
pub struct Tile {
    /// Node id, or `NONE` for a block of many small items.
    pub id: u32,
    pub rect: Rect,
    pub depth: u16,
    /// Has room for children (and a header).
    pub open: bool,
    /// For a `NONE` tile: how many items it stands for.
    pub rest: u32,
}

pub fn layout(tree: &Tree, root: u32, rect: Rect, min_px: f32, out: &mut Vec<Tile>) {
    out.clear();
    if tree.nodes[root as usize].size == 0 {
        return;
    }
    place(tree, root, rect, 0, min_px, out);
}

fn place(tree: &Tree, id: u32, rect: Rect, depth: u16, min_px: f32, out: &mut Vec<Tile>) {
    let node = &tree.nodes[id as usize];
    let open = node.is_dir && node.count > 0 && rect.width() > 24.0 && rect.height() > HEADER + 10.0;
    out.push(Tile {
        id,
        rect,
        depth,
        open,
        rest: 0,
    });
    if !open || out.len() > MAX_TILES {
        return;
    }

    let inner = Rect::from_min_max(
        pos2(rect.min.x + 2.0, rect.min.y + HEADER),
        pos2(rect.max.x - 2.0, rect.max.y - 2.0),
    );
    let area = (inner.width() * inner.height()) as f64;
    if area < 4.0 {
        return;
    }
    let scale = area / node.size as f64;
    let min_area = (min_px * min_px) as f64;

    let kids = tree.sorted_children(id);
    let mut items: Vec<(u32, f64)> = Vec::with_capacity(kids.len().min(4096));
    let mut rest_area = 0.0;
    let mut rest = 0u32;
    for &c in &kids {
        let a = tree.nodes[c as usize].size as f64 * scale;
        if a >= min_area {
            items.push((c, a));
        } else {
            rest_area += a;
            rest += 1;
        }
    }
    if rest_area >= min_area {
        items.push((NONE, rest_area));
    }

    let mut rects = Vec::with_capacity(items.len());
    squarify(&items, inner, &mut rects);

    for (&(cid, _), r) in items.iter().zip(rects) {
        if cid == NONE {
            out.push(Tile {
                id: NONE,
                rect: r,
                depth: depth + 1,
                open: false,
                rest,
            });
        } else {
            place(tree, cid, r, depth + 1, min_px, out);
        }
    }
}

/// Classic squarified layout (Bruls, Huizing, van Wijk). `items` must be
/// sorted biggest first; their areas must add up to the area of `r`.
fn squarify(items: &[(u32, f64)], mut r: Rect, out: &mut Vec<Rect>) {
    let mut i = 0;
    while i < items.len() {
        let w = r.width() as f64;
        let h = r.height() as f64;
        let short = w.min(h).max(1e-6);

        let mut j = i;
        let mut sum = 0.0;
        let mut best = f64::INFINITY;
        while j < items.len() {
            let s = sum + items[j].1;
            let big = items[i].1;
            let small = items[j].1;
            let worst = (short * short * big / (s * s)).max(s * s / (short * short * small));
            if j > i && worst > best {
                break;
            }
            best = worst;
            sum = s;
            j += 1;
        }

        let thick = (sum / short) as f32;
        if w >= h {
            let mut y = r.min.y;
            for it in &items[i..j] {
                let hh = (it.1 / thick as f64) as f32;
                out.push(Rect::from_min_max(pos2(r.min.x, y), pos2(r.min.x + thick, y + hh)));
                y += hh;
            }
            r.min.x += thick;
        } else {
            let mut x = r.min.x;
            for it in &items[i..j] {
                let ww = (it.1 / thick as f64) as f32;
                out.push(Rect::from_min_max(pos2(x, r.min.y), pos2(x + ww, r.min.y + thick)));
                x += ww;
            }
            r.min.y += thick;
        }
        i = j;
    }
}

pub fn dir_color(depth: u16) -> Color32 {
    let h = (0.60 + depth as f32 * 0.083).fract();
    Hsva::new(h, 0.55, 0.62, 1.0).into()
}

pub fn file_color(name: &str) -> Color32 {
    let ext = name.rsplit_once('.').map(|(_, e)| e).unwrap_or("");
    let mut hash: u32 = 2166136261;
    for b in ext.bytes() {
        hash = (hash ^ b.to_ascii_lowercase() as u32).wrapping_mul(16777619);
    }
    let h = (hash % 360) as f32 / 360.0;
    Hsva::new(h, 0.28, 0.80, 1.0).into()
}

/// Black or white, whichever reads better on `c`.
fn text_on(c: Color32) -> Color32 {
    let l = 0.299 * c.r() as f32 + 0.587 * c.g() as f32 + 0.114 * c.b() as f32;
    if l > 150.0 { Color32::from_gray(20) } else { Color32::WHITE }
}

fn shade(c: Color32, f: f32) -> Color32 {
    let m = |v: u8| ((v as f32 * f).clamp(0.0, 255.0)) as u8;
    Color32::from_rgb(m(c.r()), m(c.g()), m(c.b()))
}

/// A rect lit from the top left, darker to the bottom right.
fn cushion(mesh: &mut Mesh, r: Rect, c: Color32) {
    let base = mesh.vertices.len() as u32;
    let v = |mesh: &mut Mesh, p: Pos2, col: Color32| {
        mesh.vertices.push(eframe::epaint::Vertex {
            pos: p,
            uv: WHITE_UV,
            color: col,
        });
    };
    v(mesh, r.left_top(), shade(c, 1.22));
    v(mesh, r.right_top(), shade(c, 1.0));
    v(mesh, r.right_bottom(), shade(c, 0.72));
    v(mesh, r.left_bottom(), shade(c, 0.95));
    mesh.add_triangle(base, base + 1, base + 2);
    mesh.add_triangle(base, base + 2, base + 3);
}

pub fn paint(p: &Painter, tree: &Tree, tiles: &[Tile], hovered: Option<usize>, mark: u32) {
    let mut mesh = Mesh::default();
    mesh.reserve_vertices(tiles.len() * 4);
    mesh.reserve_triangles(tiles.len() * 2);

    for t in tiles {
        let r = t.rect.shrink(0.5);
        if r.width() < 1.0 || r.height() < 1.0 {
            continue;
        }
        if t.id == NONE {
            cushion(&mut mesh, r, Color32::from_gray(70));
            continue;
        }
        let n = &tree.nodes[t.id as usize];
        if n.is_dir {
            let c = dir_color(t.depth);
            if t.open {
                cushion(&mut mesh, r, shade(c, 0.45));
                let head = Rect::from_min_max(r.min, pos2(r.max.x, r.min.y + HEADER - 1.0));
                cushion(&mut mesh, head, c);
            } else {
                cushion(&mut mesh, r, c);
            }
        } else {
            cushion(&mut mesh, r, file_color(&n.name));
        }
    }
    p.add(mesh);

    let font = FontId::proportional(11.5);
    let small = FontId::proportional(10.5);
    for t in tiles {
        let r = t.rect.shrink(0.5);
        if r.width() < 34.0 || r.height() < 13.0 {
            continue;
        }
        let clip = p.with_clip_rect(r.intersect(p.clip_rect()));
        if t.id == NONE {
            clip.text(
                r.center(),
                Align2::CENTER_CENTER,
                format!("{} small items", t.rest),
                small.clone(),
                Color32::from_gray(190),
            );
            continue;
        }
        let n = &tree.nodes[t.id as usize];
        let label = if t.id == 0 {
            tree.root_path.to_string_lossy().into_owned()
        } else {
            n.name.to_string()
        };
        if n.is_dir {
            let txt = format!("{}   {}", label, fmt_size(n.size));
            clip.text(
                pos2(r.min.x + 4.0, r.min.y + 2.0),
                Align2::LEFT_TOP,
                txt,
                font.clone(),
                text_on(dir_color(t.depth)),
            );
        } else {
            clip.text(
                pos2(r.min.x + 4.0, r.min.y + 2.0),
                Align2::LEFT_TOP,
                label,
                font.clone(),
                Color32::from_gray(15),
            );
            if r.height() > 30.0 {
                clip.text(
                    pos2(r.min.x + 4.0, r.min.y + 16.0),
                    Align2::LEFT_TOP,
                    fmt_size(n.size),
                    small.clone(),
                    Color32::from_gray(45),
                );
            }
        }
    }

    if mark != NONE
        && let Some(t) = tiles.iter().find(|t| t.id == mark)
    {
        p.rect_stroke(
            t.rect.shrink(1.0),
            2.0,
            Stroke::new(2.0, Color32::from_rgb(255, 210, 60)),
            StrokeKind::Inside,
        );
    }
    if let Some(i) = hovered {
        p.rect_stroke(tiles[i].rect, 0.0, Stroke::new(2.0, Color32::WHITE), StrokeKind::Inside);
    }
}

/// Deepest tile under the pointer.
pub fn hit(tiles: &[Tile], pos: Pos2) -> Option<usize> {
    tiles.iter().rposition(|t| t.rect.contains(pos))
}
