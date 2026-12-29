# rconcrete-materials 0.2.1

Самостоятельная библиотека Rust для справочных и расчётных характеристик тяжёлого бетона и арматуры по СП 63.13330.2018 с изменениями № 1 и № 2. Содержит 19 классов B, 11 классов Bt и 21 класс арматуры. Модуль СП 16 добавляет 24 обозначения конструкционных сталей. Работает на стандартной библиотеке Rust без внешних зависимостей, сети, чтения файлов при запуске и платформенных сборочных сценариев.

[Источники и бетон](SOURCES.md) · [Сверка арматуры](verification/STEEL.md) · [А600 и ПС2](verification/A600.md) · [Проверки](verification/RESULTS-0.2.1.md) · [Сверка с SPApps](verification/SPAPPS.md) · [Миграция](MIGRATION.md) · [Сравнение приложений](AUDIT.md) · [Архитектура](ARCHITECTURE.md)

## Подключение

Подключение по тегу в Cargo.toml

```toml
[dependencies]
rconcrete-materials = { git = "https://github.com/NikitaTsybin/rconcrete-materials.git", tag = "v0.2.1" }
```

Для фиксации конкретного коммита замените `tag` на `rev` с полным хешем коммита. Для соседнего локального проекта можно использовать путь.

```toml
[dependencies]
rconcrete-materials = { path = "../rconcrete-materials", version = "=0.2.1" }
```

## Конструкционная сталь по СП 16

`Sp16::current()` выбирает СП 16.13330.2017 с изменениями № 1–6 и поправками. Из 111 строк В.3–В.5 можно получить значения по обозначению или стабильному ID. [Справочник API](API_SP16.md) · [Нормативные основания](SOURCES_SP16.md) · [Карта НДМ](verification/SP16_NDM.md).

### Mini — лист закладной детали

Справочные значения доступны без условий поставки. Для расчёта используйте `published` либо явно задайте условия таблицы 3 в `formula`. Вариант контроля в примере условный.

```rust
use rconcrete_materials::{Error, sp16::*};
# fn main() -> Result<(), Error> {
let sp = Sp16::current();
let steel = sp.plate("С245", 10.0)?;
assert_eq!(steel.elastic_modulus_mpa(), 206000.);
assert_eq!((steel.ryn_mpa(), steel.run_mpa()), (245., 370.));
assert_eq!((steel.tabulated_ry_mpa()?, steel.tabulated_ru_mpa()?), (240., 360.));
let ry = steel.published(Strength::Ry)?;
assert_eq!(ry.data().gamma_m, MaterialFactor::IncludedInTable(None));
let control = Control::NonStatisticalRolling;
let raw = steel.formula(Strength::Ry, control)?;
let rounded = raw.round_to_five("Сопоставление с прежним расчётом Mini")?;
assert_eq!(rounded.value_mpa(), 235.);
assert_eq!(rounded.data().unrounded_mpa, 245. / 1.05);
let rs = steel.formula(Strength::Rs, control)?;
assert!((rs.value_mpa() - 0.58 * 245. / 1.05).abs() < 1e-10);
# Ok(()) }
```

Повторное применение γm к готовому результату исключено типом `Design`.

```compile_fail
use rconcrete_materials::sp16::*;
let ry = Sp16::current().plate("С245", 10.).unwrap().published(Strength::Ry).unwrap();
ry.formula(Strength::Ry, Control::StatisticalRolling);
```

### НДМ — параметры диаграммы

`coordinates()` возвращает исходные точки. Выбор пути выполняет приложение. В примере для партии от С390 подтверждено отсутствие площадки CD. При неизвестной площадке библиотека оставляет путь открытым.

```rust
use rconcrete_materials::{Error, sp16::*};
# fn main() -> Result<(), Error> {
let steel = Sp16::for_edition(EDITION)?.plate("C390", 12.)?;
let curve = steel.diagram(Path::Oacef, Plateau::Absent,
    "Партия без CD, примечание В.9, элемент класса 3")?;
assert_eq!(curve.points.iter().map(|p| p.label).collect::<String>(), "OACEF");
assert_eq!(curve.points[3].strain, 67.1);
assert_eq!(Diagram::restore(curve.snapshot())?, curve);
# Ok(()) }
```

### FEM — свойства проката

```rust
use rconcrete_materials::sp16::Sp16;
let p = Sp16::current().rolled_physical();
assert_eq!((p.elastic_modulus_mpa, p.shear_modulus_mpa), (206000., 79000.));
assert_eq!((p.poisson, p.density_kg_m3, p.expansion_per_c), (0.3, 7850., 12e-6));
```

### Приложение с rconcrete-sections — толщина полки

Приложение передаёт размер из геометрии профиля в миллиметрах. Для сварного сечения выбирайте материал каждого листа независимо.

```rust
use rconcrete_materials::{Error, sp16::*};
# fn main() -> Result<(), Error> {
let flange_mm = 16.0; // значение из геометрии двутавра
let sp = Sp16::current();
let steel = sp.parallel_flange_i("С345Б", flange_mm)?;
assert_eq!(steel.published(Strength::Ry)?.value_mpa(), 315.);
assert_eq!(sp.by_id(steel.id())?.table, Table::V4);
# Ok(()) }
```

### Проектная копия

Копия сохраняет происхождение Ryn, Run, Ry и Ru по отдельности. Для переопределения используйте `declare_strength` с основанием. Простое изменение числа без обновления сведений о нём отклоняется. Новый Ryn снимает прежнее Ry, новый Run снимает прежнее Ru. Это правило действует даже при совпадении чисел. Для снимков СП 16 теперь нужна схема 2. [Переход со схемы 1](MIGRATION.md).

```rust
use rconcrete_materials::{Error, sp16::*};
# fn main() -> Result<(), Error> {
let original = Sp16::current().plate("С245", 10.)?;
let mut draft = original.custom_copy("user/plate-7", "Задание проекта, лист 7");
draft.declare_strength(Strength::Ry, 230., "Проектное Ry по заданию, лист 7")?;
let custom = SteelBase::restore(draft)?;
let ry = custom.published(Strength::Ry)?;
assert_eq!(ry.value_mpa(), 230.);
assert_eq!(ry.data().gamma_m, MaterialFactor::UserDeclared);
assert_eq!(custom.source(Strength::Ru)?.obtained, Obtained::Table);
assert_eq!(original.tabulated_ry_mpa()?, 240.);
# Ok(()) }
```

### С690 — значение проекта и строка СП

Методы `SteelBase::tabulated_ry_mpa()` и `tabulated_ru_mpa()` читают готовые сопротивления текущей записи, включая явно заданные пользователем. Исходные графы СП доступны через `row()`. У самостоятельной стали без прототипа этот метод возвращает `None`.

```rust
use rconcrete_materials::{Error, sp16::*};
# fn main() -> Result<(), Error> {
let steel = Sp16::current().plate("С690", 10.)?;
let mut draft = steel.custom_copy("user/plate-690", "Пример проектной копии");
draft.declare_strength(Strength::Ry, 610., "Пример значения, заданного проектировщиком")?;
let custom = SteelBase::restore(draft)?;
assert_eq!(custom.tabulated_ry_mpa()?, 610.);
assert!(matches!(custom.source(Strength::Ry)?.obtained, Obtained::User { .. }));
let row = custom.row().expect("У копии есть исходная строка СП");
assert!(matches!(row.tabulated_ry_mpa(), Err(Error::NotTabulated { .. })));
assert!(matches!(row.tabulated_ru_mpa(), Err(Error::NotTabulated { .. })));
assert!(matches!(custom.tabulated_ru_mpa(), Err(Error::NotTabulated { .. })));
# Ok(()) }
```

### Горячедеформированная бесшовная труба

Табличные графы доступны для справки. Для расчёта в условиях строки 2 таблицы 3 используйте `Control::HotFinishedTube`. Изменение физических свойств копии сохраняет это ограничение.

```rust
use rconcrete_materials::{Error, sp16::*};
# fn main() -> Result<(), Error> {
let tube = Sp16::current().steel("С245", Product::HotFinishedSeamlessTube, 10.)?;
let mut draft = tube.custom_copy("user/t1", "Плотность по заданию");
draft.values.physical.density_kg_m3 = 7800.;
let copy = SteelBase::restore(draft)?;
assert_eq!(copy.tabulated_ry_mpa()?, 240.);
for key in [Strength::Ry, Strength::Ru] {
    assert!(matches!(copy.published(key), Err(Error::OutsideScope(_))));
    let q = copy.formula(key, Control::HotFinishedTube)?;
    assert_eq!(q.data().gamma_m, MaterialFactor::Applied(1.1));
    assert_eq!(Design::restore(q.snapshot())?, q);
}
# Ok(()) }
```

### Сохранение и проверка снимков

```rust
use rconcrete_materials::{Error, sp16::*};
# fn main() -> Result<(), Error> {
let steel = Sp16::current().plate("С390", 12.)?
    .with_ndm_group(NdmGroup::C3, "Архив НДМ, запись 55")?;
let base = steel.snapshot();
let result = steel.formula(Strength::Ru, Control::StatisticalRolling)?.snapshot();
// Приложение само записывает и читает эти структуры.
let loaded = SteelBase::restore(base)?;
let design = Design::restore(result)?;
assert_eq!(loaded.snapshot(), design.snapshot().base);
assert_eq!(design.value_mpa(), 520. / 1.025);
# Ok(()) }
```

## Бетон и арматура по СП 63

### Договорённости API СП 63

- Все расчёты в f64. Напряжения и модули в МПа, размеры в мм, плотность в кг/м³, номинальная масса в кг/м, температура в °C, влажность в %, деформации в долях. Для параметров ломаных даны положительные величины по модулю. У исходной кривой приложения Г вершина сжатия отрицательна.
- У `Sp63::amendments_1_2()` есть итераторы `concretes()`, `tension_classes()`, `rebars()`, поиск по обозначению и строгий `by_id()`. Кириллица и латиница, запятая и точка поддерживаются в поиске по классу. Для Вр1 есть отдельный `gost6727()`. В500 и Вр500 различны. Суффиксы не отбрасываются.
- `data()` даёт неизменяемые исходные поля. Методы `uls` и `sls` доступны только у базы. Условия ПС1 не переходят в ПС2. Настройки жёсткости элемента, назначение арматуры и выбор диаграммы проверяются отдельно. Происхождение нормативной величины задаётся записью материала, условиями и `source::Property::source()`.
- Получение сопротивления не является разрешением на применение в конкретной конструкции. Методы `check_use`, `check_outdoor_static` и `diameter_rule().check_mm` проверяют только описанные в них условия. Интервал СП не является перечнем всех выпускаемых диаметров. Требования специальных норм и сведения об изделии проверяет проектировщик.

### Mini — сопротивления и независимый Bt

При явном Bt меняются характеристики растяжения. У Bt0,8–Bt3,2 Rbt взято из табл. 6.9, у Bt3,6–Bt4,8 вычислено по (6.2) без округления. Методы `rbt_source()` и `tabulated_rbt_mpa()` различают эти случаи. В примере длительный набор и вертикальный слой учитываются один раз.

```rust
use rconcrete_materials::{Error, sp63::*};
# fn main() -> Result<(), Error> {
let sp = Sp63::amendments_1_2();
let base = sp.heavy_concrete("В25")?.with_bt(sp.bt("Bt1,6")?)?;
assert_eq!(base.id(), "sp63/concrete/heavy/B25+Bt1.6");
assert_eq!(base.rbt_uls_mpa(), 1.25);
let q = base.uls(ConcreteConditions {
    loads: LoadSet::PermanentAndLongTerm,
    structure: Structure::Reinforced,
    casting: Casting::Vertical { lift_height_mm: 1600.0 },
    exposure: Exposure::AboveGroundAtmospheric { cold_design_c: -30.0 },
    corrections: Corrections::None,
})?;
assert!((q.rb_mpa() - 11.0925).abs() < 1e-12);
assert_eq!(q.rbt_mpa(), 1.125);
assert_eq!(base.sls().rbt_ser_mpa(), 1.6);
# Ok(()) }
```

### НДМ — параметры диаграмм

У двухлинейного бетона начало площадки отличается от εb0. Для исходной криволинейной диаграммы приложения Г используются сопротивления ПС2. Для восьми классов без назначения в п. 6.2.13 явное решение передают как `SteelChoice::Explicit { kind, basis }`, где basis содержит основание.

```rust
use rconcrete_materials::{Error, sp63::*};
# fn main() -> Result<(), Error> {
let sp = Sp63::amendments_1_2();
let exposure = Exposure::AboveGroundAtmospheric { cold_design_c: -40.0 };
let b = sp.heavy_concrete("B30")?.sls_for(&exposure)?;
let law = b.service_parameters(ServicePurpose::CrackFormation, ConcreteLaw::ThreeLine)?;
assert_eq!(law.compression.strains.peak_strain, 0.002);
assert_eq!(b.nonlinear_compression()?.peak_stress_mpa, -22.0);
let t = b.nonlinear_tension(NonlinearTension::Axial)?;
assert_eq!(t.peak_stress_mpa, 1.75);
let bar = sp.rebar("А600")?.uls(LoadSet::IncludingShortTerm)?;
assert_eq!(bar.tension_parameters(SteelChoice::ByCode)?.ultimate_strain, 0.015);
assert!(matches!(bar.compression_parameters(SteelChoice::ByCode),
                 Err(Error::DiagramNotSpecified(_))));
# Ok(()) }
```

### RC Shell — отдельные наборы нагрузок

При проверке прочности деформационные характеристики остаются непродолжительными по п. 6.1.23. Выключенная ветвь не меняет Rbt.

```rust
use rconcrete_materials::{Error, sp63::*};
# fn main() -> Result<(), Error> {
let sp = Sp63::amendments_1_2();
let b = sp.heavy_concrete("B25")?;
let a = sp.rebar("А500")?;
for (loads, expected) in [(LoadSet::IncludingShortTerm, 400.0),
                          (LoadSet::PermanentAndLongTerm, 435.0)] {
    let q = b.uls(ConcreteConditions {
        loads, structure: Structure::Reinforced, casting: Casting::NonVertical,
        exposure: Exposure::NoFreezing, corrections: Corrections::None,
    })?;
    let p = q.strength_parameters(ConcreteLaw::ThreeLine, Tension::Off)?;
    assert!(p.tension.is_none() && q.rbt_mpa() > 0.0);
    assert_eq!(a.uls(loads)?.rsc_mpa(), expected);
}
# Ok(()) }
```

### FEM — модуль, ползучесть, плотность и снимок

Влажность требуется только для связанных с ней величин. Проектный объёмный вес конструкции задаётся в приложении. Никакого автоматического преобразования паспортной плотности в нагрузку нет.

```rust
use rconcrete_materials::{Error, material::Density, sp63::*};
# fn main() -> Result<(), Error> {
let b = Sp63::amendments_1_2().heavy_concrete("B25")?;
assert_eq!((b.eb_mpa(), b.poisson_ratio()), (30000.0, 0.2));
let long = b.long_term_for(Humidity::from_percent(60.0)?, &Exposure::NoFreezing)?;
assert_eq!(long.creep_coefficient, 2.5);
let mut copy = b.custom_copy("user/lot-17", "Партия 17");
copy.values.density = Some(Density::new(2380.0, "Паспорт партии 17")?);
let own = ConcreteBase::restore(copy)?;
let saved = own.sls().snapshot();
assert_eq!(ConcreteSls::restore(saved)?.rb_ser_mpa(), 18.5);
assert!(b.data().density.is_none());
# Ok(()) }
```

### Grid — профиль и масса

```rust
use rconcrete_materials::{Error, sp63::*};
# fn main() -> Result<(), Error> {
let sp = Sp63::amendments_1_2();
let r = sp.rebar("A400")?;
r.check_use(RebarUse::Longitudinal { welded_mesh_or_cage: false })?;
r.diameter_rule().check_mm(12.0)?;
assert_eq!(r.data().profile, Profile::RibbedHotRolled);
assert_eq!(r.gost34028_mass(12.0)?.kg_per_m, 0.888);
assert_eq!(r.rs_uls_mpa(), 340.0);
assert_eq!(sp.heavy_concrete("В25")?.rbt_uls_mpa(), 1.05);
# Ok(()) }
```

`gost34028_mass` означает явный выбор стандарта периодического проката. 7850 кг/м³ — справочная основа номинальной массы по табл. 1 этого ГОСТ. Паспортная плотность арматуры хранится отдельно. Библиотека не рассчитывает длины анкеровки, нахлёст или расход.

### Температурные условия бетона

При известной среде вызывайте `sls_for`, `strains_for` и `long_term_for`. Для проверки перед использованием базового Eb или ползучести вызовите `exposure.check_deformations()?`. В ПС1 метод `strength_parameters` сам проверяет сохранённые условия. Для надземной конструкции под атмосферным воздействием температура −40 °C входит в область применения базовых деформационных параметров. `NoFreezing` означает отсутствие как отрицательных температур, так и циклов замораживания.

`Exposure::Special` задаёт только γb5 для прочности. Даже при γb5 = 1 для деформаций требуется отдельное решение по [п. 6.1.27](SOURCES.md). Пока оно не задано методикой, запрос с такой средой возвращает `MissingCondition`. Методы без ввода среды (`sls`, `strains`, `long_term`, `creep_coefficient`) и справочные поля дают базовые значения. Снимок ПС2 хранит сопротивления. После его загрузки необходимо проверить среду до применения деформационных параметров.

### Защита от двойного учёта

Повторный вызов на результате отклоняется компилятором.

```compile_fail
use rconcrete_materials::sp63::*;
let b = Sp63::amendments_1_2().rebar("A500").unwrap();
let q = b.uls(LoadSet::PermanentAndLongTerm).unwrap();
let wrong = q.uls(LoadSet::PermanentAndLongTerm);
```

Пользовательские материалы создаются как `custom` или через `custom_copy` и проверку `restore`. Для новой записи нужен уникальный ID с префиксом user/ и основание. Пользовательская база привязана к заявленному классу СП. При копировании можно менять числовые свойства. Для арматуры исходные профиль, область диаметров и назначение диаграммы по классу сохраняются. Дополнительные множители задаются как `Corrections::User` с целью и основанием. Для бетона и арматуры действуют единые правила ID поправки.

- После точного префикса `user/` допустимы группы латинских букв ASCII и цифр, разделённые одиночным дефисом или подчёркиванием. Пример — `user/Lot-17`. Точка, пробелы, индексы Unicode и другие алфавиты в ID не допускаются. В поле `basis` можно описать основание по-русски.
- Для сравнения игнорируются регистр букв и разделители. `user/Lot-17` и `user/lot_17` считаются повтором независимо от цели. Начало `gamma` в приведённом имени зарезервировано. Снимок сохраняет исходное написание.
- `Correction::validate_id` проверяет одиночное имя. Набор дополнительно проверяется на повторы при расчёте и восстановлении. Правило относится к поправкам, у материалов свои ID. Смысл двух по-разному названных поправок проверяет автор ввода.

## Границы 0.2.1 и проверки

Спорные варианты сжатия А600 и симметрии ПС2 оставлены для согласования. Нет вычислителей напряжения по деформации, касательных и аналитических участков. Общий вычислитель требует отдельного согласования. Для образования трещин реализован основной трёхлинейный вариант. Специальный вариант с упругой сжатой зоной не входит в эту версию. Расчёты конструкций, пожарные модели и файлы приложений остаются вне пакета.

Проверки выполняются в штатной среде Cargo без обязательных целей кросс-компиляции.

```text
cargo fmt --check
cargo test --locked
cargo test --locked --release
cargo clippy --locked --all-targets -- -D warnings
cargo build --locked
cargo doc --locked --no-deps
cargo tree --locked
```
