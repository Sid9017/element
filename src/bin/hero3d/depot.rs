//! Where the points of all meshes lie on the graphics card.
//!
//! The driver of a handheld has to set out every buffer that a picture needs, one by one, and that took it up to a
//! sixth of the picture's time while each mesh had four or five of them. To make a new buffer, and to fill it, held up
//! the picture for as long again whenever new land came in. So all meshes share one big buffer there, the depot. It
//! stays open for writing: whatever core works out a mesh puts it straight where the graphics chip will read it.
//! Systems without such buffers give every mesh one of its own.
use raylib_sys as rl;
use std::{
    collections::{BTreeMap, VecDeque},
    ffi::c_void,
    mem::transmute,
    ops::Range,
    sync::{Mutex, OnceLock, RwLock},
};

const BYTES: i32 = 0x1401; // GL_UNSIGNED_BYTE
const SHORTS: i32 = 0x1402; // GL_SHORT
const FLOATS: i32 = 0x1406; // GL_FLOAT
const HALVES: i32 = 0x140B; // GL_HALF_FLOAT
const TENTHS: i32 = 0x8D9F; // GL_INT_2_10_10_10_REV

/// Whether points and corners may lie in the same buffer. Browsers do not want that.
const TOGETHER: bool = !cfg!(target_os = "emscripten");

/// One of the numbers that belong to a point: how many parts it has, of which kind, whether these stand for 0..1 or
/// -1..1, and where among the bytes of the point they begin.
type Part = (i32, i32, bool, i32);

/// How the bytes of a point are laid out.
pub struct Layout {
    size: usize,
    /// For the slots that raylib binds to position, texture coordinate, normal and colour.
    parts: &'static [Part],
}

/// Everything as it was worked out: `[f32; 8]`, `[u8; 4]`.
pub static WHOLE: Layout = Layout { size: 36, parts: &[(3, FLOATS, false, 0), (2, FLOATS, false, 12), (3, FLOATS, false, 20), (4, BYTES, true, 32)] };
/// The same in two thirds of the room: the texture coordinate as half floats, the normal in ten bits each.
pub static SLIM: Layout = Layout { size: 24, parts: &[(3, FLOATS, false, 0), (2, HALVES, false, 12), (4, TENTHS, true, 16), (4, BYTES, true, 20)] };
/// Nothing but where the points are.
pub static SHAPE: Layout = Layout { size: 12, parts: &[(3, FLOATS, false, 0)] };
/// The grass of `sward.rs`.
pub static BLADES: Layout = Layout { size: 20, parts: &[(4, SHORTS, true, 0), (4, BYTES, true, 8), (4, BYTES, true, 12), (4, BYTES, true, 16)] };

/// A direction in ten bits for each of its parts.
pub fn tenths(v: [f32; 3]) -> u32 {
    let [x, y, z] = v.map(|v| (v.clamp(-1.0, 1.0) * 511.0).round() as i32 as u32 & 0x3ff);
    x | y << 10 | z << 20
}

/// Points and the corners of their triangles, laid out for the graphics card. To be made on any core.
pub struct Load {
    place: Place,
    layout: &'static Layout,
    points: usize,
    corners: usize,
}

enum Place {
    /// Where the graphics chip will read them.
    Depot(Berth),
    /// Still on this side.
    Here(Vec<u8>),
}

impl Load {
    /// Each three `corners` make a triangle; without any, each three points do.
    pub fn new<T: Copy>(layout: &'static Layout, points: impl ExactSizeIterator<Item = T>, corners: &[u16]) -> Self {
        assert_eq!(size_of::<T>(), layout.size);
        let count = points.len();
        let long = count * layout.size + size_of_val(corners);
        let write = |to: *mut u8| {
            let mut written = 0;
            for point in points.take(count) {
                unsafe { to.add(written * layout.size).cast::<T>().write_unaligned(point) };
                written += 1;
            }
            assert_eq!(written, count);
            unsafe { std::ptr::copy_nonoverlapping(corners.as_ptr().cast(), to.add(count * layout.size), size_of_val(corners)) };
        };
        let place = match DEPOT.get().and_then(|depot| Berth::take(depot, long)) {
            Some(berth) => {
                berth.fill(write);
                Place::Depot(berth)
            }
            None => {
                let mut bytes = vec![0; long];
                write(bytes.as_mut_ptr());
                Place::Here(bytes)
            }
        };
        Self { place, layout, points: count, corners: corners.len() }
    }

    /// Hands them over to the graphics card. Needs the window.
    pub fn upload(self) -> Store {
        let behind = self.points * self.layout.size;
        unsafe {
            let array = rl::rlLoadVertexArray();
            rl::rlEnableVertexArray(array);
            let (from, first, own, berth) = match self.place {
                Place::Depot(berth) => {
                    rl::rlEnableVertexBuffer(berth.depot.buffer);
                    rl::rlEnableVertexBufferElement(berth.depot.buffer);
                    (berth.from, berth.from + behind, [0, 0], Some(berth))
                }
                Place::Here(bytes) if TOGETHER => {
                    let both = rl::rlLoadVertexBuffer(bytes.as_ptr().cast(), bytes.len() as i32, false);
                    rl::rlEnableVertexBufferElement(both);
                    (0, behind, [both, 0], None)
                }
                Place::Here(bytes) => {
                    let (points, corners) = bytes.split_at(behind);
                    let points = rl::rlLoadVertexBuffer(points.as_ptr().cast(), points.len() as i32, false);
                    let corners = if corners.is_empty() { 0 } else { rl::rlLoadVertexBufferElement(corners.as_ptr().cast(), corners.len() as i32, false) };
                    (0, 0, [points, corners], None)
                }
            };
            for (slot, &(count, kind, share, offset)) in self.layout.parts.iter().enumerate() {
                rl::rlSetVertexAttribute(slot as u32, count, kind, share, self.layout.size as i32, from as i32 + offset);
                rl::rlEnableVertexAttribute(slot as u32);
            }
            rl::rlDisableVertexArray();
            Store { array, own, points: self.points as i32, corners: self.corners as i32, first, berth }
        }
    }
}

/// Triangles on the graphics card.
pub struct Store {
    array: u32,
    /// Buffers of its own, if it does not lie in the depot.
    own: [u32; 2],
    points: i32,
    corners: i32,
    /// Where the corners begin.
    first: usize,
    berth: Option<Berth>,
}

impl Store {
    /// Draws them with the shader in use.
    pub fn draw(&self) {
        unsafe {
            rl::rlEnableVertexArray(self.array);
            if self.corners == 0 {
                rl::rlDrawVertexArray(0, self.points);
            } else {
                self.draw_joined(self.first, self.corners);
            }
        }
    }

    /// Draws other triangles between the same points: those whose `corners` lie at `range`.
    pub fn draw_some(&self, corners: &Corners, range: Range<usize>) {
        let own = match &self.berth {
            Some(berth) => berth.depot.buffer,
            None => self.own.into_iter().rfind(|&id| id > 0).unwrap_or(0),
        };
        let (buffer, from) = match &corners.0 {
            Ok(berth) => (berth.depot.buffer, berth.from),
            Err(buffer) => (*buffer, 0),
        };
        unsafe {
            rl::rlEnableVertexArray(self.array);
            if buffer != own {
                rl::rlEnableVertexBufferElement(buffer);
            }
            self.draw_joined(from + range.start * size_of::<u16>(), range.len() as i32);
            if buffer != own {
                rl::rlEnableVertexBufferElement(own);
            }
        }
    }

    unsafe fn draw_joined(&self, first: usize, corners: i32) {
        if let Some(draw) = ranged() {
            const CORNERS: u32 = 0x1403; // GL_UNSIGNED_SHORT
            draw(rl::RL_TRIANGLES, 0, self.points as u32 - 1, corners, CORNERS, first as *const c_void);
        } else {
            rl::rlDrawVertexArrayElements(0, corners, first as *const c_void);
        }
    }

    /// To be called once the last of a row is drawn.
    pub fn done() {
        unsafe { rl::rlDisableVertexArray() };
    }
}

impl Drop for Store {
    fn drop(&mut self) {
        unsafe {
            rl::rlUnloadVertexArray(self.array);
            for id in self.own.into_iter().filter(|&id| id > 0) {
                rl::rlUnloadVertexBuffer(id);
            }
        }
    }
}

/// Corners of triangles that are drawn once, between points that lie on the graphics card already. Either in the depot
/// like these, or in a buffer of their own.
pub struct Corners(Result<Berth, u32>);

impl Corners {
    /// Needs the window.
    pub fn new(corners: &[u16]) -> Self {
        let long = size_of_val(corners);
        let berth = DEPOT.get().and_then(|depot| Berth::take(depot, long));
        Self(match berth {
            Some(berth) => {
                berth.fill(|to| unsafe { std::ptr::copy_nonoverlapping(corners.as_ptr().cast(), to, long) });
                Ok(berth)
            }
            None if TOGETHER => Err(unsafe { rl::rlLoadVertexBuffer(corners.as_ptr().cast(), long as i32, false) }),
            None => Err(unsafe {
                // Not in place of those that belong to some mesh
                rl::rlDisableVertexArray();
                rl::rlLoadVertexBufferElement(corners.as_ptr().cast(), long as i32, false)
            }),
        })
    }
}

impl Drop for Corners {
    fn drop(&mut self) {
        if let Err(own) = self.0 {
            unsafe { rl::rlUnloadVertexBuffer(own) };
        }
    }
}

type Ranged = unsafe extern "C" fn(kind: u32, low: u32, high: u32, count: i32, of: u32, first: *const c_void);

/// Draws triangles and tells which points they use, or else the driver of a handheld reads through all corners first.
fn ranged() -> Option<Ranged> {
    static RANGED: OnceLock<Option<Ranged>> = OnceLock::new();
    if cfg!(target_os = "emscripten") {
        return None;
    }
    *RANGED.get_or_init(|| unsafe { transmute(rl::rlGetProcAddress(c"glDrawRangeElements".as_ptr())) })
}

static DEPOT: OnceLock<Depot> = OnceLock::new();

struct Depot {
    buffer: u32,
    /// Address of its first byte, as long as the window is open.
    open: RwLock<Option<usize>>,
    room: Mutex<Room>,
}

/// Keeps the depot open. To be dropped before the window closes.
pub struct Keeper(());

impl Keeper {
    /// Enough for all that lies around Hero anywhere in the valley, and half as much again.
    const SIZE: usize = 48 << 20;

    /// Opens the depot if the graphics card can keep a buffer open for writing. Needs the window.
    pub fn open() -> Self {
        if DEPOT.get().is_none() {
            if let Some((buffer, start)) = open_buffer(Self::SIZE) {
                let room = Mutex::new(Room::new(Self::SIZE));
                let _ = DEPOT.set(Depot { buffer, open: RwLock::new(Some(start as usize)), room });
            }
        }
        Self(())
    }

    /// Tells the depot that one more picture is on its way to the graphics chip.
    pub fn next_picture() {
        if let Some(depot) = DEPOT.get() {
            depot.room.lock().unwrap().next_picture();
        }
    }
}

impl Drop for Keeper {
    fn drop(&mut self) {
        if let Some(depot) = DEPOT.get() {
            // Whoever is writing at this moment finishes first.
            *depot.open.write().unwrap() = None;
        }
    }
}

/// A buffer of `size` bytes that lies open for writing for good, and where. Only handhelds need it.
#[cfg(not(feature = "gizlet-os"))]
fn open_buffer(_size: usize) -> Option<(u32, *mut u8)> {
    None
}

#[cfg(feature = "gizlet-os")]
fn open_buffer(size: usize) -> Option<(u32, *mut u8)> {
    const ARRAY: u32 = 0x8892; // GL_ARRAY_BUFFER
    const FOR_GOOD: u32 = 0x0002 | 0x0040 | 0x0080; // GL_MAP_WRITE_BIT, …_PERSISTENT_BIT, …_COHERENT_BIT
    type Gen = unsafe extern "C" fn(i32, *mut u32);
    type Storage = unsafe extern "C" fn(u32, isize, *const c_void, u32);
    type Map = unsafe extern "C" fn(u32, isize, isize, u32) -> *mut u8;
    type Text = unsafe extern "C" fn(u32) -> *const std::ffi::c_char;
    let get = |name: &std::ffi::CStr| unsafe { rl::rlGetProcAddress(name.as_ptr()) };
    unsafe {
        let (gen, storage, map, text): (Option<Gen>, Option<Storage>, Option<Map>, Option<Text>) =
            (transmute(get(c"glGenBuffers")), transmute(get(c"glBufferStorageEXT")), transmute(get(c"glMapBufferRange")), transmute(get(c"glGetString")));
        let extensions = text?(0x1F03); // GL_EXTENSIONS
        if extensions.is_null() || !std::ffi::CStr::from_ptr(extensions).to_string_lossy().contains("GL_EXT_buffer_storage") {
            return None;
        }
        let mut buffer = 0;
        gen?(1, &mut buffer);
        rl::rlEnableVertexBuffer(buffer);
        storage?(ARRAY, size as isize, std::ptr::null(), FOR_GOOD);
        let start = map?(ARRAY, 0, size as isize, FOR_GOOD);
        rl::rlDisableVertexBuffer();
        if start.is_null() {
            rl::rlUnloadVertexBuffer(buffer);
            return None;
        }
        Some((buffer, start))
    }
}

/// A part of the depot that belongs to one mesh.
struct Berth {
    depot: &'static Depot,
    from: usize,
    long: usize,
}

impl Berth {
    fn take(depot: &'static Depot, long: usize) -> Option<Self> {
        let from = depot.room.lock().unwrap().take(long)?;
        Some(Self { depot, from, long })
    }

    fn fill(&self, write: impl FnOnce(*mut u8)) {
        // Once the window is closed nobody will draw it any more.
        if let Some(start) = *self.depot.open.read().unwrap() {
            write((start + self.from) as *mut u8);
        }
    }
}

impl Drop for Berth {
    fn drop(&mut self) {
        self.depot.room.lock().unwrap().give(self.from, self.long);
    }
}

/// What of the depot is free.
struct Room {
    /// Where each free part begins, and how long it is. No two of them touch.
    free: BTreeMap<usize, usize>,
    /// What has been given up: in which picture, where, how long. The graphics chip may still be reading it.
    leaving: VecDeque<(u64, usize, usize)>,
    picture: u64,
}

impl Room {
    /// Parts begin at multiples of this and fill them up.
    const GRAIN: usize = 64;
    /// The graphics chip is at most this many pictures behind: there are no more to paint on.
    const BEHIND: u64 = 5;

    fn new(size: usize) -> Self {
        Self { free: BTreeMap::from([(0, size)]), leaving: VecDeque::new(), picture: 0 }
    }

    /// The smallest free part that is long enough keeps the big ones whole.
    fn take(&mut self, long: usize) -> Option<usize> {
        let long = long.max(1).next_multiple_of(Self::GRAIN);
        let (&from, &whole) = self.free.iter().filter(|(_, &whole)| whole >= long).min_by_key(|(_, &whole)| whole)?;
        self.free.remove(&from);
        if whole > long {
            self.free.insert(from + long, whole - long);
        }
        Some(from)
    }

    fn give(&mut self, from: usize, long: usize) {
        self.leaving.push_back((self.picture, from, long.max(1).next_multiple_of(Self::GRAIN)));
    }

    fn next_picture(&mut self) {
        self.picture += 1;
        while let Some(&(given, mut from, mut long)) = self.leaving.front() {
            if given + Self::BEHIND > self.picture {
                break;
            }
            self.leaving.pop_front();
            if let Some((&before, &size)) = self.free.range(..from).next_back().filter(|(&before, &size)| before + size == from) {
                self.free.remove(&before);
                (from, long) = (before, size + long);
            }
            if let Some(size) = self.free.remove(&(from + long)) {
                long += size;
            }
            self.free.insert(from, long);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::Rng;

    fn go_on(room: &mut Room, pictures: u64) {
        (0..pictures).for_each(|_| room.next_picture());
    }

    #[test]
    fn what_is_given_up_stays_untouched_until_the_chip_is_done_with_it() {
        let mut room = Room::new(1024);
        let first = room.take(600).unwrap();
        assert_eq!(room.take(600), None, "there is not room for two");
        room.give(first, 600);
        go_on(&mut room, Room::BEHIND - 1);
        assert_eq!(room.take(600), None, "a picture under way may still show it");
        go_on(&mut room, 1);
        assert_eq!(room.take(600), Some(first));
    }

    #[test]
    fn parts_never_overlap_and_all_room_comes_back() {
        const SIZE: usize = 1 << 20;
        let mut room = Room::new(SIZE);
        let mut rng = Rng(77);
        let mut held: Vec<(usize, usize)> = Vec::new();
        let mut refused = 0;
        for _ in 0..4000 {
            if rng.next() < 0.55 {
                let long = 1 + (rng.next() * 40_000.0) as usize;
                match room.take(long) {
                    Some(from) => {
                        assert!(from % Room::GRAIN == 0 && from + long <= SIZE);
                        assert!(held.iter().all(|&(at, size)| from + long <= at || at + size <= from), "{from}, {long} lies in another");
                        held.push((from, long));
                    }
                    None => refused += 1,
                }
            } else if !held.is_empty() {
                let (from, long) = held.swap_remove((rng.next() * held.len() as f32) as usize % held.len());
                room.give(from, long);
            }
            room.next_picture();
        }
        assert!(refused < 2000, "it was full too often to tell");
        held.into_iter().for_each(|(from, long)| room.give(from, long));
        go_on(&mut room, Room::BEHIND);
        assert_eq!(room.free, BTreeMap::from([(0, SIZE)]), "the free parts did not grow together again");
    }

    #[test]
    fn a_load_holds_its_points_and_behind_them_the_corners() {
        let points = [[1.0_f32, 2.0, 3.0], [4.0, 5.0, 6.0], [7.0, 8.0, 9.0]];
        let load = Load::new(&SHAPE, points.into_iter(), &[2, 1, 0]);
        assert_eq!((load.points, load.corners), (3, 3));
        let Place::Here(bytes) = load.place else { panic!("there is no graphics card here") };
        let expected: Vec<u8> = points.iter().flatten().flat_map(|v| v.to_ne_bytes()).chain([2u16, 1, 0].into_iter().flat_map(u16::to_ne_bytes)).collect();
        assert_eq!(bytes, expected);
    }

    #[test]
    fn every_part_of_a_layout_lies_within_its_point() {
        for layout in [&WHOLE, &SLIM, &SHAPE, &BLADES] {
            let ends = layout.parts.iter().map(|&(count, kind, _, offset)| {
                let size = match kind {
                    BYTES => count,
                    SHORTS | HALVES => count * 2,
                    FLOATS => count * 4,
                    TENTHS => 4,
                    _ => panic!("unknown kind"),
                };
                (offset, offset + size)
            });
            let mut last = 0;
            for (from, to) in ends {
                assert_eq!(from, last, "a gap or an overlap");
                last = to;
            }
            assert_eq!(last as usize, layout.size);
        }
    }

    #[test]
    fn directions_keep_to_a_tenth_of_a_degree() {
        for v in [[0.0, 1.0, 0.0], [-1.0, 0.0, 0.0], [0.6, -0.8, 0.0], [0.577, 0.577, -0.577]] {
            let packed = tenths(v);
            for (c, v) in v.into_iter().enumerate() {
                let bits = (packed >> (10 * c) & 0x3ff) as i32;
                let back = (if bits > 511 { bits - 1024 } else { bits }) as f32 / 511.0;
                assert!((back - v).abs() < 0.00125, "{back} instead of {v}");
            }
        }
    }
}
