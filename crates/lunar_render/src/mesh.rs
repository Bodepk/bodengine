//! Pase GPU de mallas validadas por `lunar_render3d` (ADR-096).
//!
//! `wgpu` sigue confinado en `lunar_render`: este módulo solo consume la
//! geometría de solo lectura y las órdenes ya validadas por la capa CPU.

use std::collections::HashMap;
use std::num::NonZeroU64;

use lunar_render3d::{MeshData, MeshId, Renderer3D};
use wgpu::{
    BindGroup, BindGroupDescriptor, BindGroupEntry, BindGroupLayout, BindGroupLayoutDescriptor,
    BindGroupLayoutEntry, BindingResource, BindingType, BlendComponent, BlendFactor,
    BlendOperation, BlendState, Buffer, BufferBinding, BufferBindingType, BufferDescriptor,
    BufferUsages, ColorTargetState, ColorWrites, CompareFunction, DepthBiasState,
    DepthStencilState, Device, Extent3d, FragmentState, IndexFormat, MultisampleState,
    PipelineCompilationOptions, PipelineLayoutDescriptor, PrimitiveState, PrimitiveTopology, Queue,
    RenderPass, RenderPipeline, RenderPipelineDescriptor, ShaderModuleDescriptor, ShaderSource,
    ShaderStages, StencilState, Texture, TextureDescriptor, TextureDimension, TextureFormat,
    TextureUsages, TextureView, TextureViewDescriptor, VertexAttribute, VertexBufferLayout,
    VertexFormat, VertexState, VertexStepMode,
};

/// Vértices intercalados `(posición, normal, UV)` de `lunar_render3d`.
const MESH_VERTEX_STRIDE: u64 = 32;

/// Tamaño de la estructura WGSL: dos matrices y un `vec4`.
const MESH_UNIFORM_BYTES: u64 = 144;

/// Capacidad inicial del buffer de uniforms, en órdenes.
const MESH_INITIAL_DRAWS: usize = 64;

/// Una orden del frame ya resuelta, sin tocar la GPU (ADR-097).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeshDrawSnapshot {
    /// Handle opaco de la malla.
    pub mesh: u64,
    /// Matriz modelo de la orden.
    pub model: [f32; 16],
    /// Color final tras modular la malla y la orden.
    pub color: [f32; 4],
    /// Slot del buffer de uniforms que ocuparía la orden.
    pub slot: usize,
}

/// Instantánea CPU de lo que el pase 3D enviaría a la GPU (ADR-097).
#[derive(Debug, Clone, PartialEq)]
pub struct MeshFrameSnapshot {
    /// Matriz vista×proyección del frame.
    pub view_projection: [f32; 16],
    /// Órdenes en el orden en que fueron enviadas.
    pub draws: Vec<MeshDrawSnapshot>,
}

/// Resuelve colores y slots de un frame sin crear dispositivo ni surface.
#[must_use]
pub fn mesh_frame_snapshot(source: &Renderer3D) -> Option<MeshFrameSnapshot> {
    let mut draws = Vec::with_capacity(source.draws().len());
    for draw in source.draws() {
        let data = source.mesh_data(MeshId::from_u64(draw.mesh))?;
        let slot = draws.len();
        draws.push(MeshDrawSnapshot {
            mesh: draw.mesh,
            model: draw.model,
            color: combined_color(data.color, draw.color),
            slot,
        });
    }
    Some(MeshFrameSnapshot {
        view_projection: source.view_projection(),
        draws,
    })
}

/// Una malla ya subida a GPU, identificada por el handle opaco de `render3d`.
struct UploadedMesh {
    vertex: Buffer,
    index: Buffer,
    index_count: u32,
}

/// Posición de una orden dentro del buffer dinámico de uniforms.
struct MeshSlot {
    mesh: u64,
    offset: u32,
}

/// Estado GPU del pase 3D: pipeline, profundidad, buffers y órdenes del frame.
pub(super) struct MeshPass {
    pipeline: RenderPipeline,
    layout: BindGroupLayout,
    bind_group: BindGroup,
    uniform: Buffer,
    stride: u64,
    capacity: usize,
    uploaded: HashMap<u64, UploadedMesh>,
    slots: Vec<MeshSlot>,
    depth: Texture,
}

/// Color final: el color base de la malla modula el color de la orden.
pub(super) fn combined_color(base: [f32; 4], draw: [f32; 4]) -> [f32; 4] {
    let mut result = [0.0; 4];
    for (slot, (left, right)) in result.iter_mut().zip(base.into_iter().zip(draw)) {
        *slot = (left * right).clamp(0.0, 1.0);
    }
    result
}

/// Empaqueta la estructura WGSL en little endian; el resto del slot queda a cero.
pub(super) fn pack_uniform(
    destination: &mut [u8],
    view_projection: &[f32; 16],
    model: &[f32; 16],
    color: [f32; 4],
) {
    let values = view_projection
        .iter()
        .copied()
        .chain(model.iter().copied())
        .chain(color);
    for (index, value) in values.enumerate() {
        let offset = index * std::mem::size_of::<f32>();
        if let Some(bytes) = destination.get_mut(offset..offset + 4) {
            bytes.copy_from_slice(&value.to_le_bytes());
        }
    }
}

impl MeshPass {
    /// Crea el pipeline con profundidad y la textura inicial.
    pub(super) fn new(device: &Device, format: TextureFormat, width: u32, height: u32) -> Self {
        let stride = device
            .limits()
            .min_uniform_buffer_offset_alignment
            .max(MESH_UNIFORM_BYTES as u32) as u64;
        let shader = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("lunar mesh shader"),
            source: ShaderSource::Wgsl(std::borrow::Cow::Borrowed(include_str!("mesh.wgsl"))),
        });
        let layout = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("lunar mesh uniform layout"),
            entries: &[BindGroupLayoutEntry {
                binding: 0,
                visibility: ShaderStages::VERTEX | ShaderStages::FRAGMENT,
                ty: BindingType::Buffer {
                    ty: BufferBindingType::Uniform,
                    has_dynamic_offset: true,
                    min_binding_size: NonZeroU64::new(MESH_UNIFORM_BYTES),
                },
                count: None,
            }],
        });
        let pipeline_layout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: Some("lunar mesh pipeline layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let vertex_layout = VertexBufferLayout {
            array_stride: MESH_VERTEX_STRIDE,
            step_mode: VertexStepMode::Vertex,
            attributes: &[
                VertexAttribute {
                    format: VertexFormat::Float32x3,
                    offset: 0,
                    shader_location: 0,
                },
                VertexAttribute {
                    format: VertexFormat::Float32x3,
                    offset: 12,
                    shader_location: 1,
                },
                VertexAttribute {
                    format: VertexFormat::Float32x2,
                    offset: 24,
                    shader_location: 2,
                },
            ],
        };
        let blend = BlendState {
            color: BlendComponent {
                src_factor: BlendFactor::SrcAlpha,
                dst_factor: BlendFactor::OneMinusSrcAlpha,
                operation: BlendOperation::Add,
            },
            alpha: BlendComponent {
                src_factor: BlendFactor::One,
                dst_factor: BlendFactor::OneMinusSrcAlpha,
                operation: BlendOperation::Add,
            },
        };
        let pipeline = device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("lunar mesh pipeline"),
            layout: Some(&pipeline_layout),
            vertex: VertexState {
                module: &shader,
                entry_point: Some("vs"),
                compilation_options: PipelineCompilationOptions::default(),
                buffers: &[Some(vertex_layout)],
            },
            fragment: Some(FragmentState {
                module: &shader,
                entry_point: Some("fs"),
                compilation_options: PipelineCompilationOptions::default(),
                targets: &[Some(ColorTargetState {
                    format,
                    blend: Some(blend),
                    write_mask: ColorWrites::ALL,
                })],
            }),
            primitive: PrimitiveState {
                topology: PrimitiveTopology::TriangleList,
                cull_mode: None,
                ..PrimitiveState::default()
            },
            depth_stencil: Some(DepthStencilState {
                format: TextureFormat::Depth32Float,
                depth_write_enabled: Some(true),
                depth_compare: Some(CompareFunction::Less),
                stencil: StencilState::default(),
                bias: DepthBiasState::default(),
            }),
            multisample: MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        let (uniform, bind_group) = create_uniform(device, &layout, stride, MESH_INITIAL_DRAWS);
        let depth = create_depth(device, width, height);

        Self {
            pipeline,
            layout,
            bind_group,
            uniform,
            stride,
            capacity: MESH_INITIAL_DRAWS,
            uploaded: HashMap::new(),
            slots: Vec::new(),
            depth,
        }
    }

    /// Ajusta la textura de profundidad al tamaño actual de la surface.
    pub(super) fn resize(&mut self, device: &Device, width: u32, height: u32) {
        self.depth = create_depth(device, width, height);
    }

    /// Sube geometría nueva, descarta la retirada y empaqueta las órdenes del frame.
    pub(super) fn set_meshes(
        &mut self,
        device: &Device,
        queue: &Queue,
        source: &Renderer3D,
    ) -> bool {
        self.uploaded
            .retain(|id, _| source.mesh_data(MeshId::from_u64(*id)).is_some());
        for (id, data) in source.meshes() {
            let key = id.get();
            self.uploaded
                .entry(key)
                .or_insert_with(|| upload_mesh(device, queue, key, data));
        }

        let Some(frame) = mesh_frame_snapshot(source) else {
            return false;
        };
        if frame.draws.len() > self.capacity {
            let capacity = frame.draws.len().max(self.capacity.saturating_mul(2));
            let (uniform, bind_group) = create_uniform(device, &self.layout, self.stride, capacity);
            self.uniform = uniform;
            self.bind_group = bind_group;
            self.capacity = capacity;
        }

        let mut bytes = vec![0_u8; self.stride as usize * self.capacity];
        self.slots.clear();
        for draw in &frame.draws {
            let offset = (draw.slot as u64) * self.stride;
            pack_uniform(
                &mut bytes[offset as usize..],
                &frame.view_projection,
                &draw.model,
                draw.color,
            );
            self.slots.push(MeshSlot {
                mesh: draw.mesh,
                offset: offset as u32,
            });
        }
        queue.write_buffer(&self.uniform, 0, &bytes);
        true
    }

    /// Vista de profundidad para el pase principal del frame.
    pub(super) fn depth_view(&self) -> TextureView {
        self.depth.create_view(&TextureViewDescriptor::default())
    }

    /// Registra las órdenes acumuladas en un pase que ya tiene color y profundidad.
    pub(super) fn record<'a>(&'a self, pass: &mut RenderPass<'a>) {
        if self.slots.is_empty() {
            return;
        }
        pass.set_pipeline(&self.pipeline);
        for slot in &self.slots {
            let Some(mesh) = self.uploaded.get(&slot.mesh) else {
                continue;
            };
            pass.set_bind_group(0, &self.bind_group, &[slot.offset]);
            pass.set_vertex_buffer(0, mesh.vertex.slice(..));
            pass.set_index_buffer(mesh.index.slice(..), IndexFormat::Uint32);
            pass.draw_indexed(0..mesh.index_count, 0, 0..1);
        }
    }
}

fn create_depth(device: &Device, width: u32, height: u32) -> Texture {
    device.create_texture(&TextureDescriptor {
        label: Some("lunar mesh depth"),
        size: Extent3d {
            width: width.max(1),
            height: height.max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format: TextureFormat::Depth32Float,
        usage: TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    })
}

fn create_uniform(
    device: &Device,
    layout: &BindGroupLayout,
    stride: u64,
    capacity: usize,
) -> (Buffer, BindGroup) {
    let buffer = device.create_buffer(&BufferDescriptor {
        label: Some("lunar mesh uniforms"),
        size: stride * capacity as u64,
        usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let bind_group = device.create_bind_group(&BindGroupDescriptor {
        label: Some("lunar mesh uniform bind group"),
        layout,
        entries: &[BindGroupEntry {
            binding: 0,
            resource: BindingResource::Buffer(BufferBinding {
                buffer: &buffer,
                offset: 0,
                size: NonZeroU64::new(MESH_UNIFORM_BYTES),
            }),
        }],
    });
    (buffer, bind_group)
}

fn upload_mesh(device: &Device, queue: &Queue, id: u64, data: MeshData<'_>) -> UploadedMesh {
    let mut vertices = Vec::with_capacity(data.vertices.len() * 4);
    for value in data.vertices {
        vertices.extend_from_slice(&value.to_le_bytes());
    }
    let mut indices = Vec::with_capacity(data.indices.len() * 4);
    for value in data.indices {
        indices.extend_from_slice(&value.to_le_bytes());
    }
    let vertex = device.create_buffer(&BufferDescriptor {
        label: Some(&format!("lunar mesh {id} vertices")),
        size: vertices.len() as u64,
        usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    queue.write_buffer(&vertex, 0, &vertices);
    let index = device.create_buffer(&BufferDescriptor {
        label: Some(&format!("lunar mesh {id} indices")),
        size: indices.len() as u64,
        usage: BufferUsages::INDEX | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    queue.write_buffer(&index, 0, &indices);
    UploadedMesh {
        vertex,
        index,
        index_count: data.indices.len() as u32,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mesh_color_modulates_draw_color() {
        assert_eq!(
            combined_color([0.5, 1.0, 0.0, 1.0], [0.5, 0.25, 1.0, 0.75]),
            [0.25, 0.25, 0.0, 0.75]
        );
        assert_eq!(
            combined_color([2.0, -1.0, 0.5, 1.0], [1.0; 4]),
            [1.0, 0.0, 0.5, 1.0]
        );
    }

    #[test]
    fn uniforms_are_packed_without_gpu() {
        let mut bytes = vec![0_u8; (MESH_UNIFORM_BYTES + 112) as usize];
        let view = [1.0_f32; 16];
        let model = [2.0_f32; 16];
        pack_uniform(&mut bytes, &view, &model, [0.25, 0.5, 0.75, 1.0]);

        assert_eq!(f32::from_le_bytes(bytes[0..4].try_into().unwrap()), 1.0);
        assert_eq!(f32::from_le_bytes(bytes[64..68].try_into().unwrap()), 2.0);
        assert_eq!(
            f32::from_le_bytes(bytes[128..132].try_into().unwrap()),
            0.25
        );
        assert_eq!(f32::from_le_bytes(bytes[140..144].try_into().unwrap()), 1.0);
        assert!(
            bytes[MESH_UNIFORM_BYTES as usize..]
                .iter()
                .all(|byte| *byte == 0)
        );
    }

    #[test]
    fn mesh_shader_validates_without_a_device() {
        let module = wgpu::naga::front::wgsl::parse_str(include_str!("mesh.wgsl"))
            .expect("el WGSL debe parsearse");
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .expect("el WGSL debe validarse");
    }

    #[test]
    fn frame_snapshot_resolves_draw_data_without_gpu() {
        use lunar_render3d::MeshDraw;

        let vertices = [
            0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0,
            1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 1.0,
        ];
        let indices = vec![0, 1, 2];
        let mut source = Renderer3D::new();
        let mesh = source
            .define_mesh(&vertices, &indices, [0.5, 1.0, 1.0, 1.0])
            .expect("malla válida");
        assert!(source.set_camera(
            [0.0, 0.0, 3.0],
            [0.0; 3],
            [0.0, 1.0, 0.0],
            1.0,
            1.0,
            0.1,
            10.0
        ));
        let mut model = [0.0; 16];
        model[0] = 1.0;
        model[5] = 1.0;
        model[10] = 1.0;
        model[15] = 1.0;
        assert!(source.submit(&[MeshDraw {
            mesh: mesh.get(),
            model,
            color: [0.5, 0.5, 1.0, 1.0],
        }]));

        let frame = mesh_frame_snapshot(&source).expect("instantánea del frame");
        assert_eq!(frame.view_projection, source.view_projection());
        assert_eq!(frame.draws.len(), 1);
        let draw = frame.draws[0];
        assert_eq!(draw.mesh, mesh.get());
        assert_eq!(draw.model, model);
        assert_eq!(draw.color, [0.25, 0.5, 1.0, 1.0]);
        assert_eq!(draw.slot, 0);

        assert!(source.remove_mesh(mesh));
        assert_eq!(mesh_frame_snapshot(&source), None);
    }
}
