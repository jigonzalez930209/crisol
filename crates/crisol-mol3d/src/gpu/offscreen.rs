//! Offscreen scene pass with an exact depth buffer, composited into egui.

use egui_wgpu::wgpu;

use super::Resources;

/// The result of rendering one viewport offscreen.
pub(super) struct OffscreenScene {
    /// Command buffer that renders the scene.
    pub command: wgpu::CommandBuffer,
    /// Bind group sampling the rendered color texture.
    pub bind_group: wgpu::BindGroup,
    /// Rendered color texture.
    #[allow(dead_code)]
    pub color: wgpu::Texture,
    /// Exact depth texture.
    #[allow(dead_code)]
    pub depth: wgpu::Texture,
}

/// Render the uploaded instances into a transparent color target with depth testing.
pub(super) fn render(
    device: &wgpu::Device,
    resources: &mut Resources,
    id: u64,
    width: u32,
    height: u32,
) -> Option<OffscreenScene> {
    if !resources.buffers.contains_key(&id) {
        return None;
    }
    // A zero or oversized texture is a wgpu validation error, which aborts the frame. A
    // collapsed panel or a very large window can ask for either.
    let limit = device.limits().max_texture_dimension_2d;
    if width == 0 || height == 0 || width > limit || height > limit {
        return None;
    }
    // The textures and their bind group live as long as the viewport keeps its size:
    // creating them anew on every frame cost more than drawing the scene.
    let reuse = resources
        .targets
        .get(&id)
        .is_some_and(|target| target.width == width && target.height == height);
    if !reuse {
        let target = create_target(device, &resources.quad_layout, &resources.sampler, width, height);
        resources.targets.insert(id, target);
    }
    let target = resources.targets.get(&id)?;
    let buffers = resources.buffers.get(&id)?;
    let color_view = &target.color_view;
    let depth_view = &target.depth_view;
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("workbench_mol3d_scene_encoder"),
    });
    {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("workbench_mol3d_scene_pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: color_view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: depth_view,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_bind_group(0, &buffers.bind_group, &[]);
        if buffers.bond_count > 0 {
            pass.set_pipeline(&resources.bond_pipeline);
            pass.set_vertex_buffer(0, buffers.bonds.slice(..));
            pass.draw(0..6, 0..buffers.bond_count);
        }
        if buffers.sphere_count > 0 {
            pass.set_pipeline(&resources.sphere_pipeline);
            pass.set_vertex_buffer(0, buffers.spheres.slice(..));
            pass.draw(0..6, 0..buffers.sphere_count);
        }
    }
    Some(OffscreenScene {
        command: encoder.finish(),
        bind_group: target.bind_group.clone(),
        color: target.color.clone(),
        depth: target.depth.clone(),
    })
}

/// The offscreen textures of one viewport, kept between frames.
pub(super) struct Target {
    width: u32,
    height: u32,
    color: wgpu::Texture,
    depth: wgpu::Texture,
    color_view: wgpu::TextureView,
    depth_view: wgpu::TextureView,
    bind_group: wgpu::BindGroup,
}

fn create_target(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    sampler: &wgpu::Sampler,
    width: u32,
    height: u32,
) -> Target {
    let size = wgpu::Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    };
    let color = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("workbench_mol3d_scene_color"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let depth = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("workbench_mol3d_scene_depth"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Depth32Float,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let color_view = color.create_view(&wgpu::TextureViewDescriptor::default());
    let depth_view = depth.create_view(&wgpu::TextureViewDescriptor::default());
    let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("workbench_mol3d_quad_bind_group"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&color_view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
        ],
    });
    Target {
        width,
        height,
        color,
        depth,
        color_view,
        depth_view,
        bind_group,
    }
}
