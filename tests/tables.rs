//! Эталоны B и арматуры — согласованные выписки до написания библиотеки.
//! Читаем их при компиляции тестов. Порядок обхода каталога не используется.
use rconcrete_materials::{Error, sp63::*};
use std::collections::BTreeSet;

const SP: Sp63 = Sp63::amendments_1_2();
fn cells(line: &str) -> Vec<&str> {
    line.trim_matches('|').split('|').map(str::trim).collect()
}
fn number(s: &str) -> f64 {
    s.replace(',', ".").parse().unwrap()
}

#[test]
fn heavy_6_7_6_8_6_11() {
    let mut seen = BTreeSet::new();
    for l in include_str!("../SOURCES.md")
        .lines()
        .filter(|l| l.starts_with("| B"))
    {
        let t = cells(l);
        if t.len() != 6 {
            continue;
        }
        let b = SP.heavy_concrete(t[0]).unwrap();
        assert!(seen.insert(b.id().to_owned()));
        assert_eq!(
            b.id(),
            format!("sp63/concrete/heavy/{}", t[0].replace(',', "."))
        );
        assert_eq!(b.data().class_mpa, number(&t[0][1..]));
        assert_eq!(b.eb_mpa(), number(t[1]));
        assert_eq!(b.rbn_mpa(), number(t[2]));
        assert_eq!(b.rbtn_mpa(), number(t[3]));
        assert_eq!(b.sls().rb_ser_mpa(), number(t[2]));
        assert_eq!(b.sls().rbt_ser_mpa(), number(t[3]));
        assert_eq!(b.rb_uls_mpa(), number(t[4]));
        assert_eq!(b.rbt_uls_mpa(), number(t[5]));
        assert_eq!(b.poisson_ratio(), 0.2);
        assert_eq!(b.shear_modulus_mpa(), 0.4 * number(t[1]));
        assert_eq!(b.density_range_kg_m3(), 2200.0..=2500.0);
        assert_eq!(b.data().density, None);
        assert_eq!(SP.by_id(b.id()).unwrap(), Material::Concrete(b.clone()));
    }
    assert_eq!(seen.len(), 19);
    assert_eq!(seen, SP.concretes().map(|b| b.id().to_owned()).collect());
}

#[test]
fn independent_bt_6_9() {
    let cases = [
        ("Bt0.8", 0.8, 0.62),
        ("Bt1.2", 1.2, 0.93),
        ("Bt1.6", 1.6, 1.25),
        ("Bt2.0", 2., 1.55),
        ("Bt2.4", 2.4, 1.85),
        ("Bt2.8", 2.8, 2.15),
        ("Bt3.2", 3.2, 2.45),
    ];
    assert_eq!(SP.tension_classes().len(), 11);
    // Остальные четыре строки табл. 6.2. В (6.2) класс Bt задан напрямую.
    for (class, rn, expected) in [
        ("Bt3.6", 3.6, 36. / 13.),
        ("Bt4.0", 4., 40. / 13.),
        ("Bt4.4", 4.4, 44. / 13.),
        ("Bt4.8", 4.8, 48. / 13.),
    ] {
        let bt = SP.bt(class).unwrap();
        assert_eq!(bt.rbtn_mpa(), rn);
        assert_eq!(bt.rbt_ser_mpa(), rn);
        assert!(matches!(
            bt.tabulated_rbt_mpa(),
            Err(Error::NotTabulated { .. })
        ));
        assert!(bt.rbt_source().reference.contains("(6.2)"));
        assert!((bt.rbt_uls_mpa() - expected).abs() < 1e-14);
        for b in SP.concretes() {
            let c = b.with_bt(bt).unwrap();
            assert_eq!(c.rbt_uls_mpa(), bt.rbt_uls_mpa());
            assert_eq!(ConcreteBase::restore(c.snapshot()).unwrap(), c);
        }
    }
    for (class, rn, rt) in cases {
        let bt = SP.bt(class).unwrap();
        assert_eq!(bt.rbt_ser_mpa(), rn);
        assert_eq!(bt.tabulated_rbt_mpa().unwrap(), rt);
        assert_eq!(bt.rbt_source().reference, "6.9");
        assert_eq!(bt.id(), format!("sp63/concrete/tension/{class}"));
        assert_eq!(SP.by_id(bt.id()).unwrap(), Material::TensionClass(bt));
        for b in SP.concretes() {
            let c = b.with_bt(bt).unwrap();
            assert_eq!(c.id(), format!("{}+{}", b.id(), class));
            assert_eq!(c.rb_uls_mpa(), b.rb_uls_mpa());
            assert_eq!(c.eb_mpa(), b.eb_mpa());
            assert_eq!(c.rbtn_mpa(), rn);
            assert_eq!(c.rbt_uls_mpa(), rt);
            assert_eq!(c.sls().rbt_ser_mpa(), rn);
            assert_eq!(ConcreteBase::restore(c.snapshot()).unwrap(), c);
        }
    }
}

#[test]
fn steel_6_13_to_6_15() {
    let mut seen = BTreeSet::new();
    for line in include_str!("../verification/STEEL.md")
        .lines()
        .filter(|s| s.starts_with("| "))
    {
        let t = cells(line);
        if t.len() != 7 || !t[1].starts_with(|c: char| c.is_ascii_digit()) {
            continue;
        }
        let r = SP.rebar(t[0]).unwrap();
        assert!(seen.insert(r.id().to_owned()));
        assert_eq!(r.id(), format!("sp63/rebar/{}", t[0]));
        assert_eq!(r.rsn_mpa(), number(t[2]));
        assert_eq!(r.sls().rs_ser_mpa(), number(t[2]));
        for (load, i) in [
            (LoadSet::IncludingShortTerm, 4),
            (LoadSet::PermanentAndLongTerm, 5),
        ] {
            let q = r.uls(load).unwrap();
            assert_eq!(q.rs_mpa(), number(t[3]));
            assert_eq!(q.rsc_mpa(), number(t[i]));
        }
        if t[6] == "—" {
            assert!(matches!(r.rsw_mpa(), Err(Error::NotTabulated { .. })))
        } else {
            assert_eq!(r.rsw_mpa().unwrap(), number(t[6]))
        }
        let ds: Vec<_> = t[1].split(['–', '/']).map(number).collect();
        for &d in &ds {
            r.diameter_rule().check_mm(d).unwrap();
        }
        let expected = match *ds.as_slice() {
            [d] => DiameterRule::Single(d),
            [a, b] if t[1].contains('–') => DiameterRule::Interval {
                min_mm: a,
                max_mm: b,
            },
            [a, b] => DiameterRule::Pair(a, b),
            [a, b, c] => DiameterRule::Three(a, b, c),
            _ => panic!("неизвестный сортамент"),
        };
        assert_eq!(r.diameter_rule(), expected);
        assert!(expected.check_mm(ds[0] - 0.01).is_err());
        assert!(expected.check_mm(ds.last().unwrap() + 0.01).is_err());
        assert_eq!(
            r.es_mpa(),
            if t[0].starts_with('K') {
                195000.
            } else {
                200000.
            }
        );
        let profile = match t[0] {
            "A240" => Profile::SmoothHotRolled,
            s if s.starts_with('A') => Profile::RibbedHotRolled,
            s if s.starts_with('B') => Profile::RibbedColdWorked,
            _ => Profile::SevenWireStrand,
        };
        assert_eq!(r.data().profile, profile);
        let kind = match t[0] {
            "A240" | "A400" | "A500" | "B500" => Some(YieldKind::Physical),
            "A600" | "A800" | "A1000" | "Bp1200" | "Bp1300" | "Bp1400" | "Bp1500" | "K1400"
            | "K1500" => Some(YieldKind::Proof),
            _ => None,
        };
        assert_eq!(r.data().yield_kind, kind);
        assert_eq!(SP.by_id(r.id()).unwrap(), Material::Rebar(r.clone()));
        assert_eq!(RebarBase::restore(r.snapshot()).unwrap(), r);
        assert_eq!(
            r.sls().tension_parameters(SteelChoice::ByCode).is_ok(),
            kind.is_some()
        );
    }
    assert_eq!(seen.len(), 21);
    assert_eq!(seen, SP.rebars().map(|s| s.id().to_owned()).collect());
}

#[test]
fn all_humidity_cells_6_10_6_12() {
    let classes = [
        "B10", "B15", "B20", "B25", "B30", "B35", "B40", "B45", "B50", "B55", "B60", "B70", "B80",
        "B90", "B100",
    ];
    let rows: Vec<_> = include_str!("../SOURCES.md")
        .lines()
        .filter(|l| l.starts_with("| > 75") || l.starts_with("| 40–75") || l.starts_with("| < 40"))
        .map(cells)
        .collect();
    assert_eq!(rows.len(), 3);
    for (percent, i) in [
        (0., 2),
        (39.999, 2),
        (40., 1),
        (75., 1),
        (75.001, 0),
        (100., 0),
    ] {
        let h = Humidity::from_percent(percent).unwrap();
        let row = &rows[i];
        let nums = |s: &str| s.split(" / ").map(number).collect::<Vec<_>>();
        let phi = nums(row[3]);
        for (j, key) in classes.iter().enumerate() {
            let b = SP.heavy_concrete(key).unwrap();
            let long = b.long_term(h).unwrap();
            assert_eq!(long.creep_coefficient, phi[j.min(10)]);
            assert_eq!(long.eb_tau_mpa, b.eb_mpa() / (1. + phi[j.min(10)]));
            let s = b.strains(DeformationDuration::LongTerm(h));
            let c = nums(row[1]);
            let t = nums(row[2]);
            assert_eq!(
                [s.compression.peak_strain, s.compression.reduced_strain],
                [c[0], c[2]]
            );
            let ratio = match *key {
                "B70" => 200. / 210.,
                "B80" => 190. / 210.,
                "B90" => 180. / 210.,
                "B100" => 170. / 210.,
                _ => 1.,
            };
            assert!((s.compression.ultimate_strain - c[1] * ratio).abs() < 1e-14);
            assert_eq!(
                [
                    s.tension.peak_strain,
                    s.tension.ultimate_strain,
                    s.tension.reduced_strain
                ],
                t[..]
            );
        }
        for key in ["B3.5", "B5", "B7.5", "B12.5"] {
            assert!(matches!(
                SP.heavy_concrete(key).unwrap().long_term(h),
                Err(Error::NotTabulated { .. })
            ));
        }
    }
}

#[test]
fn gost_34028_table_1() {
    // Перепроверено по столбцу номинальной массы. Здесь г/м.
    let diameters = [
        6., 6.5, 7., 7.5, 8., 8.5, 9., 9.5, 10., 11., 12., 13., 14., 15., 16., 17., 18., 19., 20.,
        22., 25., 28., 32., 36., 40.,
    ];
    let grams = [
        222, 261, 302, 347, 395, 445, 499, 556, 617, 746, 888, 1042, 1208, 1387, 1578, 1782, 1998,
        2226, 2466, 2984, 3853, 4834, 6313, 7990, 9865,
    ];
    for (d, g) in diameters.into_iter().zip(grams) {
        let m = SP.rebar("А500").unwrap().gost34028_mass(d).unwrap();
        assert_eq!(m.kg_per_m, f64::from(g) / 1000.);
        assert_eq!(m.diameter_mm, d);
    }
    assert_eq!(NominalMass::REFERENCE_DENSITY_KG_M3, 7850.);
    for (s, d) in [
        ("A500", 34.),
        ("A240", 8.),
        ("B500", 10.),
        ("K1400", 15.2),
        ("A800", 36.),
    ] {
        assert!(SP.rebar(s).unwrap().gost34028_mass(d).is_err());
    }
}
