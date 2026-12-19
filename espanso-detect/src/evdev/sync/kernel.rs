/*
 * This file is part of espanso.
 *
 * Copyright (C) 2019-2021 Federico Terzi
 *
 * espanso is free software: you can redistribute it and/or modify
 * it under the terms of the GNU General Public License as published by
 * the Free Software Foundation, either version 3 of the License, or
 * (at your option) any later version.
 *
 * espanso is distributed in the hope that it will be useful,
 * but WITHOUT ANY WARRANTY; without even the implied warranty of
 * MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
 * GNU General Public License for more details.
 *
 * You should have received a copy of the GNU General Public License
 * along with espanso.  If not, see <https://www.gnu.org/licenses/>.
 */

// Reads the modifier state straight from the EVDEV devices.
// As opposed to the Wayland sync, this doesn't need a focused window.

use std::os::fd::RawFd;

use anyhow::{bail, Result};

// Left and right variants of CTRL, SHIFT, ALT and META
// (see linux/input-event-codes.h)
const MODIFIER_KEYS: [u16; 8] = [29, 97, 42, 54, 56, 100, 125, 126];

const KEY_MAX: usize = 0x2ff;
const LED_MAX: usize = 0x0f;
const LED_NUML: u16 = 0x00;
const LED_CAPSL: u16 = 0x01;

const EVIOCGKEY_NR: u64 = 0x18;
const EVIOCGLED_NR: u64 = 0x19;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct LockState {
    pub caps_lock: bool,
    pub num_lock: bool,
}

/// EVDEV codes of the modifier keys that are currently held on the device
pub fn get_held_modifiers(fd: RawFd) -> Result<Vec<u16>> {
    let mut keys = [0u8; KEY_MAX / 8 + 1];
    read_bitmask(fd, EVIOCGKEY_NR, &mut keys)?;
    Ok(held_modifiers(&keys))
}

/// Lock state, as shown by the LEDs of the device. A device without LEDs
/// reports every lock as disabled.
pub fn get_lock_state(fd: RawFd) -> Result<LockState> {
    let mut leds = [0u8; LED_MAX / 8 + 1];
    read_bitmask(fd, EVIOCGLED_NR, &mut leds)?;
    Ok(lock_state(&leds))
}

fn held_modifiers(keys: &[u8]) -> Vec<u16> {
    MODIFIER_KEYS
        .into_iter()
        .filter(|code| is_bit_set(keys, *code))
        .collect()
}

fn lock_state(leds: &[u8]) -> LockState {
    LockState {
        caps_lock: is_bit_set(leds, LED_CAPSL),
        num_lock: is_bit_set(leds, LED_NUML),
    }
}

fn is_bit_set(mask: &[u8], bit: u16) -> bool {
    mask[usize::from(bit / 8)] & (1 << (bit % 8)) != 0
}

// Equivalent to the _IOR('E', nr, len) macro
fn read_request(nr: u64, len: usize) -> u64 {
    (2 << 30) | ((len as u64) << 16) | (u64::from(b'E') << 8) | nr
}

fn read_bitmask(fd: RawFd, nr: u64, buffer: &mut [u8]) -> Result<()> {
    let request = read_request(nr, buffer.len());
    if unsafe { libc::ioctl(fd, request as _, buffer.as_mut_ptr()) } < 0 {
        bail!("EVDEV ioctl failed: {}", std::io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_matches_kernel_macro() {
        // EVIOCGKEY(96) and EVIOCGLED(2)
        assert_eq!(read_request(EVIOCGKEY_NR, 96), 0x8060_4518);
        assert_eq!(read_request(EVIOCGLED_NR, 2), 0x8002_4519);
    }

    #[test]
    fn held_modifiers_ignores_other_keys() {
        let mut keys = [0u8; KEY_MAX / 8 + 1];
        keys[30 / 8] |= 1 << (30 % 8); // A
        assert!(held_modifiers(&keys).is_empty());
        keys[54 / 8] |= 1 << (54 % 8); // Right shift
        keys[125 / 8] |= 1 << (125 % 8); // Left meta
        assert_eq!(held_modifiers(&keys), vec![54, 125]);
    }

    #[test]
    fn lock_state_from_leds() {
        assert_eq!(lock_state(&[0, 0]), LockState::default());
        assert!(lock_state(&[0b01, 0]).num_lock);
        assert!(!lock_state(&[0b01, 0]).caps_lock);
        assert!(lock_state(&[0b10, 0]).caps_lock);
    }
}
