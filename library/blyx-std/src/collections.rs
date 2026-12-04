pub use std::collections::hash_map::Entry;
pub use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, LinkedList, VecDeque};

pub struct OrderedMap<K: Eq, V> {
    items: Vec<(K, V)>,
}

impl<K: Eq + Clone, V> Default for OrderedMap<K, V> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K: Eq + Clone, V> OrderedMap<K, V> {
    pub fn new() -> Self {
        Self { items: Vec::new() }
    }

    pub fn insert(&mut self, key: K, val: V) -> Option<V> {
        for item in &mut self.items {
            if item.0 == key {
                let old = std::mem::replace(&mut item.1, val);
                return Some(old);
            }
        }
        self.items.push((key, val));
        None
    }

    pub fn get(&self, key: &K) -> Option<&V> {
        for item in &self.items {
            if &item.0 == key {
                return Some(&item.1);
            }
        }
        None
    }

    pub fn remove(&mut self, key: &K) -> Option<V> {
        let mut idx = None;
        for (i, item) in self.items.iter().enumerate() {
            if &item.0 == key {
                idx = Some(i);
                break;
            }
        }
        if let Some(i) = idx { Some(self.items.remove(i).1) } else { None }
    }

    pub fn iter(&self) -> impl Iterator<Item = (&K, &V)> {
        self.items.iter().map(|(k, v)| (k, v))
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn contains_key(&self, key: &K) -> bool {
        self.get(key).is_some()
    }

    pub fn keys(&self) -> impl Iterator<Item = &K> {
        self.items.iter().map(|(k, _)| k)
    }

    pub fn values(&self) -> impl Iterator<Item = &V> {
        self.items.iter().map(|(_, v)| v)
    }
}

/// Zero-heap-allocation fixed-capacity ring buffer for deterministic real-time streams.
pub struct RingBuffer<T, const N: usize> {
    slots: [Option<T>; N],
    head: usize,
    len: usize,
}

impl<T, const N: usize> Default for RingBuffer<T, N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T, const N: usize> RingBuffer<T, N> {
    pub fn new() -> Self {
        Self { slots: std::array::from_fn(|_| None), head: 0, len: 0 }
    }

    #[inline]
    pub fn capacity(&self) -> usize {
        N
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.len
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    #[inline]
    pub fn is_full(&self) -> bool {
        self.len == N
    }

    /// Push without allocating. Returns `Err(val)` if full.
    #[inline]
    pub fn push(&mut self, val: T) -> Result<(), T> {
        if N == 0 || self.len == N {
            return Err(val);
        }
        let tail = (self.head + self.len) % N;
        self.slots[tail] = Some(val);
        self.len += 1;
        Ok(())
    }

    /// Push unconditionally, evicting and returning the oldest item if full.
    #[inline]
    pub fn push_overwrite(&mut self, val: T) -> Option<T> {
        if N == 0 {
            return Some(val);
        }
        if self.len == N {
            let evicted = self.slots[self.head].replace(val);
            self.head = (self.head + 1) % N;
            evicted
        } else {
            let tail = (self.head + self.len) % N;
            self.slots[tail] = Some(val);
            self.len += 1;
            None
        }
    }

    #[inline]
    pub fn pop(&mut self) -> Option<T> {
        if self.len == 0 {
            return None;
        }
        let val = self.slots[self.head].take();
        self.head = (self.head + 1) % N;
        self.len -= 1;
        val
    }

    #[inline]
    pub fn peek(&self) -> Option<&T> {
        if self.len == 0 { None } else { self.slots[self.head].as_ref() }
    }
}

/// O(1) lookup, insertion-order-preserving map backed by an index table + dense vector.
pub struct IndexedMap<K: Eq + std::hash::Hash, V> {
    index: HashMap<K, usize>,
    entries: Vec<(K, V)>,
}

impl<K: Eq + std::hash::Hash + Clone, V> Default for IndexedMap<K, V> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K: Eq + std::hash::Hash + Clone, V> IndexedMap<K, V> {
    pub fn new() -> Self {
        Self { index: HashMap::new(), entries: Vec::new() }
    }

    pub fn with_capacity(cap: usize) -> Self {
        Self { index: HashMap::with_capacity(cap), entries: Vec::with_capacity(cap) }
    }

    #[inline]
    pub fn get(&self, key: &K) -> Option<&V> {
        self.index.get(key).map(|&i| &self.entries[i].1)
    }

    #[inline]
    pub fn get_mut(&mut self, key: &K) -> Option<&mut V> {
        self.index.get(key).copied().map(|i| &mut self.entries[i].1)
    }

    pub fn insert(&mut self, key: K, val: V) -> Option<V> {
        if let Some(&i) = self.index.get(&key) {
            return Some(std::mem::replace(&mut self.entries[i].1, val));
        }
        let idx = self.entries.len();
        self.index.insert(key.clone(), idx);
        self.entries.push((key, val));
        None
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = (&K, &V)> {
        self.entries.iter().map(|(k, v)| (k, v))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ring_buffer_zero_alloc_fifo_and_overwrite() {
        let mut rb: RingBuffer<i64, 3> = RingBuffer::new();
        assert!(rb.is_empty());
        assert_eq!(rb.push(10), Ok(()));
        assert_eq!(rb.push(20), Ok(()));
        assert_eq!(rb.push(30), Ok(()));
        assert_eq!(rb.push(40), Err(40));
        assert_eq!(rb.push_overwrite(40), Some(10));
        assert_eq!(rb.pop(), Some(20));
        assert_eq!(rb.pop(), Some(30));
        assert_eq!(rb.pop(), Some(40));
        assert_eq!(rb.pop(), None);
    }

    #[test]
    fn indexed_map_preserves_order_with_fast_lookup() {
        let mut m = IndexedMap::new();
        m.insert("b", 2);
        m.insert("a", 1);
        m.insert("c", 3);
        assert_eq!(m.insert("a", 10), Some(1));
        assert_eq!(m.get(&"a"), Some(&10));
        let keys: Vec<_> = m.iter().map(|(&k, &v)| (k, v)).collect();
        assert_eq!(keys, vec![("b", 2), ("a", 10), ("c", 3)]);
    }
}
