use std::borrow::Cow;
#[cfg(not(feature = "sso"))]
use std::cell::Cell;
use std::cmp::Ordering;
use std::fmt;
use std::hash::Hash;
use std::hash::Hasher;

#[cfg(not(feature = "sso"))]
use std::ptr::NonNull;

use crate::interner::Entry;
use crate::interner::intern;

/// Maximum byte length stored inline in a [`Word`] when the `sso` feature is enabled.
///
/// One byte of the 16-byte representation is reserved for the tag, leaving 15 for content.
#[cfg(feature = "sso")]
pub const INLINE_CAPACITY: usize = 15;

#[cfg(feature = "sso")]
const TAG_HEAP: u8 = 0xFF;

/// A globally-interned, byte-string handle.
///
/// `Word` is `Copy` and cheap to compare and hash — equality is bitwise, hashing is
/// of the canonical bit pattern, and two `Word`s with the same content are guaranteed
/// to have identical bits.
///
/// # Storage
///
/// - With `sso` enabled (the default), `Word` is 16 bytes. Sequences up to
///   [`INLINE_CAPACITY`] are stored inline in the handle itself; longer sequences are
///   stored in a leaked global arena and the handle is a pointer to that arena.
/// - Without `sso`, every `Word` is an interner pointer. Same size as a `NonNull`.
///
/// In both configurations the bit pattern of the handle is canonical: two `Word`s
/// representing the same content compare equal byte-for-byte.
#[derive(Copy, Clone)]
#[repr(C)]
pub struct Word {
    repr: Repr,
}

#[cfg(feature = "sso")]
#[derive(Copy, Clone)]
#[repr(C)]
union Repr {
    inline: Inline,
    heap: Heap,
    bytes: [u8; 16],
}

#[cfg(feature = "sso")]
#[derive(Copy, Clone)]
#[repr(C)]
struct Inline {
    tag: u8,
    bytes: [u8; INLINE_CAPACITY],
}

#[cfg(feature = "sso")]
#[derive(Copy, Clone)]
#[repr(C)]
struct Heap {
    tag: u8,
    _pad: [u8; 7],
    ptr: usize,
}

#[cfg(not(feature = "sso"))]
#[derive(Copy, Clone)]
#[repr(transparent)]
struct Repr {
    ptr: NonNull<Entry>,
}

// SAFETY: arena memory is never freed, never mutated, and is reachable from any thread.
unsafe impl Send for Word {}
// SAFETY: same as `Send`: the interned bytes are immutable and live for the program's
// lifetime, so concurrent reads are safe.
unsafe impl Sync for Word {}

#[cfg(not(feature = "sso"))]
thread_local! {
    static LOWERCASE_CACHE: [Cell<Option<(Word, Word)>>; 512] = const { [const { Cell::new(None) }; 512] };
}

impl Word {
    /// Returns `false` when this `Word` holds no `[`, `-`, `:`, `(`, space, or `$` after its first byte, so it
    /// cannot be an access path such as `$a[0]`, `$a->b` or `A::$b`.
    #[inline]
    #[must_use]
    pub fn may_be_access_path(self) -> bool {
        #[cfg(not(feature = "sso"))]
        // SAFETY: the interner entry stays alive and never changes after insertion.
        let may_be_access_path = unsafe { self.repr.ptr.as_ref().has_access_path } != 0;
        #[cfg(feature = "sso")]
        let may_be_access_path = crate::interner::may_be_access_path(self.as_bytes());

        may_be_access_path
    }

    /// Returns `true` if this `Word` holds a `[`, `-` or `:`, as an access path such as `$a[0]`, `$a->b` or `A::$b`
    /// does.
    #[inline]
    #[must_use]
    pub fn is_access_path(self) -> bool {
        self.may_be_access_path() && self.as_bytes().iter().any(|byte| matches!(byte, b'[' | b'-' | b':'))
    }

    /// Interns `bytes` and returns its canonical [`Word`].
    #[inline]
    #[must_use]
    pub fn new(bytes: &[u8]) -> Word {
        Word::from_bytes(bytes)
    }

    #[cfg(feature = "sso")]
    #[inline]
    fn from_bytes(bytes: &[u8]) -> Word {
        if bytes.len() <= INLINE_CAPACITY {
            let mut inline = Inline { tag: bytes.len() as u8, bytes: [0u8; INLINE_CAPACITY] };
            inline.bytes[..bytes.len()].copy_from_slice(bytes);
            Word { repr: Repr { inline } }
        } else {
            let ptr = intern(bytes).as_ptr() as usize;
            let heap = Heap { tag: TAG_HEAP, _pad: [0u8; 7], ptr };
            Word { repr: Repr { heap } }
        }
    }

    #[cfg(not(feature = "sso"))]
    #[inline]
    fn from_bytes(bytes: &[u8]) -> Word {
        Word { repr: Repr { ptr: intern(bytes) } }
    }

    /// Returns the byte content of this `Word`.
    #[inline]
    #[must_use]
    #[allow(clippy::multiple_unsafe_ops_per_block)]
    pub fn as_bytes(&self) -> &[u8] {
        #[cfg(feature = "sso")]
        // SAFETY: the `tag` field aliases the first byte of either union arm, and inline
        // bytes are always initialized at construction; when `tag == TAG_HEAP`, `heap.ptr`
        // is the address of an `Entry` written by the interner, so the deref and `Entry::bytes`
        // (whose contract is documented on `Entry::bytes`) are sound.
        unsafe {
            let tag = self.repr.inline.tag;
            if tag == TAG_HEAP {
                let entry = self.repr.heap.ptr as *const Entry;
                Entry::bytes(entry)
            } else {
                &self.repr.inline.bytes[..tag as usize]
            }
        }

        #[cfg(not(feature = "sso"))]
        // SAFETY: `repr.ptr` is the NonNull written at construction; the entry it points to
        // lives for the lifetime of the process.
        unsafe {
            Entry::bytes(self.repr.ptr.as_ptr())
        }
    }

    /// Returns the ASCII-lowercased word, reusing this handle when no bytes change.
    #[inline]
    #[must_use]
    pub fn to_ascii_lowercase(self) -> Word {
        #[cfg(not(feature = "sso"))]
        // SAFETY: the interner entry stays alive and never changes after insertion.
        let has_ascii_uppercase = unsafe { self.repr.ptr.as_ref().has_ascii_uppercase } != 0;
        #[cfg(feature = "sso")]
        let has_ascii_uppercase = self.as_bytes().iter().any(u8::is_ascii_uppercase);

        if !has_ascii_uppercase {
            return self;
        }

        #[cfg(not(feature = "sso"))]
        {
            LOWERCASE_CACHE.with(|cache| {
                let slot = &cache[(self.repr.ptr.as_ptr().addr() >> 3) & (cache.len() - 1)];
                if let Some((original, lowercase)) = slot.get()
                    && original == self
                {
                    return lowercase;
                }

                let lowercase = crate::ascii_lowercase_word(self.as_bytes());
                slot.set(Some((self, lowercase)));
                lowercase
            })
        }
        #[cfg(feature = "sso")]
        crate::ascii_lowercase_word(self.as_bytes())
    }

    /// Returns the length, in bytes, of this `Word`.
    #[inline]
    #[must_use]
    #[allow(clippy::multiple_unsafe_ops_per_block)]
    pub fn len(&self) -> usize {
        #[cfg(feature = "sso")]
        // SAFETY: see `as_bytes` — the same union discipline applies.
        unsafe {
            let tag = self.repr.inline.tag;
            if tag == TAG_HEAP {
                let entry = self.repr.heap.ptr as *const Entry;
                (*entry).len as usize
            } else {
                tag as usize
            }
        }

        #[cfg(not(feature = "sso"))]
        // SAFETY: see `as_bytes` — `repr.ptr` is the canonical interner pointer.
        unsafe {
            self.repr.ptr.as_ref().len as usize
        }
    }

    /// Returns `true` if this `Word` has zero length.
    #[inline]
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Returns the bytes interpreted as UTF-8 if they are valid; otherwise `None`.
    #[inline]
    #[must_use]
    pub fn as_str(&self) -> Option<&str> {
        std::str::from_utf8(self.as_bytes()).ok()
    }

    /// Returns the bytes as UTF-8, replacing invalid sequences with the replacement
    /// character (`U+FFFD`).
    #[inline]
    #[must_use]
    pub fn as_str_lossy(&self) -> Cow<'_, str> {
        String::from_utf8_lossy(self.as_bytes())
    }

    /// Returns `true` if this `Word`'s content is stored inline in the handle.
    ///
    /// Always `false` when the `sso` feature is disabled.
    #[inline]
    #[must_use]
    pub fn is_inline(&self) -> bool {
        #[cfg(feature = "sso")]
        // SAFETY: `inline.tag` aliases the first byte of the 16-byte representation; reading
        // it is valid regardless of which arm of the union currently holds data.
        unsafe {
            self.repr.inline.tag != TAG_HEAP
        }
        #[cfg(not(feature = "sso"))]
        {
            false
        }
    }
}

#[cfg(feature = "sso")]
impl PartialEq for Word {
    #[inline]
    #[allow(clippy::multiple_unsafe_ops_per_block)]
    fn eq(&self, other: &Self) -> bool {
        // SAFETY: `repr.bytes` is the canonical 16-byte representation of any `Word` regardless
        // of which union arm is active, so comparing the two byte arrays is well-defined.
        unsafe { self.repr.bytes == other.repr.bytes }
    }
}

#[cfg(not(feature = "sso"))]
impl PartialEq for Word {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.repr.ptr == other.repr.ptr
    }
}

impl Eq for Word {}

#[cfg(feature = "sso")]
impl Hash for Word {
    #[inline]
    #[allow(clippy::multiple_unsafe_ops_per_block)]
    fn hash<H>(&self, state: &mut H)
    where
        H: Hasher,
    {
        // The hash must be value-determined *and* stable across processes, so it must never
        // depend on a pointer. An inline word hashes its 16-byte repr (tag + content); a heap
        // word hashes the interner entry's precomputed content hash rather than its address.
        // SAFETY: `inline.tag` aliases the first byte of the repr; when it is `TAG_HEAP`,
        // `heap.ptr` is the `Entry` address written at construction and live for the process.
        unsafe {
            if self.repr.inline.tag == TAG_HEAP {
                state.write_u64((*(self.repr.heap.ptr as *const Entry)).hash);
            } else {
                state.write(&self.repr.bytes);
            }
        }
    }
}

#[cfg(not(feature = "sso"))]
impl Hash for Word {
    #[inline]
    fn hash<H>(&self, state: &mut H)
    where
        H: Hasher,
    {
        // Hash the interner entry's precomputed content hash, never the pointer: the pointer
        // value varies between processes, which would make any `WordMap`/`WordSet` iteration
        // order non-deterministic across runs.
        // SAFETY: `repr.ptr` is the canonical interner pointer written at construction; the
        // `Entry` it addresses lives for the lifetime of the process.
        state.write_u64(unsafe { self.repr.ptr.as_ref().hash });
    }
}

impl PartialOrd for Word {
    #[inline]
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Word {
    #[inline]
    fn cmp(&self, other: &Self) -> Ordering {
        self.as_bytes().cmp(other.as_bytes())
    }
}

impl fmt::Debug for Word {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.as_str() {
            Some(s) => fmt::Debug::fmt(s, f),
            None => fmt::Debug::fmt(self.as_bytes(), f),
        }
    }
}

impl fmt::Display for Word {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        mago_bytes::write_escaped(f, self.as_bytes())
    }
}

impl From<&[u8]> for Word {
    #[inline]
    fn from(bytes: &[u8]) -> Word {
        Word::new(bytes)
    }
}

impl From<&str> for Word {
    #[inline]
    fn from(s: &str) -> Word {
        Word::new(s.as_bytes())
    }
}

impl AsRef<[u8]> for Word {
    #[inline]
    fn as_ref(&self) -> &[u8] {
        self.as_bytes()
    }
}

#[cfg(feature = "serde")]
impl serde::Serialize for Word {
    #[inline]
    fn serialize<S>(&self, ser: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        match crate::table::encoded(*self) {
            Some(index) => ser.serialize_u32(index),
            None => ser.serialize_bytes(self.as_bytes()),
        }
    }
}

#[cfg(feature = "serde")]
impl<'de> serde::Deserialize<'de> for Word {
    fn deserialize<D>(de: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        if let Some(table) = crate::table::decoding() {
            let index = <u32 as serde::Deserialize>::deserialize(de)?;

            return table.get(index).ok_or_else(|| {
                serde::de::Error::invalid_value(serde::de::Unexpected::Unsigned(index.into()), &"a word table index")
            });
        }

        struct V;

        impl<'de> serde::de::Visitor<'de> for V {
            type Value = Word;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a byte sequence")
            }

            fn visit_bytes<E>(self, v: &[u8]) -> Result<Self::Value, E>
            where
                E: serde::de::Error,
            {
                Ok(Word::new(v))
            }

            fn visit_byte_buf<E>(self, v: Vec<u8>) -> Result<Self::Value, E>
            where
                E: serde::de::Error,
            {
                Ok(Word::new(&v))
            }

            fn visit_str<E>(self, v: &str) -> Result<Self::Value, E>
            where
                E: serde::de::Error,
            {
                Ok(Word::new(v.as_bytes()))
            }

            fn visit_string<E>(self, v: String) -> Result<Self::Value, E>
            where
                E: serde::de::Error,
            {
                Ok(Word::new(v.as_bytes()))
            }

            fn visit_seq<A>(self, mut seq: A) -> Result<Self::Value, A::Error>
            where
                A: serde::de::SeqAccess<'de>,
            {
                let mut out: Vec<u8> = Vec::with_capacity(seq.size_hint().unwrap_or(0));
                while let Some(b) = seq.next_element::<u8>()? {
                    out.push(b);
                }
                Ok(Word::new(&out))
            }
        }

        de.deserialize_bytes(V)
    }
}
