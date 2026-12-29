//! Регрессия независимого аудита 0.2.0. Только публичный интерфейс.
use rconcrete_materials::{Error, material::Origin, sp16::*};

fn tube() -> SteelBase {
    Sp16::current()
        .steel("С245", Product::HotFinishedSeamlessTube, 10.)
        .unwrap()
}

fn roundtrip(base: &SteelBase) -> SteelBase {
    let restored = SteelBase::restore(base.snapshot()).unwrap();
    assert_eq!(&restored, base);
    restored
}

#[test]
fn unchanged_density_and_modulus_never_unlock_hot_tubes() {
    let original = tube();
    for change in 0..3 {
        let mut draft = original.custom_copy("user/t1", "Копия материала");
        match change {
            1 => draft.values.physical.density_kg_m3 = 7800.,
            2 => draft.values.physical.elastic_modulus_mpa = 205000.,
            _ => {}
        }
        let copy = roundtrip(&SteelBase::restore(draft).unwrap());
        if change == 0 {
            assert_eq!(original.data(), copy.data())
        }
        let again =
            roundtrip(&SteelBase::restore(copy.custom_copy("user/t2", "Повторная копия")).unwrap());
        for steel in [&original, &copy, &again] {
            for (key, reference, expected) in [
                (Strength::Ry, 240., 222.72727272727272),
                (Strength::Ru, 360., 336.3636363636363),
            ] {
                assert_eq!(steel.reference_mpa(key), Ok(reference));
                assert!(
                    matches!(steel.published(key), Err(Error::OutsideScope(_))),
                    "{key:?}, изменение {change}"
                );
                assert_eq!(steel.source(key).unwrap().obtained, Obtained::Table);
                let q = steel.formula(key, Control::HotFinishedTube).unwrap();
                assert!((q.value_mpa() - expected).abs() < 1e-10);
                assert_eq!(q.input_source().obtained, Obtained::Table);
                assert_eq!(q.data().gamma_m, MaterialFactor::Applied(1.1));
                assert_eq!(Design::restore(q.snapshot()).unwrap(), q);
            }
        }
    }
}

#[test]
fn illegal_published_results_cannot_be_restored() {
    let plate = Sp16::current().plate("С245", 10.).unwrap();
    let mut accepted = Vec::new();
    for key in [Strength::Ry, Strength::Ru] {
        for change in 0..3 {
            let mut forged = plate.published(key).unwrap().snapshot();
            forged.base = tube().custom_copy("user/copy", "Копия трубы");
            if change == 1 {
                forged.base.values.physical.density_kg_m3 = 7800.
            }
            if change == 2 {
                forged.base.values.physical.elastic_modulus_mpa = 205000.
            }
            assert!(matches!(forged.base.origin, Origin::User { .. }));
            forged.values.gamma_m = MaterialFactor::UserDeclared;
            if let Ok(q) = Design::restore(forged) {
                accepted.push((key, change, q.value_mpa()));
            }
        }
    }
    assert!(
        accepted.is_empty(),
        "Восстановлены недопустимые результаты {accepted:?}"
    );
}

fn check_result(base: &SteelBase, key: Strength, value: f64, expected_basis: Option<&str>) {
    let q = base.published(key).unwrap();
    assert_eq!(q.value_mpa(), value);
    let source = base.source(key).unwrap();
    assert_eq!(q.source(), source);
    assert_eq!(q.input_source(), source);
    assert_eq!(q.factor_source().unwrap(), source);
    if let Some(basis) = expected_basis {
        assert_eq!(q.data().gamma_m, MaterialFactor::UserDeclared);
        assert_eq!(
            source.obtained,
            Obtained::User {
                basis: basis.into(),
                derived_from: base.row().map(|r| r.id.into())
            }
        );
    } else {
        assert_eq!(q.data().gamma_m, MaterialFactor::IncludedInTable(None));
        assert_eq!(source.obtained, Obtained::Table);
    }
    assert_eq!(Design::restore(q.snapshot()).unwrap(), q);
}

#[test]
fn explicit_values_have_separate_evidence_even_when_equal() {
    let mut draft = tube().custom_copy("user/1", "Основание записи");
    draft
        .declare_strength(Strength::Ry, 240., "Проектное Ry")
        .unwrap();
    let first = roundtrip(&SteelBase::restore(draft).unwrap());
    check_result(&first, Strength::Ry, 240., Some("Проектное Ry"));
    assert!(matches!(
        first.published(Strength::Ru),
        Err(Error::OutsideScope(_))
    ));
    assert_eq!(
        first.source(Strength::Ryn).unwrap().obtained,
        Obtained::Table
    );
    let mut second = first.custom_copy("user/2", "Вторая запись");
    second
        .declare_strength(Strength::Ru, 331., "Проектное Ru")
        .unwrap();
    let second = roundtrip(&SteelBase::restore(second).unwrap());
    let third =
        roundtrip(&SteelBase::restore(second.custom_copy("user/3", "Третья запись")).unwrap());
    for copy in [&second, &third] {
        assert_eq!(copy.row(), tube().row());
        check_result(copy, Strength::Ry, 240., Some("Проектное Ry"));
        check_result(copy, Strength::Ru, 331., Some("Проектное Ru"));
        assert_eq!(
            copy.formula(Strength::Ry, Control::HotFinishedTube)
                .unwrap()
                .data()
                .input_mpa,
            245.
        );
    }
    let mut forged = second.published(Strength::Ry).unwrap().snapshot();
    forged.base.values.strength_origins.ry = StrengthOrigin::Table;
    assert!(matches!(
        Design::restore(forged),
        Err(Error::OutsideScope(_))
    ));
}

#[test]
fn raw_edits_and_incomplete_declarations_fail_closed() {
    let mut draft = tube().custom_copy("user/t", "Копия");
    let original = draft.clone();
    for (key, value, basis) in [
        (Strength::Ru, 355., " "),
        (Strength::Ry, 222., "а\nб"),
        (Strength::Rs, 10., "Не исходная графа"),
        (Strength::Ryn, f64::NAN, "Источник"),
        (Strength::Ry, -1., "Источник"),
    ] {
        assert!(draft.declare_strength(key, value, basis).is_err());
        assert_eq!(draft, original);
    }
    assert!(
        tube()
            .snapshot()
            .declare_strength(Strength::Ry, 222., "Источник")
            .is_err()
    );
    for field in 0..6 {
        let mut bad = original.clone();
        match field {
            0 => bad.values.strengths.ry_mpa = Some(220.),
            1 => bad.values.strengths.ru_mpa = Some(334.),
            2 => bad.values.strengths.ryn_mpa = 249.,
            3 => bad.values.strengths.run_mpa = 380.,
            4 => bad.values.strength_origins.ry = StrengthOrigin::Missing,
            _ => {
                bad.origin = Origin::User {
                    basis: "Нет прототипа".into(),
                    derived_from: None,
                }
            }
        }
        assert_eq!(SteelBase::restore(bad), Err(Error::SnapshotMismatch));
    }
    draft
        .declare_strength(Strength::Ry, 222., "Проектное Ry")
        .unwrap();
    let mut other = draft.clone();
    other.values.strengths.ry_mpa = Some(224.);
    assert_eq!(SteelBase::restore(other), Err(Error::SnapshotMismatch));
    let StrengthOrigin::Declared { basis, .. } = &mut draft.values.strength_origins.ry else {
        panic!()
    };
    basis.clear();
    assert!(SteelBase::restore(draft).is_err());
    let mut impossible = original;
    impossible
        .declare_strength(Strength::Ry, 246., "Недопустимое Ry")
        .unwrap();
    assert!(SteelBase::restore(impossible).is_err());
}

#[test]
fn changing_inputs_invalidates_the_corresponding_design_value_only() {
    use Strength::*;
    let plate = Sp16::current().plate("С245", 10.).unwrap();
    for (key, x, dependent, other, remaining) in [
        (Ryn, 245., Ry, Ru, 360.),
        (Ryn, 250., Ry, Ru, 360.),
        (Run, 370., Ru, Ry, 240.),
        (Run, 380., Ru, Ry, 240.),
    ] {
        let mut draft = plate.custom_copy("user/lot", "Запись");
        draft.declare_strength(key, x, "Испытания").unwrap();
        let base = roundtrip(&SteelBase::restore(draft.clone()).unwrap());
        check_result(&base, other, remaining, None);
        assert!(matches!(
            base.published(dependent),
            Err(Error::NotTabulated { .. })
        ));
        let q = base
            .formula(dependent, Control::NonStatisticalRolling)
            .unwrap();
        assert_eq!(q.value_mpa(), x / 1.05);
        assert_eq!(
            q.input_source().obtained,
            Obtained::User {
                basis: "Испытания".into(),
                derived_from: Some(plate.id().into())
            }
        );
        assert_eq!(Design::restore(q.snapshot()).unwrap(), q);
        let mut stale = draft.clone();
        stale.values.strengths.ry_mpa = Some(240.);
        stale.values.strengths.ru_mpa = Some(360.);
        stale.values.strength_origins.ry = StrengthOrigin::Table;
        stale.values.strength_origins.ru = StrengthOrigin::Table;
        assert_eq!(SteelBase::restore(stale), Err(Error::SnapshotMismatch));
        let y = if dependent == Ry { 220. } else { 345. };
        draft
            .declare_strength(dependent, y, "Новая оценка")
            .unwrap();
        let declared = roundtrip(&SteelBase::restore(draft.clone()).unwrap());
        check_result(&declared, dependent, y, Some("Новая оценка"));
        let old = draft.clone();
        draft
            .declare_strength(key, x + 1., "Повторные испытания")
            .unwrap();
        let clean = SteelBase::restore(draft.clone()).unwrap();
        assert!(clean.published(dependent).is_err());
        draft.values.strengths.ry_mpa = old.values.strengths.ry_mpa;
        draft.values.strengths.ru_mpa = old.values.strengths.ru_mpa;
        draft.values.strength_origins.ry = old.values.strength_origins.ry;
        draft.values.strength_origins.ru = old.values.strength_origins.ru;
        assert_eq!(SteelBase::restore(draft), Err(Error::SnapshotMismatch));
    }
}

#[test]
fn inherited_columns_for_all_products_and_rows() {
    use Product::*;
    let sp = Sp16::current();
    let mut checked = 0;
    for product in [
        Plate,
        UniversalWideFlat,
        LongBar,
        ParallelFlangeI,
        OtherRolledShape,
        BentFromSheet,
        WeldedTube,
        HotFinishedSeamlessTube,
    ] {
        for row in sp.rows().iter().filter(|row| row.table == product.table()) {
            let mut original = row.bind(product, None).unwrap();
            if original.disputed() {
                original = original.accept_interpretation("Контроль границ").unwrap()
            }
            let mut d = original.custom_copy("user/plate", "Только физические свойства");
            d.values.physical.density_kg_m3 = 7800.;
            d.values.physical.elastic_modulus_mpa = 210000.;
            let copy = roundtrip(&SteelBase::restore(d).unwrap());
            for key in [Strength::Ryn, Strength::Run, Strength::Ry, Strength::Ru] {
                assert_eq!(copy.source(key), original.source(key));
                assert_eq!(copy.reference_mpa(key), original.reference_mpa(key));
            }
            for key in [Strength::Ry, Strength::Ru] {
                if row.grade == "С690" {
                    assert!(matches!(
                        copy.published(key),
                        Err(Error::NotTabulated { .. })
                    ));
                } else if product == HotFinishedSeamlessTube {
                    assert!(matches!(copy.published(key), Err(Error::OutsideScope(_))));
                } else {
                    check_result(&copy, key, original.reference_mpa(key).unwrap(), None);
                }
            }
            checked += 1;
        }
    }
    assert_eq!(checked, 346);
}

#[test]
fn disputed_intervals_block_both_kinds_of_strengths() {
    let sp = Sp16::current();
    for steel in [
        sp.parallel_flange_i("С390Б", 100.),
        sp.shaped_product("С345", 20.),
        sp.shaped_product("С345", 40.),
    ] {
        let steel = steel.unwrap();
        let mut d = steel.custom_copy("user/lot", "Проект");
        d.declare_strength(Strength::Ry, 290., "Материал проекта")
            .unwrap();
        let copy = SteelBase::restore(d).unwrap();
        let again =
            roundtrip(&SteelBase::restore(copy.custom_copy("user/new", "Вторая запись")).unwrap());
        assert!(again.disputed());
        for key in [Strength::Ry, Strength::Ru] {
            assert!(matches!(
                again.published(key),
                Err(Error::DisputedInterval(_))
            ));
        }
        assert!(matches!(
            again.formula(Strength::Rs, Control::StatisticalRolling),
            Err(Error::DisputedInterval(_))
        ));
        let approved = roundtrip(&again.accept_interpretation("Трактовка проекта").unwrap());
        let approved =
            SteelBase::restore(approved.custom_copy("user/ok", "Третья запись")).unwrap();
        check_result(&approved, Strength::Ry, 290., Some("Материал проекта"));
        for key in [Strength::Ry, Strength::Ru] {
            let mut saved = approved.published(key).unwrap().snapshot();
            saved.base.values.interpretation = None;
            assert!(matches!(
                Design::restore(saved),
                Err(Error::DisputedInterval(_))
            ));
        }
    }
}

#[test]
fn standalone_material_and_missing_table_entries_require_explicit_values() {
    use Strength::*;
    let own = SteelBase::custom(
        "user/own",
        "Спецификация",
        "Труба",
        Product::HotFinishedSeamlessTube,
        Some(10.),
        Physical::ROLLED,
        Strengths {
            ryn_mpa: 245.,
            run_mpa: 370.,
            ry_mpa: Some(240.),
            ru_mpa: None,
        },
    )
    .unwrap();
    let copy = roundtrip(&SteelBase::restore(own.custom_copy("user/own2", "Копия")).unwrap());
    check_result(&copy, Ry, 240., Some("Спецификация"));
    assert!(matches!(
        copy.published(Ru),
        Err(Error::NotTabulated { .. })
    ));
    let mut d = Sp16::current()
        .plate("С690", 10.)
        .unwrap()
        .custom_copy("user/690", "Проект");
    d.declare_strength(Ry, 620., "Решение проекта").unwrap();
    let b = roundtrip(&SteelBase::restore(d).unwrap());
    check_result(&b, Ry, 620., Some("Решение проекта"));
    assert!(matches!(b.published(Ru), Err(Error::NotTabulated { .. })));
    assert!(matches!(
        b.row().unwrap().tabulated_ry_mpa(),
        Err(Error::NotTabulated { .. })
    ));
}

#[test]
fn schema_one_and_foreign_headers_cannot_restore() {
    use rconcrete_materials::sp63::{ConcreteBase, RebarBase, Sp63};
    let sp = Sp63::amendments_1_2();
    let mut concrete = sp.heavy_concrete("В25").unwrap().snapshot();
    let mut bar = sp.rebar("А500").unwrap().snapshot();
    let mut steel = tube().snapshot();
    assert_eq!(steel.versions.schema, 2);
    assert_eq!(steel.versions.data, "2026-12-29.2");
    let mut saved = tube()
        .formula(Strength::Ry, Control::HotFinishedTube)
        .unwrap()
        .snapshot();
    saved.base.versions.schema = 1;
    saved.base.versions.data = "2026-12-29.1".into();
    assert!(matches!(
        SteelBase::restore(saved.base.clone()),
        Err(Error::UnsupportedSchema(1))
    ));
    assert!(matches!(
        Design::restore(saved),
        Err(Error::UnsupportedSchema(1))
    ));
    bar.versions = steel.versions.clone();
    std::mem::swap(&mut concrete.versions, &mut steel.versions);
    assert!(ConcreteBase::restore(concrete).is_err());
    assert!(RebarBase::restore(bar).is_err());
    assert!(SteelBase::restore(steel).is_err());
}

#[test]
fn sp63_copies_retain_class_and_exposure_restrictions() {
    use rconcrete_materials::sp63::*;
    let sp = Sp63::amendments_1_2();
    let mut bar = sp.rebar("А600").unwrap();
    let mut concrete = sp.heavy_concrete("В15").unwrap();
    for id in ["user/a", "user/b"] {
        let mut d = bar.custom_copy(id, "Проект");
        d.values.es_mpa = 201000.;
        bar = RebarBase::restore(d).unwrap();
        bar = RebarBase::restore(bar.snapshot()).unwrap();
        assert!(matches!(
            bar.check_use(RebarUse::Transverse { a240: None }),
            Err(Error::OutsideScope(_))
        ));
        assert!(matches!(bar.rsw_mpa(), Err(Error::NotTabulated { .. })));
        let mut bad = bar.snapshot();
        bad.values.rsw_mpa = Some(300.);
        assert!(matches!(
            RebarBase::restore(bad),
            Err(Error::OutsideScope(_))
        ));
        let mut d = concrete.custom_copy(id, "Проект");
        d.values.eb_mpa = 27000.;
        concrete = ConcreteBase::restore(d).unwrap();
        concrete = ConcreteBase::restore(concrete.snapshot()).unwrap();
        assert!(matches!(
            concrete.check_use(ConcreteUse {
                prestress: Prestress::A600,
                post_tensioned: false,
                repeated: false
            }),
            Err(Error::OutsideScope(_))
        ));
        assert!(matches!(
            concrete.sls_for(&Exposure::Special {
                gamma_b5: 0.9,
                basis: "Проект".into()
            }),
            Err(Error::MissingCondition(_))
        ));
    }
}
