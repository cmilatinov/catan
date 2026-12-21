//! A minimal binary glTF writer: meshes of one primitive each, metallic-roughness
//! materials, and textures read from image files beside the model.

use serde_json::{json, Value};

use crate::geometry::{Mesh, Point};

/// A linear RGB colour.
#[derive(Clone, Copy, Debug)]
pub struct Colour {
    pub red: f32,
    pub green: f32,
    pub blue: f32,
}

impl Colour {
    pub const WHITE: Self = Self::grey(1.0);

    pub const fn grey(level: f32) -> Self {
        Self {
            red: level,
            green: level,
            blue: level,
        }
    }

    fn rgb(self) -> Value {
        json!([self.red, self.green, self.blue])
    }

    fn rgba(self) -> Value {
        json!([self.red, self.green, self.blue, 1.0])
    }
}

/// The image files of a textured material, as paths relative to the model.
pub struct TextureFiles {
    pub base_colour: &'static str,
    pub normal: &'static str,
    /// A greyscale roughness map. glTF reads roughness from G and metalness from B, so a
    /// grey image works as long as the metallic factor is 0.
    pub roughness: &'static str,
    pub normal_scale: f32,
}

pub struct Material {
    pub name: &'static str,
    pub base_colour: Colour,
    pub metallic: f32,
    pub roughness: f32,
    pub emissive: Colour,
    pub textures: Option<TextureFiles>,
}

/// A mesh of the model and the index of its material in the model's materials.
pub struct Part {
    pub name: &'static str,
    pub mesh: Mesh,
    pub material: usize,
}

pub struct Model {
    pub parts: Vec<Part>,
    pub materials: Vec<Material>,
}

const ARRAY_BUFFER: u32 = 34962;
const ELEMENT_ARRAY_BUFFER: u32 = 34963;
const FLOAT: u32 = 5126;
const UNSIGNED_INT: u32 = 5125;
const LINEAR: u32 = 9729;
const LINEAR_MIPMAP_LINEAR: u32 = 9987;
const REPEAT: u32 = 10497;

/// The model's buffer and the JSON entries that describe it, built up part by part.
#[derive(Default)]
struct Builder {
    buffer: Vec<u8>,
    views: Vec<Value>,
    accessors: Vec<Value>,
    images: Vec<Value>,
    textures: Vec<Value>,
}

impl Model {
    /// The model as the bytes of a `.glb` file.
    pub fn to_glb(&self) -> Vec<u8> {
        let mut builder = Builder::default();
        let meshes: Vec<Value> = self.parts.iter().map(|part| builder.mesh(part)).collect();
        let materials: Vec<Value> = self
            .materials
            .iter()
            .map(|material| builder.material(material))
            .collect();
        let nodes: Vec<Value> = self
            .parts
            .iter()
            .enumerate()
            .map(|(index, part)| json!({ "name": part.name, "mesh": index }))
            .collect();
        let document = json!({
            "asset": { "version": "2.0", "generator": "catan examples/table_model.rs" },
            "scene": 0,
            "scenes": [{ "nodes": (0..nodes.len()).collect::<Vec<_>>() }],
            "nodes": nodes,
            "meshes": meshes,
            "materials": materials,
            "textures": builder.textures,
            "images": builder.images,
            "samplers": [{
                "magFilter": LINEAR,
                "minFilter": LINEAR_MIPMAP_LINEAR,
                "wrapS": REPEAT,
                "wrapT": REPEAT,
            }],
            "accessors": builder.accessors,
            "bufferViews": builder.views,
            "buffers": [{ "byteLength": builder.buffer.len() }],
        });
        glb_bytes(&document.to_string(), builder.buffer)
    }
}

impl Builder {
    fn mesh(&mut self, part: &Part) -> Value {
        let vertices = &part.mesh.vertices;
        let positions: Vec<Point> = vertices.iter().map(|vertex| vertex.position).collect();
        let normals: Vec<Point> = vertices.iter().map(|vertex| vertex.normal).collect();
        let uvs: Vec<f32> = vertices
            .iter()
            .flat_map(|vertex| [vertex.uv.u, vertex.uv.v])
            .collect();
        let position = self.points(&positions, true);
        let normal = self.points(&normals, false);
        let uv = self.floats(&uvs, "VEC2", ARRAY_BUFFER);
        let indices = self.indices(part);
        json!({
            "name": part.name,
            "primitives": [{
                "attributes": { "POSITION": position, "NORMAL": normal, "TEXCOORD_0": uv },
                "indices": indices,
                "material": part.material,
            }],
        })
    }

    fn material(&mut self, material: &Material) -> Value {
        let mut pbr = json!({
            "baseColorFactor": material.base_colour.rgba(),
            "metallicFactor": material.metallic,
            "roughnessFactor": material.roughness,
        });
        let mut entry = json!({
            "name": material.name,
            "emissiveFactor": material.emissive.rgb(),
        });
        if let Some(files) = &material.textures {
            pbr["baseColorTexture"] = json!({ "index": self.texture(files.base_colour) });
            pbr["metallicRoughnessTexture"] = json!({ "index": self.texture(files.roughness) });
            entry["normalTexture"] =
                json!({ "index": self.texture(files.normal), "scale": files.normal_scale });
        }
        entry["pbrMetallicRoughness"] = pbr;
        entry
    }

    fn texture(&mut self, uri: &str) -> usize {
        self.images.push(json!({ "uri": uri }));
        self.textures
            .push(json!({ "source": self.images.len() - 1, "sampler": 0 }));
        self.textures.len() - 1
    }

    /// A VEC3 accessor of `points`, with its bounds when `bounded` (glTF requires them on
    /// positions).
    fn points(&mut self, points: &[Point], bounded: bool) -> usize {
        let floats: Vec<f32> = points.iter().flat_map(|p| [p.x, p.y, p.z]).collect();
        let accessor = self.floats(&floats, "VEC3", ARRAY_BUFFER);
        if bounded {
            let bound = |pick: fn(f32, f32) -> f32| {
                let start = points[0];
                let fold = points.iter().fold(start, |acc, p| {
                    Point::new(pick(acc.x, p.x), pick(acc.y, p.y), pick(acc.z, p.z))
                });
                json!([fold.x, fold.y, fold.z])
            };
            self.accessors[accessor]["min"] = bound(f32::min);
            self.accessors[accessor]["max"] = bound(f32::max);
        }
        accessor
    }

    fn floats(&mut self, floats: &[f32], kind: &str, target: u32) -> usize {
        let components = if kind == "VEC2" { 2 } else { 3 };
        let bytes: Vec<u8> = floats.iter().flat_map(|f| f.to_le_bytes()).collect();
        let view = self.view(&bytes, target);
        self.accessor(view, FLOAT, floats.len() / components, kind)
    }

    fn indices(&mut self, part: &Part) -> usize {
        let indices: Vec<u32> = part
            .mesh
            .triangles
            .iter()
            .flat_map(|t| [t.first, t.second, t.third])
            .collect();
        let bytes: Vec<u8> = indices.iter().flat_map(|i| i.to_le_bytes()).collect();
        let view = self.view(&bytes, ELEMENT_ARRAY_BUFFER);
        self.accessor(view, UNSIGNED_INT, indices.len(), "SCALAR")
    }

    fn view(&mut self, bytes: &[u8], target: u32) -> usize {
        let offset = self.buffer.len();
        self.buffer.extend_from_slice(bytes);
        self.views.push(json!({
            "buffer": 0,
            "byteOffset": offset,
            "byteLength": bytes.len(),
            "target": target,
        }));
        self.views.len() - 1
    }

    fn accessor(&mut self, view: usize, component: u32, count: usize, kind: &str) -> usize {
        self.accessors.push(json!({
            "bufferView": view,
            "componentType": component,
            "count": count,
            "type": kind,
        }));
        self.accessors.len() - 1
    }
}

/// The GLB container: a 12-byte header, then the JSON chunk padded with spaces and the
/// binary chunk padded with zeros, each to a multiple of 4 bytes.
fn glb_bytes(json: &str, mut binary: Vec<u8>) -> Vec<u8> {
    let mut json = json.as_bytes().to_vec();
    json.resize(json.len().next_multiple_of(4), b' ');
    binary.resize(binary.len().next_multiple_of(4), 0);
    let total = 12 + 8 + json.len() + 8 + binary.len();
    let mut glb = Vec::with_capacity(total);
    glb.extend_from_slice(b"glTF");
    glb.extend_from_slice(&2u32.to_le_bytes());
    glb.extend_from_slice(&byte_length(total));
    glb.extend_from_slice(&byte_length(json.len()));
    glb.extend_from_slice(b"JSON");
    glb.extend_from_slice(&json);
    glb.extend_from_slice(&byte_length(binary.len()));
    glb.extend_from_slice(b"BIN\0");
    glb.extend_from_slice(&binary);
    glb
}

fn byte_length(length: usize) -> [u8; 4] {
    u32::try_from(length)
        .expect("a model under 4 GiB")
        .to_le_bytes()
}
