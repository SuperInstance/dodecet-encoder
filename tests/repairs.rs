use dodecet_encoder::calculus::{decode_function, encode_function, laplacian};
use dodecet_encoder::eisenstein::{EisensteinConstraint, SnapResult, COVERING_RADIUS};
use dodecet_encoder::geometric::shapes::Triangle;
use dodecet_encoder::hex::format_spaced;
use dodecet_encoder::simd::SimdHex;
use dodecet_encoder::temporal::TemporalAgent;
use dodecet_encoder::{DodecetArray, DodecetString, Point3D, Transform3D};

fn xyz(p: &Point3D) -> (i16, i16, i16) {
    p.signed()
}

#[test]
fn identity_translation_and_compose() {
    let p = Point3D::new(100, 200, 300);
    assert_eq!(Transform3D::identity().apply(&p), p);
    let t = Transform3D::translation(5, -7, 9);
    assert_eq!(xyz(&t.apply(&p)), (105, 193, 309));
    let r = Transform3D::rotation_z(90.0);
    assert_eq!(xyz(&r.apply(&p)), (-200, 100, 300));
    assert_eq!(t.compose(&r).apply(&p), t.apply(&r.apply(&p)));
    assert_eq!(r.compose(&t).apply(&p), r.apply(&t.apply(&p)));
}

#[test]
fn laplacian_uses_the_function() {
    let f = |p: &[f64]| p[0] * p[0] + p[1] * p[1];
    assert!((laplacian(&f, &[1.0, 2.0], 1e-3) - 4.0).abs() < 1e-5);
}

#[test]
fn triangle_area_does_not_wrap() {
    let t = Triangle::new(
        Point3D::new(0, 0, 0),
        Point3D::new(100, 0, 0),
        Point3D::new(0, 100, 0),
    );
    assert_eq!(t.area(), 5000.0);
}

#[test]
fn bad_text_is_an_error_not_a_panic() {
    let s = "12\u{e9}45";
    assert!(DodecetArray::<2>::from_hex_str(s).is_err());
    assert!(DodecetString::from_hex_str(s).is_err());
    let _ = format_spaced(s);
    assert!(SimdHex::decode("GGG").is_err());
    assert!(DodecetString::from_hex_str("+FF").is_err());
}

#[test]
fn encoded_identity_keeps_its_endpoints() {
    let table = encode_function(|x| x, -1.0, 1.0, 4);
    for x in [-1.0, -0.5, 0.0, 0.5, 1.0] {
        let y = decode_function(&table, -1.0, 1.0, x);
        assert!((y - x).abs() < 1e-3, "{x} -> {y}");
    }
}

#[test]
fn anomaly_threshold_does_not_grow_with_history() {
    let mut agent = TemporalAgent::new();
    for i in 0..3000 {
        agent.observe(if i % 2 == 0 { 0.0 } else { 0.1 }, 0.0);
    }
    assert!(agent.observe(0.5, 0.288).is_anomaly);
}

fn random(seed: &mut u64) -> f64 {
    *seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
    (*seed >> 11) as f64 / (1u64 << 53) as f64
}

/// Parity of the permutation that sorts the three coordinates, by inversions.
#[test]
fn parity_matches_the_permutation() {
    let mut seed = 5;
    let e = EisensteinConstraint::new();
    for _ in 0..2000 {
        let (x, y) = (random(&mut seed) * 8.0 - 4.0, random(&mut seed) * 8.0 - 4.0);
        let h = 3f64.sqrt() / 2.0;
        let (a, b) = (x + y * 0.5 / h, y / h);
        let v = [a, b, -(a + b)];
        let mut order = [0, 1, 2];
        order.sort_by(|&i, &j| v[j].total_cmp(&v[i]));
        let inversions = (0..3)
            .flat_map(|i| (i + 1..3).map(move |j| (i, j)))
            .filter(|&(i, j)| order[i] > order[j])
            .count();
        let want = if inversions % 2 == 0 { 1 } else { -1 };
        assert_eq!(e.snap(x, y).parity, want, "({x}, {y}) {order:?}");
    }
}

/// Compared with sampling: distance to the nearest lattice point.
#[test]
fn cdf_is_a_distribution() {
    let e = EisensteinConstraint::new();
    let mut seed = 9;
    let errors: Vec<f64> = (0..200_000)
        .map(|_| {
            e.snap(random(&mut seed) * 50.0, random(&mut seed) * 50.0)
                .error
        })
        .collect();
    for r in [0.2, 0.45, 0.53, 0.56, COVERING_RADIUS] {
        let mut s: SnapResult = e.snap(0.0, 0.0);
        s.error = r;
        let seen = errors.iter().filter(|&&d| d <= r).count() as f64 / errors.len() as f64;
        assert!(
            (s.cdf_below() - seen).abs() < 0.01,
            "{r}: {}",
            s.cdf_below()
        );
        assert!(s.cdf_below() <= 1.0 + 1e-12);
    }
}

#[test]
fn huge_and_nan_points_are_never_safe() {
    let e = EisensteinConstraint::new();
    for p in [(1e300, 0.0), (f64::NAN, 0.0), (0.0, f64::INFINITY)] {
        let s = e.snap(p.0, p.1);
        assert!(!s.is_safe && s.error.is_infinite());
    }
    let mut agent = TemporalAgent::new();
    assert!(agent.observe(f64::NAN, 0.0).is_anomaly);
    assert_eq!(agent.summary().history_count, 0);
}
