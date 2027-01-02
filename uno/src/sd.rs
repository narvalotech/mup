//! Init SD card over SPI and list root directory

use defmt::*;
use defmt_rtt as _;
use embassy_time::{Delay};
use embedded_sdmmc::{SdCard, TimeSource, Timestamp, VolumeIdx, VolumeManager, Mode};
use core::ops::ControlFlow;
use core::mem;
use static_cell::StaticCell;
use panic_probe as _;

// spi stuff
use embassy_sync::blocking_mutex::raw::NoopRawMutex;
use embassy_embedded_hal::shared_bus::blocking::spi::SpiDeviceWithConfig;
use embassy_rp::spi::{Config as SpiConfig};
use embassy_rp::gpio::Output;

use crate::SpiBus;

/// embedded-sdmmc needs a time source for file timestamps. We don't have an
/// RTC here, so just return a fixed bogus time.
struct DummyTimesource();

impl TimeSource for DummyTimesource {
    fn get_timestamp(&self) -> Timestamp {
        Timestamp {
            year_since_1970: 0,
            zero_indexed_month: 0,
            zero_indexed_day: 0,
            hours: 0,
            minutes: 0,
            seconds: 0,
        }
    }
}

type SdSpi = SpiDeviceWithConfig<'static, NoopRawMutex, SpiBus, Output<'static>>;

use pure_wav::{Parser, ProcessDataOutput, ReadInstruction};
use crate::pinout::I2sSink;

pub async fn test_sd(sd_spi: SdSpi, i2s: &mut I2sSink) {
    info!("Test SD card");

    let sdcard = SdCard::new(sd_spi, Delay);

    info!(
        "Card size: {} bytes",
        unwrap!(sdcard.num_bytes().map_err(|e| info!("sd error: {:?}", Debug2Format(&e))))
    );

    {
        // It's now safe to raise the clock for faster block reads/writes.
        let mut fast_config = SpiConfig::default();
        fast_config.frequency = 16_000_000;
        sdcard.spi(|spi_dev| spi_dev.set_config(fast_config));
    }

    let volume_mgr = VolumeManager::new(sdcard, DummyTimesource());
    let volume0 = unwrap!(volume_mgr.open_volume(VolumeIdx(0)).map_err(|_| ()));
    let root_dir = unwrap!(volume0.open_root_dir().map_err(|_| ()));

    info!("Files on SD card:");
    unwrap!(root_dir
    .iterate_dir(|entry| {
        info!(
            "  {} ({} bytes){}",
            Display2Format(&entry.name),
            entry.size,
            if entry.attributes.is_directory() { " [dir]" } else { "" }
        );
        ControlFlow::Continue(())
    })
    .map_err(|_| ()));

    info!("read wav");

    // ================== Wav file reading ==================

    let (meta_data, file) = {
        let file = root_dir.open_file_in_dir("DAY.WAV", Mode::ReadOnly).unwrap();
        let mut parser = Parser::default();
        let mut buffer = [Default::default(); Parser::MAX_BUFFER_LEN];
        loop {
            let ReadInstruction { position, len } = parser.read_instruction();
            file.seek_from_start(position.into()).unwrap();
            let buffer = &mut buffer[..len.try_into().unwrap()];
            let _ = file.read(buffer).unwrap();
            match parser.process_data(buffer).unwrap() {
                ProcessDataOutput::InProgress(next_parser) => {
                    parser = next_parser;
                }
                ProcessDataOutput::Done(meta_data) => {
                    break (meta_data, file);
                }
            }
        }
    };

    file.seek_from_start(meta_data.data_position.into()).unwrap();

    info!("start i2s");
    i2s.start();

    let mut buffer: [u8; 2] = [0; 2];
    let mut position: usize = 0;

    const BUFFER_SIZE: usize = 960;
    static DMA_BUFFER: StaticCell<[u32; BUFFER_SIZE * 2]> = StaticCell::new();
    let dma_buffer = DMA_BUFFER.init_with(|| [0u32; BUFFER_SIZE * 2]);
    let (mut back_buffer, mut front_buffer) = dma_buffer.split_at_mut(BUFFER_SIZE);

    info!("start playback");
    while position < (meta_data.data_len as usize) {
        // trigger transfer of front buffer data to the pio fifo
        // but don't await the returned future, yet
        let dma_future = i2s.write(front_buffer);

        // fill back buffer with fresh audio samples before awaiting the dma future
        for s in back_buffer.iter_mut() {
            // Read the two samples
            let _ = file.read(&mut buffer).unwrap();
            let left_sample = i16::from_le_bytes(buffer);
            position += size_of::<i16>();

            let _ = file.read(&mut buffer).unwrap();
            let right_sample = i16::from_le_bytes(buffer);
            position += size_of::<i16>();

            // pack left into upper 16 bits, right into lower 16 bits;
            *s = ((left_sample as u16 as u32) << 16) | (right_sample as u16 as u32);
        }

        // now await the dma future. once the dma finishes, the next buffer needs to be queued
        // within DMA_DEPTH / SAMPLE_RATE = 8 / 48000 seconds = 166us
        dma_future.await;
        mem::swap(&mut back_buffer, &mut front_buffer);
    }

    i2s.stop();
}
