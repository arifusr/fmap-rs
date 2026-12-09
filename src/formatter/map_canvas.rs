use crate::model::TreeNode;

pub struct CanvasOptions {
    pub max_label: usize,
    pub level_gap: usize,
    pub row_gap: usize,
    pub ascii: bool,
}

impl Default for CanvasOptions {
    fn default() -> Self {
        Self {
            max_label: 36,
            level_gap: 6,
            row_gap: 2,
            ascii: false,
        }
    }
}

#[derive(Clone, Debug)]
pub struct CanvasNodeInfo {
    pub id: String,
    pub text: String,
    pub depth: usize,
    pub label: String,
    pub has_children: bool,
    pub folded: bool,
    pub marker: String,
    pub width: usize,
    pub x: usize,
    pub y: usize,
    pub parent_idx: Option<usize>,
    pub arrow_links: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct CanvasData {
    pub nodes: Vec<CanvasNodeInfo>,
    pub width: usize,
    pub height: usize,
    pub grid: Vec<Vec<char>>,
    /// Menandai sel grid yang ditempati garis arrow link (bukan edge pohon),
    /// supaya TUI bisa mewarnainya berbeda tanpa mengganggu label node.
    pub arrow_mask: Vec<Vec<bool>>,
    pub ascii: bool,
}

impl CanvasData {
    pub fn to_string(&self) -> String {
        self.grid
            .iter()
            .map(|row| row.iter().collect::<String>().trim_end().to_string())
            .collect::<Vec<_>>()
            .join("\n")
    }
}

/// Node positions and canvas dimensions without the (potentially huge) character
/// grid. The graphical renderer and the viewport painter only need this.
#[derive(Clone, Debug)]
pub struct CanvasLayout {
    pub nodes: Vec<CanvasNodeInfo>,
    pub width: usize,
    pub height: usize,
    pub ascii: bool,
}

/// A lazily painted window into a [`CanvasLayout`]. Only the requested viewport
/// is allocated; coordinates are stored relative to `origin_x`/`origin_y`.
#[derive(Clone, Debug)]
pub struct CanvasViewport {
    pub origin_x: usize,
    pub origin_y: usize,
    pub width: usize,
    pub height: usize,
    pub grid: Vec<Vec<char>>,
    pub arrow_mask: Vec<Vec<bool>>,
}

pub fn render_canvas(root: &TreeNode, options: &CanvasOptions) -> String {
    let data = compute_canvas(root, options);
    data.to_string()
}

/// Build the child-index adjacency list once so layout and drawing passes do not
/// have to scan every node to find each parent's children (which is O(n^2)).
pub fn child_lists(nodes: &[CanvasNodeInfo]) -> Vec<Vec<usize>> {
    let mut children = vec![Vec::new(); nodes.len()];
    for (idx, node) in nodes.iter().enumerate() {
        if let Some(parent) = node.parent_idx {
            if parent < children.len() {
                children[parent].push(idx);
            }
        }
    }
    children
}

pub fn compute_layout(root: &TreeNode, options: &CanvasOptions) -> CanvasLayout {
    let mut layout_nodes: Vec<CanvasNodeInfo> = Vec::new();
    let mut max_depth = 0;

    fn collect(
        n: &TreeNode,
        depth: usize,
        parent_idx: Option<usize>,
        max_depth: &mut usize,
        options: &CanvasOptions,
        list: &mut Vec<CanvasNodeInfo>,
    ) {
        if depth > *max_depth {
            *max_depth = depth;
        }

        let label = truncate_label(&n.text, options.max_label);
        let has_children = !n.children.is_empty();
        let marker = if has_children {
            if n.folded {
                if options.ascii {
                    "+".into()
                } else {
                    "▸".into()
                }
            } else if options.ascii {
                "-".into()
            } else {
                "▾".into()
            }
        } else {
            String::new()
        };

        let width = display_width(&label) + 4 + if has_children { 2 } else { 0 };
        let current_idx = list.len();

        list.push(CanvasNodeInfo {
            id: n.id.clone(),
            text: n.text.clone(),
            depth,
            label,
            has_children,
            folded: n.folded,
            marker,
            width,
            x: 0,
            y: 0,
            parent_idx,
            arrow_links: n.arrow_links.clone(),
        });

        if !n.folded {
            for child in &n.children {
                collect(
                    child,
                    depth + 1,
                    Some(current_idx),
                    max_depth,
                    options,
                    list,
                );
            }
        }
    }

    collect(root, 0, None, &mut max_depth, options, &mut layout_nodes);

    if layout_nodes.is_empty() {
        return CanvasLayout {
            nodes: Vec::new(),
            width: 0,
            height: 0,
            ascii: options.ascii,
        };
    }

    // Hitung lebar maksimal per level
    let mut max_width = vec![0; max_depth + 1];
    for ln in &layout_nodes {
        if ln.width > max_width[ln.depth] {
            max_width[ln.depth] = ln.width;
        }
    }

    let mut x_at = vec![0; max_depth + 1];
    for d in 1..=max_depth {
        x_at[d] = x_at[d - 1] + max_width[d - 1] + options.level_gap;
    }

    for ln in &mut layout_nodes {
        ln.x = x_at[ln.depth];
    }

    // Hitung posisi Y daun dan pusatkan induk
    let children = child_lists(&layout_nodes);
    let mut next_row = 0;
    assign_y(
        0,
        &mut layout_nodes,
        &children,
        options.row_gap,
        &mut next_row,
    );

    let min_y = layout_nodes.iter().map(|n| n.y).min().unwrap_or(0);
    for ln in &mut layout_nodes {
        ln.y -= min_y;
    }

    let total_width = x_at[max_depth] + max_width[max_depth] + 4;
    let total_height = layout_nodes.iter().map(|n| n.y).max().unwrap_or(0) + 1;

    CanvasLayout {
        nodes: layout_nodes,
        width: total_width,
        height: total_height,
        ascii: options.ascii,
    }
}

pub fn compute_canvas(root: &TreeNode, options: &CanvasOptions) -> CanvasData {
    let layout = compute_layout(root, options);
    let mut grid = vec![vec![' '; layout.width]; layout.height];
    let mut arrow_mask = vec![vec![false; layout.width]; layout.height];

    if layout.width > 0 && layout.height > 0 {
        let mut surface = Surface::new(
            &mut grid,
            &mut arrow_mask,
            0,
            0,
            layout.width,
            layout.height,
        );

        // Gambar edge garis konektor antar induk dan anak
        let children = child_lists(&layout.nodes);
        draw_tree_edges(&mut surface, &layout.nodes, &children, layout.ascii);

        // Gambar arrow link antar-node (bukan edge pohon). Digambar sebelum label
        // agar kotak/label node tetap utuh dan menutupi garis yang melewatinya.
        draw_arrow_links(&mut surface, &layout.nodes, layout.ascii);

        // Gambar label node [ Text ▾ ]
        draw_node_labels(&mut surface, &layout.nodes);
    }

    CanvasData {
        nodes: layout.nodes,
        width: layout.width,
        height: layout.height,
        grid,
        arrow_mask,
        ascii: layout.ascii,
    }
}

/// Paint only the requested window of a layout. The returned grid is
/// `width` × `height` (viewport-sized), not canvas-sized, so memory and paint
/// work stay bounded by what the terminal can actually show.
pub fn compute_viewport(
    layout: &CanvasLayout,
    pan_x: usize,
    pan_y: usize,
    width: usize,
    height: usize,
) -> CanvasViewport {
    let mut grid = vec![vec![' '; width]; height];
    let mut arrow_mask = vec![vec![false; width]; height];

    if width > 0 && height > 0 && !layout.nodes.is_empty() {
        let mut surface = Surface::new(&mut grid, &mut arrow_mask, pan_x, pan_y, width, height);
        let children = child_lists(&layout.nodes);
        draw_tree_edges(&mut surface, &layout.nodes, &children, layout.ascii);
        draw_arrow_links(&mut surface, &layout.nodes, layout.ascii);
        draw_node_labels(&mut surface, &layout.nodes);
    }

    CanvasViewport {
        origin_x: pan_x,
        origin_y: pan_y,
        width,
        height,
        grid,
        arrow_mask,
    }
}

pub fn find_canvas_neighbor(
    nodes: &[CanvasNodeInfo],
    current_idx: usize,
    dx: isize,
    dy: isize,
) -> Option<usize> {
    if current_idx >= nodes.len() {
        return None;
    }
    let from = &nodes[current_idx];

    // 1. Horizontal Left
    if dx < 0 {
        if let Some(pidx) = from.parent_idx {
            return Some(pidx);
        }
        let mut best = None;
        let mut best_score = usize::MAX;
        for (i, n) in nodes.iter().enumerate() {
            if i == current_idx || n.x >= from.x {
                continue;
            }
            let dx_val = from.x - n.x;
            let dy_val = (from.y as isize - n.y as isize).unsigned_abs();
            let score = dx_val * 2 + dy_val;
            if score < best_score {
                best_score = score;
                best = Some(i);
            }
        }
        return best;
    }

    // 2. Horizontal Right
    if dx > 0 {
        let mut best_child = None;
        let mut best_child_dist = usize::MAX;
        for (i, n) in nodes.iter().enumerate() {
            if n.parent_idx == Some(current_idx) {
                let dist = (from.y as isize - n.y as isize).unsigned_abs();
                if dist < best_child_dist {
                    best_child_dist = dist;
                    best_child = Some(i);
                }
            }
        }
        if let Some(child_idx) = best_child {
            return Some(child_idx);
        }

        let mut best = None;
        let mut best_score = usize::MAX;
        for (i, n) in nodes.iter().enumerate() {
            if i == current_idx || n.x <= from.x {
                continue;
            }
            let dx_val = n.x - from.x;
            let dy_val = (from.y as isize - n.y as isize).unsigned_abs();
            let score = dx_val * 2 + dy_val;
            if score < best_score {
                best_score = score;
                best = Some(i);
            }
        }
        return best;
    }

    // 3. Vertical Up / Down
    if dy != 0 {
        let is_down = dy > 0;
        let mut same_col_best = None;
        let mut same_col_min_dy = usize::MAX;
        for (i, n) in nodes.iter().enumerate() {
            if i == current_idx || n.depth != from.depth {
                continue;
            }
            let diff_y = if is_down {
                n.y as isize - from.y as isize
            } else {
                from.y as isize - n.y as isize
            };
            if diff_y > 0 && (diff_y as usize) < same_col_min_dy {
                same_col_min_dy = diff_y as usize;
                same_col_best = Some(i);
            }
        }
        if let Some(sc) = same_col_best {
            return Some(sc);
        }

        let mut cross_best = None;
        let mut cross_best_score = usize::MAX;
        for (i, n) in nodes.iter().enumerate() {
            if i == current_idx {
                continue;
            }
            let diff_y = if is_down {
                n.y as isize - from.y as isize
            } else {
                from.y as isize - n.y as isize
            };
            if diff_y <= 0 {
                continue;
            }
            let col_diff = (from.depth as isize - n.depth as isize).unsigned_abs();
            let score = (diff_y as usize) + col_diff * 20;
            if score < cross_best_score {
                cross_best_score = score;
                cross_best = Some(i);
            }
        }
        return cross_best;
    }

    None
}

fn assign_y(
    idx: usize,
    nodes: &mut [CanvasNodeInfo],
    children: &[Vec<usize>],
    row_gap: usize,
    next_row: &mut usize,
) {
    let child_indices = &children[idx];

    if child_indices.is_empty() {
        nodes[idx].y = *next_row;
        *next_row += row_gap;
    } else {
        for &cidx in child_indices {
            assign_y(cidx, nodes, children, row_gap, next_row);
        }
        let k = child_indices.len();
        nodes[idx].y = if k % 2 == 1 {
            nodes[child_indices[(k - 1) / 2]].y
        } else {
            (nodes[child_indices[k / 2 - 1]].y + nodes[child_indices[k / 2]].y) / 2
        };
    }
}

/// A clipped drawing surface. Coordinates are absolute canvas coordinates;
/// only cells inside the current viewport are actually written.
struct Surface<'a> {
    grid: &'a mut [Vec<char>],
    mask: &'a mut [Vec<bool>],
    origin_x: usize,
    origin_y: usize,
    width: usize,
    height: usize,
}

impl<'a> Surface<'a> {
    fn new(
        grid: &'a mut [Vec<char>],
        mask: &'a mut [Vec<bool>],
        origin_x: usize,
        origin_y: usize,
        width: usize,
        height: usize,
    ) -> Self {
        debug_assert_eq!(grid.len(), height);
        debug_assert_eq!(mask.len(), height);
        Self {
            grid,
            mask,
            origin_x,
            origin_y,
            width,
            height,
        }
    }

    fn local(&self, x: usize, y: usize) -> Option<(usize, usize)> {
        if x < self.origin_x || y < self.origin_y {
            return None;
        }
        let gx = x - self.origin_x;
        let gy = y - self.origin_y;
        if gx >= self.width || gy >= self.height {
            return None;
        }
        if gy >= self.grid.len() || gx >= self.grid[gy].len() {
            return None;
        }
        Some((gx, gy))
    }

    /// Inclusive bounding-box intersection test against the viewport.
    fn intersects(&self, min_x: usize, min_y: usize, max_x: usize, max_y: usize) -> bool {
        if self.width == 0 || self.height == 0 {
            return false;
        }
        let right = self.origin_x.saturating_add(self.width).saturating_sub(1);
        let bottom = self.origin_y.saturating_add(self.height).saturating_sub(1);
        min_x <= right && max_x >= self.origin_x && min_y <= bottom && max_y >= self.origin_y
    }

    fn set(&mut self, x: usize, y: usize, ch: char) {
        if let Some((gx, gy)) = self.local(x, y) {
            self.grid[gy][gx] = ch;
        }
    }

    fn set_arrow(&mut self, x: usize, y: usize, ch: char) {
        if let Some((gx, gy)) = self.local(x, y) {
            self.grid[gy][gx] = ch;
            self.mask[gy][gx] = true;
        }
    }

    fn fill_h(&mut self, y: usize, a: usize, b: usize, ch: char) {
        self.fill_h_impl(y, a, b, ch, false);
    }

    fn fill_v(&mut self, x: usize, a: usize, b: usize, ch: char) {
        self.fill_v_impl(x, a, b, ch, false);
    }

    fn fill_h_arrow(&mut self, y: usize, a: usize, b: usize, ch: char) {
        self.fill_h_impl(y, a, b, ch, true);
    }

    fn fill_v_arrow(&mut self, x: usize, a: usize, b: usize, ch: char) {
        self.fill_v_impl(x, a, b, ch, true);
    }

    fn fill_h_impl(&mut self, y: usize, a: usize, b: usize, ch: char, arrow: bool) {
        if self.width == 0 || self.height == 0 {
            return;
        }
        let top = self.origin_y;
        let bottom = self.origin_y.saturating_add(self.height).saturating_sub(1);
        if y < top || y > bottom {
            return;
        }
        let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
        let left = self.origin_x;
        let right = self.origin_x.saturating_add(self.width).saturating_sub(1);
        let start = lo.max(left);
        let end = hi.min(right);
        if start > end {
            return;
        }
        for x in start..=end {
            if arrow {
                self.set_arrow(x, y, ch);
            } else {
                self.set(x, y, ch);
            }
        }
    }

    fn fill_v_impl(&mut self, x: usize, a: usize, b: usize, ch: char, arrow: bool) {
        if self.width == 0 || self.height == 0 {
            return;
        }
        let left = self.origin_x;
        let right = self.origin_x.saturating_add(self.width).saturating_sub(1);
        if x < left || x > right {
            return;
        }
        let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
        let top = self.origin_y;
        let bottom = self.origin_y.saturating_add(self.height).saturating_sub(1);
        let start = lo.max(top);
        let end = hi.min(bottom);
        if start > end {
            return;
        }
        for y in start..=end {
            if arrow {
                self.set_arrow(x, y, ch);
            } else {
                self.set(x, y, ch);
            }
        }
    }

    fn put_str(&mut self, x: usize, y: usize, s: &str) {
        for (i, ch) in s.chars().enumerate() {
            if let Some((gx, gy)) = self.local(x.saturating_add(i), y) {
                self.grid[gy][gx] = ch;
                // Label menimpa arrow, jadi bersihkan mask pada sel yang tertutup.
                self.mask[gy][gx] = false;
            }
        }
    }
}

/// Gambar seluruh garis penghubung pohon sekaligus untuk setiap induk.
///
/// Tiap induk dihubungkan ke "trunk" vertikal di `mid_x` lewat garis horizontal
/// pendek, lalu trunk bercabang ke masing-masing anak. Karakter persimpangan
/// dihitung dari arah yang benar-benar terpakai agar tidak ada garis yang
/// menggantung tanpa sambungan (mis. `┴` tanpa garis horizontal ke induk).
fn draw_tree_edges(
    surface: &mut Surface,
    nodes: &[CanvasNodeInfo],
    children_map: &[Vec<usize>],
    ascii: bool,
) {
    let h = if ascii { '-' } else { '─' };
    let v = if ascii { '|' } else { '│' };

    for (pidx, parent) in nodes.iter().enumerate() {
        let children = &children_map[pidx];
        if children.is_empty() {
            continue;
        }

        let px = parent.x + parent.width;
        let py = parent.y;
        let min_cx = children.iter().map(|&ci| nodes[ci].x).min().unwrap_or(px);
        let max_cx = children.iter().map(|&ci| nodes[ci].x).max().unwrap_or(px);

        // Semua anak sejajar dengan induk (umumnya anak tunggal): garis lurus.
        if children.iter().all(|&ci| nodes[ci].y == py) {
            if !surface.intersects(px.min(min_cx), py, px.max(max_cx), py) {
                continue;
            }
            for &ci in children {
                let cx = nodes[ci].x;
                if cx > px {
                    surface.fill_h(py, px, cx.saturating_sub(1), h);
                }
            }
            continue;
        }

        let mid_x = px + 2;
        let top = children.iter().map(|&ci| nodes[ci].y).min().unwrap_or(py);
        let bottom = children.iter().map(|&ci| nodes[ci].y).max().unwrap_or(py);
        if !surface.intersects(
            px.min(mid_x).min(min_cx),
            top,
            px.max(mid_x).max(max_cx),
            bottom,
        ) {
            continue;
        }

        // Garis horizontal dari kotak induk menuju trunk.
        if mid_x > px {
            surface.fill_h(py, px, mid_x.saturating_sub(1), h);
        }

        // Trunk vertikal dari anak teratas sampai anak terbawah.
        surface.fill_v(mid_x, top, bottom, v);

        // Garis horizontal dari trunk menuju tiap anak.
        for &ci in children {
            let cy = nodes[ci].y;
            let cx = nodes[ci].x;
            if cx > mid_x.saturating_add(1) {
                surface.fill_h(cy, mid_x.saturating_add(1), cx.saturating_sub(1), h);
            }
        }

        // Pasang karakter persimpangan setelah semua arah diketahui.
        let child_rows: std::collections::HashSet<usize> =
            children.iter().map(|&ci| nodes[ci].y).collect();
        let mut rows: Vec<usize> = child_rows.iter().copied().collect();
        rows.push(py);
        rows.sort_unstable();
        rows.dedup();
        for r in rows {
            let up = r > top;
            let down = r < bottom;
            let left = r == py;
            let right = child_rows.contains(&r);
            let ch = junction_char(up, down, left, right, ascii);
            surface.set(mid_x, r, ch);
        }
    }
}

/// Pilih karakter box-drawing sesuai arah garis yang aktif pada satu sel.
fn junction_char(up: bool, down: bool, left: bool, right: bool, ascii: bool) -> char {
    if ascii {
        return match (left || right, up || down) {
            (true, true) => '+',
            (true, false) => '-',
            (false, true) => '|',
            (false, false) => ' ',
        };
    }
    match (up, down, left, right) {
        (true, true, true, true) => '┼',
        (true, true, true, false) => '┤',
        (true, true, false, true) => '├',
        (true, true, false, false) => '│',
        (true, false, true, true) => '┴',
        (true, false, true, false) => '┘',
        (true, false, false, true) => '└',
        (true, false, false, false) => '│',
        (false, true, true, true) => '┬',
        (false, true, true, false) => '┐',
        (false, true, false, true) => '┌',
        (false, true, false, false) => '│',
        (false, false, true, true) => '─',
        (false, false, true, false) => '─',
        (false, false, false, true) => '─',
        (false, false, false, false) => ' ',
    }
}

fn draw_arrow_links(surface: &mut Surface, nodes: &[CanvasNodeInfo], ascii: bool) {
    let index: std::collections::HashMap<&str, usize> = nodes
        .iter()
        .enumerate()
        .map(|(i, n)| (n.id.as_str(), i))
        .collect();

    for (src_idx, src) in nodes.iter().enumerate() {
        for target_id in &src.arrow_links {
            let Some(&dst_idx) = index.get(target_id.as_str()) else {
                continue;
            };
            if dst_idx == src_idx {
                continue;
            }
            draw_arrow(surface, src, &nodes[dst_idx], ascii);
        }
    }
}

fn draw_arrow(surface: &mut Surface, src: &CanvasNodeInfo, dst: &CanvasNodeInfo, ascii: bool) {
    let src_right = src.x + src.width;
    let src_left = src.x.saturating_sub(1);
    let dst_left = dst.x.saturating_sub(1);
    let dst_right = dst.x + dst.width;
    let bar = if ascii { '-' } else { '─' };

    if dst.x >= src_right {
        // Target di kanan sumber.
        let exit_x = src_right;
        let enter_x = dst_left;
        if src.y == dst.y {
            surface.fill_h_arrow(src.y, exit_x, enter_x, bar);
            surface.set_arrow(enter_x, dst.y, arrow_head(true, ascii));
        } else {
            let corridor = exit_x + (enter_x.saturating_sub(exit_x) / 2).max(1);
            draw_corridor(surface, src.y, exit_x, corridor, dst.y, enter_x, ascii);
        }
    } else if dst_right <= src.x {
        // Target di kiri sumber.
        let exit_x = src_left;
        let enter_x = dst_right;
        if src.y == dst.y {
            surface.fill_h_arrow(src.y, exit_x, enter_x, bar);
            surface.set_arrow(enter_x, dst.y, arrow_head(false, ascii));
        } else {
            let corridor = enter_x + (exit_x.saturating_sub(enter_x) / 2).max(1);
            draw_corridor(surface, src.y, exit_x, corridor, dst.y, enter_x, ascii);
        }
    } else if src.y != dst.y {
        // Kolom node bertumpuk (umumnya level yang sama): belok lewat kanan.
        let exit_x = src_right;
        let enter_x = dst_right;
        let corridor = exit_x.max(enter_x) + 2;
        draw_corridor(surface, src.y, exit_x, corridor, dst.y, enter_x, ascii);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_corridor(
    surface: &mut Surface,
    sy: usize,
    exit_x: usize,
    corridor_x: usize,
    ty: usize,
    enter_x: usize,
    ascii: bool,
) {
    let bar = if ascii { '-' } else { '─' };
    let vbar = if ascii { '|' } else { '│' };
    let down = ty > sy;
    let first_right = corridor_x >= exit_x;
    let second_right = enter_x > corridor_x;

    surface.fill_h_arrow(sy, exit_x, corridor_x, bar);
    surface.fill_v_arrow(corridor_x, sy, ty, vbar);
    surface.fill_h_arrow(ty, corridor_x, enter_x, bar);

    if corridor_x != exit_x {
        surface.set_arrow(
            corridor_x,
            sy,
            corner_from_horizontal(first_right, down, ascii),
        );
    }
    if enter_x != corridor_x {
        surface.set_arrow(
            corridor_x,
            ty,
            corner_from_vertical(down, second_right, ascii),
        );
    }

    let head = if enter_x == corridor_x {
        if down {
            arrow_head_down(ascii)
        } else {
            arrow_head_up(ascii)
        }
    } else {
        arrow_head(second_right, ascii)
    };
    surface.set_arrow(enter_x, ty, head);
}

fn corner_from_horizontal(horizontal_right: bool, vertical_down: bool, ascii: bool) -> char {
    if ascii {
        return '+';
    }
    match (horizontal_right, vertical_down) {
        (true, true) => '┐',
        (true, false) => '┘',
        (false, true) => '┌',
        (false, false) => '└',
    }
}

fn corner_from_vertical(vertical_from_up: bool, horizontal_right: bool, ascii: bool) -> char {
    if ascii {
        return '+';
    }
    match (vertical_from_up, horizontal_right) {
        (true, true) => '└',
        (true, false) => '┘',
        (false, true) => '┌',
        (false, false) => '┐',
    }
}

fn arrow_head(right: bool, ascii: bool) -> char {
    match (right, ascii) {
        (true, true) => '>',
        (false, true) => '<',
        (true, false) => '▶',
        (false, false) => '◀',
    }
}

fn arrow_head_down(ascii: bool) -> char {
    if ascii {
        'v'
    } else {
        '▼'
    }
}

fn arrow_head_up(ascii: bool) -> char {
    if ascii {
        '^'
    } else {
        '▲'
    }
}

fn draw_node_labels(surface: &mut Surface, nodes: &[CanvasNodeInfo]) {
    for ln in nodes {
        let box_text = if ln.marker.is_empty() {
            format!("[ {} ]", ln.label)
        } else {
            format!("[ {} ] {}", ln.label, ln.marker)
        };
        let len = box_text.chars().count();
        if len == 0
            || !surface.intersects(ln.x, ln.y, ln.x.saturating_add(len.saturating_sub(1)), ln.y)
        {
            continue;
        }
        surface.put_str(ln.x, ln.y, &box_text);
    }
}

fn truncate_label(s: &str, max_len: usize) -> String {
    let t = s.trim().replace('\n', " ");
    if max_len > 0 && t.chars().count() > max_len {
        let truncated: String = t.chars().take(max_len.saturating_sub(1)).collect();
        format!("{}…", truncated)
    } else {
        t
    }
}

fn display_width(s: &str) -> usize {
    s.chars().count()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opts() -> CanvasOptions {
        CanvasOptions {
            max_label: 36,
            level_gap: 6,
            row_gap: 2,
            ascii: false,
        }
    }

    fn sample_tree() -> TreeNode {
        let mut root = TreeNode::new("root", "Root");
        let mut a = TreeNode::new("a", "A");
        a.arrow_links.push("b".to_string());
        root.children.push(a);
        root.children.push(TreeNode::new("b", "B"));
        root
    }

    #[test]
    fn arrow_links_are_drawn_and_masked() {
        let canvas = compute_canvas(&sample_tree(), &opts());
        let text = canvas.to_string();

        assert!(text.contains('◀'), "arrowhead missing:\n{}", text);
        assert!(canvas.arrow_mask.iter().flatten().any(|v| *v));
        assert!(text.contains("[ A ]"));
        assert!(text.contains("[ B ]"));
    }

    #[test]
    fn node_labels_cover_arrow_mask() {
        let canvas = compute_canvas(&sample_tree(), &opts());

        for node in &canvas.nodes {
            for x in node.x..(node.x + node.width) {
                assert!(
                    !canvas.arrow_mask[node.y][x],
                    "arrow mask leaked into label of '{}' at ({}, {})",
                    node.id, x, node.y
                );
            }
        }
    }

    #[test]
    fn ascii_mode_uses_ascii_arrowhead() {
        let mut options = opts();
        options.ascii = true;
        let canvas = compute_canvas(&sample_tree(), &options);
        let text = canvas.to_string();

        assert!(
            text.contains('<') || text.contains('>'),
            "ascii arrow missing:\n{}",
            text
        );
    }

    #[test]
    fn arrow_to_hidden_folded_target_is_skipped() {
        let mut root = TreeNode::new("root", "Root");
        let mut a = TreeNode::new("a", "A");
        a.arrow_links.push("child".to_string());
        root.children.push(a);
        let mut folded = TreeNode::new("hidden", "Hidden");
        folded.folded = true;
        folded.children.push(TreeNode::new("child", "Child"));
        root.children.push(folded);

        let canvas = compute_canvas(&root, &opts());
        assert!(!canvas.arrow_mask.iter().flatten().any(|v| *v));
    }

    #[test]
    fn parent_is_connected_to_children_with_horizontal_line() {
        let mut root = TreeNode::new("root", "Root");
        root.children.push(TreeNode::new("a", "A"));
        root.children.push(TreeNode::new("b", "B"));

        let canvas = compute_canvas(&root, &opts());
        let parent = &canvas.nodes[0];
        let px = parent.x + parent.width;
        let mid_x = px + 2;
        let row = &canvas.grid[parent.y];

        // Dua anak -> induk berada di antara keduanya, jadi persimpangan `┤`.
        assert_eq!(row[mid_x], '┤', "junction missing:\n{}", canvas.to_string());
        for x in px..mid_x {
            assert_eq!(
                row[x],
                '─',
                "horizontal connector missing at x={}:\n{}",
                x,
                canvas.to_string()
            );
        }
    }

    #[test]
    fn middle_child_uses_cross_junction() {
        let mut root = TreeNode::new("root", "Root");
        for (id, text) in [("a", "A"), ("b", "B"), ("c", "C")] {
            root.children.push(TreeNode::new(id, text));
        }

        let canvas = compute_canvas(&root, &opts());
        let parent = &canvas.nodes[0];
        let mid_x = parent.x + parent.width + 2;
        assert_eq!(
            canvas.grid[parent.y][mid_x],
            '┼',
            "cross junction missing:\n{}",
            canvas.to_string()
        );
    }

    #[test]
    fn ascii_mode_connects_parent_with_plus() {
        let mut root = TreeNode::new("root", "Root");
        root.children.push(TreeNode::new("a", "A"));
        root.children.push(TreeNode::new("b", "B"));

        let mut options = opts();
        options.ascii = true;
        let canvas = compute_canvas(&root, &options);
        let parent = &canvas.nodes[0];
        let mid_x = parent.x + parent.width + 2;
        assert_eq!(
            canvas.grid[parent.y][mid_x],
            '+',
            "ascii junction missing:\n{}",
            canvas.to_string()
        );
    }

    #[test]
    fn viewport_matches_full_canvas_region() {
        let mut root = TreeNode::new("root", "Root");
        for i in 0..4 {
            let mut branch = TreeNode::new(format!("b{i}"), format!("Branch {i}"));
            for j in 0..3 {
                branch
                    .children
                    .push(TreeNode::new(format!("l{i}{j}"), format!("Leaf {i}-{j}")));
            }
            root.children.push(branch);
        }
        // Arrow that crosses several levels/columns.
        root.children[0].arrow_links.push("l32".to_string());
        root.children[3].arrow_links.push("b0".to_string());

        let options = opts();
        let layout = compute_layout(&root, &options);
        let full = compute_canvas(&root, &options);

        let cases = [
            (0usize, 0usize, 20usize, 10usize),
            (10, 5, 30, 15),
            (
                full.width.saturating_sub(10),
                full.height.saturating_sub(8),
                20,
                12,
            ),
            (full.width + 5, full.height + 5, 8, 8),
            (5, full.height.saturating_sub(3), 15, 10),
        ];

        for (pan_x, pan_y, width, height) in cases {
            let viewport = compute_viewport(&layout, pan_x, pan_y, width, height);
            for vy in 0..height {
                for vx in 0..width {
                    let x = pan_x + vx;
                    let y = pan_y + vy;
                    let expected = if y < full.height && x < full.width {
                        full.grid[y][x]
                    } else {
                        ' '
                    };
                    assert_eq!(
                        viewport.grid[vy][vx], expected,
                        "grid mismatch at viewport ({pan_x},{pan_y}) cell ({vx},{vy}) -> canvas ({x},{y})"
                    );

                    let expected_mask = if y < full.height && x < full.width {
                        full.arrow_mask[y][x]
                    } else {
                        false
                    };
                    assert_eq!(
                        viewport.arrow_mask[vy][vx], expected_mask,
                        "arrow mask mismatch at viewport ({pan_x},{pan_y}) cell ({vx},{vy}) -> canvas ({x},{y})"
                    );
                }
            }
        }
    }
}
