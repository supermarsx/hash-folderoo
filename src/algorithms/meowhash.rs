use crate::hash::{AlgorithmInfo, HasherImpl};
use digest_09::Digest;
use meowhash::MeowHasher;

/// MeowHash-based hasher producing 1024-bit (128-byte) digests natively.
/// Non-cryptographic: meant for fast comparisons/benchmarks only.
pub struct MeowHashExpander {
    data: Vec<u8>,
}

impl MeowHashExpander {
    pub fn new() -> Self {
        Self { data: Vec::new() }
    }

    pub fn host_supported() -> bool {
        std::is_x86_feature_detected!("aes")
            && std::is_x86_feature_detected!("ssse3")
            && std::is_x86_feature_detected!("sse2")
    }

    fn native_hash(data: &[u8]) -> Vec<u8> {
        assert!(
            Self::host_supported(),
            "MeowHash requires AES, SSSE3, and SSE2 CPU features"
        );
        let mut hasher = MeowHasher::new();
        hasher.update(data);
        hasher.finalize().to_vec()
    }

    fn expand_from_digest(native: &[u8], out_len: usize) -> Vec<u8> {
        if out_len <= native.len() {
            return native[..out_len].to_vec();
        }
        // Deterministic expansion: hash(native || counter) for each chunk
        // Native is 128 bytes; each expansion iteration adds another 128 bytes
        let num_extra_chunks = (out_len - native.len() + native.len() - 1) / native.len();
        let mut out = Vec::with_capacity(native.len() + num_extra_chunks * native.len());
        out.extend_from_slice(native);
        let mut counter = 0u64;
        while out.len() < out_len {
            let mut block = Vec::with_capacity(native.len() + 8);
            block.extend_from_slice(native);
            block.extend_from_slice(&counter.to_le_bytes());
            let chunk = Self::native_hash(&block);
            out.extend_from_slice(&chunk);
            counter = counter.wrapping_add(1);
        }
        out.truncate(out_len);
        out
    }
}

impl Default for MeowHashExpander {
    fn default() -> Self {
        Self::new()
    }
}

impl HasherImpl for MeowHashExpander {
    fn name(&self) -> &str {
        "meowhash-1024"
    }

    fn info(&self) -> AlgorithmInfo {
        AlgorithmInfo {
            name: "meowhash-1024".to_string(),
            is_cryptographic: false,
            supports_xof: false,
            output_len_default: 128, // 1024-bit native output
        }
    }

    fn new_boxed() -> Box<dyn HasherImpl>
    where
        Self: Sized,
    {
        Box::new(Self::new())
    }

    fn update(&mut self, data: &[u8]) {
        self.data.extend_from_slice(data);
    }

    fn finalize_hex(&self, out_len: usize) -> String {
        let native = Self::native_hash(&self.data);
        let bytes = Self::expand_from_digest(&native, out_len);
        hex::encode(bytes)
    }
}
