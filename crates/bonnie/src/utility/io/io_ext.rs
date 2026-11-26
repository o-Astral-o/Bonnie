use crate::prelude::*;

pub trait SeekReadExt: Seek + Read + StructReadExt + StringReadExt + VecReadExt {
    #[track_caller]
    fn read_struct_at<S: Copy + 'static>(&mut self, pos: u64) -> Result<S, io::Error> {
        self.seek(SeekFrom::Start(pos))?;

        #[cfg(debug_assertions)]
        {
            // Keep it unwrap() for debug builds to catch issues early
            Ok(self.read_struct::<S>().unwrap())
        }

        #[cfg(not(debug_assertions))]
        self.read_struct::<S>()
    }

    #[track_caller]
    fn read_be_u32_at(&mut self, pos: u64) -> Result<u32, io::Error> {
        let result = self.read_struct_at::<u32>(pos)?.swap_bytes();

        Ok(result)
    }

    #[track_caller]
    fn read_be_u16_at(&mut self, pos: u64) -> Result<u16, io::Error> {
        let result = self.read_struct_at::<u16>(pos)?.swap_bytes();

        Ok(result)
    }

    #[track_caller]
    fn read_struct_at_index<S: Copy + 'static>(
        &mut self,
        pos: u64,
        index: u64,
    ) -> Result<S, io::Error> {
        self.read_struct_at::<S>(pos + index * size_of::<S>() as u64)
    }

    #[track_caller]
    fn read_null_terminated_string_at(&mut self, pos: u64) -> Result<String, io::Error> {
        self.seek(SeekFrom::Start(pos))?;

        #[cfg(debug_assertions)]
        {
            // Keep it unwrap() for debug builds to catch issues early
            Ok(self.read_null_terminated_string().unwrap())
        }

        #[cfg(not(debug_assertions))]
        self.read_null_terminated_string()
    }

    #[track_caller]
    fn read_array_at<R: Copy + 'static>(
        &mut self,
        pos: u64,
        length: usize,
    ) -> Result<Vec<R>, io::Error> {
        self.seek(SeekFrom::Start(pos))?;

        #[cfg(debug_assertions)]
        {
            // Keep it unwrap() for debug builds to catch issues early
            Ok(self.read_vec(length).unwrap())
        }

        #[cfg(not(debug_assertions))]
        self.read_vec(length)
    }

    #[track_caller]
    fn read_exact_at(&mut self, pos: u64, buf: &mut [u8]) -> Result<(), io::Error> {
        self.seek(SeekFrom::Start(pos))?;
        self.read_exact(buf)
    }

    fn buffer_size(&mut self) -> Result<u64, io::Error> {
        let cur = self.stream_position()?;
        let length = self.seek(SeekFrom::End(0))?;
        self.seek(SeekFrom::Start(cur))?;

        Ok(length)
    }
}

impl<T> SeekReadExt for T where T: Seek + Read + StructReadExt + StringReadExt + VecReadExt {}

pub trait PatternReaderExt {
    fn scan_pattern<P: AsRef<str>>(
        &mut self,
        pattern_string: P,
    ) -> Result<Option<usize>, io::Error>;
    fn scan_pattern_matches<P: AsRef<str>>(
        &mut self,
        pattern_string: P,
    ) -> Result<Vec<usize>, io::Error>;
}
pub trait BitStreamExt {
    /// Skips the specified number of bits using Seek for efficiency.
    fn skip_bits_seek(&mut self, bits: u64) -> TemplateResult<()>;
}

// Implement the trait for BitStream<T> where T implements Read and Seek
impl<T> BitStreamExt for BitStream<T>
where
    T: Read + Seek,
{
    #[inline]
    fn skip_bits_seek(&mut self, bits: u64) -> TemplateResult<()> {
        if bits == 0 {
            return Ok(());
        }
        let current_pos_bits = self.stream_position()?;
        let target_pos_bits = current_pos_bits + bits;

        self.seek(SeekFrom::Start(target_pos_bits))?;
        Ok(())
    }
}
