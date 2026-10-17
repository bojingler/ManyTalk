//! Fuzzed object graphs with a shadow model, one per worker, cross-linked through shared objects
//! (as `spikes/toy-heap` does for one thread). A worker's `roots` hold the shared objects first,
//! then its own rooted objects, parallel to `root_models`.
use crate::heap::WorkerHeap;
use crate::*;
use std::collections::HashMap;

/// Shadow of one object; its words live in `Graph::words[start..start + len]` as `NIL`, a
/// SmallInteger, a raw word, a model reference `(index + 1) << 3` or a shared reference
/// `(k + 1) << 3 | 4`.
struct MObj { h0: u64, hash: u32, start: usize, len: usize }

pub struct Graph {
    pub rng: Rng,
    objs: Vec<MObj>,
    words: Vec<u64>,
    pub root_models: Vec<usize>,
    pub shared: usize,
    pub verified_objects: u64,
    pub verifications: u64,
}

impl Graph {
    /// `expected` modelled objects: the model vectors are reserved up front so that their growth
    /// never stalls the mutator between two polls (a stall there stretches every handshake).
    pub fn new(seed: u64, shared: usize, expected: usize) -> Graph {
        Graph { rng: Rng(seed), objs: Vec::with_capacity(expected), words: Vec::with_capacity(expected * 3), root_models: Vec::new(), shared, verified_objects: 0, verifications: 0 }
    }
    pub fn live_models(&self) -> usize { self.root_models.len() }

    /// Allocates `n` objects (10 % raw-word objects, else 0–6 pointer slots: 35 % nil, 30 %
    /// SmallInteger, 5 % reference to a shared object, 30 % reference to one of this worker's
    /// roots); `garbage_pct` of them are neither modelled nor rooted. Above `max_roots` live roots,
    /// 30 % of them are dropped. Polls the attention word once per object, like the send that
    /// allocates would; no oop lives in a Rust local across the allocation.
    pub fn grow(&mut self, w: &mut WorkerHeap, n: usize, garbage_pct: u64, max_roots: usize) {
        for _ in 0..n {
            w.poll();
            let raw = self.rng.chance(10);
            let (format, size) = if raw { (FORMAT_WORDS, 1 + self.rng.below(4) as u32) } else { (FORMAT_POINTERS, self.rng.below(7) as u32) };
            let class = 1 + self.rng.below(1000) as u32;
            let r = w.alloc(class, format, size);
            if self.rng.chance(garbage_pct) { continue; }
            let start = self.words.len();
            let own = w.roots.len() - self.shared;
            for i in 0..size as usize {
                let (hw, mw) = match (raw, self.rng.below(100)) {
                    (true, _) => { let v = self.rng.next_u64(); (v, v) }
                    (_, 0..35) => (NIL, NIL),
                    (_, 35..65) => { let v = small_int((self.rng.next_u64() >> 24) as i64 - (1 << 39)); (v, v) }
                    (_, 65..70) if self.shared > 0 => { let k = self.rng.below(self.shared as u64) as usize; (w.roots[k], ((k as u64 + 1) << 3) | 4) }
                    _ if own > 0 => { let j = self.rng.below(own as u64) as usize; (w.roots[self.shared + j], (self.root_models[j] as u64 + 1) << 3) }
                    _ => (NIL, NIL),
                };
                w.set_slot(r, i, hw);
                self.words.push(mw);
            }
            self.objs.push(MObj { h0: make_h0(class, format, size), hash: w.ident_hash(r), start, len: size as usize });
            w.roots.push(r);
            self.root_models.push(self.objs.len() - 1);
            if own + 1 > max_roots { self.drop_roots(w, 30); }
        }
    }

    /// Drops a contiguous random `pct` of the own roots (a `drain`, ~30 µs for 80 k roots: a
    /// per-root coin flip here took ~0.4 ms without a poll and stretched every handshake).
    fn drop_roots(&mut self, w: &mut WorkerHeap, pct: u64) {
        let own = self.root_models.len();
        let n = own * pct as usize / 100;
        let start = self.rng.below((own - n + 1) as u64) as usize;
        w.roots.drain(self.shared + start..self.shared + start + n);
        self.root_models.drain(start..start + n);
    }

    /// Deep comparison of everything reachable from this worker's roots against the model:
    /// header fields, identity hash, every word, the graph shape as a bijection, and the shared
    /// objects' contents.
    pub fn verify(&mut self, w: &WorkerHeap) -> Result<(), String> {
        for (k, &r) in w.roots[..self.shared].iter().enumerate() {
            if !is_ref(r) || h0_size(w.h0(r)) != 2 || w.slot(r, 0) != small_int(k as i64) || w.slot(r, 1) != small_int(k as i64 * 31) {
                return Err(format!("shared object {k} corrupt at {r:#x}"));
            }
        }
        let mut seen: HashMap<u64, usize> = HashMap::new();
        let mut stack: Vec<(u64, usize)> = self.root_models.iter().enumerate().map(|(j, &m)| (w.roots[self.shared + j], m)).collect();
        while let Some((r, m)) = stack.pop() {
            match seen.insert(r, m) {
                Some(prev) if prev != m => return Err(format!("{r:#x} reached as model {m} and {prev}")),
                Some(_) => continue,
                None => {}
            }
            let o = &self.objs[m];
            if !is_ref(r) || w.h0(r) & !GC_BITS != o.h0 { return Err(format!("header mismatch at {r:#x}: {:#x} vs {:#x}", w.h0(r), o.h0)); }
            if w.ident_hash(r) != o.hash { return Err(format!("hash changed at {r:#x}")); }
            for i in 0..o.len {
                let (hw, mw) = (w.slot(r, i), self.words[o.start + i]);
                if h0_format(o.h0) == FORMAT_WORDS || mw == NIL || mw & 1 == 1 {
                    if hw != mw { return Err(format!("word {i} of {r:#x}: {hw:#x} vs {mw:#x}")); }
                } else if mw & 4 != 0 {
                    let k = (mw >> 3) as usize - 1;
                    if hw != w.roots[k] { return Err(format!("shared ref {k} in {r:#x}: {hw:#x} vs {:#x}", w.roots[k])); }
                } else {
                    if !is_ref(hw) { return Err(format!("slot {i} of {r:#x} should be a reference")); }
                    stack.push((hw, (mw >> 3) as usize - 1));
                }
            }
            self.verified_objects += 1;
        }
        let mut models: Vec<usize> = seen.values().copied().collect();
        models.sort_unstable();
        if models.windows(2).any(|p| p[0] == p[1]) { return Err("a model object has two copies".into()); }
        self.verifications += 1;
        Ok(())
    }
}
