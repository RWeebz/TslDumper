use crate::decrypt::PointerDecrypt;
use crate::memory::MemoryReader;
use anyhow::Context;

pub struct GNames {
    root_pointer: u64,
    chunks: u64,
    chunk_size: u32,
    element_count: u32,
    chunk_count: u32,
    gnames_xe_keys: Vec<u32>,
    entry_header_xe_key: Option<crate::engine::GNamesXeKey>,
    safety: crate::capture_profile::CaptureSafetyPolicy,
    initialization_evidence: GNamesInitializationEvidence,
    cache: parking_lot::Mutex<std::collections::HashMap<i32, String>>,
    complete_walk: parking_lot::Mutex<Option<Vec<NameWalkEntry>>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GNamesRootTransformationEvidence {
    pub label: String,
    pub input: u64,
    pub decoded: u64,
    pub dereferenced: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GNamesDereferenceEvidence {
    pub label: String,
    pub address: u64,
    pub value: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GNamesXeDecryptEvidence {
    pub label: String,
    pub key: Option<u32>,
    pub secondary: bool,
    pub input: u64,
    pub output: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GNamesInitializationEvidence {
    pub global_address: u64,
    pub initial_global_value: u64,
    pub dereferences: Vec<GNamesDereferenceEvidence>,
    pub xe_decryptions: Vec<GNamesXeDecryptEvidence>,
    pub root_transformations: Vec<GNamesRootTransformationEvidence>,
    pub root_pointer: u64,
    pub chunks_field_offset: u64,
    pub encrypted_chunks_pointer: u64,
    pub chunks_pointer: u64,
    pub entry_header_xe_key: Option<crate::engine::GNamesXeKey>,
    pub element_count: u32,
    pub chunk_count: u32,
    pub chunk_size: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NameWalkStatus {
    Empty,
    InvalidPointer,
    InvalidMapping,
    NonResident,
    PartialRead,
    MappingChanged,
    TransportFailed,
    Unreadable,
    Undecodable,
    Accepted,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NameWalkEntry {
    pub index: i32,
    pub status: NameWalkStatus,
    pub name: Option<String>,
    pub detail: Option<String>,
}

pub fn decompose_index(index: i32, chunk_size: u32) -> (u32, u32) {
    let index = index.max(0) as u32;
    (index / chunk_size, index % chunk_size)
}

impl GNames {
    #[cfg(test)]
    pub fn initialize_from_discovery(
        memory: &impl MemoryReader,
        decrypt: &impl PointerDecrypt,
        module_base: u64,
        definition: &crate::bootstrap_discovery::DiscoveredGNames,
    ) -> anyhow::Result<Self> {
        Self::initialize_from_discovery_with_policy(
            memory,
            decrypt,
            module_base,
            definition,
            crate::capture_profile::CaptureSafetyPolicy::current(),
        )
    }

    pub fn initialize_from_discovery_with_policy(
        memory: &impl MemoryReader,
        decrypt: &impl PointerDecrypt,
        module_base: u64,
        definition: &crate::bootstrap_discovery::DiscoveredGNames,
        safety: crate::capture_profile::CaptureSafetyPolicy,
    ) -> anyhow::Result<Self> {
        let mut names = Self::initialize_with_metadata_root_chain(
            memory,
            decrypt,
            module_base,
            definition.storage_rva,
            definition.chunk_size,
            &definition.entry_xe_keys,
            definition.chunks_offset,
            definition.chunks_xe_key,
            definition.entry_header_xe_key,
            0,
            0,
            definition.root_pointer_dereferences,
            &definition.root_xe_steps,
            &definition.root_steps,
        )?;
        names.safety = safety;
        let read_count = |offset: u64,
                          xe_key: Option<crate::engine::GNamesXeKey>,
                          label: &str|
         -> anyhow::Result<(u64, u64, u64)> {
            let address = names
                .root_pointer
                .checked_add(offset)
                .with_context(|| format!("GNames {label} address overflow"))?;
            let raw = match definition.count_width {
                4 => memory.read_u32(address)? as u64,
                8 => memory.read_u64(address)?,
                width => anyhow::bail!("unsupported configured GNames count width {width}"),
            };
            let value = if let Some(xe_key) = xe_key {
                decrypt.decrypt_ptr_with_key_slot(xe_key.key as u64, raw, xe_key.secondary)
            } else if definition.counts_encrypted {
                decrypt.decrypt_ptr(raw)
            } else {
                raw
            };
            let _ =
                u32::try_from(value).with_context(|| format!("live GNames {label} exceeds u32"))?;
            Ok((address, raw, value))
        };
        let (element_count_address, raw_element_count, element_count) = read_count(
            definition.element_count_offset,
            definition.element_count_xe_key,
            "element count",
        )?;
        let (chunk_count_address, raw_chunk_count, chunk_count) = read_count(
            definition.chunk_count_offset,
            definition.chunk_count_xe_key,
            "chunk count",
        )?;
        for (label, address, raw, value, xe_key, encrypted) in [
            (
                "GNames element count",
                element_count_address,
                raw_element_count,
                element_count,
                definition.element_count_xe_key,
                definition.counts_encrypted,
            ),
            (
                "GNames chunk count",
                chunk_count_address,
                raw_chunk_count,
                chunk_count,
                definition.chunk_count_xe_key,
                definition.counts_encrypted,
            ),
        ] {
            names
                .initialization_evidence
                .dereferences
                .push(GNamesDereferenceEvidence {
                    label: format!("read encrypted {label}"),
                    address,
                    value: raw,
                });
            if let Some(xe_key) = xe_key {
                names
                    .initialization_evidence
                    .xe_decryptions
                    .push(GNamesXeDecryptEvidence {
                        label: format!("decode {label}"),
                        key: Some(xe_key.key),
                        secondary: xe_key.secondary,
                        input: raw,
                        output: value,
                    });
            } else if encrypted {
                names
                    .initialization_evidence
                    .xe_decryptions
                    .push(GNamesXeDecryptEvidence {
                        label: format!("decode {label}"),
                        key: None,
                        secondary: false,
                        input: raw,
                        output: value,
                    });
            }
        }
        let element_count = element_count as u32;
        let chunk_count = chunk_count as u32;
        safety.validate_name_count(element_count)?;
        let expected_chunks = element_count.div_ceil(definition.chunk_size);
        if chunk_count == 0 || chunk_count != expected_chunks {
            anyhow::bail!(
                "live GNames metadata is inconsistent: {element_count} elements at chunk size 0x{:X} require {expected_chunks} chunks, got {chunk_count}",
                definition.chunk_size
            );
        }
        names.element_count = element_count;
        names.chunk_count = chunk_count;
        names.initialization_evidence.element_count = element_count;
        names.initialization_evidence.chunk_count = chunk_count;
        tracing::info!(
            element_count,
            chunk_count,
            "captured bounded live GNames traversal metadata"
        );
        Ok(names)
    }

    #[cfg(test)]
    pub fn initialize_with_layout(
        memory: &impl MemoryReader,
        decrypt: &impl PointerDecrypt,
        module_base: u64,
        encrypted_global_rva: u32,
        chunk_size: u32,
        gnames_xe_keys: &[u32],
        layout: &crate::engine::Ue4Layout,
    ) -> anyhow::Result<Self> {
        Self::initialize_with_chunks_offset(
            memory,
            decrypt,
            module_base,
            encrypted_global_rva,
            chunk_size,
            gnames_xe_keys,
            layout.gnames_chunks,
        )
    }

    #[cfg(test)]
    fn initialize_with_chunks_offset(
        memory: &impl MemoryReader,
        decrypt: &impl PointerDecrypt,
        module_base: u64,
        encrypted_global_rva: u32,
        chunk_size: u32,
        gnames_xe_keys: &[u32],
        chunks_offset: u64,
    ) -> anyhow::Result<Self> {
        Self::initialize_with_metadata(
            memory,
            decrypt,
            module_base,
            encrypted_global_rva,
            chunk_size,
            gnames_xe_keys,
            chunks_offset,
            0,
            0,
        )
    }

    #[allow(clippy::too_many_arguments)]
    #[cfg(test)]
    pub fn initialize_with_metadata(
        memory: &impl MemoryReader,
        decrypt: &impl PointerDecrypt,
        module_base: u64,
        encrypted_global_rva: u32,
        chunk_size: u32,
        gnames_xe_keys: &[u32],
        chunks_offset: u64,
        element_count: u32,
        chunk_count: u32,
    ) -> anyhow::Result<Self> {
        Self::initialize_with_metadata_root_chain(
            memory,
            decrypt,
            module_base,
            encrypted_global_rva,
            chunk_size,
            gnames_xe_keys,
            chunks_offset,
            None,
            None,
            element_count,
            chunk_count,
            0,
            &[],
            &[],
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn initialize_with_metadata_root_chain(
        memory: &impl MemoryReader,
        decrypt: &impl PointerDecrypt,
        module_base: u64,
        encrypted_global_rva: u32,
        chunk_size: u32,
        gnames_xe_keys: &[u32],
        chunks_offset: u64,
        chunks_xe_key: Option<crate::engine::GNamesXeKey>,
        entry_header_xe_key: Option<crate::engine::GNamesXeKey>,
        element_count: u32,
        chunk_count: u32,
        root_pointer_dereferences: u8,
        root_xe_steps: &[crate::engine::GNamesXeStep],
        root_steps: &[crate::engine::GNamesRootStep],
    ) -> anyhow::Result<Self> {
        if chunk_size == 0 {
            anyhow::bail!("GNames chunk size cannot be zero");
        }
        if element_count > 0 {
            let expected_chunks = element_count.div_ceil(chunk_size);
            if chunk_count != expected_chunks {
                anyhow::bail!(
                    "GNames metadata is inconsistent: {element_count} elements at chunk size 0x{chunk_size:X} require {expected_chunks} chunks, got {chunk_count}"
                );
            }
        }
        let global_address = module_base
            .checked_add(encrypted_global_rva as u64)
            .context("GNames global address overflow")?;
        let encrypted_global = memory.read_u64(global_address)?;
        let mut root_transformations = Vec::new();
        let mut dereferences = vec![GNamesDereferenceEvidence {
            label: "read encrypted GNames root storage".into(),
            address: global_address,
            value: encrypted_global,
        }];
        let mut xe_decryptions = Vec::new();
        let mut decrypted_global = if root_xe_steps.is_empty() && root_steps.is_empty() {
            let decoded = decrypt.decrypt_ptr(encrypted_global);
            xe_decryptions.push(GNamesXeDecryptEvidence {
                label: "default GNames root XeDecrypt".into(),
                key: None,
                secondary: false,
                input: encrypted_global,
                output: decoded,
            });
            root_transformations.push(GNamesRootTransformationEvidence {
                label: "default XeDecrypt root transformation".into(),
                input: encrypted_global,
                decoded,
                dereferenced: None,
            });
            decoded
        } else {
            encrypted_global
        };
        for (step_index, step) in root_xe_steps.iter().enumerate() {
            let input = decrypted_global;
            let decoded = decrypt.decrypt_ptr_with_key_slot(step.key as u64, input, step.secondary);
            let dereferenced = if step.dereference_after {
                let value = memory.read_u64(decoded).with_context(|| {
                    format!(
                        "dereference keyed GNames root step {step_index} at 0x{decoded:016X} (initial global value 0x{encrypted_global:016X})"
                    )
                })?;
                dereferences.push(GNamesDereferenceEvidence {
                    label: format!("dereference keyed GNames root step {step_index}"),
                    address: decoded,
                    value,
                });
                Some(value)
            } else {
                None
            };
            xe_decryptions.push(GNamesXeDecryptEvidence {
                label: format!("keyed GNames root step {step_index}"),
                key: Some(step.key),
                secondary: step.secondary,
                input,
                output: decoded,
            });
            root_transformations.push(GNamesRootTransformationEvidence {
                label: format!(
                    "keyed root transformation step {step_index} (key 0x{:08X}, secondary={})",
                    step.key, step.secondary
                ),
                input,
                decoded,
                dereferenced,
            });
            decrypted_global = dereferenced.unwrap_or(decoded);
        }
        for (step_index, step) in root_steps.iter().enumerate() {
            let input = decrypted_global;
            let decoded = step.transform.decrypt(input);
            let dereferenced = if step.dereference_after {
                let value = memory.read_u64(decoded).with_context(|| {
                    format!(
                        "dereference GNames root transform step {step_index} at 0x{decoded:016X} (initial global value 0x{encrypted_global:016X})"
                    )
                })?;
                dereferences.push(GNamesDereferenceEvidence {
                    label: format!("dereference GNames root transform step {step_index}"),
                    address: decoded,
                    value,
                });
                Some(value)
            } else {
                None
            };
            root_transformations.push(GNamesRootTransformationEvidence {
                label: format!("root transformation step {step_index}"),
                input,
                decoded,
                dereferenced,
            });
            decrypted_global = dereferenced.unwrap_or(decoded);
        }
        for hop in 0..root_pointer_dereferences {
            let address = decrypted_global;
            let encrypted_next = memory.read_u64(address).with_context(|| {
                format!("read GNames root pointer hop {hop} at 0x{address:016X}")
            })?;
            let decoded = decrypt.decrypt_ptr(encrypted_next);
            dereferences.push(GNamesDereferenceEvidence {
                label: format!("read GNames root pointer hop {hop}"),
                address,
                value: encrypted_next,
            });
            xe_decryptions.push(GNamesXeDecryptEvidence {
                label: format!("decode GNames root pointer hop {hop}"),
                key: None,
                secondary: false,
                input: encrypted_next,
                output: decoded,
            });
            root_transformations.push(GNamesRootTransformationEvidence {
                label: format!("root pointer hop {hop}"),
                input: encrypted_next,
                decoded,
                dereferenced: Some(encrypted_next),
            });
            decrypted_global = decoded;
        }
        if !is_valid_heap_address(decrypted_global) {
            let transformation = if !root_steps.is_empty() {
                format!(
                    "root transformation step {}",
                    root_steps.len().saturating_sub(1)
                )
            } else if !root_xe_steps.is_empty() {
                format!(
                    "keyed root transformation step {}",
                    root_xe_steps.len().saturating_sub(1)
                )
            } else {
                "default XeDecrypt root transformation".to_owned()
            };
            anyhow::bail!(
                "GNames {transformation} produced a non-canonical root 0x{decrypted_global:016X} from global value 0x{encrypted_global:016X}"
            );
        }
        let encrypted_chunks = memory
            .read_u64(decrypted_global + chunks_offset)
            .with_context(|| {
                format!(
                    "read GNames chunks field at root 0x{decrypted_global:016X} + 0x{chunks_offset:X}"
                )
            })?;
        dereferences.push(GNamesDereferenceEvidence {
            label: "read encrypted GNames chunks pointer".into(),
            address: decrypted_global + chunks_offset,
            value: encrypted_chunks,
        });
        let chunks = if let Some(xe_key) = chunks_xe_key {
            decrypt.decrypt_ptr_with_key_slot(xe_key.key as u64, encrypted_chunks, xe_key.secondary)
        } else {
            decrypt.decrypt_ptr(encrypted_chunks)
        };
        xe_decryptions.push(GNamesXeDecryptEvidence {
            label: "decode GNames chunks pointer".into(),
            key: chunks_xe_key.map(|xe_key| xe_key.key),
            secondary: chunks_xe_key.is_some_and(|xe_key| xe_key.secondary),
            input: encrypted_chunks,
            output: chunks,
        });

        if !is_valid_heap_address(chunks) {
            return Err(anyhow::anyhow!(
                "GNames chunks pointer invalid: 0x{chunks:016X}"
            ));
        }
        tracing::debug!(
            gnames_global_address = format!("0x{global_address:016X}"),
            gnames_root_pointer = format!("0x{decrypted_global:016X}"),
            gnames_chunks_pointer = format!("0x{chunks:016X}"),
            gnames_chunks_offset = format!("0x{chunks_offset:X}"),
            gnames_chunk_size = format!("0x{chunk_size:X}"),
            element_count,
            chunk_count,
            "GNames runtime addresses initialized"
        );

        Ok(Self {
            root_pointer: decrypted_global,
            chunks,
            chunk_size,
            element_count,
            chunk_count,
            gnames_xe_keys: gnames_xe_keys.to_vec(),
            entry_header_xe_key,
            safety: crate::capture_profile::CaptureSafetyPolicy::current(),
            initialization_evidence: GNamesInitializationEvidence {
                global_address,
                initial_global_value: encrypted_global,
                dereferences,
                xe_decryptions,
                root_transformations,
                root_pointer: decrypted_global,
                chunks_field_offset: chunks_offset,
                encrypted_chunks_pointer: encrypted_chunks,
                chunks_pointer: chunks,
                entry_header_xe_key,
                element_count,
                chunk_count,
                chunk_size,
            },
            cache: parking_lot::Mutex::new(std::collections::HashMap::new()),
            complete_walk: parking_lot::Mutex::new(None),
        })
    }

    pub fn complete_entries(&self) -> Option<Vec<NameWalkEntry>> {
        self.complete_walk.lock().clone()
    }

    pub(crate) fn initialization_evidence(&self) -> &GNamesInitializationEvidence {
        &self.initialization_evidence
    }

    /// Walk and account for every reported GNames element in bounded windows.
    ///
    /// Each phase captures deduplicated ranges first. Decoding then consumes
    /// only immutable bytes from that phase.
    pub fn walk(
        &self,
        memory: &impl MemoryReader,
        decrypt: &impl PointerDecrypt,
        walk_batch_slots: usize,
    ) -> anyhow::Result<Vec<NameWalkEntry>> {
        use crate::memory::CapturedRanges;

        if self.complete_walk.lock().is_some() {
            anyhow::bail!("GNames has already been walked for this SDK Dump invocation");
        }
        if self.element_count == 0 || self.chunk_count == 0 {
            anyhow::bail!("complete GNames Walk requires configured element and chunk counts");
        }
        self.safety.validate_walk_batch(walk_batch_slots)?;
        let mut stage = crate::pipeline_debug::PipelineStage::measured(
            "sdk-snapshot",
            "complete-gnames-walk",
            "name_ids",
            self.element_count as u64,
        );
        let mut output = Vec::new();
        output
            .try_reserve_exact(self.element_count as usize)
            .context("reserve terminal GNames accounting records within policy")?;
        for start in (0..self.element_count).step_by(walk_batch_slots) {
            let end = self
                .element_count
                .min(start.saturating_add(walk_batch_slots as u32));
            let ids = start..end;
            let chunk_requests = ids
                .clone()
                .map(|id| {
                    let chunk = id / self.chunk_size;
                    (self.chunks + chunk as u64 * 8, 8usize)
                })
                .collect::<Vec<_>>();
            let chunk_capture = CapturedRanges::capture(memory, &chunk_requests);

            let mut pending_entries = Vec::<(i32, u64)>::new();
            let mut window = std::collections::BTreeMap::<i32, NameWalkEntry>::new();
            for id in ids.clone() {
                let index = id as i32;
                let (chunk, within) = decompose_index(index, self.chunk_size);
                if chunk >= self.chunk_count {
                    window.insert(
                        index,
                        name_walk_entry(
                            index,
                            NameWalkStatus::InvalidPointer,
                            "name ID resolves beyond recovered chunk count",
                        ),
                    );
                    continue;
                }
                let address = self.chunks + chunk as u64 * 8;
                let raw = match chunk_capture.bytes(address, 8) {
                    Ok(raw) => raw,
                    Err(_) => {
                        window.insert(index, name_read_failure(index, &chunk_capture, address, 8));
                        continue;
                    }
                };
                let raw_pointer = read_u64_prefix(raw).unwrap_or(0);
                if raw_pointer == 0 {
                    window.insert(index, empty_name_walk_entry(index));
                    continue;
                }
                let Some(chunk_pointer) = self
                    .decode_heap_pointer(decrypt, raw_pointer)
                    .filter(|pointer| is_valid_heap_address(*pointer))
                else {
                    window.insert(
                        index,
                        name_walk_entry(
                            index,
                            NameWalkStatus::InvalidPointer,
                            format!("invalid GNames chunk pointer 0x{raw_pointer:016X}"),
                        ),
                    );
                    continue;
                };
                let Some(entry_address) = chunk_pointer.checked_add(within as u64 * 8) else {
                    window.insert(
                        index,
                        name_walk_entry(
                            index,
                            NameWalkStatus::InvalidPointer,
                            "GNames entry pointer address overflow",
                        ),
                    );
                    continue;
                };
                pending_entries.push((index, entry_address));
            }

            let entry_capture = CapturedRanges::capture(
                memory,
                &pending_entries
                    .iter()
                    .map(|(_, address)| (*address, 8usize))
                    .collect::<Vec<_>>(),
            );
            let mut pending_payloads = Vec::<(i32, u64)>::new();
            for (index, address) in pending_entries {
                let raw = match entry_capture.bytes(address, 8) {
                    Ok(raw) => raw,
                    Err(_) => {
                        window.insert(index, name_read_failure(index, &entry_capture, address, 8));
                        continue;
                    }
                };
                let raw_pointer = read_u64_prefix(raw).unwrap_or(0);
                if raw_pointer == 0 {
                    window.insert(index, empty_name_walk_entry(index));
                    continue;
                }
                let Some(entry_pointer) = self
                    .decode_heap_pointer(decrypt, raw_pointer)
                    .filter(|pointer| is_valid_heap_address(*pointer))
                else {
                    window.insert(
                        index,
                        name_walk_entry(
                            index,
                            NameWalkStatus::InvalidPointer,
                            format!("invalid GNames entry pointer 0x{raw_pointer:016X}"),
                        ),
                    );
                    continue;
                };
                pending_payloads.push((index, entry_pointer));
            }

            let initial_payload_size = self.safety.max_name_payload_bytes.min(256);
            let entry_read_size = 16usize
                .checked_add(initial_payload_size)
                .context("initial GNames entry read size overflow")?;
            let payload_capture = CapturedRanges::capture(
                memory,
                &pending_payloads
                    .iter()
                    .map(|(_, address)| (*address, entry_read_size))
                    .collect::<Vec<_>>(),
            );
            let mut accepted = Vec::new();
            for (index, address) in pending_payloads {
                let bytes = match payload_capture.bytes(address, entry_read_size) {
                    Ok(bytes) => bytes,
                    Err(_) => {
                        window.insert(
                            index,
                            name_read_failure(index, &payload_capture, address, entry_read_size),
                        );
                        continue;
                    }
                };
                let Some(encrypted_header) = read_u64_prefix(bytes) else {
                    window.insert(
                        index,
                        name_walk_entry(
                            index,
                            NameWalkStatus::Undecodable,
                            "truncated GNames entry header",
                        ),
                    );
                    continue;
                };
                let wide = self.decode_entry_header(decrypt, encrypted_header) & 1 != 0;
                let payload = if name_payload_has_terminator(&bytes[16..], wide)
                    || initial_payload_size == self.safety.max_name_payload_bytes
                {
                    bytes[16..].to_vec()
                } else {
                    let string_address = match address.checked_add(16) {
                        Some(address) => address,
                        None => {
                            window.insert(
                                index,
                                name_walk_entry(
                                    index,
                                    NameWalkStatus::Undecodable,
                                    "GNames string address overflow",
                                ),
                            );
                            continue;
                        }
                    };
                    match memory.read_bytes(string_address, self.safety.max_name_payload_bytes) {
                        Ok(payload) => payload,
                        Err(error) => {
                            window.insert(
                                index,
                                name_walk_entry(
                                    index,
                                    NameWalkStatus::Unreadable,
                                    format!("extended GNames payload read failed: {error:#}"),
                                ),
                            );
                            continue;
                        }
                    }
                };
                match parse_name_bytes_checked(&payload, wide, self.safety) {
                    Ok(name) if !name.is_empty() => {
                        accepted.push((index, name.clone()));
                        window.insert(
                            index,
                            NameWalkEntry {
                                index,
                                status: NameWalkStatus::Accepted,
                                name: Some(name),
                                detail: None,
                            },
                        );
                    }
                    Ok(_) => {
                        window.insert(
                            index,
                            name_walk_entry(index, NameWalkStatus::Empty, "empty GNames string"),
                        );
                    }
                    Err(error) => {
                        window.insert(
                            index,
                            name_walk_entry(index, NameWalkStatus::Undecodable, error),
                        );
                    }
                }
            }
            self.cache.lock().extend(accepted);
            for index in ids {
                output.push(window.remove(&(index as i32)).unwrap_or_else(|| {
                    name_walk_entry(
                        index as i32,
                        NameWalkStatus::Undecodable,
                        "GNames walk did not produce an accounting record",
                    )
                }));
            }
            stage.progress(end as u64);
        }
        debug_assert_eq!(output.len(), self.element_count as usize);
        *self.complete_walk.lock() = Some(output.clone());
        stage.complete();
        Ok(output)
    }

    pub fn cached(&self, index: i32) -> Option<String> {
        self.cache.lock().get(&index).cloned()
    }

    pub fn cached_entries(&self) -> Vec<(i32, String)> {
        let mut entries: Vec<_> = self
            .cache
            .lock()
            .iter()
            .map(|(index, name)| (*index, name.clone()))
            .collect();
        entries.sort_by_key(|(index, _)| *index);
        entries
    }

    pub(crate) fn resolve(
        &self,
        memory: &impl MemoryReader,
        decrypt: &impl PointerDecrypt,
        index: i32,
    ) -> anyhow::Result<String> {
        if let Some(value) = self.cache.lock().get(&index).cloned() {
            return Ok(value);
        }
        if self.complete_walk.lock().is_some() {
            anyhow::bail!(
                "GNames ID {index} was not retained by the complete walk; refusing a second registry visit"
            );
        }

        let (block_index, entry_index) = decompose_index(index, self.chunk_size);
        let block_offset = (block_index as u64)
            .checked_mul(8)
            .ok_or_else(|| anyhow::anyhow!("GNames block offset overflow for index {index}"))?;
        let block_address = self
            .chunks
            .checked_add(block_offset)
            .ok_or_else(|| anyhow::anyhow!("GNames block address overflow for index {index}"))?;
        let raw_block_ptr = memory.read_u64(block_address)?;
        let block_ptr = self
            .decode_heap_pointer(decrypt, raw_block_ptr)
            .ok_or_else(|| {
                anyhow::anyhow!(
                    "GNames block pointer invalid for index {index}: 0x{raw_block_ptr:016X}"
                )
            })?;
        if !is_valid_heap_address(block_ptr) {
            return Err(anyhow::anyhow!(
                "GNames block pointer invalid for index {index}: 0x{block_ptr:016X}"
            ));
        }

        let entry_offset = (entry_index as u64)
            .checked_mul(8)
            .ok_or_else(|| anyhow::anyhow!("GNames entry offset overflow for index {index}"))?;
        let entry_address = block_ptr
            .checked_add(entry_offset)
            .ok_or_else(|| anyhow::anyhow!("GNames entry address overflow for index {index}"))?;
        let raw_entry_ptr = memory.read_u64(entry_address)?;
        let entry_ptr = self
            .decode_heap_pointer(decrypt, raw_entry_ptr)
            .ok_or_else(|| {
                anyhow::anyhow!(
                    "GNames entry pointer invalid for index {index}: 0x{raw_entry_ptr:016X}"
                )
            })?;
        if !is_valid_heap_address(entry_ptr) {
            return Err(anyhow::anyhow!(
                "GNames entry pointer invalid for index {index}: 0x{entry_ptr:016X}"
            ));
        }

        let encrypted_header = memory.read_u64(entry_ptr)?;
        let header = self.decode_entry_header(decrypt, encrypted_header);
        let is_wide = header & 1 != 0;
        let string_address = entry_ptr
            .checked_add(16)
            .ok_or_else(|| anyhow::anyhow!("GNames string address overflow for index {index}"))?;
        let payload = read_name_payload_bounded(memory, string_address, is_wide, self.safety)?;
        let value =
            parse_name_bytes_checked(&payload, is_wide, self.safety).map_err(anyhow::Error::msg)?;

        self.cache.lock().insert(index, value.clone());
        Ok(value)
    }

    fn decode_heap_pointer(&self, decrypt: &impl PointerDecrypt, value: u64) -> Option<u64> {
        if is_valid_heap_address(value) {
            return Some(value);
        }

        self.gnames_xe_keys
            .iter()
            .map(|&key| decrypt.decrypt_ptr_with_key(key as u64, value))
            .find(|&decoded| is_valid_heap_address(decoded))
    }

    fn decode_entry_header(&self, decrypt: &impl PointerDecrypt, value: u64) -> u64 {
        self.entry_header_xe_key.map_or_else(
            || decrypt.decrypt_ptr(value),
            |xe_key| decrypt.decrypt_ptr_with_key_slot(xe_key.key as u64, value, xe_key.secondary),
        )
    }
}

fn name_read_failure(
    index: i32,
    capture: &crate::memory::CapturedRanges,
    address: u64,
    size: usize,
) -> NameWalkEntry {
    use crate::memory::MemoryReadOutcome;

    let Some(read) = capture.get(address, size) else {
        return name_walk_entry(
            index,
            NameWalkStatus::Unreadable,
            format!("GNames read at 0x{address:016X}+0x{size:X} was not captured"),
        );
    };
    let status = match read.result.outcome {
        MemoryReadOutcome::NonResident => NameWalkStatus::NonResident,
        MemoryReadOutcome::Invalid => NameWalkStatus::InvalidMapping,
        MemoryReadOutcome::Partial => NameWalkStatus::PartialRead,
        MemoryReadOutcome::MappingChanged => NameWalkStatus::MappingChanged,
        MemoryReadOutcome::TransportFailed => NameWalkStatus::TransportFailed,
        MemoryReadOutcome::Success
        | MemoryReadOutcome::PageTableReadFailed
        | MemoryReadOutcome::ProcessUnavailable
        | MemoryReadOutcome::Failed => NameWalkStatus::Unreadable,
    };
    name_walk_entry(index, status, read.result.diagnostic())
}

fn read_u64_prefix(bytes: &[u8]) -> Option<u64> {
    Some(u64::from_le_bytes(bytes.get(..8)?.try_into().ok()?))
}

fn parse_name_bytes_checked(
    bytes: &[u8],
    wide: bool,
    safety: crate::capture_profile::CaptureSafetyPolicy,
) -> Result<String, String> {
    safety
        .validate_name_payload_bytes(bytes.len())
        .map_err(|error| format!("{error:#}"))?;
    if wide && !bytes.len().is_multiple_of(2) {
        return Err("odd-sized UTF-16 GNames payload".into());
    }
    if wide {
        let units = bytes
            .chunks_exact(2)
            .map(|chunk| u16::from_le_bytes([chunk[0], chunk[1]]))
            .take_while(|value| *value != 0)
            .collect::<Vec<_>>();
        String::from_utf16(&units).map_err(|error| format!("invalid UTF-16 GNames entry: {error}"))
    } else {
        let end = bytes
            .iter()
            .position(|byte| *byte == 0)
            .unwrap_or(bytes.len());
        std::str::from_utf8(&bytes[..end])
            .map(str::to_owned)
            .map_err(|error| format!("invalid UTF-8 GNames entry: {error}"))
    }
}

fn name_payload_has_terminator(bytes: &[u8], wide: bool) -> bool {
    if wide {
        bytes
            .chunks_exact(2)
            .any(|chunk| u16::from_le_bytes([chunk[0], chunk[1]]) == 0)
    } else {
        bytes.contains(&0)
    }
}

fn read_name_payload_bounded(
    memory: &impl MemoryReader,
    address: u64,
    wide: bool,
    safety: crate::capture_profile::CaptureSafetyPolicy,
) -> anyhow::Result<Vec<u8>> {
    let initial_size = safety.max_name_payload_bytes.min(256);
    let initial = memory.read_bytes(address, initial_size)?;
    if initial_size == safety.max_name_payload_bytes || name_payload_has_terminator(&initial, wide)
    {
        return Ok(initial);
    }
    memory
        .read_bytes(address, safety.max_name_payload_bytes)
        .context("extend unterminated GNames payload to the capture safety limit")
}

fn name_walk_entry(index: i32, status: NameWalkStatus, detail: impl Into<String>) -> NameWalkEntry {
    NameWalkEntry {
        index,
        status,
        name: None,
        detail: Some(detail.into()),
    }
}

fn empty_name_walk_entry(index: i32) -> NameWalkEntry {
    NameWalkEntry {
        index,
        status: NameWalkStatus::Empty,
        name: None,
        detail: None,
    }
}

fn is_valid_heap_address(addr: u64) -> bool {
    (0x10000..=0x7FFFFFFFFFFF).contains(&addr)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::FakeMemory;

    #[test]
    fn name_parser_accepts_the_policy_limit_and_rejects_one_byte_over() {
        let policy = crate::capture_profile::CaptureSafetyPolicy::current();
        let at_limit = vec![b'A'; policy.max_name_payload_bytes];
        let over_limit = vec![b'A'; policy.max_name_payload_bytes + 1];

        assert_eq!(
            parse_name_bytes_checked(&at_limit, false, policy)
                .unwrap()
                .len(),
            1_024
        );
        assert!(parse_name_bytes_checked(&over_limit, false, policy).is_err());
    }

    #[test]
    fn complete_walk_extends_to_a_1024_byte_name_without_truncation() {
        let mut memory = FakeMemory::new();
        let module_base = 0x1000_0000;
        let root = 0x5000_0000;
        let chunks = 0x5000_1000;
        let block = 0x5000_2000;
        let entry = 0x5000_3000;
        memory.write_u64(module_base + 0x2000, root);
        memory.write_u64(root + 0x10, chunks);
        memory.write_u64(chunks, block);
        memory.write_u64(block, entry);
        let mut payload = vec![0u8; 16 + 1_024];
        payload[16..].fill(b'A');
        memory.write(entry, &payload);
        let names = GNames::initialize_with_metadata(
            &memory,
            &IdentityDecrypt,
            module_base,
            0x2000,
            4,
            &[],
            0x10,
            1,
            1,
        )
        .unwrap();

        let entries = names.walk(&memory, &IdentityDecrypt, 1).unwrap();

        assert_eq!(entries[0].status, NameWalkStatus::Accepted);
        assert_eq!(entries[0].name.as_ref().unwrap().len(), 1_024);
    }

    struct IdentityDecrypt;

    impl PointerDecrypt for IdentityDecrypt {
        fn decrypt_ptr(&self, value: u64) -> u64 {
            value
        }
    }

    struct KeyedDecrypt;

    impl PointerDecrypt for KeyedDecrypt {
        fn decrypt_ptr(&self, value: u64) -> u64 {
            value
        }

        fn decrypt_ptr_with_key(&self, key: u64, value: u64) -> u64 {
            match (key, value) {
                (0x1111_2222, 0x9000_0000_0000_0001) => 0x5000_4000,
                (0x3333_4444, 0x9000_0000_0000_0002) => 0x5000_5000,
                _ => value,
            }
        }
    }

    struct CurrentBuildDecrypt;

    impl PointerDecrypt for CurrentBuildDecrypt {
        fn decrypt_ptr(&self, value: u64) -> u64 {
            value
        }

        fn decrypt_ptr_with_key_slot(&self, key: u64, value: u64, secondary: bool) -> u64 {
            assert!(!secondary);
            match (key as u32, value) {
                (0x483E_C435, 0x9000_0000_0000_0001) => 0x5000_0000,
                (0x483E_C4AC, 0x9000_0000_0000_0002) => 1,
                (0x483E_C5F1, 0x9000_0000_0000_0003) => 1,
                (0x483E_C41B, 0x9000_0000_0000_0004) => 0x5000_1000,
                (0x483E_C44D, 0x9000_0000_0000_0005) => 0,
                _ => value,
            }
        }
    }

    #[test]
    fn current_build_definition_decodes_the_verified_root_metadata_and_entry_header() {
        let module_base = 0x1000_0000;
        let root = 0x5000_0000;
        let chunks = 0x5000_1000;
        let block = 0x5000_2000;
        let entry = 0x5000_3000;
        let definition = crate::engine::current_engine().gnames;
        let definition =
            crate::bootstrap_discovery::test_discovered_gnames(definition, 0x1293_7030);
        assert_eq!(definition.chunks_offset, 0x10);
        assert_eq!(definition.chunk_size, 0x3F30);

        let mut memory = FakeMemory::new();
        memory.write_u64(module_base + 0x1293_7030, 0x9000_0000_0000_0001);
        memory.write_u64(root, 0x9000_0000_0000_0002);
        memory.write_u64(root + 8, 0x9000_0000_0000_0003);
        memory.write_u64(root + 0x10, 0x9000_0000_0000_0004);
        memory.write_u64(chunks, block);
        memory.write_u64(block, entry);
        let mut payload = vec![0u8; 16 + 512];
        payload[..8].copy_from_slice(&0x9000_0000_0000_0005u64.to_le_bytes());
        payload[16..20].copy_from_slice(b"None");
        memory.write(entry, &payload);

        let names = GNames::initialize_from_discovery(
            &memory,
            &CurrentBuildDecrypt,
            module_base,
            &definition,
        )
        .unwrap();
        let entries = names.walk(&memory, &CurrentBuildDecrypt, 16).unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].status, NameWalkStatus::Accepted);
        assert_eq!(entries[0].name.as_deref(), Some("None"));
    }

    #[test]
    fn decomposes_gnames_index_into_block_and_entry() {
        assert_eq!(decompose_index(0, 0x3E20), (0, 0));
        assert_eq!(decompose_index(0x3E20, 0x3E20), (1, 0));
        assert_eq!(decompose_index(0x3E21, 0x3E20), (1, 1));
    }

    #[test]
    fn resolves_ascii_entry_from_initialized_gnames() {
        let mut memory = FakeMemory::new();
        let module_base = 0x1000_0000;
        let global_rva = 0x2000;
        let decrypted_global = 0x5000_2000;
        let chunks = 0x5000_3000;
        let block = 0x5000_4000;
        let entry = 0x5000_5000;

        memory.write_u64(module_base + global_rva as u64, decrypted_global);
        memory.write_u64(
            decrypted_global + crate::engine::Ue4Layout::default().gnames_chunks,
            chunks,
        );
        memory.write_u64(chunks, block);
        memory.write_u64(block, entry);
        memory.write_u64(entry, 0);
        let mut name_bytes = [0u8; 256];
        name_bytes[..4].copy_from_slice(b"None");
        memory.write(entry + 16, &name_bytes);

        let names = GNames::initialize_with_layout(
            &memory,
            &IdentityDecrypt,
            module_base,
            global_rva,
            0x3E20,
            &[],
            &crate::engine::Ue4Layout::default(),
        )
        .expect("names initialize");

        assert_eq!(names.resolve(&memory, &IdentityDecrypt, 0).unwrap(), "None");
    }

    #[test]
    fn initializes_from_gnames_global_and_pointer_read_offset() {
        let mut memory = FakeMemory::new();
        let module_base = 0x1000_0000;
        let global_rva = 0x2000;
        let decrypted_global = 0x5000_2000;
        let chunks = 0x5000_3000;
        let block = 0x5000_4000;
        let entry = 0x5000_5000;

        memory.write_u64(module_base + global_rva as u64, decrypted_global);
        memory.write_u64(decrypted_global + 0x10, chunks);
        memory.write_u64(chunks, block);
        memory.write_u64(block, entry);
        memory.write_u64(entry, 0);
        let mut name_bytes = [0u8; 256];
        name_bytes[..4].copy_from_slice(b"None");
        memory.write(entry + 16, &name_bytes);

        let names = GNames::initialize_with_layout(
            &memory,
            &IdentityDecrypt,
            module_base,
            global_rva,
            0x3E4C,
            &[],
            &crate::engine::Ue4Layout::default(),
        )
        .expect("names initialize from runtime layout");

        assert_eq!(names.resolve(&memory, &IdentityDecrypt, 0).unwrap(), "None");
    }

    #[test]
    fn resolves_ascii_entry_with_keyed_gnames_pointers() {
        let mut memory = FakeMemory::new();
        let module_base = 0x1000_0000;
        let global_rva = 0x2000;
        let decrypted_global = 0x5000_2000;
        let chunks = 0x5000_3000;
        let encoded_block = 0x9000_0000_0000_0001;
        let block = 0x5000_4000;
        let encoded_entry = 0x9000_0000_0000_0002;
        let entry = 0x5000_5000;

        memory.write_u64(module_base + global_rva as u64, decrypted_global);
        memory.write_u64(
            decrypted_global + crate::engine::Ue4Layout::default().gnames_chunks,
            chunks,
        );
        memory.write_u64(chunks, encoded_block);
        memory.write_u64(block, encoded_entry);
        memory.write_u64(entry, 0);
        let mut name_bytes = [0u8; 256];
        name_bytes[..4].copy_from_slice(b"None");
        memory.write(entry + 16, &name_bytes);

        let names = GNames::initialize_with_layout(
            &memory,
            &KeyedDecrypt,
            module_base,
            global_rva,
            0x3E4C,
            &[0x1111_2222, 0x3333_4444],
            &crate::engine::Ue4Layout::default(),
        )
        .expect("names initialize");

        assert_eq!(names.resolve(&memory, &KeyedDecrypt, 0).unwrap(), "None");
    }

    #[test]
    fn resolve_returns_error_when_entry_pointer_address_overflows() {
        let mut memory = FakeMemory::new();
        let module_base = 0x1000_0000;
        let global_rva = 0x2000;
        let decrypted_global = 0x5000_2000;
        let chunks = 0x5000_3000;

        memory.write_u64(module_base + global_rva as u64, decrypted_global);
        memory.write_u64(
            decrypted_global + crate::engine::Ue4Layout::default().gnames_chunks,
            chunks,
        );
        memory.write_u64(chunks, u64::MAX - 3);

        let names = GNames::initialize_with_layout(
            &memory,
            &IdentityDecrypt,
            module_base,
            global_rva,
            0x3E4C,
            &[],
            &crate::engine::Ue4Layout::default(),
        )
        .expect("names initialize");

        assert!(names.resolve(&memory, &IdentityDecrypt, 1).is_err());
    }

    #[test]
    fn complete_walk_accounts_for_every_reported_name_id() {
        let mut memory = FakeMemory::new();
        let module_base = 0x1000_0000;
        let global_rva = 0x2000;
        let root = 0x5000_0000;
        let chunks = 0x5000_1000;
        let block0 = 0x5000_2000;
        let block1 = 0x5000_3000;
        let accepted = 0x5000_4000;
        let unreadable = 0x5000_5000;
        let undecodable = 0x5000_6000;
        memory.write_u64(module_base + global_rva, root);
        memory.write_u64(root + 0x10, chunks);
        memory.write_u64(chunks, block0);
        memory.write_u64(chunks + 8, block1);
        memory.write_u64(block0, accepted);
        memory.write_u64(block0 + 8, 0);
        memory.write_u64(block0 + 16, u64::MAX);
        memory.write_u64(block0 + 24, unreadable);
        memory.write_u64(block1, undecodable);
        let mut accepted_raw = vec![0u8; 16 + 512];
        accepted_raw[16..20].copy_from_slice(b"None");
        memory.write(accepted, &accepted_raw);
        let mut invalid_raw = vec![0u8; 16 + 512];
        invalid_raw[16] = 0xFF;
        memory.write(undecodable, &invalid_raw);

        let names = GNames::initialize_with_metadata(
            &memory,
            &IdentityDecrypt,
            module_base,
            global_rva as u32,
            4,
            &[],
            0x10,
            5,
            2,
        )
        .unwrap();
        let entries = names.walk(&memory, &IdentityDecrypt, 2).unwrap();

        assert_eq!(entries.len(), 5);
        assert_eq!(entries[0].status, NameWalkStatus::Accepted);
        assert_eq!(entries[0].name.as_deref(), Some("None"));
        assert_eq!(entries[1].status, NameWalkStatus::Empty);
        assert_eq!(entries[2].status, NameWalkStatus::InvalidPointer);
        assert_eq!(entries[3].status, NameWalkStatus::Unreadable);
        assert_eq!(entries[4].status, NameWalkStatus::Undecodable);
    }
}
