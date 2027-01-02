#![no_std]
#![no_main]

use defmt::*;
use defmt_rtt as _;
use embassy_executor::Spawner;
use embassy_time::{Timer};
use panic_probe as _;

// spi stuff
use embassy_embedded_hal::shared_bus::blocking::spi::SpiDeviceWithConfig;
use embassy_sync::blocking_mutex::raw::NoopRawMutex;
use embassy_sync::blocking_mutex::Mutex;
use embassy_rp::spi::{Spi, Config as SpiConfig};
use embassy_rp::spi;
use embassy_rp::gpio::{Output, Input, Level, Pull};
use embassy_rp::clocks;
use static_cell::StaticCell;
use core::cell::RefCell;

// i2c stuff
use embassy_rp::i2c;
use embassy_embedded_hal::shared_bus::asynch::i2c::I2cDevice;
use embassy_sync::mutex::Mutex as AsyncMutex;

pub mod buttons;
pub mod cap;
pub mod sd;
pub mod disp;
pub mod dac;
pub mod dac_init;
pub mod pinout_prod;
// pub mod pinout_dev;

use crate::pinout_prod as pinout;
// use crate::pinout_dev as pinout;
use pinout::{SpiBus, SpiResources, ClockResources, DisplayResources, I2CResources, DacResources, I2SResources, AnalogResources, AssignedResources};

#[allow(unused_imports)]
use crate::sd::test_sd;
#[allow(unused_imports)]
use crate::disp::test_display;
#[allow(unused_imports)]
use crate::dac::{i2s_init, i2s_triangle_wave_test};
#[allow(unused_imports)]
use crate::dac_init::test_dac_init;
#[allow(unused_imports)]
use crate::cap::test_cap;
#[allow(unused_imports)]
use crate::buttons::test_buttons;

#[unsafe(link_section = ".start_block")]
#[used]
pub static IMAGE_DEF: embassy_rp::block::ImageDef = embassy_rp::block::ImageDef::secure_exe();

const DISPLAY_FREQ: u32 = 32_000_000;
const SD_FREQ: u32 = 400_000;

static SPI_BUS: StaticCell<Mutex<NoopRawMutex, RefCell<SpiBus>>> = StaticCell::new();

static I2C_BUS: StaticCell<AsyncMutex<NoopRawMutex, pinout::I2cBus>> = StaticCell::new();

#[embassy_executor::main]
async fn main(_spawner: Spawner) {
    let p = embassy_rp::init(Default::default());
    let r = split_resources!(p);

    info!("Hello!");
    Timer::after_millis(500).await;

    // ================== I2C setup ==================

    let i2c = i2c::I2c::new_async(
        r.i2c.i2c,
        r.i2c.scl,
        r.i2c.sda,
        pinout::Irqs,
        i2c::Config::default(),
    );
    let i2c_bus: &'static AsyncMutex<NoopRawMutex, pinout::I2cBus> = I2C_BUS.init(AsyncMutex::new(i2c));
    let i2c_dev_dac = I2cDevice::new(i2c_bus);

    // ================== I2S MCLK setup ==================

    let gpout = clocks::Gpout::new(r.clock.out);
    gpout.set_src(clocks::GpoutSrc::Xosc);
    gpout.enable();
    let freq = gpout.get_freq();
    info!("Freq: {} Hz", freq);

    // ================== I2S setup ==================

    let _dac = test_dac_init(r.dac, i2c_dev_dac).await; // keep dac driver alive
    let mut i2s = i2s_init(r.i2s).await;
    // i2s_triangle_wave_test(&mut i2s).await;

    // ================== SPI setup ==================

    let spi = Spi::new_blocking(
        r.spi.spi,
        r.spi.sck,
        r.spi.mosi,
        r.spi.miso,
        SpiConfig::default(),
    );
    let spi_bus: &'static Mutex<NoopRawMutex, RefCell<SpiBus>> =
    SPI_BUS.init(Mutex::new(RefCell::new(spi)));

    // ================== SDCARD setup ==================

    let mut sd_cfg = SpiConfig::default();
    sd_cfg.frequency = SD_FREQ;
    let cs_sd = Output::new(r.spi.cs_sd, Level::High);
    let spi_dev_sd = SpiDeviceWithConfig::new(spi_bus, cs_sd, sd_cfg);
    test_sd(spi_dev_sd, &mut i2s).await;

    // ================== CAP slider setup ==================

    let i2c_dev_cap = I2cDevice::new(i2c_bus);
    let _cap = test_cap(i2c_dev_cap, Input::new(r.i2c.interrupt_cap, Pull::Up)).await;

    test_buttons(r.buttons).await;

    // ================== Display setup ==================

    let mut display_cfg = SpiConfig::default();
    display_cfg.frequency = DISPLAY_FREQ;
    display_cfg.phase = spi::Phase::CaptureOnSecondTransition;
    display_cfg.polarity = spi::Polarity::IdleHigh;
    let cs_display = Output::new(r.spi.cs_disp, Level::High);
    let spi_dev_display = SpiDeviceWithConfig::new(spi_bus, cs_display, display_cfg);
    test_display(r.disp, spi_dev_display).await;

    loop {
        Timer::after_secs(1).await;
    }
}

#[defmt::panic_handler]
fn panic() -> ! {
    cortex_m::asm::udf()
}
