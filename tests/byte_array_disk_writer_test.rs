// Migrated from aria2 ByteArrayDiskWriterTest.cc

use aria2_rs::byte_array_disk_writer::ByteArrayDiskWriter;
use aria2_rs::disk_writer::DiskWriter;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_write_and_read() {
        let mut bw = ByteArrayDiskWriter::new();

        // "Hello" at offset 0.
        bw.write_data(b"Hello", 0).unwrap();
        // " World" at offset 5, i.e. at the end of the stream.
        bw.write_data(b" World", 5).unwrap();
        // "!!" at offset 12, i.e. one byte past the end of the stream.
        bw.write_data(b"!!", 12).unwrap();
        // A single space fills the hole left at offset 11.
        bw.write_data(b" ", 11).unwrap();

        let mut buf = vec![0u8; 100];
        let c = bw.read_data(&mut buf, 1).unwrap();

        assert_eq!(b"ello World !!", &buf[..c]);
        assert_eq!(14, bw.size() as usize);
    }

    #[test]
    fn test_write_and_read2() {
        let mut bw = ByteArrayDiskWriter::new();

        bw.write_data(b"Hello World", 0).unwrap();
        // Overwrites the tail of the first message.
        bw.write_data(b"From Mars", 6).unwrap();

        let mut buf = vec![0u8; 100];
        let c = bw.read_data(&mut buf, 0).unwrap();

        assert_eq!(b"Hello From Mars", &buf[..c]);
        assert_eq!(15, bw.size() as usize);
    }
}