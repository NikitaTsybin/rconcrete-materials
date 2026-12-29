use rconcrete_materials::{Error, material::*, source::*, sp63::*};
const SP: Sp63 = Sp63::amendments_1_2();
fn short() -> ConcreteConditions {
    ConcreteConditions {
        loads: LoadSet::IncludingShortTerm,
        structure: Structure::Reinforced,
        casting: Casting::NonVertical,
        exposure: Exposure::NoFreezing,
        corrections: Corrections::None,
    }
}
fn extra(id: &str, target: Target, k: f64) -> Correction {
    Correction {
        id: id.into(),
        target,
        multiplier: k,
        basis: "Протокол испытаний 12".into(),
    }
}
fn close(x: f64, y: f64) {
    assert!((x - y).abs() < 1e-12, "{x} и {y}");
}

#[test]
fn duration_placement_structure_and_exposure() {
    let b = SP.heavy_concrete("В25").unwrap();
    let mut c = short();
    let q = b.uls(c.clone()).unwrap();
    assert!(!q.is_custom());
    assert_eq!((q.rb_mpa(), q.rbt_mpa()), (14.5, 1.05));
    c.loads = LoadSet::PermanentAndLongTerm;
    for (layer, rb) in [(1499., 13.05), (1500., 13.05), (1500.001, 11.0925)] {
        c.casting = Casting::Vertical {
            lift_height_mm: layer,
        };
        let q = b.uls(c.clone()).unwrap();
        close(q.rb_mpa(), rb);
        close(q.rbt_mpa(), 0.945);
        assert_eq!(q.factors().gamma_b1, 0.9);
    }
    c.structure = Structure::PlainConcrete;
    let plain = b.uls(c.clone()).unwrap();
    close(plain.rb_mpa(), 9.98325);
    close(plain.rbt_mpa(), 0.945);
    c.exposure = Exposure::Special {
        gamma_b5: 0.8,
        basis: "Указания проекта".into(),
    };
    let q = b.uls(c.clone()).unwrap();
    assert!(q.is_custom());
    close(q.rb_mpa(), 7.9866);
    close(q.rbt_mpa(), 0.756);
    assert_eq!(q, b.uls(c).unwrap());
    assert_eq!((b.sls().rb_ser_mpa(), b.sls().rbt_ser_mpa()), (18.5, 1.55));
    assert_eq!(b.rb_uls_mpa(), 14.5);
}

#[test]
fn missing_and_invalid_conditions() {
    let b = SP.heavy_concrete("B30").unwrap();
    for v in [-1., 0., f64::INFINITY, f64::NAN] {
        let mut c = short();
        c.casting = Casting::Vertical { lift_height_mm: v };
        assert!(b.uls(c).is_err());
        assert!(
            SP.rebar("A500")
                .unwrap()
                .diameter_rule()
                .check_mm(v)
                .is_err()
        );
    }
    for t in [-40., 50.] {
        assert_eq!(b.expansion_per_c(t).unwrap(), 1e-5);
        assert_eq!(
            ConcreteConditions {
                exposure: Exposure::AboveGroundAtmospheric { cold_design_c: t },
                ..short()
            }
            .factors()
            .unwrap()
            .gamma_b5,
            1.
        );
    }
    for t in [-40.01, 50.01, f64::NAN] {
        assert!(b.expansion_per_c(t).is_err());
        assert!(
            ConcreteConditions {
                exposure: Exposure::AboveGroundAtmospheric { cold_design_c: t },
                ..short()
            }
            .factors()
            .is_err()
        );
    }
    for h in [-0.01, 100.1, f64::NAN, f64::INFINITY] {
        assert!(Humidity::from_percent(h).is_err());
    }
    for k in [0., 1.01, f64::NAN] {
        assert!(
            ConcreteConditions {
                exposure: Exposure::Special {
                    gamma_b5: k,
                    basis: "СП".into()
                },
                ..short()
            }
            .factors()
            .is_err()
        );
    }
    assert!(
        ConcreteConditions {
            exposure: Exposure::Special {
                gamma_b5: 0.9,
                basis: " ".into()
            },
            ..short()
        }
        .factors()
        .is_err()
    );
}

#[test]
fn custom_factors_cannot_replace_builtins() {
    let b = SP.heavy_concrete("B30").unwrap();
    let mut c = short();
    let a = extra("user/test", Target::Tension, 0.8);
    c.corrections = Corrections::User(vec![
        a.clone(),
        extra("user/c", Target::Compression, 1.1),
        extra("user/both", Target::Both, 0.5),
    ]);
    let q = b.uls(c.clone()).unwrap();
    assert!(q.is_custom());
    close(q.rb_mpa(), 9.35);
    close(q.rbt_mpa(), 0.46);
    assert_eq!(q.snapshot().conditions, c);
    assert_eq!(ConcreteUls::restore(q.snapshot()).unwrap(), q);
    for list in [
        vec![a.clone(), a.clone()],
        vec![extra("user/γb3", Target::Both, 0.85)],
        vec![extra("user/gamma_b1", Target::Compression, 0.9)],
    ] {
        c.corrections = Corrections::User(list);
        assert!(matches!(b.uls(c.clone()), Err(Error::DuplicateFactor(_))));
    }
    for list in [
        vec![],
        vec![Correction {
            basis: " ".into(),
            ..a.clone()
        }],
        vec![extra("user/z", Target::Both, 0.)],
        vec![extra("user/z", Target::Both, f64::MAX)],
    ] {
        c.corrections = Corrections::User(list);
        assert!(b.uls(c.clone()).is_err());
    }
    let s = SP
        .rebar("А500")
        .unwrap()
        .uls(SteelConditions {
            loads: LoadSet::PermanentAndLongTerm,
            corrections: Corrections::User(vec![a]),
        })
        .unwrap();
    close(s.rs_mpa(), 348.);
    assert_eq!(s.rsc_mpa(), 435.);
    assert!(s.is_custom());
    assert_eq!(RebarUls::restore(s.snapshot()).unwrap(), s);
}

#[test]
fn minimum_concrete_class() {
    use Prestress::*;
    for (prestress, min) in [
        (None, 15.),
        (A600, 20.),
        (A800, 25.),
        (A1000, 30.),
        (WireOrStrand, 35.),
    ] {
        let u = ConcreteUse {
            prestress,
            post_tensioned: false,
            repeated: false,
        };
        assert_eq!(u.minimum_class_mpa().unwrap(), min);
        assert_eq!(
            ConcreteUse {
                repeated: true,
                ..u
            }
            .minimum_class_mpa()
            .unwrap(),
            min + 5.
        );
        for c in SP.concretes() {
            assert_eq!(c.check_use(u).is_ok(), c.data().class_mpa >= min);
        }
    }
    let post = ConcreteUse {
        prestress: A600,
        post_tensioned: true,
        repeated: false,
    };
    assert_eq!(post.minimum_class_mpa().unwrap(), 30.);
    assert_eq!(
        SP.heavy_concrete("B30")
            .unwrap()
            .minimum_transfer_mpa(post)
            .unwrap(),
        21.
    );
    assert_eq!(
        SP.heavy_concrete("B20")
            .unwrap()
            .minimum_transfer_mpa(ConcreteUse {
                post_tensioned: false,
                ..post
            })
            .unwrap(),
        15.
    );
    assert!(
        ConcreteUse {
            prestress: None,
            ..post
        }
        .minimum_class_mpa()
        .is_err()
    );
}

#[test]
fn transverse_role_and_missing_resistance_are_distinct() {
    let transverse = RebarUse::Transverse { a240: None };
    let a = SP.rebar("А600").unwrap();
    assert!(matches!(
        a.check_use(transverse),
        Err(Error::OutsideScope(_))
    ));
    assert!(matches!(a.rsw_mpa(), Err(Error::NotTabulated { .. })));
    let wire = SP.rebar("Вр500").unwrap();
    wire.check_use(transverse).unwrap();
    assert!(matches!(wire.rsw_mpa(), Err(Error::NotTabulated { .. })));
    assert!(
        wire.check_use(RebarUse::Longitudinal {
            welded_mesh_or_cage: false
        })
        .is_err()
    );
    wire.check_use(RebarUse::Longitudinal {
        welded_mesh_or_cage: true,
    })
    .unwrap();
    let smooth = SP.rebar("A240").unwrap();
    assert!(matches!(
        smooth.check_use(transverse),
        Err(Error::MissingCondition(_))
    ));
    for category in [1, 2, 3] {
        assert_eq!(
            smooth
                .check_use(RebarUse::Transverse {
                    a240: Some(A240Grade::St3ps { category })
                })
                .is_ok(),
            category >= 2
        );
    }
    let ordinary = RebarUse::Longitudinal {
        welded_mesh_or_cage: false,
    };
    a.check_use(ordinary).unwrap();
    a.check_use(RebarUse::Prestressed).unwrap();
    assert!(
        SP.rebar("A500")
            .unwrap()
            .check_use(RebarUse::Prestressed)
            .is_err()
    );
    assert!(
        SP.rebar("K1750")
            .unwrap()
            .check_use(RebarUse::PassiveInPrestressed)
            .is_err()
    );
    assert!(
        SP.rebar("K1750")
            .unwrap()
            .diameter_rule()
            .check_mm(9.1)
            .is_err()
    );
    assert!(
        SP.rebar("Bp1400")
            .unwrap()
            .diameter_rule()
            .check_mm(4.5)
            .is_err()
    );
}

#[test]
fn temperature_scope() {
    let a = SP.rebar("A400").unwrap();
    a.check_outdoor_static(-30., SteelGrade::Grade35Gs).unwrap();
    assert!(
        a.check_outdoor_static(-30.1, SteelGrade::Grade35Gs)
            .is_err()
    );
    a.check_outdoor_static(-40., SteelGrade::Other).unwrap();
    assert!(a.check_outdoor_static(-40.1, SteelGrade::Other).is_err());
    let b = SP.rebar("A600").unwrap();
    for (t, ok) in [
        (-71., false),
        (-70., true),
        (-55.01, true),
        (-55., false),
        (-40., true),
        (50., true),
        (51., false),
    ] {
        assert_eq!(
            b.check_outdoor_static(t, SteelGrade::Grade20G2sfba).is_ok(),
            ok
        );
    }
}

#[test]
fn identity_and_source() {
    assert_eq!(SP.edition(), EDITION);
    assert_eq!(Property::SteelStrength.source().document, EDITION);
    assert_eq!(Property::NominalMass.source().document, GOST34028);
    assert!(Sp63::for_edition("2018").is_err());
    for key in ["Вр500", "Bp500", "вP500", "Bр500"] {
        assert_eq!(SP.rebar(key).unwrap().id(), "sp63/rebar/Bp500");
    }
    assert_ne!(
        SP.rebar("В500").unwrap().id(),
        SP.rebar("Bp500").unwrap().id()
    );
    assert_eq!(SP.gost6727("Вр1").unwrap().class(), "Bp500");
    assert_eq!(SP.bt("Вт2,0").unwrap(), SP.bt("bt2").unwrap());
    assert_eq!(
        SP.heavy_concrete("В12,5").unwrap().id(),
        "sp63/concrete/heavy/B12.5"
    );
    for key in [
        "A500C",
        "A500C СтЗГпс",
        "К1600",
        "K1700",
        "Вр1",
        "12А500",
        "B25",
        "",
    ] {
        assert!(SP.rebar(key).is_err());
    }
    for key in [
        "sp63/rebar/в500",
        "sp63/concrete/heavy/B12,5",
        "user/A400",
        "sp63/concrete/heavy/B25+Bt2.0+Bt1.6",
    ] {
        assert!(SP.by_id(key).is_err());
    }
}

#[test]
fn snapshots_keep_numbers_and_validate_before_reuse() {
    let original = SP.heavy_concrete("B25").unwrap();
    let mut copy = original.custom_copy("user/17", "Серия 17");
    copy.values.rb_uls_mpa = 15.;
    copy.values.density = Some(Density::new(2380., "Паспорт 13").unwrap());
    let custom = ConcreteBase::restore(copy.clone()).unwrap();
    assert_eq!(custom.snapshot(), copy);
    assert_eq!(
        custom.origin(),
        &Origin::User {
            basis: "Серия 17".into(),
            derived_from: Some(original.id().into())
        }
    );
    assert_eq!(original.rb_uls_mpa(), 14.5);
    assert!(custom.uls(short()).unwrap().is_custom());
    assert_eq!(
        ConcreteSls::restore(custom.sls().snapshot()).unwrap(),
        custom.sls()
    );
    let mut old = custom.uls(short()).unwrap().snapshot();
    old.base.versions.data = "old".into();
    assert!(matches!(
        ConcreteUls::restore(old.clone()),
        Err(Error::DataVersionMismatch(_))
    ));
    assert_eq!(old.values.rb_mpa, 15.);
    let mut tampered = original.snapshot();
    tampered.values.rb_uls_mpa = 350.;
    assert_eq!(
        ConcreteBase::restore(tampered),
        Err(Error::SnapshotMismatch)
    );
    let bar = SP.rebar("A400").unwrap();
    let mut copy = bar.custom_copy("user/old", "Каталог НДМ до изменения № 1");
    copy.values.rs_uls_mpa = 350.;
    let saved = RebarBase::restore(copy).unwrap();
    assert_eq!(saved.rs_uls_mpa(), 350.);
    assert_eq!(bar.rs_uls_mpa(), 340.);
    let mut q = bar.uls(LoadSet::IncludingShortTerm).unwrap().snapshot();
    q.values.rs_mpa = 350.;
    assert_eq!(RebarUls::restore(q), Err(Error::SnapshotMismatch));
    assert_eq!(
        RebarSls::restore(saved.sls().snapshot()).unwrap(),
        saved.sls()
    );
    let mut v = bar.snapshot();
    v.versions.schema = 10;
    assert!(matches!(
        RebarBase::restore(v),
        Err(Error::UnsupportedSchema(10))
    ));
    let mut v = bar.snapshot();
    v.versions.edition = "x".into();
    assert!(matches!(
        RebarBase::restore(v),
        Err(Error::UnknownEdition(_))
    ));
}

#[test]
fn invalid_user_data() {
    let b = SP.heavy_concrete("B20").unwrap();
    for (id, basis) in [("b", "abc"), ("user/", "a"), ("user/x", " ")] {
        assert!(ConcreteBase::restore(b.custom_copy(id, basis)).is_err());
    }
    let mut copy = b.custom_copy("user/1", "Паспорт");
    for density in [2199., 2200., 2500., 2501.] {
        copy.values.density = Some(Density::new(density, "Паспорт").unwrap());
        assert_eq!(
            ConcreteBase::restore(copy.clone()).is_ok(),
            (2200.0..=2500.0).contains(&density)
        );
    }
    copy.values.density = None;
    for v in [0., -1., f64::NAN, f64::INFINITY] {
        copy.values.rbt_uls_mpa = v;
        assert!(ConcreteBase::restore(copy.clone()).is_err());
    }
    let mut r = SP.rebar("A600").unwrap().custom_copy("user/2", "Паспорт");
    r.values.rsw_mpa = Some(300.);
    assert!(RebarBase::restore(r).is_err());
}
#[test]
fn tension_origin_tracks_the_selected_rule() {
    let b = SP.heavy_concrete("B30").unwrap();
    for (bt, property) in [
        (None, Property::ConcreteStrength),
        (Some("Bt2"), Property::BtStrength),
        (Some("Bt4"), Property::BtFormula),
    ] {
        let c = if let Some(name) = bt {
            b.with_bt(SP.bt(name).unwrap()).unwrap()
        } else {
            b.clone()
        };
        assert_eq!(
            c.rbt_source(),
            Basis::Standard {
                row: c.id(),
                source: property.source()
            }
        );
        let mut own = c.custom_copy("user/new", "Испытания");
        own.values.rbt_uls_mpa = 1.123;
        assert_eq!(
            ConcreteBase::restore(own).unwrap().rbt_source(),
            Basis::User("Испытания")
        );
    }
}
#[test]
fn snapshots_detect_changed_conditions() {
    let base = SP.heavy_concrete("B60").unwrap();
    let mut saved = base.uls(short()).unwrap().snapshot();
    saved.conditions.loads = LoadSet::PermanentAndLongTerm;
    assert_eq!(ConcreteUls::restore(saved), Err(Error::SnapshotMismatch));
    let mut steel = SP
        .rebar("A500")
        .unwrap()
        .uls(LoadSet::IncludingShortTerm)
        .unwrap()
        .snapshot();
    steel.conditions.loads = LoadSet::PermanentAndLongTerm;
    assert_eq!(RebarUls::restore(steel), Err(Error::SnapshotMismatch));
}
