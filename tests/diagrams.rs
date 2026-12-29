use rconcrete_materials::{Error, sp63::*};
const SP: Sp63 = Sp63::amendments_1_2();

fn near(x: f64, y: f64) {
    assert!((x - y).abs() < 1e-12, "{x} и {y}");
}
#[test]
fn short_strains_and_high_strength_regression() {
    for b in SP.concretes() {
        let s = b.strains(DeformationDuration::Short);
        let expected = match b.class() {
            "B70" => 0.0033,
            "B80" => 0.0031333333333333335,
            "B90" => 0.002966666666666667,
            "B100" => 0.0028,
            _ => 0.0035,
        };
        near(s.compression.ultimate_strain, expected);
        assert_eq!(s.compression.peak_strain, 0.002);
        assert_eq!(s.compression.reduced_strain, 0.0015);
        assert_eq!(
            s.tension,
            Strains {
                peak_strain: 0.0001,
                ultimate_strain: 0.00015,
                reduced_strain: 0.00008
            }
        );
    }
    let s = SP
        .heavy_concrete("B100")
        .unwrap()
        .strains(DeformationDuration::Short);
    assert_ne!(s.compression.peak_strain, 0.0016);
    assert_ne!(s.compression.ultimate_strain, 0.00306);
}
#[test]
fn resistance_duration_is_not_strain_duration() {
    let b = SP.heavy_concrete("B30").unwrap();
    let q = b
        .uls(ConcreteConditions {
            loads: LoadSet::PermanentAndLongTerm,
            structure: Structure::Reinforced,
            casting: Casting::NonVertical,
            exposure: Exposure::NoFreezing,
            corrections: Corrections::None,
        })
        .unwrap();
    let two = q
        .strength_parameters(ConcreteLaw::TwoLine, Tension::Off)
        .unwrap();
    assert!(two.tension.is_none());
    near(q.rbt_mpa(), 1.035);
    near(two.compression.resistance_mpa, 15.3);
    near(two.compression.initial_slope_mpa, 10200.);
    assert_eq!(two.compression.first_strain, 0.0015);
    assert_eq!(two.duration, DeformationDuration::Short);
    let three = q
        .strength_parameters(ConcreteLaw::ThreeLine, Tension::On)
        .unwrap();
    near(three.compression.first_stress_mpa, 9.18);
    near(three.compression.first_strain, 9.18 / 32500.);
    near(three.tension.unwrap().first_stress_mpa, 0.621);
    let h = Humidity::from_percent(40.).unwrap();
    let duration = DeformationDuration::LongTerm(h);
    let law = ConcreteLaw::ThreeLine;
    let long = b
        .sls()
        .service_parameters(
            ServicePurpose::Deformation {
                duration,
                cracked: false,
            },
            law,
        )
        .unwrap();
    near(long.compression.initial_slope_mpa, 32500. / 3.3);
    near(long.compression.strains.peak_strain, 0.0034);
    near(long.tension.unwrap().strains.ultimate_strain, 0.00031);
    let uncracked = b
        .sls()
        .service_parameters(ServicePurpose::CrackFormation, law)
        .unwrap();
    near(uncracked.tension.unwrap().resistance_mpa, 1.75);
    assert!(
        b.sls()
            .service_parameters(ServicePurpose::CrackFormation, ConcreteLaw::TwoLine)
            .is_err()
    );
    assert!(
        b.sls()
            .service_parameters(ServicePurpose::CrackOpening, law)
            .unwrap()
            .tension
            .is_none()
    );
    let old = SP.heavy_concrete("B12.5").unwrap().sls();
    let cracked = ServicePurpose::Deformation {
        duration,
        cracked: true,
    };
    assert!(matches!(
        old.service_parameters(cracked, law),
        Err(Error::NotTabulated { .. })
    ));
    assert!(
        old.service_parameters(cracked, ConcreteLaw::TwoLine)
            .is_ok()
    );
}

#[test]
fn appendix_g_reference_points() {
    let q = SP.heavy_concrete("B30").unwrap().sls();
    let p = q.nonlinear_compression().unwrap();
    near(p.peak_stress_mpa, -22.);
    near(p.peak_strain, -0.0020351882160392796);
    // Для B30 дробь в (Г.8) равна 829/376. Независимая
    // рациональная запись для проверки коэффициентов (Г.5)–(Г.7).
    let nu = 22. * 376. / (30. * 829.);
    near(p.nu_peak, nu);
    near(p.ascending.omega1, 1.168476075593084);
    near(p.descending.nu0, 205. * nu / 100.);
    near(p.descending.omega1, (1950. * nu - 138.) / 1000.);
    near(p.descending.omega1 + p.descending.omega2, 1.);
    near(p.min_descending_eta, 0.85);
    let axial = q.nonlinear_tension(NonlinearTension::Axial).unwrap();
    near(axial.peak_stress_mpa, 1.75);
    near(axial.peak_strain, 0.00007637752318603383);
    near(axial.nu_peak, 0.705);
    for (height_mm, stress) in [(300., 1.76225), (9600., 1.58725)] {
        let p = q
            .nonlinear_tension(NonlinearTension::Bending { height_mm })
            .unwrap();
        near(p.peak_stress_mpa, stress);
    }
    assert!(
        q.nonlinear_tension(NonlinearTension::Bending { height_mm: 0. })
            .is_err()
    );
}
#[test]
fn steel_branch_limits_and_explicit_choice() {
    let q = SP
        .rebar("A600")
        .unwrap()
        .uls(LoadSet::IncludingShortTerm)
        .unwrap();
    let p = q.tension_parameters(SteelChoice::ByCode).unwrap();
    near(p.first_strain, 0.00234);
    near(p.first_stress_mpa, 468.);
    near(p.yield_strain, 0.0046);
    near(p.plateau_mpa, 572.);
    near(p.plateau_strain, 0.00686);
    near(p.ultimate_strain, 0.015);
    assert!(matches!(
        q.compression_parameters(SteelChoice::ByCode),
        Err(Error::DiagramNotSpecified(_))
    ));
    let q = SP
        .rebar("В500")
        .unwrap()
        .uls(LoadSet::IncludingShortTerm)
        .unwrap();
    let p = q.compression_parameters(SteelChoice::ByCode).unwrap();
    near(p.plateau_mpa, 380.);
    near(p.yield_strain, 0.0019);
    near(p.ultimate_strain, 0.025);
    for class in [
        "Вр500", "Bp1600", "K1450", "K1550", "K1650", "K1750", "K1850", "K1900",
    ] {
        let s = SP.rebar(class).unwrap().sls();
        assert!(matches!(
            s.tension_parameters(SteelChoice::ByCode),
            Err(Error::DiagramNotSpecified(_))
        ));
        let kind = YieldKind::Proof;
        assert!(
            s.tension_parameters(SteelChoice::Explicit { kind, basis: " " })
                .is_err()
        );
        let p = s
            .tension_parameters(SteelChoice::Explicit {
                kind,
                basis: "Тестовый выбор",
            })
            .unwrap();
        assert_eq!(p.choice_basis.as_deref(), Some("Тестовый выбор"));
    }
}
#[test]
fn previous_rconcrete_catalogs() {
    // 11 расхождений с исходным CSV, без чтения приложений.
    for (name, old, current) in [
        ("A400", 350., 340.),
        ("B500", 435., 415.),
        ("Bp1200", 1050., 1000.),
        ("Bp1300", 1130., 1100.),
        ("Bp1400", 1215., 1170.),
        ("Bp1500", 1300., 1250.),
        ("Bp1600", 1390., 1340.),
        ("K1400", 1215., 1170.),
        ("K1500", 1300., 1250.),
    ] {
        let r = SP.rebar(name).unwrap();
        assert_eq!(r.rs_uls_mpa(), current);
        assert_ne!(r.rs_uls_mpa(), old);
    }
    let a = SP.rebar("A400").unwrap();
    assert_ne!(a.rsn_mpa(), 400.);
    assert_eq!(a.rsn_mpa(), 390.);
    assert_ne!(a.data().rsc_short_mpa, 350.);
    assert_eq!(a.data().rsc_short_mpa, 340.);
    let shell = SP.rebar("A500").unwrap();
    assert_eq!(
        (shell.data().rsc_short_mpa, shell.data().rsc_sustained_mpa),
        (400., 435.)
    );
    let a600 = SP.rebar("A600").unwrap();
    assert_eq!(a600.data().rsc_sustained_mpa, 470.);
    assert_ne!(a600.data().rsc_sustained_mpa, a600.rs_uls_mpa().min(500.));
}
#[test]
fn impossible_diagram_is_not_silently_reordered() {
    let b = SP
        .heavy_concrete("B3.5")
        .unwrap()
        .with_bt(SP.bt("Bt4.8").unwrap())
        .unwrap();
    assert_eq!(b.sls().rbt_ser_mpa(), 4.8);
    assert!(matches!(
        b.sls()
            .service_parameters(ServicePurpose::CrackFormation, ConcreteLaw::ThreeLine),
        Err(Error::InvalidDiagram(_))
    ));
    let mut custom = SP
        .rebar("А500")
        .unwrap()
        .custom_copy("user/soft", "Искусственный пример");
    custom.values.es_mpa = 1000.;
    let base = RebarBase::restore(custom).unwrap();
    assert!(matches!(
        base.sls().tension_parameters(SteelChoice::ByCode),
        Err(Error::InvalidDiagram(_))
    ));
}
