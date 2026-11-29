use super::*;
use crate::plot::axis::Transform;
use crate::plot::{Bounds, Plot, PlotState, Scale, Series};
use egui::{Rect, pos2};

#[test]
fn supported_formats_are_accepted() {
    assert!(set_output_format(wgpu::TextureFormat::Bgra8UnormSrgb));
    assert!(set_output_format(wgpu::TextureFormat::Rgba8Unorm));
    assert!(!set_output_format(wgpu::TextureFormat::R32Float));
    assert!(set_output_format(wgpu::TextureFormat::Bgra8UnormSrgb));
}

#[test]
fn a_line_series_collects_screen_points() {
    let data = [[0.0, 0.0], [1.0, 1.0], [2.0, 0.5]];
    let plot = Plot::new("gpu-test").series(Series::line("v", &data));
    let transform = Transform {
        frame: Rect::from_min_max(pos2(0.0, 0.0), pos2(200.0, 100.0)),
        view: Bounds::from_corners([0.0, 0.0], [2.0, 1.0]),
        x_scale: Scale::Linear,
        y_scale: Scale::Linear,
        y2: None,
    };
    let lines = collect(
        &plot,
        &transform,
        &PlotState::default(),
        &crisol_ui_kit::theme::Theme::dark(),
    );
    assert_eq!(lines.len(), 1);
    assert!(lines[0].points.len() >= 2);
}

fn test_device() -> Option<(wgpu::Device, wgpu::Queue)> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())).ok()?;
    pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("workbench_plot_gpu_test"),
        required_features: wgpu::Features::empty(),
        required_limits: wgpu::Limits::default(),
        experimental_features: wgpu::ExperimentalFeatures::disabled(),
        memory_hints: wgpu::MemoryHints::default(),
        trace: wgpu::Trace::Off,
    }))
    .ok()
}

#[test]
fn the_line_buffer_cache_is_bounded_on_a_real_device() {
    let Some((device, _queue)) = test_device() else {
        return;
    };
    let mut resources = Resources::new(&device);
    let vertex = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("workbench_plot_gpu_test_vertex"),
        size: 4,
        usage: wgpu::BufferUsages::VERTEX,
        mapped_at_creation: false,
    });
    let uniform = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("workbench_plot_gpu_test_uniform"),
        size: std::mem::size_of::<Uniform>() as u64,
        usage: wgpu::BufferUsages::UNIFORM,
        mapped_at_creation: false,
    });
    let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("workbench_plot_gpu_test_bind_group"),
        layout: &resources.layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                buffer: &uniform,
                offset: 0,
                size: None,
            }),
        }],
    });
    for id in 0..=MAX_LINE_BUFFERS as u64 {
        insert_line(
            &mut resources.lines,
            id,
            LineBuffer {
                vertex: vertex.clone(),
                bind_group: bind_group.clone(),
                vertices: 0,
            },
        );
    }
    assert!(resources.lines.len() < MAX_LINE_BUFFERS);
    assert!(resources.lines.contains_key(&(MAX_LINE_BUFFERS as u64)));
}
