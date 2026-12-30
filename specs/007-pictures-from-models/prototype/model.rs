//! Test code behind research.md: draws STL parts and grows strokes along the shape. Only `std`.
//! model speed <folder> | model up <folder> | model brush <out.raw> <file or folder> <yaw> <size> <strokes file>
use std::{
    cmp::Reverse,
    collections::{BinaryHeap, HashMap},
    env, fs,
    path::Path,
    time::Instant,
};

type V = [f32; 3];
type Triangle = [V; 3];
fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn dot(a: V, b: V) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V, b: V) -> V {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn norm(a: V) -> V {
    let l = dot(a, a).sqrt().max(1e-12);
    a.map(|v| v / l)
}

fn read(path: &Path) -> Vec<(String, Vec<Triangle>)> {
    let mut files: Vec<_> = if path.is_dir() {
        fs::read_dir(path)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.extension().is_some_and(|e| e == "stl"))
            .collect()
    } else {
        vec![path.to_path_buf()]
    };
    files.sort();
    let mut seen: Vec<Vec<u8>> = vec![];
    files
        .iter()
        .filter_map(|f| {
            let b = fs::read(f).unwrap();
            if seen.contains(&b) {
                return None;
            }
            let t = b[84..]
                .chunks_exact(50)
                .map(|c| {
                    let v = |i: usize| {
                        f32::from_le_bytes(c[12 + 4 * i..16 + 4 * i].try_into().unwrap())
                    };
                    [[v(0), v(1), v(2)], [v(3), v(4), v(5)], [v(6), v(7), v(8)]]
                })
                .collect();
            seen.push(b);
            Some((f.file_stem().unwrap().to_string_lossy().into(), t))
        })
        .collect()
}

struct Shape {
    w: usize,
    h: usize,
    z: Vec<f32>,
    n: Vec<V>,
}

/// Draws bands of rows on all cores. `turn` maps a corner to x right, y down, z to the viewer, in pixels.
fn draw(
    parts: &[&[Triangle]],
    turn: impl Fn(V) -> V + Sync,
    w: usize,
    h: usize,
    threads: usize,
) -> Shape {
    let all: Vec<&Triangle> = vec![];
    drop(all);
    let mut z = vec![f32::MIN; w * h];
    let mut n = vec![[0f32; 3]; w * h];
    // 1. turn all corners in parallel and sort into bands
    let bands = threads;
    let rows = h.div_ceil(bands);
    let chunks: Vec<&[Triangle]> = parts.iter().flat_map(|p| p.chunks(40_000)).collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let turned: Vec<Vec<(usize, Vec<Vec<Triangle>>)>> = std::thread::scope(|s| {
        let work: Vec<_> = (0..threads)
            .map(|_| {
                s.spawn(|| {
                    let mut out = vec![];
                    loop {
                        let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let Some(c) = chunks.get(i) else { break };
                        let mut own = vec![vec![]; bands];
                        for t in *c {
                            let q = [turn(t[0]), turn(t[1]), turn(t[2])];
                            let (lo, hi) = (
                                q[0][1].min(q[1][1]).min(q[2][1]),
                                q[0][1].max(q[1][1]).max(q[2][1]),
                            );
                            if hi < 0. || lo >= h as f32 {
                                continue;
                            }
                            for b in
                                (lo.max(0.) as usize / rows)..=((hi as usize).min(h - 1) / rows)
                            {
                                own[b].push(q)
                            }
                        }
                        out.push((i, own))
                    }
                    out
                })
            })
            .collect();
        work.into_iter().map(|w| w.join().unwrap()).collect()
    });
    let mut turned: Vec<_> = turned.into_iter().flatten().collect();
    turned.sort_by_key(|t| t.0);
    // 2. fill each band
    std::thread::scope(|s| {
        for (b, (z, n)) in z
            .chunks_mut(rows * w)
            .zip(n.chunks_mut(rows * w))
            .enumerate()
        {
            let turned = &turned;
            s.spawn(move || {
                let top = b * rows;
                let height = z.len() / w;
                for (_, own) in turned {
                    for q in &own[b] {
                        let [a, b, d] = *q;
                        let area = (b[0] - a[0]) * (d[1] - a[1]) - (b[1] - a[1]) * (d[0] - a[0]);
                        if area.abs() < 1e-9 {
                            continue;
                        }
                        let mut m = norm(cross(sub(b, a), sub(d, a)));
                        m[1] = -m[1];
                        m[0] = m[0];
                        if m[2] > 0. {
                            m = m.map(|v| -v)
                        }
                        let m = [-m[0], m[1] * -1., -m[2]];
                        let m = [m[0], -m[1], m[2]];
                        let r = |v: f32, l: usize| v.max(0.).min(l as f32) as usize;
                        for y in r(a[1].min(b[1]).min(d[1]) - top as f32, height)
                            ..(r(a[1].max(b[1]).max(d[1]) - top as f32, height) + 1).min(height)
                        {
                            for x in r(a[0].min(b[0]).min(d[0]), w)
                                ..(r(a[0].max(b[0]).max(d[0]), w) + 1).min(w)
                            {
                                let (px, py) =
                                    (x as f32 + 0.5 - a[0], (y + top) as f32 + 0.5 - a[1]);
                                let u = (px * (d[1] - a[1]) - py * (d[0] - a[0])) / area;
                                let v = ((b[0] - a[0]) * py - (b[1] - a[1]) * px) / area;
                                if u < -1e-3 || v < -1e-3 || u + v > 1.001 {
                                    continue;
                                }
                                let zz = a[2] + u * (b[2] - a[2]) + v * (d[2] - a[2]);
                                let i = y * w + x;
                                if zz > z[i] {
                                    z[i] = zz;
                                    n[i] = m
                                }
                            }
                        }
                    }
                }
            });
        }
    });
    Shape { w, h, z, n }
}

fn bounds(parts: &[&[Triangle]], f: impl Fn(V) -> V) -> (V, V) {
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    for p in parts {
        for t in *p {
            for v in t {
                let v = f(*v);
                for k in 0..3 {
                    lo[k] = lo[k].min(v[k]);
                    hi[k] = hi[k].max(v[k])
                }
            }
        }
    }
    (lo, hi)
}

/// How strongly the shape bends at each pixel: grooves in full, outer edges less, steps in depth in full.
fn bend(s: &Shape) -> Vec<f32> {
    let (w, h) = (s.w, s.h);
    let on = |i: usize| s.z[i] > f32::MIN;
    let mut n = s.n.clone();
    for _ in 0..2 {
        let o = n.clone();
        for y in 1..h - 1 {
            for x in 1..w - 1 {
                let i = y * w + x;
                if !on(i) {
                    continue;
                }
                let mut m = [0f32; 3];
                for j in [
                    i - w - 1,
                    i - w,
                    i - w + 1,
                    i - 1,
                    i,
                    i + 1,
                    i + w - 1,
                    i + w,
                    i + w + 1,
                ] {
                    if on(j) && (s.z[j] - s.z[i]).abs() < 4. {
                        for k in 0..3 {
                            m[k] += o[j][k]
                        }
                    }
                }
                n[i] = norm(m)
            }
        }
    }
    let mut e = vec![1f32; w * h];
    const R: usize = 2;
    for y in R..h - R {
        for x in R..w - R {
            let i = y * w + x;
            if !on(i) {
                continue;
            }
            let mut m = 0f32;
            for (j, k, dx, dy) in [
                (i - R, i + R, 2. * R as f32, 0.),
                (i - R * w, i + R * w, 0., 2. * R as f32),
            ] {
                if !on(j) || !on(k) {
                    m = 1.;
                    continue;
                }
                let dz = s.z[k] - s.z[j];
                let slope = (n[i][0] * dx + n[i][1] * dy).abs() / n[i][2].max(0.12);
                if dz.abs() > slope + 6. {
                    m = 1.
                }
                let hollow = -dot(sub(n[k], n[j]), norm([dx, dy, dz]));
                let a = (1. - dot(n[j], n[k])).max(0.).sqrt();
                m = m.max(if hollow > 0. { a } else { a / 3. })
            }
            e[i] = m.min(1.)
        }
    }
    e
}

struct Canvas {
    w: usize,
    h: usize,
    piece: Vec<usize>,
    border: HashMap<(usize, usize), f32>,
}
/// Splits the picture into pieces with closed borders, and says how strong each border is.
fn pieces(s: &Shape, e: &[f32]) -> Canvas {
    let (w, h) = (s.w, s.h);
    let on = |i: usize| s.z[i] > f32::MIN;
    let mut id = vec![0; w * h];
    let mut c = 0;
    let mut open = BinaryHeap::new();
    for i in 0..w * h {
        if on(i) && id[i] == 0 && e[i] < 0.1 {
            c += 1;
            id[i] = c;
            let mut g = vec![i];
            let mut k = 0;
            while k < g.len() {
                let j = g[k];
                k += 1;
                for q in [j - 1, j + 1, j - w, j + w] {
                    if on(q) && id[q] == 0 && e[q] < 0.1 {
                        id[q] = c;
                        g.push(q)
                    }
                }
            }
            if g.len() < 12 {
                for j in g {
                    id[j] = usize::MAX
                }
            }
        }
    }
    for i in id.iter_mut() {
        if *i == usize::MAX {
            *i = 0
        }
    }
    for i in 0..w * h {
        if id[i] > 0 {
            open.push((Reverse((e[i] * 1e4) as u32), i))
        }
    }
    while let Some((_, i)) = open.pop() {
        for q in [i - 1, i + 1, i - w, i + w] {
            if on(q) && id[q] == 0 {
                id[q] = id[i];
                open.push((Reverse((e[q] * 1e4) as u32), q))
            }
        }
    }
    let mut sum: HashMap<(usize, usize), (f32, u32)> = HashMap::new();
    for i in 0..w * (h - 1) {
        for q in [i + 1, i + w] {
            if id[i] != id[q] && id[i] > 0 && id[q] > 0 {
                let b = sum.entry((id[i].min(id[q]), id[i].max(id[q]))).or_default();
                b.0 += e[i].max(e[q]);
                b.1 += 1
            }
        }
    }
    Canvas {
        w,
        h,
        piece: id,
        border: sum
            .into_iter()
            .map(|(k, (s, n))| (k, s / n as f32))
            .collect(),
    }
}

/// Crossing a border costs by its strength, moving inside a piece costs little.
fn grow(c: &Canvas, from: &[usize], reach: f32) -> HashMap<usize, u32> {
    let limit = (reach * 1000.) as u32;
    let mut cost = vec![u32::MAX; c.w * c.h];
    let mut open = BinaryHeap::new();
    let mut out = HashMap::new();
    // A piece that the brush only grazes is not meant.
    let mut hit: HashMap<usize, usize> = HashMap::new();
    for i in from {
        *hit.entry(c.piece[*i]).or_default() += 1
    }
    let mut all: HashMap<usize, usize> = HashMap::new();
    for p in &c.piece {
        if hit.contains_key(p) {
            *all.entry(*p).or_default() += 1
        }
    }
    for i in from {
        let p = c.piece[*i];
        let meant = hit[&p] * 100 >= from.len() * 8 || hit[&p] * 4 >= all[&p];
        if p > 0 && meant {
            cost[*i] = 0;
            open.push((Reverse(0), *i))
        }
    }
    while let Some((Reverse(k), i)) = open.pop() {
        if k > cost[i] {
            continue;
        }
        out.insert(i, k);
        for q in [i - 1, i + 1, i - c.w, i + c.w] {
            let (a, b) = (c.piece[i], c.piece[q]);
            if b == 0 {
                continue;
            }
            let s = if a == b {
                0.004
            } else {
                let s = c.border[&(a.min(b), a.max(b))];
                0.004 + (s / 0.30).powi(3) * 8.
            };
            let k = k + (s * 1000.) as u32;
            if k < limit && k < cost[q] {
                cost[q] = k;
                open.push((Reverse(k), q))
            }
        }
    }
    out
}

fn main() {
    let a: Vec<String> = env::args().collect();
    let cores = std::thread::available_parallelism().unwrap().get();
    match a[1].as_str() {
        "speed" => {
            let t = Instant::now();
            let m = read(Path::new(&a[2]));
            println!(
                "{} parts, {} triangles, read in {:?}",
                m.len(),
                m.iter().map(|p| p.1.len()).sum::<usize>(),
                t.elapsed()
            );
            let p: Vec<&[Triangle]> = m.iter().map(|p| &p.1[..]).collect();
            let (lo, hi) = bounds(&p, |v| v);
            for threads in [1, 4, cores] {
                for size in [700, 1400, 2400] {
                    let sc = size as f32 / 180.;
                    let (s, c) = 0.5f32.sin_cos();
                    let mid = [0, 1, 2].map(|k| (lo[k] + hi[k]) / 2.);
                    let turn = |v: V| {
                        let v = sub(v, mid);
                        [
                            (v[0] * c + v[2] * s) * sc + size as f32 / 2.,
                            size as f32 / 2. - v[1] * sc,
                            (v[2] * c - v[0] * s) * sc,
                        ]
                    };
                    let t = Instant::now();
                    for _ in 0..5 {
                        std::hint::black_box(draw(&p, turn, size, size, threads));
                    }
                    println!("{threads:2} threads, {size} px: {:?}", t.elapsed() / 5)
                }
            }
        }
        "up" => {
            let m = read(Path::new(&a[2]));
            let p: Vec<&[Triangle]> = m.iter().map(|p| &p.1[..]).collect();
            let (lo, hi) = bounds(&p, |v| v);
            let size = (0..3).map(|k| hi[k] - lo[k]).fold(0., f32::max);
            for k in 0..3 {
                for (sign, end) in [(1., lo[k]), (-1., hi[k])] {
                    let mut flat = 0.;
                    for t in p.iter().flat_map(|p| p.iter()) {
                        let n = cross(sub(t[1], t[0]), sub(t[2], t[0]));
                        if t.iter().all(|v| (v[k] - end).abs() < size * 0.004)
                            && norm(n)[k] * sign < -0.95
                        {
                            flat += dot(n, n).sqrt() / 2.
                        }
                    }
                    println!(
                        "{}{} up: flat ground {flat:.0} mm2",
                        if sign > 0. { '+' } else { '-' },
                        ['x', 'y', 'z'][k]
                    )
                }
            }
        }
        _ => {
            let m = read(Path::new(&a[3]));
            let p: Vec<&[Triangle]> = m
                .iter()
                .filter(|p| p.0 != "DATA")
                .map(|p| &p.1[..])
                .collect();
            let size: usize = a[5].parse().unwrap();
            let (s, c) = a[4].parse::<f32>().unwrap().to_radians().sin_cos();
            let rot = |v: V| [v[0] * c + v[2] * s, v[1], v[2] * c - v[0] * s];
            let zoom: Vec<f32> = a.get(7).map_or(vec![0.5, 0.5, 1.], |z| {
                z.split(',').map(|v| v.parse().unwrap()).collect()
            });
            let (lo, hi) = bounds(&p, rot);
            let sc = size as f32 * 0.94 / (hi[0] - lo[0]).max(hi[1] - lo[1]) * zoom[2];
            let half = size as f32 / 2.;
            let (cx, cy) = (
                (lo[0] + hi[0]) / 2. + (zoom[0] - 0.5) * size as f32 / sc * zoom[2],
                (lo[1] + hi[1]) / 2. - (zoom[1] - 0.5) * size as f32 / sc * zoom[2],
            );
            let shape = draw(
                &p,
                |v| {
                    let v = rot(v);
                    [(v[0] - cx) * sc + half, half - (v[1] - cy) * sc, v[2] * sc]
                },
                size,
                size,
                cores,
            );
            let t = Instant::now();
            let e = bend(&shape);
            let canvas = pieces(&shape, &e);
            println!(
                "prepared in {:?}, {} borders",
                t.elapsed(),
                canvas.border.len()
            );
            let light = |i: usize| {
                if shape.z[i] > f32::MIN {
                    0.28 + 0.72 * dot(shape.n[i], [-0.4, -0.6, 0.69]).max(0.)
                } else {
                    0.12
                }
            };
            let mut out: Vec<u8> = (0..size * size)
                .flat_map(|i| [(210. * light(i)) as u8; 3])
                .collect();
            let grey = out.clone();
            let text = fs::read_to_string(&a[6]).unwrap();
            let palette = [
                [255, 90, 90],
                [90, 220, 90],
                [90, 150, 255],
                [255, 210, 60],
                [230, 90, 230],
                [70, 220, 220],
                [255, 150, 60],
            ];
            for (k, l) in text.lines().filter(|l| !l.trim().is_empty()).enumerate() {
                // name | +x,y x,y | -x,y | = x,y x,y ... (truth)
                let f: Vec<&str> = l.split('|').map(str::trim).collect();
                let mut add = vec![u32::MAX; size * size];
                let mut rem = add.clone();
                let mut marked = vec![0i8; size * size];
                let mut time = std::time::Duration::ZERO;
                let pts = |s: &str| {
                    s.split_whitespace()
                        .map(|p| {
                            let (x, y) = p.split_once(',').unwrap();
                            [
                                x.parse::<f32>().unwrap() * size as f32,
                                y.parse::<f32>().unwrap() * size as f32,
                            ]
                        })
                        .collect::<Vec<_>>()
                };
                let mut strokes = 0;
                let mut truth = None;
                for q in &f[1..] {
                    if let Some(t) = q.strip_prefix('=') {
                        truth = Some(pts(t));
                        continue;
                    }
                    strokes += 1;
                    let adds = q.starts_with('+');
                    let p = pts(&q[1..]);
                    let mut under = vec![];
                    let r = 0.006 * size as f32;
                    for w in 0..p.len() {
                        let (u, v) = (p[w], p[(w + 1).min(p.len() - 1)]);
                        let n = ((u[0] - v[0]).hypot(u[1] - v[1]) as usize).max(1);
                        for s in 0..=n {
                            let t = s as f32 / n as f32;
                            let (x, y) = (u[0] + (v[0] - u[0]) * t, u[1] + (v[1] - u[1]) * t);
                            for yy in (y - r) as usize..=(y + r) as usize {
                                for xx in (x - r) as usize..=(x + r) as usize {
                                    if (xx as f32 + 0.5 - x).hypot(yy as f32 + 0.5 - y) <= r {
                                        under.push(yy * size + xx)
                                    }
                                }
                            }
                        }
                    }
                    let t = Instant::now();
                    let g = grow(&canvas, &under, if adds { 8. } else { 4. });
                    time = time.max(t.elapsed());
                    for (i, k) in g {
                        if adds {
                            add[i] = add[i].min(k)
                        } else {
                            rem[i] = rem[i].min(k)
                        }
                    }
                    for i in under {
                        marked[i] = if adds { 1 } else { -1 }
                    }
                }
                let on: Vec<bool> = (0..size * size)
                    .map(|i| {
                        marked[i] > 0 || marked[i] == 0 && add[i] < u32::MAX && rem[i] >= add[i]
                    })
                    .collect();
                let mut score = String::new();
                if let Some(t) = truth {
                    let inside = |x: f32, y: f32| {
                        let mut r = false;
                        for i in 0..t.len() {
                            let (a, b) = (t[i], t[(i + 1) % t.len()]);
                            if (a[1] > y) != (b[1] > y)
                                && x < (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]) + a[0]
                            {
                                r = !r
                            }
                        }
                        r
                    };
                    let (mut both, mut any) = (0, 0);
                    for i in 0..size * size {
                        let q = inside((i % size) as f32, (i / size) as f32);
                        both += (q && on[i]) as u32;
                        any += (q || on[i]) as u32;
                    }
                    score = format!("overlap {:.0} %", 100. * both as f32 / any as f32);
                    for i in 0..t.len() {
                        let (a, b) = (t[i], t[(i + 1) % t.len()]);
                        for s in 0..=400 {
                            let s = s as f32 / 400.;
                            let (x, y) = (
                                (a[0] + (b[0] - a[0]) * s) as usize,
                                (a[1] + (b[1] - a[1]) * s) as usize,
                            );
                            let i = (y.min(size - 1) * size + x.min(size - 1)) * 3;
                            out[i..i + 3].fill(255)
                        }
                    }
                }
                println!("{:18} {strokes} strokes, slowest {time:?} {score}", f[0]);
                for i in 0..size * size {
                    if on[i] {
                        for q in 0..3 {
                            if out[i * 3 + q] != 255 {
                                out[i * 3 + q] = (grey[i * 3 + q] as u32 * palette[k % 7][q] / 230)
                                    .min(254) as u8
                            }
                        }
                    }
                }
            }
            let both: Vec<u8> = (0..size)
                .flat_map(|y| {
                    [
                        &grey[y * size * 3..(y + 1) * size * 3],
                        &out[y * size * 3..(y + 1) * size * 3],
                    ]
                    .concat()
                })
                .collect();
            fs::write(&a[2], both).unwrap();
        }
    }
}
