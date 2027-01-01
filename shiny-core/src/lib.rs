pub use std::sync::Arc;

use std::fmt;
use std::ops::{Deref, DerefMut};
use std::sync::{Mutex as StdMutex, MutexGuard as StdMutexGuard, PoisonError};

pub struct Mutex<T>(StdMutex<T>);

impl<T> Mutex<T> {
    pub fn new(value: T) -> Self {
        Self(StdMutex::new(value))
    }

    pub fn lock(&self) -> MutexGuard<'_, T> {
        let guard = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        MutexGuard(guard)
    }

    pub fn into_inner(self) -> T {
        self.0.into_inner().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn get_mut(&mut self) -> &mut T {
        self.0.get_mut().unwrap_or_else(PoisonError::into_inner)
    }
}

impl<T: Default> Default for Mutex<T> {
    fn default() -> Self {
        Self::new(T::default())
    }
}

impl<T: fmt::Debug> fmt::Debug for Mutex<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&*self.lock(), f)
    }
}

pub struct MutexGuard<'a, T>(StdMutexGuard<'a, T>);

impl<T> Deref for MutexGuard<'_, T> {
    type Target = T;
    fn deref(&self) -> &Self::Target { &self.0 }
}

impl<T> DerefMut for MutexGuard<'_, T> {
    fn deref_mut(&mut self) -> &mut Self::Target { &mut self.0 }
}

impl<T> From<T> for Mutex<T> {
    fn from(value: T) -> Self { Self::new(value) }
}

#[cfg(test)]
mod tests {
    use super::Mutex;

    #[test]
    fn mutex_lock_mutates_value() {
        let mutex = Mutex::new(41);
        *mutex.lock() += 1;
        assert_eq!(*mutex.lock(), 42);
    }

    #[test]
    fn mutex_recovers_poisoned_value() {
        let mutex = std::sync::Arc::new(Mutex::new(7));
        let thread_mutex = mutex.clone();
        let _ = std::thread::spawn(move || {
            let _guard = thread_mutex.lock();
            panic!("intentional test panic while holding mutex");
        }).join();
        assert_eq!(*mutex.lock(), 7);
    }
}

#[derive(Clone)]
pub struct FastHasher(u64);

impl Default for FastHasher {
    fn default() -> Self { Self(0x517c_c1b7_2722_0a95) }
}

impl FastHasher {
    #[inline]
    fn absorb(&mut self, value: u64) {
        self.0 = self.0.rotate_left(5) ^ value;
        self.0 = self.0.wrapping_mul(0x517c_c1b7_2722_0a95);
    }
}

impl std::hash::Hasher for FastHasher {
    #[inline]
    fn finish(&self) -> u64 {
        let mut value = self.0;
        value ^= value >> 32;
        value = value.wrapping_mul(0xd6e8_feb8_6659_fd93);
        value ^= value >> 32;
        value = value.wrapping_mul(0xd6e8_feb8_6659_fd93);
        value ^ (value >> 32)
    }

    #[inline]
    fn write(&mut self, bytes: &[u8]) {
        let mut chunks = bytes.chunks_exact(8);
        for chunk in &mut chunks {
            self.absorb(u64::from_le_bytes(chunk.try_into().expect("8-byte chunk")));
        }
        let tail = chunks.remainder();
        if !tail.is_empty() {
            let mut word = [0u8; 8];
            word[..tail.len()].copy_from_slice(tail);
            self.absorb(u64::from_le_bytes(word) ^ ((tail.len() as u64) << 56));
        }
        self.absorb(bytes.len() as u64);
    }

    #[inline] fn write_u8(&mut self, i: u8) { self.absorb(i as u64); }
    #[inline] fn write_u16(&mut self, i: u16) { self.absorb(i as u64); }
    #[inline] fn write_u32(&mut self, i: u32) { self.absorb(i as u64); }
    #[inline] fn write_u64(&mut self, i: u64) { self.absorb(i); }
    #[inline] fn write_u128(&mut self, i: u128) { self.absorb(i as u64); self.absorb((i >> 64) as u64); }
    #[inline] fn write_usize(&mut self, i: usize) { self.absorb(i as u64); }
    #[inline] fn write_i8(&mut self, i: i8) { self.absorb(i as u8 as u64); }
    #[inline] fn write_i16(&mut self, i: i16) { self.absorb(i as u16 as u64); }
    #[inline] fn write_i32(&mut self, i: i32) { self.absorb(i as u32 as u64); }
    #[inline] fn write_i64(&mut self, i: i64) { self.absorb(i as u64); }
    #[inline] fn write_i128(&mut self, i: i128) { self.write_u128(i as u128); }
    #[inline] fn write_isize(&mut self, i: isize) { self.absorb(i as usize as u64); }
}

pub type FxBuildHasher = std::hash::BuildHasherDefault<FastHasher>;
pub type FxHashMap<K, V> = std::collections::HashMap<K, V, FxBuildHasher>;
pub type FxHashSet<K> = std::collections::HashSet<K, FxBuildHasher>;

#[cfg(test)]
mod hasher_tests {
    use super::FastHasher;
    use std::hash::{Hash, Hasher};

    #[test]
    fn hasher_is_deterministic_for_equal_values() {
        fn hash_value<T: Hash>(value: &T) -> u64 {
            let mut hasher = FastHasher::default();
            value.hash(&mut hasher);
            hasher.finish()
        }
        assert_eq!(hash_value(&("node", 12usize)), hash_value(&("node", 12usize)));
        assert_ne!(hash_value(&("node", 12usize)), hash_value(&("node", 13usize)));
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Either<L, R> {
    Left(L),
    Right(R),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExactlyOneError;

pub trait Itertools: Iterator + Sized {
    fn collect_vec(self) -> Vec<Self::Item> { self.collect() }

    /// Returns `true` if any remaining item equals `query`, consuming the
    /// iterator up to and including the first match.
    fn contains<Q>(&mut self, query: &Q) -> bool
    where
        Self::Item: std::borrow::Borrow<Q>,
        Q: PartialEq + ?Sized,
    {
        self.any(|item| std::borrow::Borrow::borrow(&item) == query)
    }

    fn exactly_one(mut self) -> Result<Self::Item, ExactlyOneError> {
        let first = self.next().ok_or(ExactlyOneError)?;
        if self.next().is_some() { Err(ExactlyOneError) } else { Ok(first) }
    }

    fn join(self, separator: &str) -> String
    where
        Self::Item: fmt::Display,
    {
        use fmt::Write as _;
        let mut output = String::new();
        let mut iter = self.peekable();
        while let Some(item) = iter.next() {
            let _ = write!(&mut output, "{item}");
            if iter.peek().is_some() { output.push_str(separator); }
        }
        output
    }

    fn partition_map<A, B>(self, mut map: impl FnMut(Self::Item) -> Either<A, B>) -> (Vec<A>, Vec<B>) {
        let mut left = Vec::new();
        let mut right = Vec::new();
        for item in self {
            match map(item) {
                Either::Left(value) => left.push(value),
                Either::Right(value) => right.push(value),
            }
        }
        (left, right)
    }
}

impl<I: Iterator> Itertools for I {}

#[cfg(test)]
mod iterator_tests {
    use super::{Either, Itertools};

    #[test]
    fn iterator_helpers_cover_expected_cases() {
        assert_eq!([1, 2, 3].into_iter().collect_vec(), vec![1, 2, 3]);
        assert_eq!([1].into_iter().exactly_one(), Ok(1));
        assert!(std::iter::empty::<i32>().exactly_one().is_err());
        assert!([1, 2].into_iter().exactly_one().is_err());
        assert_eq!([1, 2, 3].into_iter().join(","), "1,2,3");
        let (even, odd) = [1, 2, 3].into_iter().partition_map(|n| {
            if n % 2 == 0 { Either::Left(n) } else { Either::Right(n) }
        });
        assert_eq!(even, vec![2]);
        assert_eq!(odd, vec![1, 3]);
    }
}

#[repr(transparent)]
pub struct ByAddress<T: ?Sized + std::ops::Deref>(pub T);

impl<T: ?Sized + std::ops::Deref> ByAddress<T> {
    fn address(&self) -> *const () { (&*self.0) as *const T::Target as *const () }
    pub fn from_ref(value: &T) -> &Self {
        // SAFETY: transparent wrapper has the same layout as its single field.
        unsafe { &*(value as *const T as *const Self) }
    }
}

impl<T: ?Sized + std::ops::Deref + Clone> Clone for ByAddress<T> {
    fn clone(&self) -> Self { Self(self.0.clone()) }
}
impl<T: ?Sized + std::ops::Deref + Copy> Copy for ByAddress<T> {}
impl<T: ?Sized + std::ops::Deref + Default> Default for ByAddress<T> {
    fn default() -> Self { Self(T::default()) }
}
impl<T: ?Sized + std::ops::Deref + fmt::Debug> fmt::Debug for ByAddress<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("ByAddress").field(&&self.0).field(&self.address()).finish()
    }
}
impl<T: ?Sized + std::ops::Deref + fmt::Display> fmt::Display for ByAddress<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { fmt::Display::fmt(&self.0, f) }
}
impl<T: ?Sized + std::ops::Deref> PartialEq for ByAddress<T> {
    fn eq(&self, other: &Self) -> bool { std::ptr::eq(self.address(), other.address()) }
}
impl<T: ?Sized + std::ops::Deref> Eq for ByAddress<T> {}
impl<T: ?Sized + std::ops::Deref> PartialOrd for ByAddress<T> {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.address().cmp(&other.address()))
    }
}
impl<T: ?Sized + std::ops::Deref> Ord for ByAddress<T> {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.address().cmp(&other.address())
    }
}
impl<T: ?Sized + std::ops::Deref> std::hash::Hash for ByAddress<T> {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) { std::hash::Hash::hash(&self.address(), state); }
}
impl<T: ?Sized + std::ops::Deref> std::ops::Deref for ByAddress<T> {
    type Target = T;
    fn deref(&self) -> &Self::Target { &self.0 }
}
impl<T: ?Sized + std::ops::Deref + std::ops::DerefMut> std::ops::DerefMut for ByAddress<T> {
    fn deref_mut(&mut self) -> &mut Self::Target { &mut self.0 }
}
impl<T: std::ops::Deref> From<T> for ByAddress<T> {
    fn from(value: T) -> Self { Self(value) }
}

#[cfg(test)]
mod pointer_tests {
    use super::ByAddress;
    use std::sync::Arc;

    #[test]
    fn compares_pointer_identity_not_value() {
        let first = Arc::new(5);
        let same = first.clone();
        let other = Arc::new(5);
        assert_eq!(ByAddress(first.clone()), ByAddress(same));
        assert_ne!(ByAddress(first), ByAddress(other));
    }
}

pub mod ordered {
    use std::borrow::Borrow;
    use std::collections::HashMap;
    use std::fmt;
    use std::hash::{BuildHasherDefault, Hash};
    use std::iter::FromIterator;

    use crate::FastHasher;

    type Build = BuildHasherDefault<FastHasher>;

    pub struct IndexMap<K, V> {
        entries: Vec<(K, V)>,
        positions: HashMap<K, usize, Build>,
    }

    impl<K, V> Clone for IndexMap<K, V>
    where K: Eq + Hash + Clone, V: Clone {
        fn clone(&self) -> Self {
            Self { entries: self.entries.clone(), positions: self.positions.clone() }
        }
    }

    impl<K, V> Default for IndexMap<K, V> {
        fn default() -> Self {
            Self { entries: Vec::new(), positions: HashMap::default() }
        }
    }

    impl<K, V> IndexMap<K, V>
    where K: Eq + Hash + Clone {
        pub fn new() -> Self { Self::default() }
        pub fn with_capacity(capacity: usize) -> Self {
            Self { entries: Vec::with_capacity(capacity), positions: HashMap::with_capacity_and_hasher(capacity, Build::default()) }
        }
        pub fn len(&self) -> usize { self.entries.len() }
        pub fn is_empty(&self) -> bool { self.entries.is_empty() }
        pub fn clear(&mut self) { self.entries.clear(); self.positions.clear(); }
        pub fn insert(&mut self, key: K, value: V) -> Option<V> {
            if let Some(&i) = self.positions.get(&key) {
                return Some(std::mem::replace(&mut self.entries[i].1, value));
            }
            let i = self.entries.len();
            self.positions.insert(key.clone(), i);
            self.entries.push((key, value));
            None
        }
        pub fn get<Q>(&self, key: &Q) -> Option<&V>
        where K: Borrow<Q>, Q: Eq + Hash + ?Sized {
            self.positions.get(key).map(|&i| &self.entries[i].1)
        }
        pub fn get_mut<Q>(&mut self, key: &Q) -> Option<&mut V>
        where K: Borrow<Q>, Q: Eq + Hash + ?Sized {
            let i = *self.positions.get(key)?;
            Some(&mut self.entries[i].1)
        }
        pub fn contains_key<Q>(&self, key: &Q) -> bool
        where K: Borrow<Q>, Q: Eq + Hash + ?Sized { self.positions.contains_key(key) }
        pub fn iter(&self) -> impl ExactSizeIterator<Item = (&K, &V)> { self.entries.iter().map(|(k, v)| (k, v)) }
        pub fn iter_mut(&mut self) -> impl ExactSizeIterator<Item = (&K, &mut V)> { self.entries.iter_mut().map(|(k, v)| (&*k, v)) }
        pub fn keys(&self) -> impl ExactSizeIterator<Item = &K> { self.entries.iter().map(|(k, _)| k) }
        pub fn values(&self) -> impl ExactSizeIterator<Item = &V> { self.entries.iter().map(|(_, v)| v) }
        pub fn values_mut(&mut self) -> impl ExactSizeIterator<Item = &mut V> { self.entries.iter_mut().map(|(_, v)| v) }
        pub fn entry(&mut self, key: K) -> Entry<'_, K, V> { Entry { map: self, key } }
        pub fn retain(&mut self, mut keep: impl FnMut(&K, &mut V) -> bool) {
            self.entries.retain_mut(|(k, v)| keep(k, v));
            self.positions.clear();
            for (i, (k, _)) in self.entries.iter().enumerate() { self.positions.insert(k.clone(), i); }
        }
    }

    pub struct Entry<'a, K, V> { map: &'a mut IndexMap<K, V>, key: K }
    impl<'a, K, V> Entry<'a, K, V> where K: Eq + Hash + Clone {
        pub fn or_default(self) -> &'a mut V where V: Default { self.or_insert_with(V::default) }
        pub fn or_insert(self, value: V) -> &'a mut V { self.or_insert_with(|| value) }
        pub fn or_insert_with(self, make: impl FnOnce() -> V) -> &'a mut V {
            let i = if let Some(&i) = self.map.positions.get(&self.key) { i } else {
                let i = self.map.entries.len();
                self.map.positions.insert(self.key.clone(), i);
                self.map.entries.push((self.key, make()));
                return &mut self.map.entries[i].1;
            };
            &mut self.map.entries[i].1
        }
    }

    impl<K: fmt::Debug, V: fmt::Debug> fmt::Debug for IndexMap<K, V> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.debug_map().entries(self.entries.iter().map(|(k,v)|(k,v))).finish() }
    }
    impl<K, V> FromIterator<(K,V)> for IndexMap<K,V> where K: Eq + Hash + Clone {
        fn from_iter<T: IntoIterator<Item=(K,V)>>(iter: T) -> Self { let mut out = Self::new(); for (k,v) in iter { out.insert(k,v); } out }
    }
    impl<K,V> IntoIterator for IndexMap<K,V> {
        type Item=(K,V); type IntoIter=std::vec::IntoIter<(K,V)>;
        fn into_iter(self)->Self::IntoIter { self.entries.into_iter() }
    }
    impl<'a,K,V> IntoIterator for &'a IndexMap<K,V> {
        type Item=(&'a K,&'a V); type IntoIter=std::iter::Map<std::slice::Iter<'a,(K,V)>,fn(&'a (K,V))->(&'a K,&'a V)>;
        fn into_iter(self)->Self::IntoIter { fn pair<'a,K,V>((k,v): &'a (K,V))->(&'a K,&'a V) {(k,v)} self.entries.iter().map(pair::<K,V>) }
    }

    pub struct IndexSet<T> { items: Vec<T>, membership: std::collections::HashSet<T, Build> }
    impl<T> Clone for IndexSet<T> where T: Eq + Hash + Clone {
        fn clone(&self) -> Self { Self { items: self.items.clone(), membership: self.membership.clone() } }
    }
    impl<T> Default for IndexSet<T> { fn default()->Self { Self { items: Vec::new(), membership: std::collections::HashSet::default() } } }
    impl<T> IndexSet<T> where T: Eq + Hash + Clone {
        pub fn new()->Self { Self::default() }
        pub fn with_capacity(n:usize)->Self { Self { items:Vec::with_capacity(n), membership:std::collections::HashSet::with_capacity_and_hasher(n,Build::default()) } }
        pub fn len(&self)->usize { self.items.len() }
        pub fn is_empty(&self)->bool { self.items.is_empty() }
        pub fn insert(&mut self, value:T)->bool { if self.membership.insert(value.clone()) { self.items.push(value); true } else { false } }
        pub fn contains<Q>(&self, value:&Q)->bool where T: Borrow<Q>, Q: Hash+Eq+?Sized { self.membership.contains(value) }
        pub fn iter(&self)->std::slice::Iter<'_,T> { self.items.iter() }
        pub fn extend<I:IntoIterator<Item=T>>(&mut self, iter:I) { for value in iter { self.insert(value); } }
        pub fn retain(&mut self, mut keep: impl FnMut(&T) -> bool) {
            self.items.retain(|value| keep(value));
            self.membership.clear();
            for value in &self.items { self.membership.insert(value.clone()); }
        }
    }
    impl<T> std::ops::Index<usize> for IndexSet<T> { type Output=T; fn index(&self, index:usize)->&T { &self.items[index] } }
    impl<T> FromIterator<T> for IndexSet<T> where T: Eq+Hash+Clone { fn from_iter<I:IntoIterator<Item=T>>(iter:I)->Self { let mut set=Self::new(); set.extend(iter); set } }
    impl<T> IntoIterator for IndexSet<T> { type Item=T; type IntoIter=std::vec::IntoIter<T>; fn into_iter(self)->Self::IntoIter { self.items.into_iter() } }
    impl<'a,T> IntoIterator for &'a IndexSet<T> { type Item=&'a T; type IntoIter=std::slice::Iter<'a,T>; fn into_iter(self)->Self::IntoIter { self.items.iter() } }
    impl<T:fmt::Debug> fmt::Debug for IndexSet<T> { fn fmt(&self,f:&mut fmt::Formatter<'_>)->fmt::Result { f.debug_set().entries(&self.items).finish() } }
}

pub use ordered::{IndexMap, IndexSet};

pub trait VecIntersect<T> { fn intersect(self, other: Vec<T>) -> Vec<T>; }
impl<T: Eq + std::hash::Hash> VecIntersect<T> for Vec<T> {
    fn intersect(self, other: Vec<T>) -> Vec<T> {
        let membership: std::collections::HashSet<T> = other.into_iter().collect();
        self.into_iter().filter(|item| membership.contains(item)).collect()
    }
}

/// Maps both elements of a homogeneous pair.
pub trait TupleMap<T> { fn map<U, F: FnMut(T) -> U>(self, f: F) -> (U, U); }
impl<T> TupleMap<T> for (T, T) {
    fn map<U, F: FnMut(T) -> U>(self, mut f: F) -> (U, U) { (f(self.0), f(self.1)) }
}

/// Range map for non-overlapping inclusive `usize` intervals. Intervals are
/// kept sorted; insert/remove split existing intervals when required.
pub mod ranges {
    use std::ops::RangeInclusive;

    #[derive(Clone, Debug)]
    pub struct RangeInclusiveMap<K, V> {
        ranges: Vec<(RangeInclusive<usize>, V)>,
        _key: std::marker::PhantomData<K>,
    }

    impl<K, V> Default for RangeInclusiveMap<K, V> {
        fn default() -> Self { Self { ranges: Vec::new(), _key: std::marker::PhantomData } }
    }

    impl<V: Clone> RangeInclusiveMap<usize, V> {
        pub fn new() -> Self { Self { ranges: Vec::new(), _key: std::marker::PhantomData } }
        pub fn is_empty(&self) -> bool { self.ranges.is_empty() }
        pub fn len(&self) -> usize { self.ranges.len() }
        pub fn get(&self, point: &usize) -> Option<&V> {
            self.ranges.iter().find(|(range, _)| range.contains(point)).map(|(_, value)| value)
        }
        pub fn get_key_value(&self, point: &usize) -> Option<(&RangeInclusive<usize>, &V)> {
            self.ranges.iter().find(|(range, _)| range.contains(point)).map(|(range, value)| (range, value))
        }
        pub fn insert(&mut self, range: RangeInclusive<usize>, value: V) {
            let start = *range.start();
            let end = *range.end();
            if start > end { return; }
            self.remove(start..=end);
            self.ranges.push((start..=end, value));
            self.ranges.sort_by_key(|(r, _)| *r.start());
        }
        pub fn remove(&mut self, range: RangeInclusive<usize>) {
            let start = *range.start();
            let end = *range.end();
            if start > end { return; }
            let mut next = Vec::with_capacity(self.ranges.len() + 1);
            for (old, value) in self.ranges.drain(..) {
                let old_start = *old.start();
                let old_end = *old.end();
                if old_end < start || old_start > end {
                    next.push((old, value));
                    continue;
                }
                if old_start < start {
                    next.push((old_start..=start - 1, value.clone()));
                }
                if old_end > end {
                    if let Some(right_start) = end.checked_add(1) {
                        next.push((right_start..=old_end, value));
                    }
                }
            }
            self.ranges = next;
        }
        pub fn iter(&self) -> impl Iterator<Item = (&RangeInclusive<usize>, &V)> {
            self.ranges.iter().map(|(range, value)| (range, value))
        }
    }
}

pub use ranges::RangeInclusiveMap;

#[cfg(test)]
mod native_collection_tests {
    use super::{IndexMap, IndexSet, RangeInclusiveMap, TupleMap, VecIntersect};

    #[test]
    fn ordered_map_preserves_insertion_order_and_updates_values() {
        let mut map = IndexMap::new();
        map.insert("b", 2);
        map.insert("a", 1);
        map.insert("b", 3);
        assert_eq!(map.iter().map(|(k, v)| (*k, *v)).collect::<Vec<_>>(), vec![("b", 3), ("a", 1)]);
        *map.entry("c").or_default() += 4;
        assert_eq!(map.get("c"), Some(&4));
        assert_eq!(map.into_iter().collect::<Vec<_>>(), vec![("b", 3), ("a", 1), ("c", 4)]);
    }

    #[test]
    fn ordered_set_deduplicates_without_reordering() {
        let mut set = IndexSet::new();
        assert!(set.insert(2));
        assert!(set.insert(1));
        assert!(!set.insert(2));
        assert_eq!(set.into_iter().collect::<Vec<_>>(), vec![2, 1]);
    }

    #[test]
    fn range_map_splits_and_replaces_ranges() {
        let mut map = RangeInclusiveMap::<usize, &str>::new();
        map.insert(0..=9, "old");
        map.insert(3..=5, "new");
        assert_eq!(map.get(&2), Some(&"old"));
        assert_eq!(map.get(&4), Some(&"new"));
        assert_eq!(map.get(&8), Some(&"old"));
        map.remove(4..=7);
        assert_eq!(map.get(&4), None);
        assert_eq!(map.get(&8), Some(&"old"));
    }

    #[test]
    fn pair_map_and_vector_intersection_preserve_order() {
        assert_eq!((1, 2).map(|x| x + 1), (2, 3));
        assert_eq!(vec![3, 1, 2].intersect(vec![2, 3]), vec![3, 2]);
    }
}
