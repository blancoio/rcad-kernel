//! Whatever the writer writes, the reader reads back to the same values, and
//! random damage to valid files is never a panic.

use step::{Header, InstanceId, Part21Writer, ReadError, Value, read};

/// A seeded xorshift64* generator, so every run sees the same cases.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }

    fn chance(&mut self, one_in: usize) -> bool {
        self.below(one_in) == 0
    }
}

const EXTREME_REALS: [f64; 20] = [
    0.0,
    -0.0,
    f64::MAX,
    f64::MIN,
    f64::MIN_POSITIVE,
    -f64::MIN_POSITIVE,
    5e-324,
    -5e-324,
    1e16,
    9_999_999_999_999_998.0,
    1e15,
    1e-4,
    9.999_999_999_999_999e-5,
    1e308,
    0.1,
    1.0 / 3.0,
    std::f64::consts::PI,
    1e22,
    -123_456_789.123_456_79,
    2.225_073_858_507_201_4e-308,
];

fn real(rng: &mut Rng) -> f64 {
    match rng.below(4) {
        0 => EXTREME_REALS[rng.below(EXTREME_REALS.len())],
        1 => loop {
            let x = f64::from_bits(rng.next());
            if x.is_finite() {
                return x;
            }
        },
        2 => {
            let m = (rng.next() >> 11) as f64 / (1u64 << 53) as f64;
            let e = rng.below(40) as i32 - 20;
            let x = m * 10f64.powi(e);
            if rng.chance(2) { -x } else { x }
        }
        _ => (rng.below(2001) as f64 - 1000.0) / 8.0,
    }
}

fn integer(rng: &mut Rng) -> i64 {
    match rng.below(4) {
        0 => [0, 1, -1, i64::MAX, i64::MIN, i64::MAX - 1, i64::MIN + 1][rng.below(7)],
        1 => rng.next() as i64,
        2 => rng.below(2000) as i64 - 1000,
        _ => (rng.next() >> rng.below(64)) as i64,
    }
}

fn character(rng: &mut Rng) -> char {
    let cp = match rng.below(9) {
        0 => b'\'' as u32,
        1 => b'\\' as u32,
        2 => rng.below(0x20) as u32,
        3 => 0x7f + rng.below(0x81) as u32,
        4 => 0x100 + rng.below(0xFF00) as u32,
        5 => 0x10000 + rng.below(0x100000) as u32,
        6 => 0x20 + rng.below(0x5f) as u32,
        7 => [0xD7FF, 0xE000, 0xFFFF, 0x10000, 0x10FFFF, 0x80, 0xFF, 0x100][rng.below(8)],
        _ => 0x41 + rng.below(26) as u32,
    };
    // Surrogates are not characters; fall back to a quote.
    char::from_u32(cp).unwrap_or('\'')
}

fn string(rng: &mut Rng) -> String {
    let len = if rng.chance(20) {
        rng.below(1500)
    } else {
        rng.below(14)
    };
    // Runs of one kind make the \X2\ and \X4\ groups long.
    let mut out = String::new();
    let mut count = 0;
    while count < len {
        let c = character(rng);
        let run = if rng.chance(3) { 1 + rng.below(6) } else { 1 };
        for _ in 0..run {
            out.push(c);
        }
        count += run;
    }
    out
}

const KEYWORDS: [&str; 6] = ["A", "LENGTH_MEASURE", "_X9", "!USER_DEFINED", "P_2_Q", "Z"];

fn value(rng: &mut Rng, depth: usize, ids: &[InstanceId]) -> Value {
    let kinds = if depth >= 5 { 8 } else { 10 };
    match rng.below(kinds) {
        0 => Value::Integer(integer(rng)),
        1 | 2 => Value::Real(real(rng)),
        3 => Value::String(string(rng)),
        4 => Value::Enumeration(["T", "F", "U", "MILLI", "A_1", "_Z9"][rng.below(6)].to_string()),
        5 => Value::Unset,
        6 => Value::Derived,
        7 => {
            if ids.is_empty() {
                Value::Unset
            } else {
                Value::Reference(ids[rng.below(ids.len())])
            }
        }
        8 => {
            let n = rng.below(5);
            Value::List((0..n).map(|_| value(rng, depth + 1, ids)).collect())
        }
        _ => Value::typed(
            KEYWORDS[rng.below(KEYWORDS.len())],
            value(rng, depth + 1, ids),
        ),
    }
}

/// `InstanceId` has no public constructor; the only way to get one is from a
/// writer, so replay one and keep every id it hands out.
fn all_ids(n: usize) -> Vec<InstanceId> {
    let mut w = Part21Writer::new(Header::ap242("d", "f", "2026-01-02T03:04:05")).unwrap();
    (0..n).map(|_| w.add("X", &[]).unwrap()).collect()
}

type Spec = Vec<(bool, Vec<(String, Vec<Value>)>)>;

fn random_instances(rng: &mut Rng, ids: &[InstanceId], count: usize) -> Spec {
    (0..count)
        .map(|i| {
            let complex = rng.chance(4);
            let parts = if complex { 1 + rng.below(4) } else { 1 };
            let parts = (0..parts)
                .map(|_| {
                    let n = rng.below(6);
                    let params = (0..n).map(|_| value(rng, 0, &ids[..i])).collect();
                    (KEYWORDS[rng.below(KEYWORDS.len())].to_string(), params)
                })
                .collect();
            (complex, parts)
        })
        .collect()
}

fn write(spec: &Spec) -> String {
    let mut w = Part21Writer::new(Header::ap242("rt", "rt.stp", "2026-01-02T03:04:05")).unwrap();
    for (complex, parts) in spec {
        if *complex {
            let refs: Vec<(&str, &[Value])> = parts
                .iter()
                .map(|(k, p)| (k.as_str(), p.as_slice()))
                .collect();
            w.add_complex(&refs).unwrap();
        } else {
            w.add(&parts[0].0, &parts[0].1).unwrap();
        }
    }
    w.finish()
}

/// Equality that tells -0.0 from 0.0 and compares reals by bits.
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Real(x), Value::Real(y)) => x.to_bits() == y.to_bits(),
        (Value::List(x), Value::List(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(p, q)| same(p, q))
        }
        (
            Value::Typed {
                keyword: k1,
                value: v1,
            },
            Value::Typed {
                keyword: k2,
                value: v2,
            },
        ) => k1 == k2 && same(v1, v2),
        _ => a == b,
    }
}

fn assert_reads_back(spec: &Spec, text: &str) {
    let f = read(text.as_bytes()).unwrap_or_else(|e| panic!("{e}\n{text}"));
    assert_eq!(f.instances.len(), spec.len());
    for (i, ((complex, parts), got)) in spec.iter().zip(&f.instances).enumerate() {
        assert_eq!(got.id.get() as usize, i + 1);
        assert_eq!(got.complex, *complex);
        assert_eq!(got.parts.len(), parts.len());
        for ((kw, params), part) in parts.iter().zip(&got.parts) {
            assert_eq!(&part.keyword, kw);
            assert_eq!(part.params.len(), params.len());
            for (want, have) in params.iter().zip(&part.params) {
                assert!(
                    same(want, have),
                    "#{}: wrote {want:?}, read {have:?}",
                    i + 1
                );
            }
        }
    }
}

#[test]
fn random_files_read_back_to_the_same_values() {
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    let ids = all_ids(12);
    for _ in 0..1500 {
        let count = 1 + rng.below(12);
        let spec = random_instances(&mut rng, &ids, count);
        let text = write(&spec);
        assert_reads_back(&spec, &text);
    }
}

#[test]
fn every_extreme_real_reads_back_bit_exact() {
    let mut rng = Rng(7);
    let mut all: Vec<f64> = EXTREME_REALS.to_vec();
    all.extend(EXTREME_REALS.iter().map(|x| -x));
    all.extend((0..20_000).map(|_| real(&mut rng)));
    // Powers of two and ten across the whole range, and their neighbours.
    for e in -1074..=1023 {
        let p = 2f64.powi(e);
        all.extend([p, f64::from_bits(p.to_bits() + 1), -p]);
    }
    for e in -323..=308 {
        let p: f64 = format!("1e{e}").parse().unwrap();
        all.extend([
            p,
            f64::from_bits(p.to_bits() + 1),
            f64::from_bits(p.to_bits() - 1),
        ]);
    }
    let spec: Spec = all
        .chunks(50)
        .map(|c| {
            (
                false,
                vec![("R".to_string(), c.iter().map(|&x| Value::Real(x)).collect())],
            )
        })
        .collect();
    assert_reads_back(&spec, &write(&spec));
}

#[test]
fn every_scalar_value_reads_back_in_a_string() {
    let all: Vec<char> = (0..=0x10FFFFu32).filter_map(char::from_u32).collect();
    let spec: Spec = all
        .chunks(2000)
        .map(|c| {
            (
                false,
                vec![("S".to_string(), vec![Value::String(c.iter().collect())])],
            )
        })
        .collect();
    assert_reads_back(&spec, &write(&spec));
    // And one at a time at the edges, so no run shares a group with a neighbour.
    for c in [
        '\0',
        '\'',
        '\\',
        '~',
        '\u{7f}',
        '\u{80}',
        '\u{ff}',
        '\u{100}',
        '\u{d7ff}',
        '\u{e000}',
        '\u{ffff}',
        '\u{10000}',
        '\u{10ffff}',
    ] {
        let s = c.to_string();
        let spec: Spec = vec![(
            false,
            vec![(
                "S".to_string(),
                vec![Value::String(format!("{s}{s}a{s}")), Value::String(s)],
            )],
        )];
        assert_reads_back(&spec, &write(&spec));
    }
}

#[test]
fn every_integer_edge_reads_back() {
    let mut rng = Rng(11);
    let mut ints = vec![0, 1, -1, i64::MAX, i64::MIN, i64::MAX - 1, i64::MIN + 1];
    ints.extend((0..5000).map(|_| integer(&mut rng)));
    let spec: Spec = ints
        .chunks(40)
        .map(|c| {
            (
                false,
                vec![(
                    "I".to_string(),
                    c.iter().map(|&n| Value::Integer(n)).collect(),
                )],
            )
        })
        .collect();
    assert_reads_back(&spec, &write(&spec));
}

#[test]
fn nested_lists_and_typed_values_up_to_the_default_bound() {
    let limit = step::ReadLimits::default().max_nesting_depth;
    let mut v = Value::Integer(1);
    for i in 0..limit {
        v = if i % 2 == 0 {
            Value::List(vec![v, Value::Unset])
        } else {
            Value::typed("T", v)
        };
    }
    let spec: Spec = vec![(false, vec![("A".to_string(), vec![v])])];
    assert_reads_back(&spec, &write(&spec));
}

#[test]
fn the_header_reads_back() {
    let h = Header {
        description: vec!["a \u{e9}'s \\ b".into(), "\u{1F600} and \u{3c0}".into()],
        implementation_level: "2;1".into(),
        file_name: "x\u{fc}.stp".into(),
        time_stamp: "2026-01-02T03:04:05+01:00".into(),
        author: vec!["Ann".into(), "Bo".into()],
        organization: vec!["Org".into()],
        preprocessor_version: "p".into(),
        originating_system: "o\ts".into(),
        authorization: "au".into(),
        schemas: vec!["S1".into(), "S2".into()],
    };
    let text = Part21Writer::new(h.clone()).unwrap().finish();
    let f = read(text.as_bytes()).unwrap();
    let strs = |v: &[String]| Value::List(v.iter().map(|s| Value::string(s.clone())).collect());
    assert_eq!(
        f.header_entity("FILE_DESCRIPTION").unwrap().params,
        vec![
            strs(&h.description),
            Value::string(h.implementation_level.clone())
        ]
    );
    assert_eq!(
        f.header_entity("FILE_NAME").unwrap().params,
        vec![
            Value::string(h.file_name.clone()),
            Value::string(h.time_stamp.clone()),
            strs(&h.author),
            strs(&h.organization),
            Value::string(h.preprocessor_version.clone()),
            Value::string(h.originating_system.clone()),
            Value::string(h.authorization.clone()),
        ]
    );
    assert_eq!(
        f.header_entity("FILE_SCHEMA").unwrap().params,
        vec![strs(&h.schemas)]
    );
    assert!(f.instances.is_empty());
}

fn check(input: &[u8], e: &ReadError) {
    assert!(e.offset <= input.len());
    let before = &input[..e.offset];
    let line = 1 + before.iter().filter(|&&b| b == b'\n').count();
    let start = before
        .iter()
        .rposition(|&b| b == b'\n')
        .map_or(0, |i| i + 1);
    assert_eq!((e.line, e.column), (line, e.offset - start + 1));
}

fn mutate(rng: &mut Rng, base: &[u8]) -> Vec<u8> {
    let mut v = base.to_vec();
    let rounds = 1 + rng.below(4);
    for _ in 0..rounds {
        if v.is_empty() {
            v.push(rng.next() as u8);
            continue;
        }
        let i = rng.below(v.len());
        match rng.below(7) {
            0 => v[i] = rng.next() as u8,
            1 => v[i] ^= 1 << rng.below(8),
            2 => {
                v.remove(i);
            }
            3 => v.insert(i, rng.next() as u8),
            4 => v.truncate(i),
            5 => {
                let end = (i + 1 + rng.below(40)).min(v.len());
                let chunk = v[i..end].to_vec();
                let at = rng.below(v.len());
                v.splice(at..at, chunk);
            }
            _ => {
                let tokens: [&[u8]; 12] = [
                    b"'",
                    b"\\",
                    b"(",
                    b")",
                    b"#",
                    b"/*",
                    b"*/",
                    b"\\X2\\",
                    b"\\X0\\",
                    b"$",
                    b".",
                    b"99999999999999999999",
                ];
                let t = tokens[rng.below(tokens.len())];
                v.splice(i..i, t.iter().copied());
            }
        }
    }
    v
}

#[test]
fn random_damage_never_panics() {
    let golden = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/golden/context_only.stp"
    ))
    .unwrap();
    let mut rng = Rng(0xDEAD_BEEF_CAFE_F00D);
    let spec = random_instances(&mut rng, &all_ids(30), 30);
    let rich = write(&spec).into_bytes();
    let (mut ok, mut bad) = (0, 0);
    for base in [&golden, &rich] {
        for _ in 0..6000 {
            let m = mutate(&mut rng, base);
            match read(&m) {
                Ok(_) => ok += 1,
                Err(e) => {
                    check(&m, &e);
                    bad += 1;
                }
            }
        }
    }
    // The damage is real, and some of it is harmless (a changed digit).
    assert!(bad > 3000, "{bad}");
    assert!(ok > 0);
}

#[test]
fn random_bytes_never_panic() {
    let mut rng = Rng(42);
    for _ in 0..3000 {
        let n = rng.below(200);
        let v: Vec<u8> = (0..n).map(|_| rng.next() as u8).collect();
        if let Err(e) = read(&v) {
            check(&v, &e);
        }
    }
    // Random text built from the grammar's own punctuation is nastier.
    let alphabet = b"ISO-10303-21;HEADER;DATA;ENDSEC;#0123456789=()',.$*/\\ XE\n";
    for _ in 0..3000 {
        let n = rng.below(120);
        let v: Vec<u8> = (0..n)
            .map(|_| alphabet[rng.below(alphabet.len())])
            .collect();
        if let Err(e) = read(&v) {
            check(&v, &e);
        }
    }
}
