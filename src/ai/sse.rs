//! Server-sent event framing shared by the streaming clients.

/// Reassembles lines from network chunks. Bytes are decoded only once a line is
/// complete, because a chunk may end in the middle of a UTF-8 character.
#[derive(Default)]
pub struct SseBuffer {
    bytes: Vec<u8>,
}

impl SseBuffer {
    pub fn push(&mut self, chunk: &[u8]) {
        self.bytes.extend_from_slice(chunk);
    }

    /// The payload of the next complete `data:` line, skipping other lines.
    pub fn next_data(&mut self) -> Option<String> {
        while let Some(end) = self.bytes.iter().position(|&b| b == b'\n') {
            let line: Vec<u8> = self.bytes.drain(..=end).collect();
            let line = String::from_utf8_lossy(&line);
            if let Some(data) = line.strip_prefix("data:") {
                return Some(data.trim().to_string());
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn characters_split_across_chunks_survive() {
        let line = "event: x\ndata: God’s love\r\n\ndata:next\n".as_bytes();
        // Every split point, including inside the three-byte apostrophe.
        for split in 0..line.len() {
            let mut buffer = SseBuffer::default();
            let mut got = Vec::new();
            for chunk in [&line[..split], &line[split..]] {
                buffer.push(chunk);
                while let Some(data) = buffer.next_data() {
                    got.push(data);
                }
            }
            assert_eq!(got, ["God’s love", "next"], "split at {}", split);
        }
    }
}
