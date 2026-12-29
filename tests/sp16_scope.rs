use rconcrete_materials::{Error, sp16::*};
const SP: Sp16 = Sp16::current();
#[test]
fn explicit_paths_and_plateau() {
    use Path::*;
    use Plateau::*;
    let basis = "Категория и класс элемента приняты в проекте";
    let mild = SP.plate("C245", 10.).unwrap();
    let high = SP.plate("C390", 12.).unwrap();
    for (steel, path, status, expected) in [
        (&mild, Obd, Present, "OBD"),
        (&mild, Oacd, Present, "OACD"),
        (&high, Oacde, Present, "OACDE"),
        (&high, Oacef, Absent, "OACEF"),
    ] {
        let d = steel.diagram(path, status, basis).unwrap();
        assert_eq!((d.path, d.plateau, d.basis.as_str()), (path, status, basis));
        assert_eq!(
            d.points.iter().map(|p| p.label).collect::<String>(),
            expected
        );
        assert!(d.points.windows(2).all(|p| p[0].strain < p[1].strain));
        assert_eq!(d.source.unit, "1");
        assert!(steel.diagram(path, status, " ").is_err());
        assert!(matches!(
            steel.diagram(path, Unknown, basis),
            Err(Error::MissingCondition(_))
        ));
    }
    for path in [Obd, Oacd, Oacde] {
        assert!(matches!(
            high.diagram(path, Absent, basis),
            Err(Error::NotPermitted(_))
        ))
    }
    assert!(high.diagram(Oacef, Present, basis).is_err());
    assert!(mild.diagram(Oacef, Absent, basis).is_err());
    for (grade, t) in [("С235", 3.), ("С355К", 12.), ("С690", 20.)] {
        assert!(matches!(
            SP.plate(grade, t).unwrap().diagram(Obd, Present, basis),
            Err(Error::DiagramNotSpecified(_))
        ))
    }
    // Класс С390Б даже при Ryn = 330 остаётся в группе С390.
    assert!(
        SP.parallel_flange_i("С390Б", 101.)
            .unwrap()
            .diagram(Oacef, Absent, basis)
            .is_ok()
    );
}

#[test]
fn climate_and_impact_boundaries() {
    use ImpactRequirement::*;
    use StructureGroup::*;
    assert_eq!(SP.check_temperature(-60.), Ok(()));
    assert_eq!(SP.check_temperature(100.), Ok(()));
    for t in [-60.01, 100.01, f64::NAN, f64::INFINITY] {
        assert!(SP.check_temperature(t).is_err())
    }
    assert_eq!(
        SP.plate("C245", 4.99)
            .unwrap()
            .impact_requirement(One, -60., -20),
        Ok(TestNotRequired)
    );
    let s = SP.plate("C245", 5.).unwrap();
    assert_eq!(s.impact_requirement(One, -45., 0), Ok(Minimum(34)));
    assert_eq!(s.impact_requirement(One, -45.01, 0), Ok(NotPermitted));
    assert_eq!(s.impact_requirement(Two, -55., 0), Ok(Minimum(34)));
    assert_eq!(s.impact_requirement(Two, -55.01, 0), Ok(NotPermitted));
    assert_eq!(s.impact_requirement(Four, -45., 0), Ok(LimitedUse34));
    assert_eq!(s.impact_requirement(Three, 0., -20), Ok(ActualResults));
    assert!(matches!(
        s.impact_requirement(One, -40., -60),
        Err(Error::NotTabulated { .. })
    ));
    for (t, k) in [(40., 34), (40.01, 66)] {
        // При t > 40 у листа С440 меняется Ryn. Для проверки сноски 4 сохраняем Ryn = 440.
        let s = SteelBase::custom(
            "user/demo",
            "Контроль таблицы В.1",
            "Тест",
            Product::Plate,
            Some(t),
            Physical::ROLLED,
            Strengths {
                ryn_mpa: 440.,
                run_mpa: 540.,
                ry_mpa: None,
                ru_mpa: None,
            },
        )
        .unwrap();
        assert_eq!(s.impact_requirement(One, -45., -40), Ok(Minimum(k)));
    }
    let h = SP.plate("C550", 16.).unwrap();
    assert_eq!(h.impact_requirement(Four, -60., -60), Ok(NotPermitted));
    assert_eq!(h.impact_requirement(One, -60., -60), Ok(Minimum(66)));
    assert_eq!(h.impact_source(One, -60., -60).unwrap().reference, "В.1");
}
#[test]
fn composition_rows_at_thresholds() {
    for (y, c, p, s, ce, sum) in [
        (289., 0.22, 0.04, 0.025, None, None),
        (290., 0.14, 0.025, 0.025, Some(0.46), None),
        (390., 0.12, 0.017, 0.010, Some(0.47), Some(0.020)),
        (540., 0.13, 0.015, 0.010, Some(0.48), None),
        (590., 0.15, 0.015, 0.004, Some(0.60), None),
    ] {
        let steel = SteelBase::custom(
            "user/test",
            "Испытание",
            "Собственная",
            Product::Plate,
            None,
            Physical::ROLLED,
            Strengths {
                ryn_mpa: y,
                run_mpa: 650.,
                ry_mpa: None,
                ru_mpa: None,
            },
        )
        .unwrap();
        let lim = steel.composition_limits().unwrap();
        assert_eq!(
            (
                lim.carbon,
                lim.phosphorus,
                lim.sulfur,
                lim.carbon_equivalent,
                lim.sulfur_plus_phosphorus
            ),
            (c, p, s, ce, sum)
        );
    }
}

#[test]
fn diagram_restore_checks_path_basis_and_points() {
    let steel = SP.plate("C390", 12.).unwrap();
    let d = steel
        .diagram(Path::Oacef, Plateau::Absent, "Без площадки CD по В.9")
        .unwrap();
    let mut snap = d.snapshot();
    assert_eq!(Diagram::restore(snap.clone()).unwrap(), d);
    snap.values[2].strain += 0.1;
    assert_eq!(Diagram::restore(snap), Err(Error::SnapshotMismatch));
    let mut snap = d.snapshot();
    snap.conditions.plateau = Plateau::Present;
    assert!(matches!(
        Diagram::restore(snap),
        Err(Error::NotPermitted(_))
    ));
    let mut snap = d.snapshot();
    snap.conditions.basis.clear();
    assert!(matches!(
        Diagram::restore(snap),
        Err(Error::MissingCondition(_))
    ));
}

#[test]
fn all_impact_cells_thin_plate_variant() {
    use ImpactRequirement::*;
    use StructureGroup::*;
    // Контрольное чтение В.1 для листа 10 мм. Звёздочки обозначают сноски 2 и 3.
    let columns = [
        (235., 20),
        (245., 0),
        (245., -20),
        (290., -20),
        (290., -40),
        (390., -40),
        (390., -60),
        (440., -40),
        (440., -60),
        (540., -60),
    ];
    for (climate, group, values) in [
        (-45., One, "- 34 + 34 + 34 + 34 40 66"),
        (-45., Four, "+* 34* + + + + + + + -"),
        (-55., One, "- - - - 34 34 + 34 + 66"),
        (-55., Three, "- 34 34 34 + 34 + 34 + 66"),
        (-55., Four, "- 34 + 34* + + + + + -"),
        (-60., Two, "- - - - 34 - 34 - 34 66"),
        (-60., Four, "- - - 34 + + + + + -"),
    ] {
        for ((y, temp), val) in columns.into_iter().zip(values.split_whitespace()) {
            let steel = SteelBase::custom(
                "user/reference",
                "Контроль таблицы В.1",
                if y == 235. { "С235" } else { "Проба" },
                Product::Plate,
                Some(10.),
                Physical::ROLLED,
                Strengths {
                    ryn_mpa: y,
                    run_mpa: 650.,
                    ry_mpa: None,
                    ru_mpa: None,
                },
            )
            .unwrap();
            let expected = match val {
                "-" => NotPermitted,
                "+" => ActualResults,
                "+*" => C235WithoutGuarantee,
                "34*" => LimitedUse34,
                _ => Minimum(val.parse().unwrap()),
            };
            assert_eq!(
                steel.impact_requirement(group, climate, temp).unwrap(),
                expected
            );
        }
    }
}
