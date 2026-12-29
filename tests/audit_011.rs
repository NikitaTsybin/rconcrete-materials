//! Регрессии аудита 0.1.0.
use rconcrete_materials::{Error, sp63::*};

const SP: Sp63 = Sp63::amendments_1_2();

fn conditions(exposure: Exposure, corrections: Corrections) -> ConcreteConditions {
    ConcreteConditions {
        loads: LoadSet::PermanentAndLongTerm,
        structure: Structure::Reinforced,
        casting: Casting::NonVertical,
        exposure,
        corrections,
    }
}
fn factor(id: &str) -> Correction {
    Correction {
        id: id.into(),
        target: Target::Both,
        multiplier: 0.9,
        basis: "Проверка аудита".into(),
    }
}

#[test]
fn gamma_b1_aliases_do_not_reduce_strength_twice() {
    let b = SP.heavy_concrete("B25").unwrap();
    let mut accepted = Vec::new();
    for id in ["user/γb₁", "user/gamma.b1", "user/γб1"] {
        let c = conditions(Exposure::NoFreezing, Corrections::User(vec![factor(id)]));
        if let Ok(q) = b.uls(c) {
            accepted.push((id, q.rb_mpa()));
        }
    }
    assert!(accepted.is_empty(), "повтор γb1, Rb в МПа {accepted:?}");
}

#[test]
fn special_strength_factor_does_not_authorize_deformations() {
    let b = SP.heavy_concrete("B25").unwrap();
    for k in [0.8, 1.] {
        let c = conditions(
            Exposure::Special {
                gamma_b5: k,
                basis: "Основание только для прочности".into(),
            },
            Corrections::None,
        );
        let q = b.uls(c).unwrap();
        assert!((q.rb_mpa() - 13.05 * k).abs() < 1e-12);
        let restored = ConcreteUls::restore(q.snapshot()).unwrap();
        for law in [ConcreteLaw::TwoLine, ConcreteLaw::ThreeLine] {
            for t in [Tension::Off, Tension::On] {
                assert!(
                    matches!(restored.strength_parameters(law,t),Err(Error::MissingCondition(msg)) if msg.contains("6.1.27"))
                );
            }
        }
    }
}

#[test]
fn same_id_rules_for_both_materials_and_snapshot_restore() {
    let b = SP.heavy_concrete("B25").unwrap();
    let r = SP.rebar("A500").unwrap();
    let loads = LoadSet::PermanentAndLongTerm;
    let mut cb = b
        .uls(conditions(
            Exposure::NoFreezing,
            Corrections::User(vec![factor("user/lot")]),
        ))
        .unwrap()
        .snapshot();
    let mut rb = r
        .uls(SteelConditions {
            loads,
            corrections: cb.conditions.corrections.clone(),
        })
        .unwrap()
        .snapshot();

    for id in [
        "user/γb₁",
        "user/gamma.b1",
        "user/γб1",
        "user/ΓB₃",
        "user/GAMMA_b5",
        "user/g-a-m-m-a-s",
        "user/gamma_bt",
        "user/gamma-b01",
        "user/γв4",
        "user/ｇamma-b1",
        "user/gаmma_b1",
        "user/b\u{200b}1",
        "user/",
        "user/_lot",
        "user/lot-",
        "user/lot__2",
        "user/a/-",
        "User/lot",
        "user/a b",
        "user/lot.2",
        "lot",
    ] {
        assert!(Correction::validate_id(id).is_err(), "{id}");
        let list = Corrections::User(vec![factor(id)]);
        assert!(
            b.uls(conditions(Exposure::NoFreezing, list.clone()))
                .is_err(),
            "{id}"
        );
        assert!(
            r.uls(SteelConditions {
                loads,
                corrections: list.clone()
            })
            .is_err(),
            "{id}"
        );
        // Остальные поля корректны, меняется только ID.
        cb.conditions.corrections = list.clone();
        rb.conditions.corrections = list;
        assert!(ConcreteUls::restore(cb.clone()).is_err(), "{id}");
        assert!(RebarUls::restore(rb.clone()).is_err(), "{id}");
    }
}

#[test]
fn correction_identity_is_canonical_but_the_snapshot_preserves_spelling() {
    let b = SP.heavy_concrete("B25").unwrap();
    let a = factor("user/Lot-17");
    let list = Corrections::User(vec![a.clone(), factor("user/second_trial")]);
    let q = b
        .uls(conditions(Exposure::NoFreezing, list.clone()))
        .unwrap();
    assert_eq!(q.snapshot().conditions.corrections, list);
    assert_eq!(ConcreteUls::restore(q.snapshot()).unwrap(), q);
    for id in ["user/lot17", "user/LOT_17", "user/LoT-17"] {
        Correction::validate_id(id).unwrap();
        let other = Correction {
            target: Target::Tension,
            ..factor(id)
        };
        let c = conditions(
            Exposure::NoFreezing,
            Corrections::User(vec![a.clone(), other]),
        );
        assert_eq!(c.factors(), Err(Error::DuplicateFactor(id.into())));
    }
    // Правила поправок не меняют ранее допустимые ключи материалов.
    let own = ConcreteBase::restore(b.custom_copy("user/Бетон.17", "Паспорт")).unwrap();
    assert_eq!(own.id(), "user/Бетон.17");
}

#[test]
fn deformation_scope_includes_minus_forty() {
    use rconcrete_materials::source::Property;
    assert_eq!(Property::DeformationExposure.source().clause, "6.1.27");
    let b = SP.heavy_concrete("B30").unwrap();
    let h = Humidity::from_percent(60.).unwrap();
    let duration = DeformationDuration::LongTerm(h);
    for env in [
        Exposure::NoFreezing,
        Exposure::AboveGroundAtmospheric {
            cold_design_c: -40.,
        },
        Exposure::AboveGroundAtmospheric { cold_design_c: 50. },
    ] {
        env.check_deformations().unwrap();
        assert_eq!(b.long_term_for(h, &env).unwrap(), b.long_term(h).unwrap());
        assert_eq!(b.strains_for(duration, &env).unwrap(), b.strains(duration));
        let service = b.sls_for(&env).unwrap();
        assert_eq!(
            service.nonlinear_compression().unwrap(),
            b.sls().nonlinear_compression().unwrap()
        );
        assert_eq!(
            service
                .service_parameters(ServicePurpose::CrackOpening, ConcreteLaw::TwoLine)
                .unwrap(),
            b.sls()
                .service_parameters(ServicePurpose::CrackOpening, ConcreteLaw::TwoLine)
                .unwrap()
        );
        let q = b.uls(conditions(env, Corrections::None)).unwrap();
        assert_eq!(q.factors().gamma_b5, 1.);
        assert_eq!(
            q.strength_parameters(ConcreteLaw::ThreeLine, Tension::Off)
                .unwrap()
                .compression
                .strains,
            b.strains(DeformationDuration::Short).compression
        );
    }
    for env in [
        Exposure::Special {
            gamma_b5: 1.,
            basis: "Только прочность".into(),
        },
        Exposure::AboveGroundAtmospheric {
            cold_design_c: -40.001,
        },
        Exposure::AboveGroundAtmospheric {
            cold_design_c: -70.,
        },
    ] {
        assert!(
            matches!(env.check_deformations(),Err(Error::MissingCondition(s)) if s.contains("6.1.27"))
        );
        assert!(b.long_term_for(h, &env).is_err());
        assert!(b.strains_for(duration, &env).is_err());
        assert!(b.sls_for(&env).is_err());
    }
    for cold_design_c in [f64::NAN, f64::INFINITY, -70.01, 50.01] {
        let env = Exposure::AboveGroundAtmospheric { cold_design_c };
        assert!(env.check_deformations().is_err());
        assert!(b.uls(conditions(env, Corrections::None)).is_err());
    }
}

#[test]
fn compatible_010_snapshots_preserve_versions_and_recheck_restrictions() {
    let b = SP.heavy_concrete("B25").unwrap();
    let a = SP.rebar("A600").unwrap();
    assert_eq!(b.snapshot().versions.data, "2026-12-29.2");
    let mut steel = a.uls(LoadSet::PermanentAndLongTerm).unwrap().snapshot();
    let mut concrete = b
        .uls(conditions(
            Exposure::Special {
                gamma_b5: 0.8,
                basis: "Прочность".into(),
            },
            Corrections::None,
        ))
        .unwrap()
        .snapshot();
    steel.base.versions.data = "2026-12-29.1".into();
    concrete.base.versions.data = "2026-12-29.1".into();
    assert_eq!(RebarUls::restore(steel.clone()).unwrap().snapshot(), steel);
    let restored = ConcreteUls::restore(concrete.clone()).unwrap();
    assert_eq!(restored.snapshot(), concrete);
    assert!(
        restored
            .strength_parameters(ConcreteLaw::TwoLine, Tension::Off)
            .is_err()
    );
    concrete.conditions.corrections = Corrections::User(vec![factor("user/γb₁")]);
    assert!(matches!(
        ConcreteUls::restore(concrete.clone()),
        Err(Error::DuplicateFactor(_))
    ));
    concrete.base.values.eb_mpa = 1.;
    steel.base.values.rsn_mpa = 1.;
    assert_eq!(
        ConcreteBase::restore(concrete.base),
        Err(Error::SnapshotMismatch)
    );
    assert_eq!(RebarBase::restore(steel.base), Err(Error::SnapshotMismatch));
}
