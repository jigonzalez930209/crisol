//! Filters that can be applied from the chart's analysis menu.

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use super::analysis::savgol;

/// A filter available from the analysis menu.
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
#[non_exhaustive]
pub enum FilterKind {
    /// Savitzky-Golay polynomial smoothing.
    SavitzkyGolay,
    /// A centered moving average.
    MovingAverage,
    /// A Gaussian-weighted moving average.
    Gaussian,
    /// A centered median filter for impulsive noise.
    Median,
    /// A first-order exponential low-pass filter.
    LowPass,
    /// A second-order IIR notch at [`FilterSettings::notch_frequency`].
    Notch,
}

impl FilterKind {
    /// Every filter, in menu order.
    pub const ALL: [Self; 6] = [
        Self::SavitzkyGolay,
        Self::MovingAverage,
        Self::Gaussian,
        Self::Median,
        Self::LowPass,
        Self::Notch,
    ];

    /// The menu label.
    pub const fn label(self) -> &'static str {
        match self {
            Self::SavitzkyGolay => "Savitzky–Golay",
            Self::MovingAverage => "Moving average",
            Self::Gaussian => "Gaussian",
            Self::Median => "Median",
            Self::LowPass => "Low-pass (exponential)",
            Self::Notch => "Notch (band-stop)",
        }
    }
}

/// Parameters shared by the filters.
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(try_from = "FilterSettingsRepr"))]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FilterSettings {
    /// Savitzky-Golay window, forced odd and at least 3.
    pub savgol_window: usize,
    /// Savitzky-Golay polynomial order.
    pub savgol_order: usize,
    /// Moving-average window.
    pub moving_window: usize,
    /// Gaussian standard deviation in samples.
    pub gaussian_sigma: f64,
    /// Median window.
    pub median_window: usize,
    /// Exponential low-pass coefficient in `(0, 1]`.
    pub lowpass_alpha: f64,
    /// Notch center frequency in cycles per sample, `(0, 0.5)`.
    pub notch_frequency: f64,
    /// Notch quality factor: higher is narrower.
    pub notch_q: f64,
}

#[cfg(feature = "serde")]
#[derive(Deserialize)]
#[serde(default)]
struct FilterSettingsRepr {
    savgol_window: usize,
    savgol_order: usize,
    moving_window: usize,
    gaussian_sigma: f64,
    median_window: usize,
    lowpass_alpha: f64,
    notch_frequency: f64,
    notch_q: f64,
}

#[cfg(feature = "serde")]
impl Default for FilterSettingsRepr {
    fn default() -> Self {
        let settings = FilterSettings::default();
        Self {
            savgol_window: settings.savgol_window,
            savgol_order: settings.savgol_order,
            moving_window: settings.moving_window,
            gaussian_sigma: settings.gaussian_sigma,
            median_window: settings.median_window,
            lowpass_alpha: settings.lowpass_alpha,
            notch_frequency: settings.notch_frequency,
            notch_q: settings.notch_q,
        }
    }
}

#[cfg(feature = "serde")]
impl TryFrom<FilterSettingsRepr> for FilterSettings {
    type Error = String;

    fn try_from(repr: FilterSettingsRepr) -> Result<Self, Self::Error> {
        Ok(Self {
            savgol_window: repr.savgol_window,
            savgol_order: repr.savgol_order,
            moving_window: repr.moving_window,
            gaussian_sigma: repr.gaussian_sigma,
            median_window: repr.median_window,
            lowpass_alpha: repr.lowpass_alpha,
            notch_frequency: repr.notch_frequency,
            notch_q: repr.notch_q,
        }
        .sanitized())
    }
}

impl FilterSettings {
    /// Clamp every parameter to a range the filters can run in bounded memory.
    fn sanitized(self) -> Self {
        Self {
            savgol_window: self.savgol_window.clamp(3, 1024),
            savgol_order: self.savgol_order.min(128),
            moving_window: self.moving_window.clamp(3, 1024),
            gaussian_sigma: if self.gaussian_sigma.is_finite() {
                self.gaussian_sigma.abs().clamp(0.25, 128.0)
            } else {
                2.0
            },
            median_window: self.median_window.clamp(3, 1024),
            lowpass_alpha: if self.lowpass_alpha.is_finite() {
                self.lowpass_alpha.clamp(0.01, 1.0)
            } else {
                0.25
            },
            notch_frequency: if self.notch_frequency.is_finite() {
                self.notch_frequency.clamp(1.0e-4, 0.499)
            } else {
                0.1
            },
            notch_q: if self.notch_q.is_finite() {
                self.notch_q.clamp(0.1, 1.0e6)
            } else {
                10.0
            },
        }
    }
}

impl Default for FilterSettings {
    fn default() -> Self {
        Self {
            savgol_window: 11,
            savgol_order: 3,
            moving_window: 7,
            gaussian_sigma: 2.0,
            median_window: 5,
            lowpass_alpha: 0.25,
            notch_frequency: 0.1,
            notch_q: 10.0,
        }
    }
}

/// Apply `filters` to the y values, preserving x.
pub fn apply_filters(data: &[[f64; 2]], filters: &[FilterKind], settings: &FilterSettings) -> Vec<[f64; 2]> {
    if filters.is_empty() {
        return data.to_vec();
    }
    let settings = &settings.sanitized();
    let mut values = data.iter().map(|point| point[1]).collect::<Vec<_>>();
    for filter in filters {
        values = apply(*filter, &values, settings);
    }
    data.iter()
        .zip(values)
        .map(|(point, value)| [point[0], value])
        .collect()
}

fn apply(filter: FilterKind, values: &[f64], settings: &FilterSettings) -> Vec<f64> {
    if values.is_empty() {
        return Vec::new();
    }
    match filter {
        FilterKind::SavitzkyGolay => {
            let window = odd(settings.savgol_window);
            let order = settings.savgol_order.min(window.saturating_sub(2)).max(1);
            savgol(values, window, order)
        }
        FilterKind::MovingAverage => moving(values, odd(settings.moving_window), Window::Mean),
        FilterKind::Gaussian => gaussian(values, settings.gaussian_sigma.abs().max(0.25)),
        FilterKind::Median => moving(values, odd(settings.median_window), Window::Median),
        FilterKind::LowPass => {
            let alpha = settings.lowpass_alpha.clamp(0.01, 1.0);
            let mut out = Vec::with_capacity(values.len());
            let mut previous = values[0];
            for value in values {
                previous += alpha * (value - previous);
                out.push(previous);
            }
            out
        }
        FilterKind::Notch => notch(values, settings.notch_frequency, settings.notch_q),
    }
}

/// Second-order IIR notch (band-stop) at `frequency` cycles per sample.
fn notch(values: &[f64], frequency: f64, q: f64) -> Vec<f64> {
    let frequency = frequency.clamp(1.0e-4, 0.499);
    let q = q.max(0.1);
    let omega = std::f64::consts::TAU * frequency;
    let alpha = omega.sin() / (2.0 * q);
    let a0 = 1.0 + alpha;
    let b0 = 1.0 / a0;
    let b1 = -2.0 * omega.cos() / a0;
    let a1 = -2.0 * omega.cos() / a0;
    let a2 = (1.0 - alpha) / a0;
    let mut x1 = values.first().copied().unwrap_or(0.0);
    let mut x2 = x1;
    let mut y1 = 0.0;
    let mut y2 = 0.0;
    values
        .iter()
        .map(|&x| {
            let y = b0 * x + b1 * x1 + b0 * x2 - a1 * y1 - a2 * y2;
            x2 = x1;
            x1 = x;
            y2 = y1;
            y1 = y;
            y
        })
        .collect()
}

enum Window {
    Mean,
    Median,
}

fn moving(values: &[f64], window: usize, kind: Window) -> Vec<f64> {
    let half = window / 2;
    (0..values.len())
        .map(|index| {
            let mut samples = Vec::with_capacity(window);
            for offset in 0..window {
                let source = (index as i64 + offset as i64 - half as i64)
                    .clamp(0, values.len().saturating_sub(1) as i64) as usize;
                samples.push(values[source]);
            }
            match kind {
                Window::Mean => samples.iter().sum::<f64>() / samples.len() as f64,
                Window::Median => {
                    samples.sort_by(f64::total_cmp);
                    samples[samples.len() / 2]
                }
            }
        })
        .collect()
}

fn gaussian(values: &[f64], sigma: f64) -> Vec<f64> {
    let radius = (3.0 * sigma).ceil() as usize;
    let weights = (-(radius as i64)..=radius as i64)
        .map(|offset| (-(offset as f64).powi(2) / (2.0 * sigma * sigma)).exp())
        .collect::<Vec<_>>();
    let total = weights.iter().sum::<f64>();
    (0..values.len())
        .map(|index| {
            let mut sum = 0.0;
            for (offset, weight) in (-(radius as i64)..=radius as i64).zip(&weights) {
                let source = (index as i64 + offset).clamp(0, values.len().saturating_sub(1) as i64) as usize;
                sum += values[source] * weight;
            }
            sum / total
        })
        .collect()
}

fn odd(window: usize) -> usize {
    let window = window.max(3);
    if window.is_multiple_of(2) { window + 1 } else { window }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(feature = "serde")]
    #[test]
    fn forged_filter_parameters_are_clamped() {
        let settings: FilterSettings = serde_json::from_str(
            r#"{"gaussian_sigma":1e9,"savgol_order":50000,"moving_window":1000000000,"notch_q":-5}"#,
        )
        .expect("settings");
        assert!(settings.gaussian_sigma <= 128.0);
        assert!(settings.savgol_order <= 128);
        assert!(settings.moving_window <= 1024);
        assert!(settings.notch_q >= 0.1);
        let data = [[0.0, 0.0]; 8];
        let _ = apply_filters(&data, &FilterKind::ALL, &settings);
    }

    fn spike() -> Vec<[f64; 2]> {
        (0..21)
            .map(|index| [f64::from(index), if index == 10 { 10.0 } else { 0.0 }])
            .collect()
    }

    #[test]
    fn every_filter_keeps_the_x_values_and_length() {
        let data = spike();
        let settings = FilterSettings::default();
        for filter in FilterKind::ALL {
            let filtered = apply_filters(&data, &[filter], &settings);
            assert_eq!(filtered.len(), data.len(), "{filter:?}");
            assert!(filtered.iter().zip(&data).all(|(a, b)| a[0] == b[0]));
        }
    }

    #[test]
    fn the_notch_removes_its_center_frequency() {
        let samples = 1024;
        let tone = 0.125;
        let data: Vec<[f64; 2]> = (0..samples)
            .map(|index| {
                let t = index as f64;
                [t, (std::f64::consts::TAU * tone * t).sin() + 0.5]
            })
            .collect();
        let settings = FilterSettings {
            notch_frequency: tone,
            notch_q: 20.0,
            ..FilterSettings::default()
        };
        let filtered = apply_filters(&data, &[FilterKind::Notch], &settings);
        let amplitude = |values: &[[f64; 2]]| {
            values
                .iter()
                .skip(100)
                .map(|point| point[1] * (std::f64::consts::TAU * tone * point[0]).sin())
                .sum::<f64>()
                / (values.len() - 100) as f64
                * 2.0
        };
        assert!(amplitude(&filtered) < amplitude(&data) * 0.05);
        let mean = filtered.iter().skip(100).map(|point| point[1]).sum::<f64>() / (samples - 100) as f64;
        assert!((mean - 0.5).abs() < 0.01, "{mean}");
    }

    #[test]
    fn savgol_preserves_a_straight_line() {
        let data = (0..21)
            .map(|index| [f64::from(index), 2.0 * f64::from(index) + 1.0])
            .collect::<Vec<_>>();
        let filtered = apply_filters(&data, &[FilterKind::SavitzkyGolay], &FilterSettings::default());
        // The clamped window ends are the only places a straight line can bend.
        for (point, expected) in filtered.iter().zip(&data).skip(6).take(filtered.len() - 12) {
            assert!((point[1] - expected[1]).abs() < 1.0e-6);
        }
    }

    #[test]
    fn moving_average_and_gaussian_reduce_a_spike() {
        let settings = FilterSettings::default();
        for filter in [FilterKind::MovingAverage, FilterKind::Gaussian] {
            let filtered = apply_filters(&spike(), &[filter], &settings);
            assert!(filtered[10][1] < 10.0, "{filter:?}");
            assert!(filtered[10][1] > 0.0, "{filter:?}");
        }
    }

    #[test]
    fn median_removes_a_single_outlier() {
        let filtered = apply_filters(&spike(), &[FilterKind::Median], &FilterSettings::default());
        assert_eq!(filtered[10][1], 0.0);
    }

    #[test]
    fn the_low_pass_moves_toward_the_input() {
        let data = [[0.0, 0.0], [1.0, 10.0], [2.0, 10.0]];
        let filtered = apply_filters(&data, &[FilterKind::LowPass], &FilterSettings::default());
        assert!(filtered[1][1] > 0.0 && filtered[1][1] < 10.0);
        assert!(filtered[2][1] > filtered[1][1]);
    }
}
