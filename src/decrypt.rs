use crate::memory::MemoryReader;
use anyhow::Context;
use std::mem::transmute;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;
use windows::Win32::System::Memory::*;

/// The XeDecrypt function signature as called by the C++ dumper.
type XeDecryptFn = extern "system" fn(encrypted: u64) -> u64;
type KeyedXeDecryptFn = extern "system" fn(key: u64, encrypted: u64) -> u64;

/// Invocation ABI for the storage selected as the default Xenuine decoder.
/// Some builds route that storage through a keyed entry point, even when it is
/// the decoder used for default (unkeyed-at-the-call-site) transformations.
enum DefaultXeDecryptFn {
    Plain(XeDecryptFn),
    Keyed(KeyedXeDecryptFn),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DefaultXeDecryptAbi {
    Plain,
    Keyed,
}

/// Manages Xenuine shellcode execution for decrypting obfuscated pointers.
///
/// Follows the TslDumper `TlsInit` approach exactly:
/// 1. Read a u64 qword from `base + data_rva` → resolves the actual function address
/// 2. Read the discovered bounded execution buffer from the real function
/// 3. Verify its `LEA RAX,[rip+disp32]` prologue
/// 4. Resolve the key from the LEA displacement
/// 5. Replace the first 10 bytes with `mov rax, <resolved key>`
/// 6. Copy patched bytes into executable memory
/// 7. Cast to function pointer: `fn(value: u64) -> u64`
pub struct XeDecrypt {
    decrypt_key: u64,
    default_decrypt_fn: DefaultXeDecryptFn,
    executable_memory: *mut std::ffi::c_void,
    function_address: u64,
    keyed_decrypt_fn: KeyedXeDecryptFn,
    keyed_executable_memory: *mut std::ffi::c_void,
    keyed_function_address: u64,
    secondary_keyed_decrypt_fn: KeyedXeDecryptFn,
    secondary_keyed_executable_memory: *mut std::ffi::c_void,
    secondary_keyed_function_address: u64,
    invocation_count: AtomicU64,
}

unsafe impl Send for XeDecrypt {}
unsafe impl Sync for XeDecrypt {}

impl XeDecrypt {
    /// Initialize XeDecrypt from one accepted current-invocation description.
    pub fn from_discovery(
        memory: &impl MemoryReader,
        module_base: u64,
        discovery: &crate::bootstrap_discovery::DiscoveredDecrypt,
    ) -> anyhow::Result<Self> {
        let data_rva = discovery.routine_storage_rva;
        let data_address = module_base
            .checked_add(data_rva as u64)
            .context("XeDecrypt data address overflow")?;
        let function_address = memory
            .read_u64(data_address)
            .context("read discovered XeDecrypt function pointer")?;
        if !is_canonical_user_address(function_address) {
            anyhow::bail!(
                "discovered XeDecrypt storage RVA resolved an invalid function pointer: 0x{function_address:016X}"
            );
        }

        let shell_probe_size = discovery.executable_extent as usize;
        if shell_probe_size == 0 || shell_probe_size > 0x10_000 {
            anyhow::bail!("discovered XeDecrypt executable extent is outside the bounded range");
        }
        let shellcode = capture_bounded_xe_shellcode(memory, function_address, shell_probe_size)
            .context("read discovered XeDecrypt execution buffer")?;
        tracing::debug!(
            prefix = ?&shellcode[..shellcode.len().min(24)],
            "captured XeDecrypt shellcode prefix"
        );
        let (key_address, shellcode, default_abi) =
            prepare_tsl_default_shellcode(function_address, shellcode)?;
        let shell_size = shellcode.len();

        let executable_memory = unsafe {
            VirtualAlloc(
                Some(std::ptr::null_mut()),
                shell_size,
                MEM_COMMIT | MEM_RESERVE,
                PAGE_READWRITE,
            )
        };
        if executable_memory.is_null() {
            anyhow::bail!("failed to allocate discovered XeDecrypt execution buffer");
        }
        unsafe {
            std::ptr::copy_nonoverlapping(
                shellcode.as_ptr(),
                executable_memory as *mut u8,
                shellcode.len(),
            );
        }
        let mut old_protect = PAGE_PROTECTION_FLAGS(0);
        if let Err(error) = unsafe {
            VirtualProtect(
                executable_memory,
                shell_size,
                PAGE_EXECUTE_READ,
                &mut old_protect,
            )
        } {
            unsafe {
                let _ = VirtualFree(executable_memory, 0, MEM_RELEASE);
            }
            return Err(anyhow::anyhow!("VirtualProtect failed: {error:?}"));
        }

        let (keyed_function_address, keyed_key_address, keyed_shellcode) =
            match capture_keyed_shellcode(
                memory,
                module_base,
                discovery.keyed_storage_rva,
                shell_probe_size,
            ) {
                Ok(prepared) => prepared,
                Err(error) => {
                    unsafe {
                        let _ = VirtualFree(executable_memory, 0, MEM_RELEASE);
                    }
                    return Err(error.context("prepare configured primary keyed XeDecrypt"));
                }
            };
        tracing::debug!(
            prefix = ?&keyed_shellcode[..keyed_shellcode.len().min(24)],
            "captured keyed XeDecrypt shellcode prefix"
        );
        let keyed_shell_size = keyed_shellcode.len();
        let keyed_executable_memory = unsafe {
            VirtualAlloc(
                Some(std::ptr::null_mut()),
                keyed_shell_size,
                MEM_COMMIT | MEM_RESERVE,
                PAGE_READWRITE,
            )
        };
        if keyed_executable_memory.is_null() {
            unsafe {
                let _ = VirtualFree(executable_memory, 0, MEM_RELEASE);
            }
            anyhow::bail!("failed to allocate configured keyed XeDecrypt execution buffer");
        }
        unsafe {
            std::ptr::copy_nonoverlapping(
                keyed_shellcode.as_ptr(),
                keyed_executable_memory as *mut u8,
                keyed_shellcode.len(),
            );
        }
        let mut keyed_old_protect = PAGE_PROTECTION_FLAGS(0);
        if let Err(error) = unsafe {
            VirtualProtect(
                keyed_executable_memory,
                keyed_shell_size,
                PAGE_EXECUTE_READ,
                &mut keyed_old_protect,
            )
        } {
            unsafe {
                let _ = VirtualFree(keyed_executable_memory, 0, MEM_RELEASE);
                let _ = VirtualFree(executable_memory, 0, MEM_RELEASE);
            }
            return Err(anyhow::anyhow!(
                "keyed XeDecrypt VirtualProtect failed: {error:?}"
            ));
        }

        let (secondary_keyed_function_address, secondary_keyed_key_address, secondary_shellcode) =
            match capture_keyed_shellcode(
                memory,
                module_base,
                discovery.secondary_keyed_storage_rva,
                shell_probe_size,
            ) {
                Ok(prepared) => prepared,
                Err(error) => {
                    unsafe {
                        let _ = VirtualFree(keyed_executable_memory, 0, MEM_RELEASE);
                        let _ = VirtualFree(executable_memory, 0, MEM_RELEASE);
                    }
                    return Err(error.context("prepare configured secondary keyed XeDecrypt"));
                }
            };
        tracing::debug!(
            prefix = ?&secondary_shellcode[..secondary_shellcode.len().min(24)],
            "captured secondary keyed XeDecrypt patched shellcode prefix"
        );
        let secondary_shell_size = secondary_shellcode.len();
        let secondary_keyed_executable_memory = unsafe {
            VirtualAlloc(
                Some(std::ptr::null_mut()),
                secondary_shell_size,
                MEM_COMMIT | MEM_RESERVE,
                PAGE_READWRITE,
            )
        };
        if secondary_keyed_executable_memory.is_null() {
            unsafe {
                let _ = VirtualFree(keyed_executable_memory, 0, MEM_RELEASE);
                let _ = VirtualFree(executable_memory, 0, MEM_RELEASE);
            }
            anyhow::bail!("failed to allocate secondary keyed XeDecrypt execution buffer");
        }
        unsafe {
            std::ptr::copy_nonoverlapping(
                secondary_shellcode.as_ptr(),
                secondary_keyed_executable_memory as *mut u8,
                secondary_shell_size,
            );
        }
        let mut secondary_old_protect = PAGE_PROTECTION_FLAGS(0);
        if let Err(error) = unsafe {
            VirtualProtect(
                secondary_keyed_executable_memory,
                secondary_shell_size,
                PAGE_EXECUTE_READ,
                &mut secondary_old_protect,
            )
        } {
            unsafe {
                let _ = VirtualFree(secondary_keyed_executable_memory, 0, MEM_RELEASE);
                let _ = VirtualFree(keyed_executable_memory, 0, MEM_RELEASE);
                let _ = VirtualFree(executable_memory, 0, MEM_RELEASE);
            }
            return Err(anyhow::anyhow!(
                "secondary keyed XeDecrypt VirtualProtect failed: {error:?}"
            ));
        }

        tracing::info!(
            data_rva = format!("0x{data_rva:08X}"),
            function_address = format!("0x{function_address:016X}"),
            key_address = format!("0x{key_address:016X}"),
            default_abi = ?default_abi,
            keyed_data_rva = format!("0x{:08X}", discovery.keyed_storage_rva),
            keyed_function_address = format!("0x{keyed_function_address:016X}"),
            keyed_key_address = format!("0x{keyed_key_address:016X}"),
            secondary_keyed_data_rva = format!("0x{:08X}", discovery.secondary_keyed_storage_rva),
            secondary_keyed_function_address = format!("0x{secondary_keyed_function_address:016X}"),
            secondary_keyed_key_address = format!("0x{secondary_keyed_key_address:016X}"),
            shellcode_size = shell_size,
            shellcode_probe_size = shell_probe_size,
            "XeDecrypt initialized from accepted current-invocation discovery"
        );
        Ok(Self {
            decrypt_key: key_address,
            default_decrypt_fn: unsafe {
                match default_abi {
                    DefaultXeDecryptAbi::Plain => {
                        DefaultXeDecryptFn::Plain(transmute::<*mut std::ffi::c_void, XeDecryptFn>(
                            executable_memory,
                        ))
                    }
                    DefaultXeDecryptAbi::Keyed => {
                        DefaultXeDecryptFn::Keyed(transmute::<
                            *mut std::ffi::c_void,
                            KeyedXeDecryptFn,
                        >(executable_memory))
                    }
                }
            },
            executable_memory,
            function_address,
            keyed_decrypt_fn: unsafe {
                transmute::<*mut std::ffi::c_void, KeyedXeDecryptFn>(keyed_executable_memory)
            },
            keyed_executable_memory,
            keyed_function_address,
            secondary_keyed_decrypt_fn: unsafe {
                transmute::<*mut std::ffi::c_void, KeyedXeDecryptFn>(
                    secondary_keyed_executable_memory,
                )
            },
            secondary_keyed_executable_memory,
            secondary_keyed_function_address,
            invocation_count: AtomicU64::new(0),
        })
    }

    /// Decrypt an obfuscated value.
    ///
    /// Calls the patched shellcode with the LEA-derived key and encrypted value.
    pub fn decrypt(&self, value: u64) -> u64 {
        self.invoke(self.decrypt_key, value, None)
    }

    pub fn decrypt_with_key(&self, key: u64, value: u64) -> u64 {
        self.invoke(key, value, Some(false))
    }

    pub fn decrypt_with_key_slot(&self, key: u64, value: u64, secondary: bool) -> u64 {
        self.invoke(key, value, Some(secondary))
    }

    fn invoke(&self, key: u64, value: u64, keyed_slot: Option<bool>) -> u64 {
        let invocation = self.invocation_count.fetch_add(1, Ordering::Relaxed) + 1;
        let log_invocation = invocation == 1 || invocation.is_power_of_two();
        let started = Instant::now();
        let function_address = match keyed_slot {
            Some(true) => self.secondary_keyed_function_address,
            Some(false) => self.keyed_function_address,
            None => self.function_address,
        };
        if log_invocation {
            tracing::debug!(
                invocation,
                keyed_slot = ?keyed_slot,
                key = format!("0x{key:016X}"),
                encrypted = format!("0x{value:016X}"),
                function_address = format!("0x{function_address:016X}"),
                "XeDecrypt shellcode invocation started"
            );
        }
        let decrypted = match keyed_slot {
            Some(true) => (self.secondary_keyed_decrypt_fn)(key, value),
            Some(false) => (self.keyed_decrypt_fn)(key, value),
            None => match self.default_decrypt_fn {
                DefaultXeDecryptFn::Plain(decrypt) => decrypt(value),
                DefaultXeDecryptFn::Keyed(decrypt) => decrypt(self.decrypt_key, value),
            },
        };
        if log_invocation {
            tracing::debug!(
                invocation,
                decrypted = format!("0x{decrypted:016X}"),
                elapsed_us = started.elapsed().as_micros(),
                "XeDecrypt shellcode invocation completed"
            );
        }
        decrypted
    }
}

fn is_canonical_user_address(address: u64) -> bool {
    (0x1_0000..=0x0000_7FFF_FFFF_FFFF).contains(&address)
}

pub(crate) fn decoded_xe_routine_extent(
    function_address: u64,
    bytes: &[u8],
) -> anyhow::Result<usize> {
    use iced_x86::{Decoder, DecoderOptions, FlowControl};

    let mut decoder = Decoder::with_ip(64, bytes, function_address, DecoderOptions::NONE);
    while decoder.can_decode() {
        let instruction = decoder.decode();
        if instruction.is_invalid() {
            anyhow::bail!("XeDecrypt routine contains an invalid or truncated instruction");
        }
        match instruction.flow_control() {
            FlowControl::Next => {}
            FlowControl::Return => return Ok(decoder.position()),
            flow => anyhow::bail!(
                "XeDecrypt routine contains unsupported {flow:?} control flow before its return"
            ),
        }
    }
    anyhow::bail!(
        "XeDecrypt routine has no bounded return within 0x{:X} bytes",
        bytes.len()
    )
}

fn capture_bounded_xe_shellcode(
    memory: &impl MemoryReader,
    function_address: u64,
    probe_size: usize,
) -> anyhow::Result<Vec<u8>> {
    let mut shellcode = memory.read_bytes(function_address, probe_size)?;
    let extent = decoded_xe_routine_extent(function_address, &shellcode)?;
    shellcode.truncate(extent);
    Ok(shellcode)
}

fn capture_keyed_shellcode(
    memory: &impl MemoryReader,
    module_base: u64,
    data_rva: u32,
    shell_size: usize,
) -> anyhow::Result<(u64, u64, Vec<u8>)> {
    let data_address = module_base
        .checked_add(data_rva as u64)
        .context("keyed XeDecrypt data address overflow")?;
    let function_address = memory
        .read_u64(data_address)
        .context("read configured keyed XeDecrypt function pointer")?;
    if !is_canonical_user_address(function_address) {
        anyhow::bail!(
            "configured keyed XeDecrypt data RVA resolved an invalid function pointer: 0x{function_address:016X}"
        );
    }
    let shellcode = capture_bounded_xe_shellcode(memory, function_address, shell_size)
        .context("read configured keyed XeDecrypt execution buffer")?;
    let (key_address, patched) = prepare_tsl_keyed_shellcode(function_address, shellcode)?;
    Ok((function_address, key_address, patched))
}

fn prepare_tsl_rip_relative_shellcode(
    function_address: u64,
    mut shellcode: Vec<u8>,
) -> anyhow::Result<(u64, Vec<u8>)> {
    if shellcode.len() < 10 {
        anyhow::bail!("Tsl RIP-relative XeDecrypt recipe requires at least 10 bytes");
    }
    if shellcode[..3] != [0x48, 0x8D, 0x05] {
        anyhow::bail!(
            "Tsl RIP-relative XeDecrypt recipe expected `48 8D 05`, observed {:02X} {:02X} {:02X}",
            shellcode[0],
            shellcode[1],
            shellcode[2]
        );
    }
    let displacement = i32::from_le_bytes(shellcode[3..7].try_into()?);
    let key_address = (function_address as i128)
        .checked_add(7)
        .and_then(|address| address.checked_add(displacement as i128))
        .and_then(|address| u64::try_from(address).ok())
        .context("XeDecrypt RIP-relative key address overflow")?;
    if !is_canonical_user_address(key_address) {
        anyhow::bail!("XeDecrypt RIP-relative key address is invalid: 0x{key_address:016X}");
    }

    shellcode[..2].copy_from_slice(&[0x48, 0xB8]);
    shellcode[2..10].copy_from_slice(&key_address.to_le_bytes());
    Ok((key_address, shellcode))
}

fn prepare_tsl_default_shellcode(
    function_address: u64,
    shellcode: Vec<u8>,
) -> anyhow::Result<(u64, Vec<u8>, DefaultXeDecryptAbi)> {
    if shellcode.len() >= 10
        && shellcode[..3] == [0x48, 0x8D, 0x05]
        && shellcode[7..10] == [0x48, 0x8B, 0xCA]
    {
        let (key, patched) = prepare_tsl_keyed_shellcode(function_address, shellcode)?;
        return Ok((key, patched, DefaultXeDecryptAbi::Keyed));
    }

    let (key, patched) = prepare_tsl_rip_relative_shellcode(function_address, shellcode)?;
    Ok((key, patched, DefaultXeDecryptAbi::Plain))
}

fn prepare_tsl_keyed_shellcode(
    function_address: u64,
    shellcode: Vec<u8>,
) -> anyhow::Result<(u64, Vec<u8>)> {
    if shellcode.len() < 10 {
        anyhow::bail!("keyed Tsl XeDecrypt recipe requires at least 10 bytes");
    }
    if shellcode[..3] != [0x48, 0x8D, 0x05] || shellcode[7..10] != [0x48, 0x8B, 0xCA] {
        anyhow::bail!("keyed Tsl XeDecrypt recipe expected `48 8D 05 ... 48 8B CA` prologue");
    }
    let displacement = i32::from_le_bytes(shellcode[3..7].try_into()?);
    let key_address = (function_address as i128)
        .checked_add(7)
        .and_then(|address| address.checked_add(displacement as i128))
        .and_then(|address| u64::try_from(address).ok())
        .context("keyed XeDecrypt RIP-relative key address overflow")?;
    if !is_canonical_user_address(key_address) {
        anyhow::bail!("keyed XeDecrypt key address is invalid: 0x{key_address:016X}");
    }

    let mut patched = Vec::with_capacity(shellcode.len() + 3);
    patched.extend_from_slice(&[0x48, 0xB8]);
    patched.extend_from_slice(&key_address.to_le_bytes());
    patched.extend_from_slice(&shellcode[7..]);
    Ok((key_address, patched))
}

pub trait PointerDecrypt: Sync {
    fn decrypt_ptr(&self, value: u64) -> u64;

    fn decrypt_ptr_with_key(&self, key: u64, value: u64) -> u64 {
        let _ = key;
        self.decrypt_ptr(value)
    }

    fn decrypt_ptr_with_key_slot(&self, key: u64, value: u64, secondary: bool) -> u64 {
        let _ = secondary;
        self.decrypt_ptr_with_key(key, value)
    }
}

impl PointerDecrypt for XeDecrypt {
    fn decrypt_ptr(&self, value: u64) -> u64 {
        self.decrypt(value)
    }

    fn decrypt_ptr_with_key(&self, key: u64, value: u64) -> u64 {
        self.decrypt_with_key(key, value)
    }

    fn decrypt_ptr_with_key_slot(&self, key: u64, value: u64, secondary: bool) -> u64 {
        self.decrypt_with_key_slot(key, value, secondary)
    }
}

impl Drop for XeDecrypt {
    fn drop(&mut self) {
        if !self.executable_memory.is_null() {
            unsafe {
                let _ = VirtualFree(self.executable_memory, 0, MEM_RELEASE);
            }
        }
        if !self.keyed_executable_memory.is_null() {
            unsafe {
                let _ = VirtualFree(self.keyed_executable_memory, 0, MEM_RELEASE);
            }
        }
        if !self.secondary_keyed_executable_memory.is_null() {
            unsafe {
                let _ = VirtualFree(self.secondary_keyed_executable_memory, 0, MEM_RELEASE);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CURRENT_KEYED_XE_ROUTINE: [u8; 37] = [
        0x48, 0x8D, 0x05, 0x71, 0x08, 0x00, 0x00, 0x48, 0x8B, 0xCA, 0x48, 0x81, 0xC1, 0x19, 0x49,
        0xD0, 0x88, 0x48, 0x29, 0xC1, 0xC0, 0xC1, 0x41, 0x48, 0x81, 0xF1, 0x47, 0xF8, 0x6F, 0x7C,
        0xC0, 0xC1, 0x42, 0x48, 0x8B, 0xC1, 0xC3,
    ];

    #[test]
    fn decodes_the_complete_current_keyed_routine_through_its_return() {
        let mut captured = CURRENT_KEYED_XE_ROUTINE.to_vec();
        captured.extend_from_slice(&[0xCC; 27]);

        let extent = decoded_xe_routine_extent(0x0000_7FF4_F05E_0B91, &captured).unwrap();

        assert_eq!(extent, CURRENT_KEYED_XE_ROUTINE.len());
    }

    #[test]
    fn rejects_a_truncated_xe_routine_without_a_bounded_return() {
        let error =
            decoded_xe_routine_extent(0x0000_7FF4_F05E_0B91, &CURRENT_KEYED_XE_ROUTINE[..35])
                .unwrap_err();

        assert!(error.to_string().contains("invalid or truncated"));
    }

    #[test]
    fn prepares_reference_style_rip_relative_stub() {
        let function = 0x0000_7FF4_7F0D_0DE1;
        let displacement = -0x1234i32;
        let mut bytes = vec![0xCC; 50];
        bytes[..3].copy_from_slice(&[0x48, 0x8D, 0x05]);
        bytes[3..7].copy_from_slice(&displacement.to_le_bytes());
        bytes[7..10].copy_from_slice(&[0x48, 0x8B, 0xCA]);

        let (key, patched) = prepare_tsl_rip_relative_shellcode(function, bytes).unwrap();

        assert_eq!(key, function + 7 - 0x1234);
        assert_eq!(&patched[..2], &[0x48, 0xB8]);
        assert_eq!(&patched[2..10], &key.to_le_bytes());
    }

    #[test]
    fn rejects_a_different_decrypt_prologue_without_guessing() {
        let error =
            prepare_tsl_rip_relative_shellcode(0x0000_7FF4_0000_0000, vec![0x90; 50]).unwrap_err();
        assert!(error.to_string().contains("expected `48 8D 05`"));
    }

    #[test]
    fn keyed_stub_preserves_the_rdx_to_rcx_shuffle() {
        let function = 0x0000_7FF4_7F0D_0DE1;
        let mut bytes = vec![0xC3; 50];
        bytes[..3].copy_from_slice(&[0x48, 0x8D, 0x05]);
        bytes[3..7].copy_from_slice(&0x100i32.to_le_bytes());
        bytes[7..10].copy_from_slice(&[0x48, 0x8B, 0xCA]);

        let (key, patched) = prepare_tsl_keyed_shellcode(function, bytes).unwrap();

        assert_eq!(key, function + 7 + 0x100);
        assert_eq!(&patched[..2], &[0x48, 0xB8]);
        assert_eq!(&patched[2..10], &key.to_le_bytes());
        assert_eq!(&patched[10..13], &[0x48, 0x8B, 0xCA]);
        assert_eq!(patched.len(), 53);
    }

    #[test]
    fn keyed_default_storage_uses_the_keyed_call_abi() {
        let function = 0x0000_7FF4_7F0D_0DE1;
        let mut bytes = vec![0xC3; 50];
        bytes[..3].copy_from_slice(&[0x48, 0x8D, 0x05]);
        bytes[3..7].copy_from_slice(&0x100i32.to_le_bytes());
        bytes[7..10].copy_from_slice(&[0x48, 0x8B, 0xCA]);

        let (key, patched, abi) = prepare_tsl_default_shellcode(function, bytes).unwrap();

        assert_eq!(abi, DefaultXeDecryptAbi::Keyed);
        assert_eq!(key, function + 7 + 0x100);
        assert_eq!(&patched[10..13], &[0x48, 0x8B, 0xCA]);
    }
}
