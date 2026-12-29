use Control::*;
use Strength::*;
use rconcrete_materials::{Error, sp16::*};
const SP: Sp16 = Sp16::current();
fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-10, "{a} ≠ {b}")
}
#[test]
fn product_and_ambiguity() {
    use Product::*;
    assert_eq!(SP.classes(None).len(), 24);
    for (p, n) in [
        (Plate, 15),
        (UniversalWideFlat, 15),
        (LongBar, 15),
        (ParallelFlangeI, 8),
        (OtherRolledShape, 8),
        (WeldedTube, 15),
        (HotFinishedSeamlessTube, 15),
        (BentFromSheet, 15),
    ] {
        assert_eq!(SP.classes(Some(p)).len(), n);
        if p.table() == Table::V3 {
            assert_eq!(SP.steel("C245", p, 10.).unwrap().product(), p)
        }
    }
    let q = Query {
        grade: "C245",
        product: None,
        thickness_mm: Some(10.),
    };
    assert_eq!(SP.candidates(q).unwrap().len(), 2);
    assert!(matches!(SP.select(q),Err(Error::Ambiguous(ids)) if ids.len()==2));
    assert!(matches!(
        SP.select(Query {
            grade: "C235",
            thickness_mm: Some(3.),
            ..q
        }),
        Err(Error::MissingCondition(_))
    ));
    assert_eq!(SP.ranges("C355", Plate).unwrap().len(), 10);
    assert_eq!(SP.ranges("C355-1", Plate).unwrap().len(), 3);
    for g in ["С245", "C245", "с245", "c245"] {
        assert_eq!(SP.plate(g, 10.).unwrap().grade(), "С245")
    }
    for g in ["С355-К", "С355К", "C355-K", "c355k"] {
        assert_eq!(SP.plate(g, 10.).unwrap().grade(), "С355-К")
    }
    assert_eq!(
        SP.parallel_flange_i("C355B", 16.).unwrap(),
        SP.parallel_flange_i("с355б", 16.).unwrap()
    );
    assert_ne!(
        SP.plate("C355-1", 12.).unwrap().id(),
        SP.plate("C355K", 12.).unwrap().id()
    );
    assert_eq!(SP.parallel_flange_i("С245", 10.), Err(Error::WrongProduct));
    for g in ["С355-", "С355--1", "С3551", "C355X", "C345-Б", "C245.0", ""] {
        assert!(matches!(SP.plate(g, 8.), Err(Error::UnknownClass(_))));
    }
    assert!(matches!(
        SP.by_id("sp16/flat-long-tube/С245/ge2-le20"),
        Err(Error::UnknownId(_))
    ));
    assert_eq!(SP.plate("C255", 6.).unwrap().ryn_mpa(), 245.);
    assert_eq!(SP.shaped_product("C255", 6.).unwrap().ryn_mpa(), 255.);
    assert_eq!(ParallelFlangeI.dimension(), Dimension::Flange);
    assert_eq!(WeldedTube.dimension(), Dimension::Wall);
    assert_eq!(BentFromSheet.dimension(), Dimension::ParentSheet);
}
#[test]
fn exact_limits_and_no_clamping() {
    for (t, y) in [
        (15.99, 350.),
        (16., 350.),
        (16.01, 340.),
        (40., 340.),
        (40.01, 330.),
    ] {
        assert_eq!(SP.plate("С355", t).unwrap().tabulated_ry_mpa(), Ok(y))
    }
    assert_eq!(SP.plate("C255", 3.9).unwrap().tabulated_ry_mpa(), Ok(250.));
    for t in [3.9_f64.next_up(), 3.95, 4_f64.next_down()] {
        assert_eq!(SP.plate("С255", t), Err(Error::ThicknessGap))
    }
    assert_eq!(SP.plate("C255", 4.).unwrap().tabulated_ry_mpa(), Ok(240.));
    for g in ["С255Б", "С255Б-1", "С355Б", "С390Б", "С440Б"] {
        assert_eq!(
            SP.parallel_flange_i(g, 400.)
                .unwrap()
                .row()
                .unwrap()
                .interval
                .upper_mm,
            None
        );
    }
    for t in [0., -1., f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(
            SP.parallel_flange_i("C355B", t),
            Err(Error::InvalidThickness)
        )
    }
    assert!(matches!(
        SP.plate("C355", 361.),
        Err(Error::OutsideScope(_))
    ));
}
#[test]
fn disputed_intervals_are_readable_but_require_acceptance() {
    let rows: Vec<_> = SP.rows().iter().filter(|r| r.disputed).collect();
    assert_eq!(rows.len(), 3);
    for s in [
        SP.parallel_flange_i("C390B", 100.),
        SP.shaped_product("C345", 20.),
        SP.shaped_product("C345", 40.),
    ]
    .into_iter()
    .map(Result::unwrap)
    {
        assert!(s.disputed());
        assert_eq!(
            s.row().unwrap().interval_source().obtained,
            Obtained::Interpretation
        );
        let y = s.tabulated_ry_mpa().unwrap();
        assert!(matches!(s.published(Ry), Err(Error::DisputedInterval(_))));
        assert!(matches!(
            s.formula(Rs, StatisticalRolling),
            Err(Error::DisputedInterval(_))
        ));
        assert!(matches!(
            s.diagram(Path::Obd, Plateau::Present, "выбор"),
            Err(Error::DisputedInterval(_))
        ));
        assert!(s.clone().accept_interpretation(" ").is_err());
        let approved = s
            .accept_interpretation("Принята трактовка диапазонов карты СП 16")
            .unwrap();
        let q = approved.published(Ry).unwrap();
        assert_eq!(q.value_mpa(), y);
        let mut saved = q.snapshot();
        assert_eq!(Design::restore(saved.clone()).unwrap(), q);
        saved.base.values.interpretation = None;
        assert!(matches!(
            Design::restore(saved),
            Err(Error::DisputedInterval(_))
        ));
    }
}
#[test]
fn grade_690_does_not_inherit_missing_values() {
    let s = SP.plate("C690", 8.).unwrap();
    assert_eq!((s.ryn_mpa(), s.run_mpa()), (690., 785.));
    for k in [Ry, Ru] {
        assert!(matches!(s.published(k), Err(Error::NotTabulated { .. })))
    }
    let q = s.formula(Ry, NonStatisticalRolling).unwrap();
    assert_eq!(q.source().obtained, Obtained::Formula);
    assert_eq!(q.data().gamma_m, MaterialFactor::Applied(1.1));
    assert!(s.tabulated_ry_mpa().is_err());
}
#[test]
fn control_threshold_and_tubes() {
    let ordinary = SP.plate("C245", 10.).unwrap();
    assert_eq!(ordinary.gamma_m(StatisticalRolling), Ok(1.025));
    assert_eq!(ordinary.gamma_m(NonStatisticalRolling), Ok(1.05));
    assert_eq!(ordinary.gamma_m(ForeignCertified), Ok(1.1));
    assert_eq!(ordinary.gamma_m(LimitedKs1), Ok(1.));
    assert_eq!(ordinary.gamma_m(HotFinishedTube), Err(Error::WrongProduct));
    for (t, y, k) in [(10., 390., 1.1), (20., 380., 1.05)] {
        let b = SP.shaped_product("C390", t).unwrap();
        assert_eq!(b.ryn_mpa(), y);
        assert_eq!(b.gamma_m(NonStatisticalRolling), Ok(k));
    }
    let hot = SP
        .steel("C245", Product::HotFinishedSeamlessTube, 10.)
        .unwrap();
    assert_eq!(hot.gamma_m(HotFinishedTube), Ok(1.1));
    assert_eq!(hot.gamma_m(StatisticalRolling), Err(Error::WrongProduct));
    assert!(hot.published(Ry).is_err());
    near(
        hot.formula(Ry, HotFinishedTube).unwrap().value_mpa(),
        222.72727272727272,
    );
    let welded = SP.steel("C245", Product::WeldedTube, 10.).unwrap();
    assert_eq!(welded.gamma_m(DomesticWeldedTube), Ok(1.05));
    assert_eq!(welded.gamma_m(HotFinishedTube), Err(Error::WrongProduct));
}
#[test]
fn mini_and_ndm_and_unrounded_formulas() {
    let b = SP.plate("C245", 10.).unwrap();
    let ndm = b.published(Ry).unwrap();
    assert_eq!(ndm.value_mpa(), 240.);
    assert_eq!(ndm.data().gamma_m, MaterialFactor::IncludedInTable(None));
    assert_eq!(ndm.application_factors(), &["γc", "γc1", "γu", "γn"]);
    assert_eq!(b.published(Ru).unwrap().value_mpa(), 360.);
    assert!(ndm.round_to_five("попытка").is_err());
    for (k, v) in [
        (Ry, 233.33333333333334),
        (Ru, 352.3809523809524),
        (Rs, 135.33333333333334),
        (Rp, 352.3809523809524),
        (Rlp, 176.1904761904762),
        (Rcd, 8.80952380952381),
    ] {
        let q = b.formula(k, NonStatisticalRolling).unwrap();
        near(q.value_mpa(), v);
        assert_eq!(q.source().reference, "2");
        assert_eq!(q.input_source().reference, "В.3");
        assert_eq!(q.data().gamma_m, MaterialFactor::Applied(1.05));
    }
    let mini = b
        .formula(Ry, NonStatisticalRolling)
        .unwrap()
        .round_to_five("Методика Mini")
        .unwrap();
    assert_eq!(mini.value_mpa(), 235.);
    near(mini.data().unrounded_mpa, 233.33333333333334);
    assert_eq!(Design::restore(mini.snapshot()).unwrap(), mini);
    assert!(mini.round_to_five("повтор").is_err());
    assert!(
        b.formula(Rs, StatisticalRolling)
            .unwrap()
            .round_to_five("основание")
            .is_err()
    );
    assert!(
        b.formula(Ry, StatisticalRolling)
            .unwrap()
            .round_to_five("")
            .is_err()
    );
    assert!(b.formula(Ryn, StatisticalRolling).is_err());
    let contact = b
        .calculate(Calculation::new(
            Rp,
            Method::ContactTable(NonStatisticalRolling),
        ))
        .unwrap();
    assert_eq!(contact.value_mpa(), 352.);
    assert_eq!(contact.source().reference, "В.6");
    assert_eq!(
        contact.data().gamma_m,
        MaterialFactor::IncludedInTable(Some(1.05))
    );
    assert!(matches!(
        b.calculate(Calculation::new(Rp, Method::ContactTable(ForeignCertified))),
        Err(Error::NotTabulated { .. })
    ));
}
