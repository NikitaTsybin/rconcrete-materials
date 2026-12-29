//! Эталоны сопротивлений и интервалов подготовлены до реализации (аудит).
use rconcrete_materials::{Error, sp16::*};
use std::collections::{BTreeMap, BTreeSet};
const SP: Sp16 = Sp16::current();
const MAP: &str = include_str!("../verification/SP16_NDM.md");
const NDM: &str = include_str!("../verification/NDM_STEEL.txt");
const SOURCES: &str = include_str!("../SOURCES_SP16.md");

fn number(s: &str) -> f64 {
    s.replace(',', ".").parse().unwrap()
}
fn cells(line: &str) -> Vec<&str> {
    line.trim_matches('|').split('|').map(str::trim).collect()
}
fn map_rows() -> impl Iterator<Item = (Table, Vec<&'static str>)> {
    let mut tab = None;
    MAP.lines().filter_map(move |line| {
        if let Some(rest) = line.strip_prefix("## В.") {
            tab = Some(match &rest[..1] {
                "3" => Table::V3,
                "4" => Table::V4,
                "5" => Table::V5,
                _ => panic!(),
            })
        }
        (line.starts_with("| ") && line.contains("`sp16/")).then(|| (tab.unwrap(), cells(line)))
    })
}
fn bounds(cell: &str) -> (bool, f64, Option<f64>) {
    let cell = cell.trim_end_matches(" ?");
    let (a, b) = cell[1..cell.len() - 1].split_once('…').unwrap();
    (
        cell.starts_with('['),
        number(a),
        (b != "∞").then(|| number(b)),
    )
}
fn representative(t: Table) -> Product {
    match t {
        Table::V3 => Product::Plate,
        Table::V4 => Product::ParallelFlangeI,
        Table::V5 => Product::OtherRolledShape,
    }
}

#[test]
fn audit_all_111_keys_444_cells_and_published_discrepancies() {
    let mut keys = BTreeSet::new();
    let mut counts = [0; 3];
    let mut differing = [0; 2];
    let mut checked = 0;
    let mut reversed = SP.rows().to_vec();
    reversed.reverse();
    for (tab, c) in map_rows() {
        let id = c[10].trim_matches('`');
        assert!(keys.insert(id));
        let r = SP.by_id(id).unwrap();
        assert_eq!(r, reversed.iter().find(|r| r.id == id).unwrap());
        counts[match tab {
            Table::V3 => 0,
            Table::V4 => 1,
            Table::V5 => 2,
        }] += 1;
        assert_eq!(
            (r.table, r.grade, r.disputed),
            (tab, c[1], c[2].ends_with('?'))
        );
        let (inc, a, b) = bounds(c[2]);
        assert_eq!(
            r.interval,
            Interval {
                lower_mm: a,
                upper_mm: b,
                lower_inclusive: inc,
                upper_inclusive: b.is_some()
            }
        );
        let s = r.bind(representative(tab), None).unwrap();
        for (i, key) in [Strength::Ryn, Strength::Run, Strength::Ry, Strength::Ru]
            .into_iter()
            .enumerate()
        {
            let val = s.reference_mpa(key);
            checked += 1;
            if c[3 + i] == "—" {
                assert_eq!(r.grade, "С690");
                assert!(matches!(val, Err(Error::NotTabulated { .. })));
            } else {
                let x = number(c[3 + i]);
                assert_eq!(val, Ok(x), "{id} {key:?}");
                let src = s.source(key).unwrap();
                assert_eq!(
                    (
                        src.row.as_str(),
                        src.column,
                        src.reference,
                        src.unit,
                        src.edition
                    ),
                    (id, key.name(), tab.name(), "МПа", EDITION)
                );
                if i >= 2 {
                    let calc = (number(c[i + 1]) / 1.025 / 5.).round() * 5.;
                    let flag = if i == 2 { 'y' } else { 'u' };
                    assert_eq!(x != calc, c[9].contains(&format!("{flag}{calc}")), "{id}");
                    differing[i - 2] += usize::from(x != calc);
                }
            }
        }
        let coords = r.coordinates();
        if c[7] == "—" {
            assert!(matches!(coords, Err(Error::DiagramNotSpecified(_))))
        } else {
            assert_eq!(coords.unwrap().group, c[7].parse::<u8>().unwrap())
        }
    }
    assert_eq!(SP.rows().len(), 111);
    assert_eq!(
        (counts, keys.len(), checked, differing),
        ([47, 41, 23], 111, 444, [25, 4])
    );
}

#[test]
fn every_boundary_below_at_and_above() {
    let mut intervals = BTreeMap::new();
    for (table, c) in map_rows() {
        let (inc, a, b) = bounds(c[2]);
        intervals
            .entry((table.name(), c[1]))
            .or_insert_with(Vec::new)
            .push((table, inc, a, b, c[10].trim_matches('`')));
    }
    let mut probes = 0;
    let mut hits = 0;
    for ((_, grade), items) in intervals {
        let product = representative(items[0].0);
        let mut points: Vec<_> = items
            .iter()
            .flat_map(|x| [Some(x.2), x.3])
            .flatten()
            .collect();
        points.sort_by(f64::total_cmp);
        points.dedup();
        for p in points {
            for t in [p - 0.001, p, p + 0.001] {
                probes += 1;
                let expected: Vec<_> = items
                    .iter()
                    .filter(|(_, inc, a, b, _)| {
                        let lower = if *inc { t >= *a } else { t > *a };
                        lower && t <= b.unwrap_or(f64::INFINITY)
                    })
                    .map(|i| i.4)
                    .collect();
                let result = SP.steel(grade, product, t);
                match expected.as_slice() {
                    [] => assert!(matches!(
                        result,
                        Err(Error::OutsideScope(_) | Error::ThicknessGap | Error::InvalidThickness)
                    )),
                    [id] => {
                        hits += 1;
                        assert_eq!(result.unwrap().id(), *id, "{grade} {t}")
                    }
                    _ => panic!("Перекрытие {grade}, {t}"),
                }
            }
        }
    }
    assert_eq!((probes, hits), (414, 347));
}

#[test]
fn all_106_ndm_mappings_and_1378_values() {
    let mut indexed = BTreeMap::new();
    for (tab, c) in map_rows() {
        if c[0] != "—" {
            let i = c[0].parse::<usize>().unwrap();
            assert!(indexed.insert(i, (tab, c)).is_none());
        }
    }
    assert_eq!(indexed.len(), 106);
    let mut n = 0;
    for line in NDM.lines().filter(|l| !l.starts_with('#')) {
        let cells: Vec<_> = line.split_whitespace().collect();
        let idx = cells[0].parse::<usize>().unwrap();
        assert!((34..=139).contains(&idx));
        let (tab, row) = indexed.remove(&idx).unwrap();
        assert_eq!(tab.name(), format!("В.{}", cells[1]));
        assert_eq!(row[1], cells[2]);
        let r = SP.by_id(row[10].trim_matches('`')).unwrap();
        assert_eq!(r.interval.lower_mm, number(cells[3]));
        assert_eq!(
            r.interval.upper_mm,
            match idx {
                35 => Some(3.9),
                82 | 89 | 103 | 111 | 116 => None,
                _ => Some(number(cells[4])),
            }
        );
        assert_eq!(row[8].trim_end_matches('∗'), cells[5]);
        let steel = r.bind(representative(tab), None).unwrap();
        let mut actual = vec![
            steel.ryn_mpa(),
            steel.tabulated_ry_mpa().unwrap(),
            steel.elastic_modulus_mpa(),
        ];
        for p in steel.coordinates().unwrap().points {
            if "ACDEF".contains(p.label) {
                actual.extend([p.strain, p.stress])
            }
        }
        assert_eq!(
            actual,
            cells[6..].iter().map(|s| number(s)).collect::<Vec<_>>(),
            "{idx}"
        );
        n += actual.len();
    }
    assert!(indexed.is_empty());
    assert_eq!(n, 1378);
}

#[test]
fn v9_coordinates_by_grade() {
    let groups: Vec<_> = SOURCES
        .lines()
        .filter(|l| l.starts_with("| ") && l.split('|').count() == 10 && l.contains(", С"))
        .map(cells)
        .collect();
    assert_eq!(groups.len(), 5);
    for r in SP.rows() {
        let Some(g) = groups
            .iter()
            .find(|g| g[1].split(", ").any(|s| s == r.grade))
        else {
            assert!(matches!(r.grade, "С235" | "С355-К" | "С690"));
            continue;
        };
        let c = r.coordinates().unwrap();
        let a = number(g[2]);
        let expected = [
            (0., 0.),
            (a, a),
            (1., 1.),
            (1.7, 1.),
            (number(g[3]), 1.),
            (number(g[4]), number(g[5])),
            (number(g[6]), number(g[7])),
        ];
        for ((p, (x, y)), label) in c.points.into_iter().zip(expected).zip("OABCDEF".chars()) {
            assert_eq!((p.label, p.strain, p.stress), (label, x, y));
        }
    }
}

#[test]
fn v6_96_values_and_physical_properties() {
    let mut count = 0;
    for line in include_str!("../verification/SP16_V6.txt")
        .lines()
        .filter(|l| !l.starts_with('#'))
    {
        let c: Vec<_> = line.split_whitespace().collect();
        for (i, col) in [ContactColumn::Gamma1025, ContactColumn::Gamma1050]
            .into_iter()
            .enumerate()
        {
            let row = SP.contact(number(c[0]), col).unwrap();
            for (key, pair) in [Strength::Rp, Strength::Rlp, Strength::Rcd]
                .into_iter()
                .zip(&c[1..])
            {
                assert_eq!(
                    row.get(key).unwrap(),
                    number(pair.split('/').nth(i).unwrap())
                );
                assert_eq!(row.source(key).unwrap().reference, "В.6");
                count += 1;
            }
        }
    }
    assert_eq!(count, 96);
    assert!(matches!(
        SP.contact(485., ContactColumn::Gamma1050),
        Err(Error::NotTabulated { .. })
    ));
    let p = SP.rolled_physical();
    assert_eq!(
        (
            p.elastic_modulus_mpa,
            p.shear_modulus_mpa,
            p.poisson,
            p.density_kg_m3,
            p.expansion_per_c
        ),
        (206000., 79000., 0.3, 7850., 0.000012)
    );
    use PhysicalProperty::*;
    for prop in [ElasticModulus, ShearModulus, Poisson, Density, Expansion] {
        assert_eq!(prop.source().reference, "Б.1")
    }
}
