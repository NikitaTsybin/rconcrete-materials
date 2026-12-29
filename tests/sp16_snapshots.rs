use rconcrete_materials::{Error, material::Origin, sp16::*, sp63};
const SP: Sp16 = Sp16::current();
fn correction(id: &str) -> Correction {
    Correction {
        id: id.into(),
        basis: "Решение проекта".into(),
        multiplier: 0.9,
    }
}
#[test]
fn correction_trace_and_revalidation() {
    let steel = SP.plate("C245", 10.).unwrap();
    let mut req = Calculation::new(Strength::Ry, Method::Published);
    req.corrections.push(correction("user/Lot-17"));
    let q = steel.calculate(req.clone()).unwrap();
    assert_eq!(q.value_mpa(), 216.);
    assert_eq!(q.data().base_mpa, 240.);
    assert_eq!(q.conditions(), &req);
    assert_eq!(Design::restore(q.snapshot()).unwrap(), q);
    for id in [
        "user/γb₁",
        "user/gamma.b1",
        "user/γб1",
        "user/γm",
        "user/GAMMA-M",
        "user/g_am-ma_c1",
        "user/γu",
        "user/gamma_n",
        "user/gаmma_m",
        "user/a__b",
        "user/a.b",
        "user/lot_17",
        "user/LOT17",
    ] {
        let mut bad = req.clone();
        bad.corrections.push(correction(id));
        assert!(steel.calculate(bad.clone()).is_err(), "{id}");
        let mut edited = q.snapshot();
        edited.conditions = bad;
        assert!(Design::restore(edited).is_err());
    }
    for k in [0., -0.1, f64::INFINITY, f64::NAN] {
        let mut bad = req.clone();
        bad.corrections[0].multiplier = k;
        assert!(steel.calculate(bad).is_err())
    }
    req.corrections[0].basis.clear();
    assert!(steel.calculate(req).is_err());
}
#[test]
fn user_base_and_ndm_archive_are_independent() {
    let steel = SP.parallel_flange_i("C345B", 16.).unwrap();
    let mut draft = steel.custom_copy("user/Плавка.7", "Задание заказчика");
    draft
        .declare_strength(Strength::Ry, 310., "Задание заказчика")
        .unwrap();
    draft.values.physical.elastic_modulus_mpa = 210000.;
    let copy = SteelBase::restore(draft)
        .unwrap()
        .with_ndm_group(NdmGroup::C2, "Архив НДМ 91")
        .unwrap();
    assert_eq!(copy.row(), steel.row());
    assert_eq!(copy.elastic_modulus_mpa(), 210000.);
    assert!(matches!(
        copy.physical_source(PhysicalProperty::ElasticModulus)
            .obtained,
        Obtained::User { .. }
    ));
    assert!(matches!(copy.origin(),Origin::User{derived_from:Some(s),..} if s==steel.id()));
    assert_eq!(copy.data().ndm.as_ref().unwrap().group, NdmGroup::C2);
    let q = copy.published(Strength::Ry).unwrap();
    assert_eq!(q.value_mpa(), 310.);
    assert_eq!(q.data().gamma_m, MaterialFactor::UserDeclared);
    assert_eq!(Design::restore(q.snapshot()).unwrap(), q);
    assert_eq!(
        SP.by_id(steel.id()).unwrap().tabulated_ry_mpa().unwrap(),
        315.
    );
    let strengths = Strengths {
        ryn_mpa: 300.,
        run_mpa: 465.,
        ry_mpa: None,
        ru_mpa: None,
    };
    let own = SteelBase::custom(
        "user/1",
        "ТУ проекта",
        "Моя сталь",
        Product::Plate,
        None,
        Physical::ROLLED,
        strengths,
    )
    .unwrap();
    assert_eq!(own.row(), None);
    let src = own.physical_source(PhysicalProperty::ElasticModulus);
    assert_eq!(src.document, "Пользовательские данные");
    assert!(matches!(
        src.obtained,
        Obtained::User {
            derived_from: None,
            ..
        }
    ));
    assert_eq!(SteelBase::restore(own.snapshot()).unwrap(), own);
    assert!(own.coordinates().is_err());
    assert!(matches!(
        own.published(Strength::Ry),
        Err(Error::NotTabulated { .. })
    ));
    let result = own.formula(Strength::Ry, Control::LimitedKs1).unwrap();
    assert_eq!(result.value_mpa(), 300.);
    assert_eq!(result.source().obtained, Obtained::Formula);
    assert!(matches!(
        result.input_source().obtained,
        Obtained::User { .. }
    ));
}
#[test]
fn tampering_and_invalid_custom_properties() {
    let steel = SP.plate("C245", 10.).unwrap();
    for field in 0..7 {
        let mut changed = steel.snapshot();
        match field {
            0 => changed.values.physical.density_kg_m3 += 1.,
            1 => changed.values.strengths.ryn_mpa -= 1.,
            2 => changed.values.strengths.ru_mpa = None,
            3 => changed.values.product = Product::OtherRolledShape,
            4 => changed.values.thickness_mm = Some(21.),
            5 => changed.values.grade = "С255".into(),
            _ => changed.values.interpretation = Some("Лишнее".into()),
        }
        assert_eq!(SteelBase::restore(changed), Err(Error::SnapshotMismatch))
    }
    let q = steel
        .formula(Strength::Rs, Control::NonStatisticalRolling)
        .unwrap();
    for field in 0..6 {
        let mut changed = q.snapshot();
        match field {
            0 => changed.values.input_mpa = 240.,
            1 => changed.values.value_mpa = 0.,
            2 => changed.conditions.method = Method::Formula(Control::StatisticalRolling),
            3 => changed.values.gamma_m = MaterialFactor::IncludedInTable(None),
            4 => changed.values.base_mpa = 1.,
            _ => changed.values.unrounded_mpa = 42.,
        }
        assert_eq!(Design::restore(changed), Err(Error::SnapshotMismatch))
    }
    for field in 0..11 {
        let mut b = steel.custom_copy("user/A", "Партия 23");
        match field {
            0 => b.values.physical.poisson = 0.5,
            1 => b.values.strengths.run_mpa = 200.,
            2 => b.values.strengths.ry_mpa = Some(246.),
            3 => b.values.physical.shear_modulus_mpa = f64::NAN,
            4 => b.values.physical.expansion_per_c = f64::INFINITY,
            5 => b.values.physical.elastic_modulus_mpa = 0.,
            6 => b.values.physical.density_kg_m3 = -1.,
            7 => {
                b.values.ndm = Some(NdmArchive {
                    group: NdmGroup::C3,
                    basis: String::new(),
                })
            }
            8 => b.id = "sp16/1".into(),
            9 => b.values.thickness_mm = Some(f64::NAN),
            _ => {
                b.origin = Origin::User {
                    basis: " ".into(),
                    derived_from: None,
                }
            }
        }
        assert!(SteelBase::restore(b).is_err(), "{field}")
    }
}
#[test]
fn cross_family_versions_and_sp63_011() {
    let sc = sp63::Sp63::amendments_1_2();
    let steel = SP.plate("С245", 10.).unwrap();
    let mut concrete = sc.heavy_concrete("В25").unwrap().snapshot();
    assert_eq!(concrete.versions.data, "2026-12-29.2");
    assert_eq!(concrete.versions.schema, 1);
    assert_eq!(concrete.versions.edition, "sp63.13330.2018+1+2");
    assert_eq!(
        sp63::ConcreteBase::restore(concrete.clone())
            .unwrap()
            .snapshot(),
        concrete
    );
    let mut rb = sc.rebar("А500").unwrap().snapshot();
    assert_eq!(sp63::RebarBase::restore(rb.clone()).unwrap().snapshot(), rb);
    let mut b = steel.snapshot();
    assert_eq!(SP.versions(), b.versions);
    assert_eq!(Sp16::for_edition(EDITION), Ok(SP));
    assert!(Sp16::for_edition(&rb.versions.edition).is_err());
    assert!(sp63::Sp63::for_edition(EDITION).is_err());
    // Проверяем редакции отдельно от ставших различными схем.
    std::mem::swap(&mut b.versions.edition, &mut concrete.versions.edition);
    rb.versions.edition = SP.versions().edition;
    assert!(matches!(
        sp63::ConcreteBase::restore(concrete),
        Err(Error::UnknownEdition(_))
    ));
    assert!(matches!(
        sp63::RebarBase::restore(rb),
        Err(Error::UnknownEdition(_))
    ));
    assert!(matches!(
        SteelBase::restore(b),
        Err(Error::UnknownEdition(_))
    ));
    let mut b = steel.snapshot();
    b.versions.schema += 1;
    assert!(matches!(
        SteelBase::restore(b),
        Err(Error::UnsupportedSchema(_))
    ));
    let mut b = steel.snapshot();
    b.versions.data = "2026-12-29.1".into();
    assert!(matches!(
        SteelBase::restore(b),
        Err(Error::DataVersionMismatch(_))
    ));
    let mut b = steel.snapshot();
    b.values.family = "sp63".into();
    assert!(matches!(SteelBase::restore(b), Err(Error::WrongFamily(_))));
}
