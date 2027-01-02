// Motherboard pinout
//
// DISP
// P09 - DISP_DC
// P10 - DISP_RES
// P11 - DISP_BLK
//
// SD/DISP (SPI-1)
// P13 - DISP_CS
// P17 - SD_CS
// P14 - SD_SCK
// P15 - SD_MOSI (DI)
// P12 - SD_MISO (DO)
//
// EXT/DSP (SPI-PIO)
// P00 - EXT_CS
// P01 - DSP_EXT_INT
// P05 - DSP_CS
// P06 - DSP_SCK
// P07 - DSP_MISO
// P08 - DSP_MOSI
//
// USB HOST
// P02 - USB_PIO_N
// P03 - USB_PIO_P
//
// CAPSENSE - I2C-1
// P04 - CAP_INT
// P16 - DAC_INT
// P18 - I2C_SDA
// P19 - I2C_SCL
//
// DAC
// P24 - DAC_RST
// P25 - DAC_CLKOUT (is this an input?)
// P21 - SCLK
// P20 - LRCK // FIXME: swap with SCLK
// P22 - SDIN
// P23 - MCLK
//
// BUTTONS
// P26 - A0 - SW_SELECT
// P27 - A1 - SW_DIRECTION
// P28 - A2 - CHRG
// P29 - A3 - VBAT_DIV


use embassy_rp::{Peri, peripherals};
use assign_resources::assign_resources;


assign_resources! {
    clock: ClockResources {
        out: PIN_23,            // GPOUT-1
    },

    i2c: I2CResources {
        i2c: I2C1,
        sda: PIN_18,
        scl: PIN_19,
        interrupt_cap: PIN_4,
    },

    dac: DacResources {
        reset: PIN_24,
        interrupt: PIN_16,
    },

    i2s: I2SResources {
        dma: DMA_CH0,
        pio: PIO0,
        sclk: PIN_20,
        lrck: PIN_21,
        din: PIN_22,
    },

    spi: SpiResources {
        spi: SPI1,
        sck: PIN_14,
        mosi: PIN_15,
        miso: PIN_12,

        cs_sd: PIN_17,
        cs_disp: PIN_13,
    },

    disp: DisplayResources {
        dc: PIN_9,
        res: PIN_10,
        blk: PIN_11,
    },

    buttons: AnalogResources {
        adc: ADC,
        select_mux: PIN_26,
        direction_mux: PIN_27,
    },
}

use embassy_rp::spi::{Spi, Blocking};
use embassy_rp::peripherals::{SPI1, I2C1};
use embassy_rp::bind_interrupts;
use embassy_rp::i2c;
use embassy_rp::dma;
use embassy_rp::pio_programs::i2s;
use embassy_rp::peripherals::{DMA_CH0, PIO0};
use embassy_rp::pio;

pub type SpiBus = Spi<'static, SPI1, Blocking>;

pub type I2cBus = i2c::I2c<'static, I2C1, i2c::Async>;
pub type I2sSink = i2s::PioI2sOut<'static, PIO0, 0>;

bind_interrupts!(pub struct Irqs {
    I2C1_IRQ => i2c::InterruptHandler<I2C1>;
});

bind_interrupts!(pub struct I2sIrqs {
    PIO0_IRQ_0 => pio::InterruptHandler<PIO0>;
    DMA_IRQ_0 => dma::InterruptHandler<DMA_CH0>;
});
