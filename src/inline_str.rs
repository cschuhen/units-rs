use core::fmt;
use core::ops::Deref;

/// Fixed-capacity UTF-8 string that is `Copy` and requires no heap allocation.
///
/// Used only for temporary formatted measurement strings (`number_text` / `unit_text`),
/// never stored inside [`crate::Unit`] or [`crate::Presentation`].
#[derive(Copy, Clone, Eq, PartialEq)]
pub struct InlineStr<const N: usize> {
    buf: [u8; N],
    len: u8,
}

impl<const N: usize> InlineStr<N> {
    pub const fn new() -> Self {
        assert!(N <= u8::MAX as usize, "InlineStr capacity must fit in u8");
        Self {
            buf: [0; N],
            len: 0,
        }
    }

    #[inline]
    pub fn as_str(&self) -> &str {
        // SAFETY: `write_str` only copies valid `&str` bytes and tracks UTF-8 boundary lengths.
        core::str::from_utf8(&self.buf[..self.len as usize]).unwrap_or("")
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.len as usize
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn clear(&mut self) {
        self.len = 0;
    }

    pub fn set_bytes_from_str(&mut self, s: &str) -> Result<(), fmt::Error> {
        self.clear();
        fmt::Write::write_str(self, s)
    }
}

impl<const N: usize> Default for InlineStr<N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const N: usize> Deref for InlineStr<N> {
    type Target = str;

    fn deref(&self) -> &Self::Target {
        self.as_str()
    }
}

impl<const N: usize> fmt::Write for InlineStr<N> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let bytes = s.as_bytes();
        let cur = self.len as usize;
        if cur + bytes.len() > N {
            return Err(fmt::Error);
        }
        self.buf[cur..cur + bytes.len()].copy_from_slice(bytes);
        self.len = (cur + bytes.len()) as u8;
        Ok(())
    }
}

impl<const N: usize> fmt::Display for InlineStr<N> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl<const N: usize> fmt::Debug for InlineStr<N> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self.as_str(), f)
    }
}
