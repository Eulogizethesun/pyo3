use std::collections::{BTreeMap, HashMap};
use std::hint::black_box;

use codspeed_criterion_compat::{criterion_group, criterion_main, Bencher, Criterion};

use pyo3::types::IntoPyDict;
use pyo3::{prelude::*, types::PyMapping};

fn iter_dict(b: &mut Bencher<'_>) {
    Python::attach(|py| {
        const LEN: usize = 100_000;
        let dict = (0..LEN as u64)
            .map(|i| (i, i * 2))
            .into_py_dict(py)
            .unwrap();
        let mut sum = 0;
        b.iter(|| {
            for (k, _v) in &dict {
                let i: u64 = k.extract().unwrap();
                sum += i;
            }
        });
    })
}

/// Mirror of `iter_dict` extracting both key and value through the owned
/// iterator: the control arm for `iter_dict_extract`, so that the paired
/// same-window difference between the two points isolates the per-item
/// reference-count pair (both arms convert the same members).
fn iter_dict_extract_owned(b: &mut Bencher<'_>) {
    Python::attach(|py| {
        const LEN: usize = 100_000;
        let dict = (0..LEN as u64)
            .map(|i| (i, i * 2))
            .into_py_dict(py)
            .unwrap();
        let mut sum = 0;
        b.iter(|| {
            for (k, v) in &dict {
                let i: u64 = k.extract().unwrap();
                let j: u64 = v.extract().unwrap();
                sum += i + j;
            }
        });
    });
}

/// Mirror of `iter_dict_extract_owned` using the safe extracting iterator
/// (zero refcount per pair on exact native members; pinned slow path
/// otherwise).
fn iter_dict_extract(b: &mut Bencher<'_>) {
    Python::attach(|py| {
        const LEN: usize = 100_000;
        let dict = (0..LEN as u64)
            .map(|i| (i, i * 2))
            .into_py_dict(py)
            .unwrap();
        let mut sum = 0;
        b.iter(|| {
            for (i, j) in dict.iter_extract::<u64, u64>().map(|r| r.unwrap()) {
                sum += i + j;
            }
        });
    });
}

fn dict_new(b: &mut Bencher<'_>) {
    Python::attach(|py| {
        const LEN: usize = 50_000;
        b.iter_with_large_drop(|| {
            (0..LEN as u64)
                .map(|i| (i, i * 2))
                .into_py_dict(py)
                .unwrap()
        });
    });
}

fn dict_get_item(b: &mut Bencher<'_>) {
    Python::attach(|py| {
        const LEN: usize = 50_000;
        let dict = (0..LEN as u64)
            .map(|i| (i, i * 2))
            .into_py_dict(py)
            .unwrap();
        let mut sum = 0;
        b.iter(|| {
            for i in 0..LEN {
                sum += dict
                    .get_item(i)
                    .unwrap()
                    .unwrap()
                    .extract::<usize>()
                    .unwrap();
            }
        });
    });
}

fn extract_hashmap(b: &mut Bencher<'_>) {
    Python::attach(|py| {
        const LEN: usize = 100_000;
        let dict = (0..LEN as u64)
            .map(|i| (i, i * 2))
            .into_py_dict(py)
            .unwrap()
            .into_any();
        b.iter(|| HashMap::<u64, u64>::extract(dict.as_borrowed()));
    });
}

fn extract_btreemap(b: &mut Bencher<'_>) {
    Python::attach(|py| {
        const LEN: usize = 100_000;
        let dict = (0..LEN as u64)
            .map(|i| (i, i * 2))
            .into_py_dict(py)
            .unwrap()
            .into_any();
        b.iter(|| BTreeMap::<u64, u64>::extract(dict.as_borrowed()));
    });
}

fn extract_hashbrown_map(b: &mut Bencher<'_>) {
    Python::attach(|py| {
        const LEN: usize = 100_000;
        let dict = (0..LEN as u64)
            .map(|i| (i, i * 2))
            .into_py_dict(py)
            .unwrap()
            .into_any();
        b.iter(|| hashbrown::HashMap::<u64, u64>::extract(dict.as_borrowed()));
    });
}

fn mapping_from_dict(b: &mut Bencher<'_>) {
    Python::attach(|py| {
        const LEN: usize = 100_000;
        let dict = &(0..LEN as u64)
            .map(|i| (i, i * 2))
            .into_py_dict(py)
            .unwrap();
        b.iter(|| black_box(dict).cast::<PyMapping>().unwrap());
    });
}

fn criterion_benchmark(c: &mut Criterion) {
    c.bench_function("iter_dict", iter_dict);
    c.bench_function("iter_dict_extract_owned", iter_dict_extract_owned);
    c.bench_function("iter_dict_extract", iter_dict_extract);
    c.bench_function("dict_new", dict_new);
    c.bench_function("dict_get_item", dict_get_item);
    c.bench_function("extract_hashmap", extract_hashmap);
    c.bench_function("extract_btreemap", extract_btreemap);
    c.bench_function("mapping_from_dict", mapping_from_dict);
    c.bench_function("extract_hashbrown_map", extract_hashbrown_map);
}

criterion_group!(benches, criterion_benchmark);
criterion_main!(benches);
