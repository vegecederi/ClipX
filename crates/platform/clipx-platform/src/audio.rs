//! Minimal blocking PCM output for media preview: 48 kHz, stereo, signed 16-bit.
//!
//! Linux loads `libasound.so.2` at runtime (the ALSA "default" device, which PipeWire and
//! PulseAudio provide), so building ClipX needs no audio development package. Windows uses
//! `waveOut`. An `AudioOutput` must be created and used on one thread.

pub const SAMPLE_RATE: u32 = 48_000;
pub const CHANNELS: usize = 2;

pub use imp::AudioOutput;

#[cfg(target_os = "linux")]
mod imp {
    use super::{CHANNELS, SAMPLE_RATE};
    use libloading::Library;
    use std::ffi::{c_char, c_int, c_long, c_uint, c_ulong, c_void};

    type Pcm = *mut c_void;
    type Open = unsafe extern "C" fn(*mut Pcm, *const c_char, c_int, c_int) -> c_int;
    type SetParams =
        unsafe extern "C" fn(Pcm, c_int, c_int, c_uint, c_uint, c_int, c_uint) -> c_int;
    type WriteI = unsafe extern "C" fn(Pcm, *const c_void, c_ulong) -> c_long;
    type Recover = unsafe extern "C" fn(Pcm, c_int, c_int) -> c_int;
    type Delay = unsafe extern "C" fn(Pcm, *mut c_long) -> c_int;
    type Simple = unsafe extern "C" fn(Pcm) -> c_int;

    const STREAM_PLAYBACK: c_int = 0;
    const FORMAT_S16_LE: c_int = 2;
    const ACCESS_RW_INTERLEAVED: c_int = 3;
    const LATENCY_US: c_uint = 100_000;

    pub struct AudioOutput {
        pcm: Pcm,
        write: WriteI,
        recover: Recover,
        delay: Delay,
        drop_pcm: Simple,
        close: Simple,
        /// Keeps the function pointers above valid.
        _library: Library,
    }

    impl AudioOutput {
        pub fn open() -> Result<Self, String> {
            // SAFETY: the symbol types match the ALSA 1.x C declarations, and the library
            // outlives every pointer taken from it because it is stored alongside them.
            unsafe {
                let library = Library::new("libasound.so.2").map_err(|e| e.to_string())?;
                macro_rules! symbol {
                    ($ty:ty, $name:literal) => {
                        *library.get::<$ty>($name).map_err(|e| e.to_string())?
                    };
                }
                let open = symbol!(Open, b"snd_pcm_open\0");
                let set_params = symbol!(SetParams, b"snd_pcm_set_params\0");
                let write = symbol!(WriteI, b"snd_pcm_writei\0");
                let recover = symbol!(Recover, b"snd_pcm_recover\0");
                let delay = symbol!(Delay, b"snd_pcm_delay\0");
                let drop_pcm = symbol!(Simple, b"snd_pcm_drop\0");
                let close = symbol!(Simple, b"snd_pcm_close\0");

                let mut pcm: Pcm = std::ptr::null_mut();
                let code = open(&mut pcm, c"default".as_ptr(), STREAM_PLAYBACK, 0);
                if code < 0 {
                    return Err(format!("snd_pcm_open failed ({code})"));
                }
                let code = set_params(
                    pcm,
                    FORMAT_S16_LE,
                    ACCESS_RW_INTERLEAVED,
                    CHANNELS as c_uint,
                    SAMPLE_RATE,
                    1,
                    LATENCY_US,
                );
                if code < 0 {
                    close(pcm);
                    return Err(format!("snd_pcm_set_params failed ({code})"));
                }
                Ok(Self {
                    pcm,
                    write,
                    recover,
                    delay,
                    drop_pcm,
                    close,
                    _library: library,
                })
            }
        }

        /// Queues interleaved samples, blocking while the device buffer is full.
        pub fn write(&mut self, mut samples: &[i16]) -> Result<(), String> {
            while samples.len() >= CHANNELS {
                let frames = (samples.len() / CHANNELS) as c_ulong;
                // SAFETY: `samples` holds at least `frames * CHANNELS` values.
                let written = unsafe { (self.write)(self.pcm, samples.as_ptr().cast(), frames) };
                if written < 0 {
                    // SAFETY: `pcm` is open; recover handles underruns and suspends.
                    let code = unsafe { (self.recover)(self.pcm, written as c_int, 1) };
                    if code < 0 {
                        return Err(format!("audio write failed ({code})"));
                    }
                    continue;
                }
                samples = &samples[(written as usize * CHANNELS).min(samples.len())..];
            }
            Ok(())
        }

        /// Frames accepted but not yet audible.
        pub fn pending_frames(&self) -> u64 {
            let mut frames: c_long = 0;
            // SAFETY: `pcm` is open and `frames` is a valid out pointer.
            if unsafe { (self.delay)(self.pcm, &mut frames) } < 0 {
                return 0;
            }
            frames.max(0) as u64
        }
    }

    impl Drop for AudioOutput {
        fn drop(&mut self) {
            // SAFETY: `pcm` is open and never used again.
            unsafe {
                (self.drop_pcm)(self.pcm);
                (self.close)(self.pcm);
            }
        }
    }
}

#[cfg(target_os = "windows")]
mod imp {
    use super::{CHANNELS, SAMPLE_RATE};
    use std::{
        mem::{size_of, size_of_val},
        time::Duration,
    };
    use windows_sys::Win32::Media::{
        Audio::{
            CALLBACK_NULL, HWAVEOUT, WAVE_FORMAT_PCM, WAVE_MAPPER, WAVEFORMATEX, WAVEHDR,
            WHDR_DONE, WHDR_PREPARED, waveOutClose, waveOutGetPosition, waveOutOpen,
            waveOutPrepareHeader, waveOutReset, waveOutUnprepareHeader, waveOutWrite,
        },
        MMTIME, TIME_SAMPLES,
    };

    const BUFFERS: usize = 6;
    const BUFFER_SAMPLES: usize = 960 * CHANNELS;

    pub struct AudioOutput {
        device: HWAVEOUT,
        // Boxed: the driver keeps pointers into both until each header is returned.
        headers: Box<[WAVEHDR; BUFFERS]>,
        data: Box<[[i16; BUFFER_SAMPLES]; BUFFERS]>,
        next: usize,
        written: u64,
    }

    impl AudioOutput {
        pub fn open() -> Result<Self, String> {
            let block = (CHANNELS * size_of::<i16>()) as u16;
            let format = WAVEFORMATEX {
                wFormatTag: WAVE_FORMAT_PCM as u16,
                nChannels: CHANNELS as u16,
                nSamplesPerSec: SAMPLE_RATE,
                nAvgBytesPerSec: SAMPLE_RATE * u32::from(block),
                nBlockAlign: block,
                wBitsPerSample: 16,
                cbSize: 0,
            };
            let mut device: HWAVEOUT = std::ptr::null_mut();
            // SAFETY: valid out pointer and format; no callback is registered.
            let code =
                unsafe { waveOutOpen(&mut device, WAVE_MAPPER, &format, 0, 0, CALLBACK_NULL) };
            if code != 0 {
                return Err(format!("waveOutOpen failed ({code})"));
            }
            Ok(Self {
                device,
                // SAFETY: an all-zero WAVEHDR is its documented initial state.
                headers: Box::new(unsafe { std::mem::zeroed() }),
                data: Box::new([[0; BUFFER_SAMPLES]; BUFFERS]),
                next: 0,
                written: 0,
            })
        }

        pub fn write(&mut self, samples: &[i16]) -> Result<(), String> {
            for chunk in samples.chunks(BUFFER_SAMPLES) {
                let index = self.next;
                let header_size = size_of::<WAVEHDR>() as u32;
                // SAFETY: the header and its buffer are heap allocations that live until
                // `drop`, which resets the device before freeing them.
                unsafe {
                    let header = &mut self.headers[index];
                    if header.dwFlags & WHDR_PREPARED != 0 {
                        // WAVEHDR is packed; the driver sets the flag from another thread.
                        while std::ptr::addr_of!(header.dwFlags).read_unaligned() & WHDR_DONE == 0 {
                            std::thread::sleep(Duration::from_millis(4));
                        }
                        waveOutUnprepareHeader(self.device, header, header_size);
                    }
                    self.data[index][..chunk.len()].copy_from_slice(chunk);
                    *header = std::mem::zeroed();
                    header.lpData = self.data[index].as_mut_ptr().cast();
                    header.dwBufferLength = size_of_val(chunk) as u32;
                    let code = waveOutPrepareHeader(self.device, header, header_size);
                    if code != 0 {
                        return Err(format!("waveOutPrepareHeader failed ({code})"));
                    }
                    let code = waveOutWrite(self.device, header, header_size);
                    if code != 0 {
                        return Err(format!("waveOutWrite failed ({code})"));
                    }
                }
                self.written += (chunk.len() / CHANNELS) as u64;
                self.next = (index + 1) % BUFFERS;
            }
            Ok(())
        }

        pub fn pending_frames(&self) -> u64 {
            // SAFETY: MMTIME is plain data and the size passed matches it.
            unsafe {
                let mut time: MMTIME = std::mem::zeroed();
                time.wType = TIME_SAMPLES;
                if waveOutGetPosition(self.device, &mut time, size_of::<MMTIME>() as u32) != 0
                    || time.wType != TIME_SAMPLES
                {
                    return 0;
                }
                self.written.saturating_sub(u64::from(time.u.sample))
            }
        }
    }

    impl Drop for AudioOutput {
        fn drop(&mut self) {
            // SAFETY: reset returns every queued header before they are unprepared.
            unsafe {
                waveOutReset(self.device);
                for header in self.headers.iter_mut() {
                    if header.dwFlags & WHDR_PREPARED != 0 {
                        waveOutUnprepareHeader(self.device, header, size_of::<WAVEHDR>() as u32);
                    }
                }
                waveOutClose(self.device);
            }
        }
    }
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
mod imp {
    pub struct AudioOutput;

    impl AudioOutput {
        pub fn open() -> Result<Self, String> {
            Err("audio preview is not supported on this platform".into())
        }
        pub fn write(&mut self, _samples: &[i16]) -> Result<(), String> {
            Ok(())
        }
        pub fn pending_frames(&self) -> u64 {
            0
        }
    }
}
