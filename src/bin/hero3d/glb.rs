//! Reads the shape of a prop out of its GLB file. raylib would also decode the picture that is packed into every
//! one of them, 1024 pixels square, and keep it on the graphics card; the game takes its colours from
//! `<prop>_rgba.png` instead.
use super::gpu::Triangles;
use raylib_sys::Vector3 as V;

/// The mesh in `file`, or `None` if that is not a GLB holding a single plain mesh.
#[cfg(test)]
pub fn read(file: &[u8]) -> Option<Triangles> {
    Some(numbered(file)?.0)
}

/// The same mesh in the pieces that `tools/scene/rig_gorge.py` has numbered: each at the place of its number, `None` where a
/// number is not used. A mesh without numbers is one piece.
pub fn pieces(file: &[u8]) -> Option<Vec<Option<Triangles>>> {
    let (whole, numbers) = numbered(file)?;
    let Some(numbers) = numbers else { return Some(vec![Some(whole)]) };
    let most = numbers.iter().copied().max()?;
    Some((0..=most).map(|n| whole.only(|corner| numbers[corner] == n)).collect())
}

/// The whole mesh, and the number of the piece each of its points belongs to.
fn numbered(file: &[u8]) -> Option<(Triangles, Option<Vec<u8>>)> {
    let size = |at: usize| Some(u32::from_le_bytes(file.get(at..at + 4)?.try_into().ok()?) as usize);
    if file.get(..4)? != b"glTF" {
        return None;
    }
    // A header of 12 bytes, then the description and the numbers, each behind its size and kind.
    let end = 20 + size(12)?;
    let about = Reader { text: file.get(20..end)?, at: 0 }.value()?;
    let numbers = file.get(end + 8..end + 8 + size(end)?)?;

    let moved = |node: &Json| ["matrix", "translation", "rotation", "scale"].iter().any(|key| node.get(key).is_some());
    let meshes = about.get("meshes")?.list()?;
    let parts = meshes.first()?.get("primitives")?.list()?;
    if meshes.len() != 1 || parts.len() != 1 || about.get("nodes")?.list()?.iter().any(moved) {
        return None;
    }
    /// How glTF calls 32-bit floats and unsigned 16-bit whole numbers.
    const FLOATS: usize = 5126;
    const SHORTS: usize = 5123;
    let column = |accessor: &Json, kind: usize, width: usize| -> Option<&[u8]> {
        let accessor = &about.get("accessors")?.list()?[accessor.whole()?];
        let view = &about.get("bufferViews")?.list()?[accessor.get("bufferView")?.whole()?];
        if accessor.get("componentType")?.whole()? != kind || view.get("byteStride").is_some_and(|s| s.whole() != Some(width)) {
            return None;
        }
        let offset = |of: &Json| of.get("byteOffset").map_or(Some(0), Json::whole);
        let first = offset(accessor)? + offset(view)?;
        numbers.get(first..first + accessor.get("count")?.whole()? * width)
    };
    let floats = |name: &str, width: usize| -> Option<Vec<f32>> {
        let bytes = column(parts[0].get("attributes")?.get(name)?, FLOATS, width * 4)?;
        Some(bytes.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect())
    };
    let threes = |name| Some(floats(name, 3)?.chunks_exact(3).map(|p| V::new(p[0], p[1], p[2])).collect::<Vec<V>>());
    let uv = floats("TEXCOORD_0", 2)?.chunks_exact(2).map(|p| [p[0], p[1]]).collect();
    let corners = column(parts[0].get("indices")?, SHORTS, 2)?.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect();
    let numbers = floats("_PART", 1).map(|all| all.into_iter().map(|n| n as u8).collect::<Vec<u8>>());
    let mesh = Triangles::joined(threes("POSITION")?, threes("NORMAL")?, uv, corners)?;
    (numbers.as_ref().is_none_or(|all| all.len() == mesh.len())).then_some((mesh, numbers))
}

/// As much of JSON as the description holds.
enum Json {
    Map(Vec<(String, Json)>),
    List(Vec<Json>),
    Text,
    Number(f64),
    /// `true`, `false` or `null`
    Word,
}

impl Json {
    fn get(&self, key: &str) -> Option<&Json> {
        let Json::Map(entries) = self else { return None };
        entries.iter().find(|entry| entry.0 == key).map(|entry| &entry.1)
    }

    fn list(&self) -> Option<&[Json]> {
        if let Json::List(items) = self { Some(items) } else { None }
    }

    fn whole(&self) -> Option<usize> {
        if let Json::Number(number) = self { Some(*number as usize) } else { None }
    }
}

struct Reader<'a> {
    text: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    /// The next character that is not blank.
    fn peek(&mut self) -> Option<u8> {
        while self.text.get(self.at)?.is_ascii_whitespace() {
            self.at += 1;
        }
        self.text.get(self.at).copied()
    }

    fn skip(&mut self, expected: u8) -> Option<()> {
        (self.peek()? == expected).then(|| self.at += 1)
    }

    /// Goes through the entries up to `end`, which commas separate.
    fn entries(&mut self, end: u8, mut entry: impl FnMut(&mut Self) -> Option<()>) -> Option<()> {
        self.at += 1;
        let mut first = true;
        while self.peek()? != end {
            if !std::mem::take(&mut first) {
                self.skip(b',')?;
            }
            entry(self)?;
        }
        self.skip(end)
    }

    fn text(&mut self) -> Option<String> {
        self.skip(b'"')?;
        let first = self.at;
        while *self.text.get(self.at)? != b'"' {
            // The character after a backslash never ends the text.
            self.at += if self.text[self.at] == b'\\' { 2 } else { 1 };
        }
        self.at += 1;
        Some(String::from_utf8_lossy(&self.text[first..self.at - 1]).into_owned())
    }

    fn value(&mut self) -> Option<Json> {
        match self.peek()? {
            b'{' => {
                let mut map = Vec::new();
                self.entries(b'}', |reader| {
                    let key = reader.text()?;
                    reader.skip(b':')?;
                    map.push((key, reader.value()?));
                    Some(())
                })?;
                Some(Json::Map(map))
            }
            b'[' => {
                let mut list = Vec::new();
                self.entries(b']', |reader| {
                    list.push(reader.value()?);
                    Some(())
                })?;
                Some(Json::List(list))
            }
            b'"' => self.text().map(|_| Json::Text),
            _ => {
                let rest = &self.text[self.at..];
                let long = rest.iter().take_while(|c| c.is_ascii_alphanumeric() || b"+-.".contains(c)).count();
                self.at += long;
                let word = std::str::from_utf8(&rest[..long]).ok()?;
                match word {
                    "true" | "false" | "null" => Some(Json::Word),
                    _ => word.parse().ok().map(Json::Number),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wpe;

    /// A GLB with one triangle that hangs on `node`.
    fn triangle(node: &str) -> Vec<u8> {
        let mut numbers: Vec<u8> = Vec::new();
        let points = [0.0f32, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 2.0, 0.0];
        let normals = [0.0f32, 0.0, 1.0].repeat(3);
        let uv = [0.0f32, 0.0, 1.0, 0.0, 0.0, 1.0];
        for v in points.iter().chain(&normals).chain(&uv) {
            numbers.extend(v.to_le_bytes());
        }
        for k in [0u16, 1, 2, 0] {
            numbers.extend(k.to_le_bytes());
        }
        let mut about = format!(
            r#"{{ "asset": {{"generator": "a \"test\" [1, 2}}", "ok": true}}, "nodes": [{{{node}}}],
            "meshes": [{{"primitives": [{{"attributes": {{"POSITION": 0, "NORMAL": 1, "TEXCOORD_0": 2}}, "indices": 3}}]}}],
            "accessors": [{{"bufferView": 0, "componentType": 5126, "count": 3, "min": [-1.5e-3, 0, 0]}},
                {{"bufferView": 0, "byteOffset": 36, "componentType": 5126, "count": 3}},
                {{"bufferView": 1, "componentType": 5126, "count": 3}}, {{"bufferView": 2, "componentType": 5123, "count": 3}}],
            "bufferViews": [{{"byteLength": 72}}, {{"byteLength": 24, "byteOffset": 72}}, {{"byteLength": 6, "byteOffset": 96}}] }}"#
        );
        while about.len() % 4 != 0 {
            about.push(' ');
        }
        let mut file = b"glTF".to_vec();
        file.extend(2u32.to_le_bytes());
        file.extend((28 + about.len() as u32 + numbers.len() as u32).to_le_bytes());
        for (kind, part) in [(b"JSON", about.as_bytes()), (b"BIN\0", &numbers[..])] {
            file.extend((part.len() as u32).to_le_bytes());
            file.extend(kind);
            file.extend(part);
        }
        file
    }

    const PLAIN: &str = r#""mesh": 0"#;

    #[test]
    fn a_plain_mesh_comes_out_as_it_went_in() {
        let mesh = read(&triangle(PLAIN)).unwrap();
        assert_eq!(mesh.points()[2].y, 2.0);
        assert_eq!(mesh.normals()[1].z, 1.0);
        assert_eq!(mesh.bounds(), ([0.0, 0.0, 0.0], [1.0, 2.0, 0.0]));
    }

    #[test]
    fn what_is_not_a_plain_mesh_is_turned_down() {
        assert!(read(b"PNG").is_none());
        assert!(read(&triangle(PLAIN)[..150]).is_none(), "cut off");
        assert!(read(&triangle(r#""mesh": 0, "scale": [2, 2, 2]"#)).is_none(), "a node that changes its mesh");
    }

    #[test]
    fn every_prop_of_the_game_can_be_read() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/scene/props");
        let files = std::fs::read_dir(&folder).unwrap().map(|entry| entry.unwrap().path());
        assert_eq!(files.filter(|path| path.extension().is_some_and(|e| e == "glb")).count(), wpe::PROP_COUNT);
        for spec in &wpe::PROP_PHYSICS {
            let shape = read(&std::fs::read(folder.join(spec.glb)).unwrap()).unwrap_or_else(|| panic!("{}", spec.glb));
            // Props stand on the ground at their origin, see `import_prop.py`; what the program poses may hang elsewhere.
            // The hollow tree is a building, its foot a few roots.
            let (tall, off) = if spec.kind == wpe::PropKind::RootCitadel { (15.0, 0.05) } else { (6.0, 0.02) };
            let ((low, high), posed) = (shape.bounds(), matches!(spec.grounding, wpe::GroundingRule::DynamicSimulated));
            assert!((posed || low[1].abs() < off) && high[1] < tall && shape.len() > 150, "{}: {low:?} {high:?}, {} points", spec.glb, shape.len());
            if spec.kind as usize >= wpe::CH1_PROP_COUNT {
                // Gorge meshes are normalized before the instance's world scale and animation are applied.
                let size: [f32; 3] = std::array::from_fn(|i| high[i] - low[i]);
                assert!(low[1].abs() < off && [0, 2].iter().all(|&i| (low[i] + high[i]).abs() < 2.0 * off), "{}: {low:?} {high:?}", spec.glb);
                assert!((size.into_iter().fold(0.0, f32::max) - 1.0).abs() < off, "{}: {size:?}", spec.glb);
                assert!(size.iter().zip(spec.bounds_m).all(|(a, b)| (a - b).abs() < 0.001), "{}: {size:?} vs {:?}", spec.glb, spec.bounds_m);
                if let wpe::GroundingRule::MeshFeet { feet, .. } = spec.grounding {
                    for [x, y, z] in feet {
                        assert!(shape.points().iter().any(|p| (*p - V::new(x, y, z)).length() < 0.001), "{}: missing foot at {x} {y} {z}", spec.glb);
                    }
                }
            }
        }
    }
}
