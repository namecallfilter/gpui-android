// Adapted from Compose Material 3 1.5.0, `compose/material3/material3/src/androidMain/kotlin/androidx/compose/material3/internal/colorUtil/HCTSolver.android.kt`.
//
// Copyright 2024 The Android Open Source Project
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
//      http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

//! The color of a hue, a chroma and an L*, or the nearest one that sRGB has.

#![expect(
	clippy::unreadable_literal,
	reason = "the constants are upstream's, digit for digit"
)]

use std::f64::consts::PI;

use super::cam_utils::{argb_from_linrgb_components, argb_from_lstar, signum, y_from_lstar};
use super::frame::Frame;

const SCALED_DISCOUNT_FROM_LINRGB: [[f64; 3]; 3] = [
	[
		0.001200833568784504,
		0.002389694492170889,
		0.0002795742885861124,
	],
	[
		0.0005891086651375999,
		0.0029785502573438758,
		0.0003270666104008398,
	],
	[
		0.00010146692491640572,
		0.0005364214359186694,
		0.0032979401770712076,
	],
];

const LINRGB_FROM_SCALED_DISCOUNT: [[f64; 3]; 3] = [
	[1373.2198709594231, -1100.4251190754821, -7.278681089101213],
	[-271.815969077903, 559.6580465940733, -32.46047482791194],
	[1.9622899599665666, -57.173814538844006, 308.7233197812385],
];

const Y_FROM_LINRGB: [f64; 3] = [0.2126, 0.7152, 0.0722];

/// Lookup table for plane in XYZ's Y axis (relative luminance) that corresponds to a given L* in
/// L*a*b*. HCT's T is L*, and XYZ's Y is directly correlated to linear RGB, this table allows us to
/// thus find the intersection between HCT and RGB, giving a solution to the RGB coordinates that
/// correspond to a given set of HCT coordinates.
const CRITICAL_PLANES: [f64; 255] = [
	0.015176349177441876,
	0.045529047532325624,
	0.07588174588720938,
	0.10623444424209313,
	0.13658714259697685,
	0.16693984095186062,
	0.19729253930674434,
	0.2276452376616281,
	0.2579979360165119,
	0.28835063437139563,
	0.3188300904430532,
	0.350925934958123,
	0.3848314933096426,
	0.42057480301049466,
	0.458183274052838,
	0.4976837250274023,
	0.5391024159806381,
	0.5824650784040898,
	0.6277969426914107,
	0.6751227633498623,
	0.7244668422128921,
	0.775853049866786,
	0.829304845476233,
	0.8848452951698498,
	0.942497089126609,
	1.0022825574869039,
	1.0642236851973577,
	1.1283421258858297,
	1.1946592148522128,
	1.2631959812511864,
	1.3339731595349034,
	1.407011200216447,
	1.4823302800086415,
	1.5599503113873272,
	1.6398909516233677,
	1.7221716113234105,
	1.8068114625156377,
	1.8938294463134073,
	1.9832442801866852,
	2.075074464868551,
	2.1693382909216234,
	2.2660538449872063,
	2.36523901573795,
	2.4669114995532007,
	2.5710888059345764,
	2.6777882626779785,
	2.7870270208169257,
	2.898822059350997,
	3.0131901897720907,
	3.1301480604002863,
	3.2497121605402226,
	3.3718988244681087,
	3.4967242352587946,
	3.624204428461639,
	3.754355295633311,
	3.887192587735158,
	4.022731918402185,
	4.160988767090289,
	4.301978482107941,
	4.445716283538092,
	4.592217266055746,
	4.741496401646282,
	4.893568542229298,
	5.048448422192488,
	5.20615066083972,
	5.3666897647573375,
	5.5300801301023865,
	5.696336044816294,
	5.865471690767354,
	6.037501145825082,
	6.212438385869475,
	6.390297286737924,
	6.571091626112461,
	6.7548350853498045,
	6.941541251256611,
	7.131223617812143,
	7.323895587840543,
	7.5195704746346665,
	7.7182615035334345,
	7.919981813454504,
	8.124744458384042,
	8.332562408825165,
	8.543448553206703,
	8.757415699253682,
	8.974476575321063,
	9.194643831691977,
	9.417930041841839,
	9.644347703669503,
	9.873909240696694,
	10.106627003236781,
	10.342513269534024,
	10.58158024687427,
	10.8238400726681,
	11.069304815507364,
	11.317986476196008,
	11.569896988756009,
	11.825048221409341,
	12.083451977536606,
	12.345119996613247,
	12.610063955123938,
	12.878295467455942,
	13.149826086772048,
	13.42466730586372,
	13.702830557985108,
	13.984327217668513,
	14.269168601521828,
	14.55736596900856,
	14.848930523210871,
	15.143873411576273,
	15.44220572664832,
	15.743938506781891,
	16.04908273684337,
	16.35764934889634,
	16.66964922287304,
	16.985093187232053,
	17.30399201960269,
	17.62635644741625,
	17.95219714852476,
	18.281524751807332,
	18.614349837764564,
	18.95068293910138,
	19.290534541298456,
	19.633915083172692,
	19.98083495742689,
	20.331304511189067,
	20.685334046541502,
	21.042933821039977,
	21.404114048223256,
	21.76888489811322,
	22.137256497705877,
	22.50923893145328,
	22.884842241736916,
	23.264076429332462,
	23.6469514538663,
	24.033477234264016,
	24.42366364919083,
	24.817520537484558,
	25.21505769858089,
	25.61628489293138,
	26.021211842414342,
	26.429848230738664,
	26.842203703840827,
	27.258287870275353,
	27.678110301598522,
	28.10168053274597,
	28.529008062403893,
	28.96010235337422,
	29.39497283293396,
	29.83362889318845,
	30.276079891419332,
	30.722335150426627,
	31.172403958865512,
	31.62629557157785,
	32.08401920991837,
	32.54558406207592,
	33.010999283389665,
	33.4802739966603,
	33.953417292456834,
	34.430438229418264,
	34.911345834551085,
	35.39614910352207,
	35.88485700094671,
	36.37747846067349,
	36.87402238606382,
	37.37449765026789,
	37.87891309649659,
	38.38727753828926,
	38.89959975977785,
	39.41588851594697,
	39.93615253289054,
	40.460400508064545,
	40.98864111053629,
	41.520882981230194,
	42.05713473317016,
	42.597404951718396,
	43.141702194811224,
	43.6900349931913,
	44.24241185063697,
	44.798841244188324,
	45.35933162437017,
	45.92389141541209,
	46.49252901546552,
	47.065252796817916,
	47.64207110610409,
	48.22299226451468,
	48.808024568002054,
	49.3971762874833,
	49.9904556690408,
	50.587870934119984,
	51.189430279724725,
	51.79514187861014,
	52.40501387947288,
	53.0190544071392,
	53.637271562750364,
	54.259673423945976,
	54.88626804504493,
	55.517063457223934,
	56.15206766869424,
	56.79128866487574,
	57.43473440856916,
	58.08241284012621,
	58.734331877617365,
	59.39049941699807,
	60.05092333227251,
	60.715611475655585,
	61.38457167773311,
	62.057811747619894,
	62.7353394731159,
	63.417162620860914,
	64.10328893648692,
	64.79372614476921,
	65.48848194977529,
	66.18756403501224,
	66.89098006357258,
	67.59873767827808,
	68.31084450182222,
	69.02730813691093,
	69.74813616640164,
	70.47333615344107,
	71.20291564160104,
	71.93688215501312,
	72.67524319850172,
	73.41800625771542,
	74.16517879925733,
	74.9167682708136,
	75.67278210128072,
	76.43322770089146,
	77.1981124613393,
	77.96744375590167,
	78.74122893956174,
	79.51947534912904,
	80.30219030335869,
	81.08938110306934,
	81.88105503125999,
	82.67721935322541,
	83.4778813166706,
	84.28304815182372,
	85.09272707154808,
	85.90692527145302,
	86.72564993000343,
	87.54890820862819,
	88.3767072518277,
	89.2090541872801,
	90.04595612594655,
	90.88742016217518,
	91.73345337380438,
	92.58406282226491,
	93.43925555268066,
	94.29903859396902,
	95.16341895893969,
	96.03240364439274,
	96.9059996312159,
	97.78421388448044,
	98.6670533535366,
	99.55452497210776,
];

/// A point in linear RGB, each coordinate from 0 to 100, or `NONE`.
type Point = [f64; 3];

/// Upstream's `doubleArrayOf(-1.0, -1.0, -1.0)`, which stands for no point.
const NONE: Point = [-1.0, -1.0, -1.0];

fn sanitize_radians(angle: f64) -> f64 {
	(angle + PI * 8.) % (PI * 2.)
}

fn true_delinearized(rgb_component: f64) -> f64 {
	let normalized = rgb_component / 100.0;
	let delinearized = if normalized <= 0.0031308 {
		normalized * 12.92
	} else {
		1.055 * normalized.powf(1.0 / 2.4) - 0.055
	};
	delinearized * 255.
}

fn chromatic_adaptation(component: f64) -> f64 {
	let af = component.abs().powf(0.42);
	signum(component) * 400.0 * af / (af + 27.13)
}

fn hue_of(linrgb: Point) -> f64 {
	let matrix = SCALED_DISCOUNT_FROM_LINRGB;
	let r_d = linrgb[0] * matrix[0][0] + linrgb[1] * matrix[0][1] + linrgb[2] * matrix[0][2];
	let g_d = linrgb[0] * matrix[1][0] + linrgb[1] * matrix[1][1] + linrgb[2] * matrix[1][2];
	let b_d = linrgb[0] * matrix[2][0] + linrgb[1] * matrix[2][1] + linrgb[2] * matrix[2][2];

	let r_a = chromatic_adaptation(r_d);
	let g_a = chromatic_adaptation(g_d);
	let b_a = chromatic_adaptation(b_d);
	let a = (11.0 * r_a + -12.0 * g_a + b_a) / 11.0;
	let b = (r_a + g_a - 2.0 * b_a) / 9.0;
	b.atan2(a)
}

#[expect(clippy::similar_names, reason = "upstream's names for the two angles")]
fn are_in_cyclic_order(a: f64, b: f64, c: f64) -> bool {
	let delta_ab = sanitize_radians(b - a);
	let delta_ac = sanitize_radians(c - a);
	delta_ab < delta_ac
}

#[expect(
	clippy::float_cmp,
	reason = "upstream compares exactly: a segment of no length"
)]
fn intercept(source: f64, mid: f64, target: f64) -> f64 {
	if target == source {
		return target;
	}
	(mid - source) / (target - source)
}

fn lerp_point(source: Point, t: f64, target: Point) -> Point {
	[
		source[0] + (target[0] - source[0]) * t,
		source[1] + (target[1] - source[1]) * t,
		source[2] + (target[2] - source[2]) * t,
	]
}

fn set_coordinate(source: Point, coordinate: f64, target: Point, axis: usize) -> Point {
	let t = intercept(source[axis], coordinate, target[axis]);
	lerp_point(source, t, target)
}

fn is_bounded(x: f64) -> bool {
	(0.0..=100.0).contains(&x)
}

fn nth_vertex(y: f64, n: u8) -> Point {
	let k_r = Y_FROM_LINRGB[0];
	let k_g = Y_FROM_LINRGB[1];
	let k_b = Y_FROM_LINRGB[2];
	let coord_a = if n % 4 <= 1 { 0.0 } else { 100.0 };
	let coord_b = if n.is_multiple_of(2) { 0.0 } else { 100.0 };
	if n < 4 {
		let r = (y - coord_a * k_g - coord_b * k_b) / k_r;
		if is_bounded(r) {
			[r, coord_a, coord_b]
		} else {
			NONE
		}
	} else if n < 8 {
		let g = (y - coord_b * k_r - coord_a * k_b) / k_g;
		if is_bounded(g) {
			[coord_b, g, coord_a]
		} else {
			NONE
		}
	} else {
		let b = (y - coord_a * k_r - coord_b * k_g) / k_b;
		if is_bounded(b) {
			[coord_a, coord_b, b]
		} else {
			NONE
		}
	}
}

fn bisect_to_segment(y: f64, target_hue: f64) -> [Point; 2] {
	let mut left = NONE;
	let mut right = left;
	let mut left_hue = 0.0;
	let mut right_hue = 0.0;
	let mut initialized = false;
	let mut uncut = true;
	for n in 0..=11 {
		let mid = nth_vertex(y, n);
		if mid[0] < 0. {
			continue;
		}
		let mid_hue = hue_of(mid);
		if !initialized {
			left = mid;
			right = mid;
			left_hue = mid_hue;
			right_hue = mid_hue;
			initialized = true;
			continue;
		}
		if uncut || are_in_cyclic_order(left_hue, mid_hue, right_hue) {
			uncut = false;
			if are_in_cyclic_order(left_hue, target_hue, mid_hue) {
				right = mid;
				right_hue = mid_hue;
			} else {
				left = mid;
				left_hue = mid_hue;
			}
		}
	}
	[left, right]
}

#[expect(
	clippy::cast_possible_truncation,
	reason = "upstream's `toInt`: a channel of 0 to 255 less a half, rounded down"
)]
fn critical_plane_below(x: f64) -> i32 {
	(x - 0.5).floor() as i32
}

#[expect(
	clippy::cast_possible_truncation,
	reason = "upstream's `toInt`: a channel of 0 to 255 less a half, rounded up"
)]
fn critical_plane_above(x: f64) -> i32 {
	(x - 0.5).ceil() as i32
}

#[expect(
	clippy::float_cmp,
	reason = "upstream compares exactly: a segment that does not move along an axis"
)]
fn bisect_to_limit(y: f64, target_hue: f64) -> u32 {
	let [mut left, mut right] = bisect_to_segment(y, target_hue);
	let mut left_hue = hue_of(left);
	for axis in 0..=2 {
		if left[axis] != right[axis] {
			let mut l_plane;
			let mut r_plane;
			if left[axis] < right[axis] {
				l_plane = critical_plane_below(true_delinearized(left[axis]));
				r_plane = critical_plane_above(true_delinearized(right[axis]));
			} else {
				l_plane = critical_plane_above(true_delinearized(left[axis]));
				r_plane = critical_plane_below(true_delinearized(right[axis]));
			}
			for _ in 0..=7 {
				if (r_plane - l_plane).abs() <= 1 {
					break;
				}
				let m_plane = (l_plane + r_plane).div_euclid(2);
				let mid_plane_coordinate = CRITICAL_PLANES[usize::try_from(m_plane)
					.expect("a plane between two planes of the table is in the table")];
				let mid = set_coordinate(left, mid_plane_coordinate, right, axis);
				let mid_hue = hue_of(mid);
				if are_in_cyclic_order(left_hue, target_hue, mid_hue) {
					right = mid;
					r_plane = m_plane;
				} else {
					left = mid;
					left_hue = mid_hue;
					l_plane = m_plane;
				}
			}
		}
	}
	argb_from_linrgb_components(
		f64::midpoint(left[0], right[0]),
		f64::midpoint(left[1], right[1]),
		f64::midpoint(left[2], right[2]),
	)
}

fn inverse_chromatic_adaptation(adapted: f64) -> f64 {
	let adapted_abs = adapted.abs();
	let base = f64::max(0.0, 27.13 * adapted_abs / (400.0 - adapted_abs));
	signum(adapted) * base.powf(1.0 / 0.42)
}

/// The color of `hue_radians` and `chroma` whose Y is `y`, or `None` if sRGB has none.
#[expect(
	clippy::many_single_char_names,
	reason = "upstream's names for the quantities of CAM16"
)]
fn find_result_by_j(hue_radians: f64, chroma: f64, y: f64) -> Option<u32> {
	let mut j = y.sqrt() * 11.0;
	let viewing_conditions = Frame::default();
	let t_inner_coeff = 1. / (1.64 - 0.29_f64.powf(f64::from(viewing_conditions.n))).powf(0.73);
	let e_hue = 0.25 * ((hue_radians + 2.0).cos() + 3.8);
	let p1 = e_hue
		* (50000.0 / 13.0)
		* f64::from(viewing_conditions.nc)
		* f64::from(viewing_conditions.ncb);
	let h_sin = hue_radians.sin();
	let h_cos = hue_radians.cos();
	for iteration_round in 0..=4 {
		let j_normalized = j / 100.0;
		let alpha = if chroma == 0.0 || j == 0.0 {
			0.0
		} else {
			chroma / j_normalized.sqrt()
		};
		let t = (alpha * t_inner_coeff).powf(1.0 / 0.9);
		let ac_exponent = 1.0 / f64::from(viewing_conditions.c) / f64::from(viewing_conditions.z);
		let ac = f64::from(viewing_conditions.aw) * j_normalized.powf(ac_exponent);
		let p2 = ac / f64::from(viewing_conditions.nbb);
		let gamma = 23.0 * (p2 + 0.305) * t / (23.0 * p1 + 11. * t * h_cos + 108.0 * t * h_sin);
		let a = gamma * h_cos;
		let b = gamma * h_sin;
		let r_a = (460.0 * p2 + 451.0 * a + 288.0 * b) / 1403.0;
		let g_a = (460.0 * p2 - 891.0 * a - 261.0 * b) / 1403.0;
		let b_a = (460.0 * p2 - 220.0 * a - 6300.0 * b) / 1403.0;
		let r_c_scaled = inverse_chromatic_adaptation(r_a);
		let g_c_scaled = inverse_chromatic_adaptation(g_a);
		let b_c_scaled = inverse_chromatic_adaptation(b_a);
		let matrix = LINRGB_FROM_SCALED_DISCOUNT;
		let linrgb_r =
			r_c_scaled * matrix[0][0] + g_c_scaled * matrix[0][1] + b_c_scaled * matrix[0][2];
		let linrgb_g =
			r_c_scaled * matrix[1][0] + g_c_scaled * matrix[1][1] + b_c_scaled * matrix[1][2];
		let linrgb_b =
			r_c_scaled * matrix[2][0] + g_c_scaled * matrix[2][1] + b_c_scaled * matrix[2][2];
		if linrgb_r < 0. || linrgb_g < 0. || linrgb_b < 0. {
			return None;
		}
		let k_r = Y_FROM_LINRGB[0];
		let k_g = Y_FROM_LINRGB[1];
		let k_b = Y_FROM_LINRGB[2];
		let fnj = k_r * linrgb_r + k_g * linrgb_g + k_b * linrgb_b;
		if fnj <= 0. {
			return None;
		}
		if iteration_round == 4 || (fnj - y).abs() < 0.002 {
			if linrgb_r > 100.01 || linrgb_g > 100.01 || linrgb_b > 100.01 {
				return None;
			}
			return Some(argb_from_linrgb_components(linrgb_r, linrgb_g, linrgb_b));
		}
		// Iterates with Newton method,
		// Using 2 * fn(j) / j as the approximation of fn'(j)
		j -= (fnj - y) * j / (2. * fnj);
	}
	None
}

/// The color of `hue_degrees`, `chroma` and `lstar` in HCT, or if sRGB has none, the color of
/// `lstar` nearest to it in hue and chroma.
pub(in crate::color) fn solve_to_int(hue_degrees: f64, chroma: f64, lstar: f64) -> u32 {
	if chroma < 0.0001 || lstar < 0.0001 || lstar > 99.9999 {
		return argb_from_lstar(lstar);
	}
	let hue_degrees = sanitize_degrees_double(hue_degrees);
	let hue_radians = hue_degrees.to_radians();
	let y = y_from_lstar(lstar);
	find_result_by_j(hue_radians, chroma, y).unwrap_or_else(|| bisect_to_limit(y, hue_radians))
}

fn sanitize_degrees_double(degrees: f64) -> f64 {
	let mut degrees = degrees % 360.0;
	if degrees < 0. {
		degrees += 360.0;
	}
	degrees
}
