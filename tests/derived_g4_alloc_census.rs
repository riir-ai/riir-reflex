//! Plan 015 T8 G4 — the derived lane's alloc CENSUS on the interpreter.
//!
//! A dedicated test binary so the counting `#[global_allocator]` sees no
//! sibling-test traffic: one test fn measures deltas around each section.
//!
//! The census property, per the T8 gate wording ("alloc census on the
//! interpreter"): the interpreter allocates BY DESIGN (comparison lane,
//! report-side — the fit builds BTreeMaps/Vectors per call), so the bar is
//! not zero-alloc. It is (a) the count is measured and recorded, and
//! (b) it is DETERMINISTIC and NON-ACCUMULATING — the same inputs allocate
//! the same count every call, and N repeated calls allocate exactly N times
//! the single-call count (no growth, no per-call state retention).
//! A superlinear or nondeterministic delta is the falsifier.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

static ALLOC_COUNT: AtomicUsize = AtomicUsize::new(0);

struct CountingAlloc;

unsafe impl GlobalAlloc for CountingAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOC_COUNT.fetch_add(1, Ordering::Relaxed);
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        ALLOC_COUNT.fetch_add(1, Ordering::Relaxed);
        unsafe { System.realloc(ptr, layout, new_size) }
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        ALLOC_COUNT.fetch_add(1, Ordering::Relaxed);
        unsafe { System.alloc_zeroed(layout) }
    }
}

#[global_allocator]
static GLOBAL: CountingAlloc = CountingAlloc;

fn counted<T>(f: impl FnOnce() -> T) -> (T, usize) {
    let before = ALLOC_COUNT.load(Ordering::SeqCst);
    let out = f();
    let after = ALLOC_COUNT.load(Ordering::SeqCst);
    (out, after - before)
}

use riir_reflex::harness::derived_interpreter::{CalDoc, DerivedFit, argmax_first};
use riir_reflex::harness::derived_recipe::Recipe;

/// The module tests' fixture (two lexically separated label clusters),
/// mirrored here because the source fixtures are cfg(test)-internal.
fn cal_docs() -> Vec<CalDoc> {
    vec![
        ("the cat sat on the mat".to_string(), 0),
        ("a cat napped on the mat".to_string(), 0),
        ("cats love sitting on mats".to_string(), 0),
        ("the dog barked at the post".to_string(), 1),
        ("a dog growled at the gate".to_string(), 1),
        ("dogs bark at strangers".to_string(), 1),
    ]
}

fn recipe() -> Recipe {
    serde_json::from_str(
        r#"{"suite":"sst5","base_lane":"modelless",
            "features":[
              {"op":"tfidf","max_features":{"value":64,"tag":{"kind":"cal-fit","split":"t"}}},
              {"op":"rr-fusion","k":{"value":2,"tag":{"kind":"cite","ref":"t"}}}
            ],
            "rescoring":[]}"#,
    )
    .expect("recipe parses")
}

#[test]
fn the_interpreter_alloc_census_is_deterministic_and_non_accumulating() {
    let docs = cal_docs();
    let recipe = recipe();

    // Warm-up + sanity: the fit is correct (mirrors the module fixture's
    // known-answer arm) and every measured section runs at least once
    // before any delta is trusted.
    let (fit0, _) = counted(|| DerivedFit::fit(&recipe, &docs, 2).expect("fit"));
    assert_eq!(fit0.info.docs_fit, 6);
    assert_eq!(fit0.info.label_fallbacks, 0);
    let (s0, _) = counted(|| {
        fit0.score(&recipe, &[0.45, 0.55], "the cat sat on the mat")
            .expect("score")
    });
    assert_eq!(argmax_first(&s0), 0);

    // G4 census 1 — fit allocations, determinism: two identical fits
    // allocate the same count (no accumulation across calls).
    let (fit1, fit_allocs_1) = counted(|| DerivedFit::fit(&recipe, &docs, 2).expect("fit"));
    let (_, fit_allocs_2) = counted(|| DerivedFit::fit(&recipe, &docs, 2).expect("fit"));
    assert_eq!(
        fit_allocs_1, fit_allocs_2,
        "fit alloc count is NOT deterministic: {fit_allocs_1} vs {fit_allocs_2}"
    );

    // G4 census 2 — score allocations per call, determinism + the
    // non-accumulation law: 10 identical score calls allocate exactly
    // 10x one call (no per-call state retention, no superlinear growth).
    let (_, score_allocs_1) = counted(|| {
        fit1.score(&recipe, &[0.45, 0.55], "a dog barks at the gate")
            .expect("score")
    });
    let ((), score_allocs_10_total) = counted(|| {
        for _ in 0..10 {
            let _ = fit1
                .score(&recipe, &[0.45, 0.55], "a dog barks at the gate")
                .expect("score");
        }
    });
    assert_eq!(
        score_allocs_10_total,
        10 * score_allocs_1,
        "score allocs grow across repeated calls: 10x1={} vs total={}",
        10 * score_allocs_1,
        score_allocs_10_total
    );

    // The census numbers (T8 record): fit allocs at fixture scale and
    // score allocs per call. Printed for the record; the assertions
    // above are the gate.
    println!(
        "G4 derived-interpreter alloc census: fit={} allocs (fixture: 6 cal docs, 2 labels, tfidf+rrf), score={} allocs/call (deterministic, non-accumulating)",
        fit_allocs_1, score_allocs_1
    );
}
