use crate::decrypt::PointerDecrypt;
use crate::engine::{PropertyOffsetEncoding, Ue4Layout};
use crate::memory::MemoryReader;
use crate::objects::{ObjectInfo, ObjectSnapshot};
use crate::sdk_snapshot::{
    AggregateKind, CaptureInput, CapturedRegistries, SdkAggregate, SdkEnum, SdkFunction,
    SdkNameEntry, SdkObjectEntry, SdkPackage, SdkParam, SdkProperty, SdkProvenance, SdkSnapshot,
};
use anyhow::Context;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::fmt::Write as _;
use std::path::Path;

const CPF_CONST_PARM: u64 = 0x0000_0000_0000_0002;
const CPF_PARM: u64 = 0x0000_0000_0000_0080;
const CPF_OUT_PARM: u64 = 0x0000_0000_0000_0100;
const CPF_RETURN_PARM: u64 = 0x0000_0000_0000_0400;
const CPF_REFERENCE_PARM: u64 = 0x0000_0000_0000_0800;
const FUNC_STATIC: u32 = 0x0000_2000;
const FUNC_CONST: u32 = 0x1000_0000;

type SdkModel = SdkSnapshot;

pub struct SdkGenerator<'a, M, D>
where
    M: MemoryReader,
    D: PointerDecrypt,
{
    memory: &'a M,
    decrypt: &'a D,
    names: &'a crate::names::GNames,
    snapshot: &'a ObjectSnapshot,
    layout: &'a Ue4Layout,
    property_offset_program: Option<&'a crate::reflection_layout::DecodedPropertyOffsetProgram>,
}

impl<'a, M, D> SdkGenerator<'a, M, D>
where
    M: MemoryReader,
    D: PointerDecrypt,
{
    pub fn new(
        memory: &'a M,
        decrypt: &'a D,
        names: &'a crate::names::GNames,
        snapshot: &'a ObjectSnapshot,
        layout: &'a Ue4Layout,
    ) -> Self {
        Self {
            memory,
            decrypt,
            names,
            snapshot,
            layout,
            property_offset_program: None,
        }
    }

    pub(crate) fn with_property_offset_program(
        mut self,
        program: Option<&'a crate::reflection_layout::DecodedPropertyOffsetProgram>,
    ) -> Self {
        self.property_offset_program = program;
        self
    }

    #[cfg(test)]
    pub fn write(&self, output_dir: &Path) -> anyhow::Result<()> {
        let capture = self.capture(SdkProvenance::default())?;
        emit_snapshot(&capture.snapshot, Some(&capture.registries), output_dir)
    }

    pub fn capture(
        &self,
        provenance: SdkProvenance,
    ) -> anyhow::Result<crate::sdk_snapshot::CaptureResult> {
        let mut pipeline_stage = crate::pipeline_debug::PipelineStage::measured(
            "sdk-snapshot",
            "capture-model",
            "gobjects_slots",
            self.snapshot.entries.len() as u64,
        );
        let (model, reflection_diagnostics) = self.collect_model();
        let names = self.names.complete_entries().map_or_else(
            || {
                self.names
                    .cached_entries()
                    .into_iter()
                    .map(|(index, name)| SdkNameEntry {
                        index,
                        name,
                        status: crate::names::NameWalkStatus::Accepted,
                        detail: None,
                    })
                    .collect()
            },
            |entries| {
                entries
                    .into_iter()
                    .map(|entry| SdkNameEntry {
                        index: entry.index,
                        name: entry.name.unwrap_or_default(),
                        status: entry.status,
                        detail: entry.detail,
                    })
                    .collect()
            },
        );
        let objects = self
            .snapshot
            .entries
            .iter()
            .map(|entry| match &entry.object {
                Some(object) => SdkObjectEntry {
                    index: entry.slot,
                    address: object.addr,
                    class: self
                        .snapshot
                        .class_name(object)
                        .unwrap_or("Unknown")
                        .to_owned(),
                    full_name: self.snapshot.full_name(object),
                    status: entry.status,
                    detail: entry.detail.clone(),
                },
                None => SdkObjectEntry {
                    index: entry.slot,
                    address: 0,
                    class: String::new(),
                    full_name: String::new(),
                    status: entry.status,
                    detail: entry.detail.clone(),
                },
            })
            .collect();
        let mut capture = SdkSnapshot::capture(CaptureInput {
            provenance,
            packages: model.packages,
            bootstrap_discoveries: Vec::new(),
            runtime_discoveries: Vec::new(),
            registries: CapturedRegistries { names, objects },
        });
        capture.diagnostics.extend(reflection_diagnostics);
        tracing::debug!(
            packages = capture.snapshot.packages.len(),
            names = capture.registries.names.len(),
            objects = capture.registries.objects.len(),
            diagnostics = capture.diagnostics.len(),
            "SDK Snapshot capture model finalized"
        );
        pipeline_stage.progress(self.snapshot.entries.len() as u64);
        pipeline_stage.complete();
        Ok(capture)
    }

    fn collect_model(&self) -> (SdkModel, Vec<String>) {
        let pipeline_stage =
            crate::pipeline_debug::PipelineStage::start("sdk-snapshot", "collect-reflection-model");
        let aggregate_objects: Vec<&ObjectInfo> = self
            .snapshot
            .objects
            .iter()
            .filter(|object| {
                matches!(
                    self.snapshot.class_name(object),
                    Some("Class" | "ScriptStruct")
                )
            })
            .collect();
        let enum_objects: Vec<&ObjectInfo> = self
            .snapshot
            .objects
            .iter()
            .filter(|object| self.snapshot.class_name(object) == Some("Enum"))
            .collect();
        tracing::debug!(
            aggregate_objects = aggregate_objects.len(),
            enum_objects = enum_objects.len(),
            "SDK reflection object collection completed"
        );

        // MemoryReader implementations own their bounded I/O concurrency. Running these
        // callers in the global Rayon pool and then entering ProcessMemory's read pool
        // recursively nests cross-pool `install` calls as blocked workers steal more
        // reflection tasks, eventually exhausting every compute-worker stack.
        let aggregate_results = aggregate_objects
            .iter()
            .map(|object| (*object, self.read_aggregate(object)))
            .collect::<Vec<_>>();
        let enum_results = enum_objects
            .iter()
            .map(|object| (*object, self.read_enum(object)))
            .collect::<Vec<_>>();
        let mut diagnostics = Vec::new();
        let mut aggregates = Vec::new();
        for (object, result) in aggregate_results {
            match result {
                Ok((aggregate, mut aggregate_diagnostics)) => {
                    aggregates.push(aggregate);
                    diagnostics.append(&mut aggregate_diagnostics);
                }
                Err(error) => diagnostics.push(format!(
                    "omitted aggregate {} (GObjects slot {}): {error:#}",
                    object.name, object.index
                )),
            }
        }
        let mut enums = Vec::new();
        for (object, result) in enum_results {
            match result {
                Ok(sdk_enum) => enums.push(sdk_enum),
                Err(error) => diagnostics.push(format!(
                    "omitted enum {} (GObjects slot {}): {error:#}",
                    object.name, object.index
                )),
            }
        }
        tracing::debug!(
            aggregates = aggregates.len(),
            enums = enums.len(),
            "SDK reflection decoding completed"
        );

        let mut model = SdkModel::default();
        for aggregate in aggregates {
            let package = model.packages.entry(aggregate.package.clone()).or_default();
            match aggregate.kind {
                AggregateKind::Class => package.classes.push(aggregate),
                AggregateKind::Struct => package.structs.push(aggregate),
            }
        }
        for sdk_enum in enums {
            model
                .packages
                .entry(sdk_enum.package.clone())
                .or_default()
                .enums
                .push(sdk_enum);
        }
        for package in model.packages.values_mut() {
            order_aggregates(&mut package.classes, false);
            order_aggregates(&mut package.structs, true);
            package.enums.sort_by(|a, b| a.cpp_name.cmp(&b.cpp_name));
        }
        tracing::debug!(
            packages = model.packages.len(),
            "SDK reflection model grouping and ordering completed"
        );
        pipeline_stage.complete();
        (model, diagnostics)
    }

    fn read_aggregate(&self, object: &ObjectInfo) -> anyhow::Result<(SdkAggregate, Vec<String>)> {
        let class_name = self.snapshot.class_name(object).unwrap_or_default();
        let kind = if class_name == "Class" {
            AggregateKind::Class
        } else {
            AggregateKind::Struct
        };
        let header_size = (self.layout.ustruct_super + 8)
            .max(self.layout.ustruct_min_alignment + 4)
            .max(self.layout.ustruct_properties_size + 4) as usize;
        let header = self.memory.read_bytes(object.addr, header_size)?;
        let size = read_u32(&header, self.layout.ustruct_properties_size as usize)
            .context("read UStruct.PropertiesSize")?;
        if size == 0 || size > 0x10_0000 {
            anyhow::bail!("invalid UStruct.PropertiesSize 0x{size:X}");
        }
        let alignment = read_u32(&header, self.layout.ustruct_min_alignment as usize)
            .context("read UStruct.MinAlignment")?;
        if alignment == 0 || !alignment.is_power_of_two() || alignment > 0x1000 {
            anyhow::bail!("invalid UStruct.MinAlignment 0x{alignment:X}");
        }
        let super_addr = self.decode_optional_pointer(
            read_u64(&header, self.layout.ustruct_super as usize)
                .context("read UStruct.SuperStruct")?,
            "UStruct.SuperStruct",
        )?;
        let super_info = self.snapshot.get(super_addr);
        let super_cpp_name = super_info.map(|info| self.cpp_name_for_object(info));
        let super_size = super_info
            .and_then(|_| super_addr.checked_add(self.layout.ustruct_properties_size))
            .map(|address| {
                self.memory
                    .read_u32(address)
                    .context("read superclass UStruct.PropertiesSize")
            })
            .transpose()?
            .unwrap_or(0);
        if super_size > size {
            anyhow::bail!("superclass size 0x{super_size:X} exceeds aggregate size 0x{size:X}");
        }

        let child_addresses = self
            .collect_child_properties(object.addr)?
            .into_iter()
            .filter(|address| {
                self.snapshot
                    .get(*address)
                    .is_some_and(|info| info.outer_ptr == object.addr)
            })
            .collect::<Vec<_>>();
        let function_addresses = self
            .collect_children(object.addr)?
            .into_iter()
            .filter(|address| {
                self.snapshot
                    .get(*address)
                    .is_some_and(|info| info.outer_ptr == object.addr)
            })
            .collect::<Vec<_>>();
        let read_size = self.property_read_size();
        let child_raws = self.memory.read_batch(
            &child_addresses
                .iter()
                .map(|address| (*address, read_size))
                .collect::<Vec<_>>(),
        )?;
        let raw_by_address: HashMap<u64, Vec<u8>> =
            child_addresses.iter().copied().zip(child_raws).collect();

        let mut properties = Vec::new();
        let mut functions = Vec::new();
        let mut diagnostics = Vec::new();
        for address in child_addresses {
            let Some(info) = self.snapshot.get(address) else {
                continue;
            };
            let class_name = self.snapshot.class_name(info).unwrap_or_default();
            if class_name.contains("Property")
                && let Some(raw) = raw_by_address.get(&address)
            {
                match self.read_property(info, raw, 0) {
                    Ok(property) => match validate_property_boundary(&property, super_size, size) {
                        Ok(()) => properties.push(property),
                        Err(error) => diagnostics.push(format!(
                            "omitted property {}.{}: {error:#}",
                            object.name, info.name
                        )),
                    },
                    Err(error) => diagnostics.push(format!(
                        "omitted property {}.{}: {error:#}",
                        object.name, info.name
                    )),
                }
            }
        }
        for address in function_addresses {
            let Some(info) = self.snapshot.get(address) else {
                continue;
            };
            if self.snapshot.class_name(info) == Some("Function") {
                match self.read_function(info) {
                    Ok((function, mut function_diagnostics)) => {
                        functions.push(function);
                        diagnostics.append(&mut function_diagnostics);
                    }
                    Err(error) => diagnostics.push(format!(
                        "omitted function {}.{}: {error:#}",
                        object.name, info.name
                    )),
                }
            }
        }
        properties.sort_by_key(|property| {
            (
                property.offset,
                property.bool_mask.unwrap_or(0),
                property.name.clone(),
            )
        });
        functions.sort_by(|a, b| a.name.cmp(&b.name));

        Ok((
            SdkAggregate {
                kind,
                package: self.snapshot.package_name(object),
                name: object.name.clone(),
                cpp_name: cpp_type_name(&object.name, kind),
                super_cpp_name,
                super_size,
                size,
                alignment,
                properties,
                functions,
            },
            diagnostics,
        ))
    }

    fn collect_children(&self, owner: u64) -> anyhow::Result<Vec<u64>> {
        self.collect_linked_fields(owner, self.layout.ustruct_children, "UStruct.Children")
    }

    fn collect_child_properties(&self, owner: u64) -> anyhow::Result<Vec<u64>> {
        self.collect_linked_fields(
            owner,
            self.layout.ustruct_child_properties,
            "UStruct.ChildProperties",
        )
    }

    fn collect_linked_fields(
        &self,
        owner: u64,
        first_offset: u64,
        label: &str,
    ) -> anyhow::Result<Vec<u64>> {
        let first_address = owner
            .checked_add(first_offset)
            .with_context(|| format!("derive {label} address"))?;
        let raw_first = self
            .memory
            .read_u64(first_address)
            .with_context(|| format!("read {label}"))?;
        let mut current = self.decode_optional_pointer(raw_first, label)?;
        let mut children = Vec::new();
        let mut seen = HashSet::new();
        while current != 0 {
            if children.len() >= 16_384 {
                anyhow::bail!("{label} exceeded the 16384-node traversal bound");
            }
            if !seen.insert(current) {
                anyhow::bail!("{label} contains a cycle at 0x{current:016X}");
            }
            let info = self.snapshot.get(current).with_context(|| {
                format!("{label} points outside the captured GObjects Snapshot: 0x{current:016X}")
            })?;
            children.push(current);
            current = self.decode_optional_pointer(info.field_next, "FField.Next")?;
        }
        Ok(children)
    }

    fn property_read_size(&self) -> usize {
        let layout_size = (self.layout.uproperty_type_data_2 + 8)
            .max(self.layout.bool_field_mask + 1)
            .max(self.layout.uproperty_flags + 8)
            .max(self.layout.uproperty_offset + 4) as usize;
        self.property_offset_program.map_or(layout_size, |program| {
            layout_size.max(program.required_read_size())
        })
    }

    fn read_property(
        &self,
        info: &ObjectInfo,
        raw: &[u8],
        depth: usize,
    ) -> anyhow::Result<SdkProperty> {
        let array_dim = read_u32(raw, self.layout.uproperty_array_dim as usize)
            .context("read FProperty.ArrayDim")?;
        if array_dim == 0 || array_dim > 65_536 {
            anyhow::bail!("invalid FProperty.ArrayDim {array_dim}");
        }
        let element_size = read_u32(raw, self.layout.uproperty_element_size as usize)
            .context("read FProperty.ElementSize")?;
        if element_size == 0 || element_size > 0x10_0000 {
            anyhow::bail!("invalid FProperty.ElementSize 0x{element_size:X}");
        }
        let flags = read_u64(raw, self.layout.uproperty_flags as usize)
            .context("read FProperty.PropertyFlags")?;
        let class_name = self.snapshot.class_name(info).unwrap_or("UnknownProperty");
        let offset = property_offset_with_program(
            info.addr,
            class_name,
            raw,
            self.layout,
            self.property_offset_program,
        )?;
        let cpp_type = self.resolve_property_type(class_name, raw, depth, element_size)?;
        let bool_mask = if class_name == "BoolProperty" {
            raw.get(self.layout.bool_field_mask as usize)
                .copied()
                .or_else(|| raw.get(self.layout.bool_byte_mask as usize).copied())
                .filter(|mask| *mask != 0 && *mask != 0xFF)
        } else {
            None
        };
        Ok(SdkProperty {
            name: sanitize_identifier(&info.name),
            cpp_type,
            offset,
            element_size,
            size: element_size
                .checked_mul(array_dim)
                .context("FProperty total size overflow")?,
            array_dim,
            flags,
            bool_mask,
            normalized_type: Default::default(),
        })
    }

    fn resolve_property_type(
        &self,
        class_name: &str,
        raw: &[u8],
        depth: usize,
        element_size: u32,
    ) -> anyhow::Result<String> {
        if depth > 8 {
            anyhow::bail!("nested FProperty type depth exceeded 8");
        }
        let raw_type_ptr = read_u64(raw, self.layout.uproperty_type_data as usize)
            .context("read FProperty type reference")?;
        let raw_type_ptr_2 = read_u64(raw, self.layout.uproperty_type_data_2 as usize)
            .context("read FProperty secondary type reference")?;
        let type_ptr = || self.decode_optional_pointer(raw_type_ptr, "FProperty type reference");
        let type_ptr_2 =
            || self.decode_optional_pointer(raw_type_ptr_2, "FProperty secondary type reference");
        let referenced_name = |address| {
            self.snapshot
                .get(address)
                .map(|object| self.cpp_name_for_object(object))
        };
        let inner_type = |address: u64| -> anyhow::Result<String> {
            let inner = self.snapshot.get(address).with_context(|| {
                format!("nested FProperty points outside the GObjects Snapshot: 0x{address:016X}")
            })?;
            let inner_raw = self.memory.read_bytes(address, self.property_read_size())?;
            let inner_element_size =
                read_u32(&inner_raw, self.layout.uproperty_element_size as usize)
                    .context("read nested FProperty.ElementSize")?;
            if inner_element_size == 0 || inner_element_size > 0x10_0000 {
                anyhow::bail!("invalid nested FProperty.ElementSize 0x{inner_element_size:X}");
            }
            self.resolve_property_type(
                self.snapshot.class_name(inner).unwrap_or("UnknownProperty"),
                &inner_raw,
                depth + 1,
                inner_element_size,
            )
        };

        Ok(match class_name {
            "ByteProperty" => referenced_name(type_ptr()?).unwrap_or_else(|| "uint8_t".into()),
            "Int8Property" => "int8_t".into(),
            "Int16Property" => "int16_t".into(),
            "IntProperty" => "int32_t".into(),
            "Int64Property" => "int64_t".into(),
            "UInt16Property" => "uint16_t".into(),
            "UInt32Property" => "uint32_t".into(),
            "UInt64Property" => "uint64_t".into(),
            "FloatProperty" => "float".into(),
            "DoubleProperty" => "double".into(),
            "BoolProperty" => "bool".into(),
            "NameProperty" => "FName".into(),
            "StrProperty" => "FString".into(),
            "TextProperty" => "FText".into(),
            "ObjectProperty" => format!(
                "{}*",
                referenced_name(type_ptr()?).context("resolve object property class")?
            ),
            "EncryptedObjectProperty" => encrypted_object_cpp_type(
                &referenced_name(type_ptr()?).context("resolve encrypted object property class")?,
                element_size,
            )?,
            "WeakObjectProperty" => format!(
                "TWeakObjectPtr<{}>",
                referenced_name(type_ptr()?).context("resolve weak object property class")?
            ),
            "LazyObjectProperty" => format!(
                "TLazyObjectPtr<{}>",
                referenced_name(type_ptr()?).context("resolve lazy object property class")?
            ),
            "SoftObjectProperty" | "AssetObjectProperty" => format!(
                "TSoftObjectPtr<{}>",
                referenced_name(type_ptr()?).context("resolve soft object property class")?
            ),
            "ClassProperty" => {
                let secondary = referenced_name(type_ptr_2()?);
                let meta_class = match secondary {
                    Some(name) => name,
                    None => {
                        referenced_name(type_ptr()?).context("resolve class property meta class")?
                    }
                };
                format!("TSubclassOf<{meta_class}>")
            }
            "SoftClassProperty" | "AssetClassProperty" => {
                let secondary = referenced_name(type_ptr_2()?);
                let meta_class = match secondary {
                    Some(name) => name,
                    None => referenced_name(type_ptr()?)
                        .context("resolve soft class property meta class")?,
                };
                format!("TSoftClassPtr<{meta_class}>")
            }
            "InterfaceProperty" => format!(
                "TScriptInterface<{}>",
                referenced_name(type_ptr()?).context("resolve interface property class")?
            ),
            "StructProperty" => {
                referenced_name(type_ptr()?).context("resolve struct property type")?
            }
            "EnumProperty" => match referenced_name(type_ptr_2()?) {
                Some(name) => name,
                None => referenced_name(type_ptr()?).context("resolve enum property type")?,
            },
            "ArrayProperty" => format!("TArray<{}>", inner_type(type_ptr()?)?),
            "SetProperty" => format!("TSet<{}>", inner_type(type_ptr()?)?),
            "MapProperty" => format!(
                "TMap<{}, {}>",
                inner_type(type_ptr()?)?,
                inner_type(type_ptr_2()?)?
            ),
            "DelegateProperty" => "FScriptDelegate".into(),
            "MulticastDelegateProperty" | "MulticastInlineDelegateProperty" => {
                "FMulticastScriptDelegate".into()
            }
            "FieldPathProperty" => "FFieldPath".into(),
            _ => anyhow::bail!("unsupported reflected property class {class_name}"),
        })
    }

    fn read_function(&self, info: &ObjectInfo) -> anyhow::Result<(SdkFunction, Vec<String>)> {
        let flags = self
            .memory
            .read_u32(info.addr + self.layout.ufunction_flags)
            .context("read UFunction.FunctionFlags")?;
        let children = self
            .collect_child_properties(info.addr)?
            .into_iter()
            .filter(|address| {
                self.snapshot
                    .get(*address)
                    .is_some_and(|child| child.outer_ptr == info.addr)
            })
            .collect::<Vec<_>>();
        let raws = self.memory.read_batch(
            &children
                .iter()
                .map(|address| (*address, self.property_read_size()))
                .collect::<Vec<_>>(),
        )?;
        let mut params = Vec::new();
        let mut diagnostics = Vec::new();
        for (address, raw) in children.into_iter().zip(raws) {
            let Some(child) = self.snapshot.get(address) else {
                continue;
            };
            if !self
                .snapshot
                .class_name(child)
                .unwrap_or_default()
                .contains("Property")
            {
                continue;
            }
            match self.read_property(child, &raw, 0) {
                Ok(property) if property.flags & CPF_PARM != 0 => {
                    params.push(SdkParam { property });
                }
                Ok(_) => {}
                Err(error) => diagnostics.push(format!(
                    "omitted function parameter {}.{}: {error:#}",
                    info.name, child.name
                )),
            }
        }
        params.sort_by_key(|param| param.property.offset);
        Ok((
            SdkFunction {
                name: sanitize_identifier(&info.name),
                flags,
                params,
            },
            diagnostics,
        ))
    }

    fn read_enum(&self, object: &ObjectInfo) -> anyhow::Result<SdkEnum> {
        let array = self
            .memory
            .read_bytes(object.addr + self.layout.uenum_names, 16)?;
        let data = self.decode_optional_pointer(
            read_u64(&array, 0).context("read UEnum names data pointer")?,
            "UEnum names data pointer",
        )?;
        let count = read_u32(&array, 8).context("read UEnum names count")?;
        if count > 65_536 {
            anyhow::bail!("UEnum names count exceeds 65536: {count}");
        }
        let mut variants = Vec::new();
        if data != 0 && count > 0 {
            let raw = self.memory.read_bytes(data, count as usize * 16)?;
            for index in 0..count as usize {
                let entry_offset = index * 16;
                let name_index =
                    read_u32(&raw, entry_offset + self.layout.uenum_name_index as usize)
                        .with_context(|| format!("read UEnum name index {index}"))?
                        as i32;
                let value = read_i64(&raw, entry_offset + 8)
                    .with_context(|| format!("read UEnum value {index}"))?;
                let name = self.names.cached(name_index).with_context(|| {
                    format!("UEnum name index {name_index} is absent from the GNames cache")
                })?;
                variants.push((sanitize_identifier(enum_leaf_name(&name)), value));
            }
        }
        Ok(SdkEnum {
            package: self.snapshot.package_name(object),
            name: object.name.clone(),
            cpp_name: cpp_enum_name(&object.name),
            variants,
        })
    }

    fn cpp_name_for_object(&self, object: &ObjectInfo) -> String {
        match self.snapshot.class_name(object) {
            Some("Class") => cpp_type_name(&object.name, AggregateKind::Class),
            Some("ScriptStruct") => cpp_type_name(&object.name, AggregateKind::Struct),
            Some("Enum") => cpp_enum_name(&object.name),
            _ => sanitize_identifier(&object.name),
        }
    }

    fn decode_optional_pointer(&self, value: u64, label: &str) -> anyhow::Result<u64> {
        decode_optional_pointer_with(self.decrypt, value, label)
    }
}

fn decode_optional_pointer_with(
    decrypt: &(impl PointerDecrypt + ?Sized),
    value: u64,
    label: &str,
) -> anyhow::Result<u64> {
    if value == 0 || is_valid_pointer(value) {
        Ok(value)
    } else {
        let decoded = decrypt.decrypt_ptr(value);
        if is_valid_pointer(decoded) {
            Ok(decoded)
        } else {
            anyhow::bail!(
                "{label} XeDecrypt result is not a canonical user pointer: raw=0x{value:016X}, decoded=0x{decoded:016X}"
            )
        }
    }
}

fn encrypted_object_cpp_type(target: &str, element_size: u32) -> anyhow::Result<String> {
    match element_size {
        // Function parameter buffers use the ordinary pointer-width representation.
        8 => Ok(format!("{target}*")),
        // Reflected object members in this build use the target's 16-byte encrypted wrapper.
        16 => Ok(format!("TEncryptedObjectPtr<{target}>")),
        _ => anyhow::bail!(
            "unsupported EncryptedObjectProperty element size 0x{element_size:X} for {target}"
        ),
    }
}

pub fn emit_snapshot(
    snapshot: &SdkSnapshot,
    registries: Option<&CapturedRegistries>,
    output_dir: &Path,
) -> anyhow::Result<()> {
    let registry_artifacts = if registries.is_some() { 2 } else { 0 };
    let artifact_total = snapshot
        .packages
        .len()
        .saturating_add(2 + registry_artifacts) as u64;
    let mut pipeline_stage = crate::pipeline_debug::PipelineStage::measured(
        "sdk-snapshot",
        "artifact-generation",
        "artifacts",
        artifact_total,
    );
    tracing::debug!(
        output = %output_dir.display(),
        packages = snapshot.packages.len(),
        names = registries.map_or(0, |value| value.names.len()),
        objects = registries.map_or(0, |value| value.objects.len()),
        "C++ SDK artifact emission started"
    );
    let result = (|| -> anyhow::Result<()> {
        std::fs::create_dir_all(output_dir).context("create SDK output directory")?;
        write_model(&output_dir.join("DUMP"), snapshot)?;
        pipeline_stage.progress(snapshot.packages.len().saturating_add(2) as u64);
        if let Some(registries) = registries {
            let mut names = String::new();
            for entry in &registries.names {
                if entry.status == crate::names::NameWalkStatus::Accepted {
                    writeln!(names, "[{:06}] {}", entry.index, entry.name)?;
                }
            }
            std::fs::write(output_dir.join("NamesDump.txt"), names)?;
            pipeline_stage.progress(snapshot.packages.len().saturating_add(3) as u64);

            let mut objects = String::new();
            for entry in &registries.objects {
                if entry.status == crate::objects::ObjectWalkStatus::Accepted {
                    writeln!(
                        objects,
                        "[{:06}] <0x{:016X}> {}",
                        entry.index, entry.address, entry.full_name
                    )?;
                }
            }
            std::fs::write(output_dir.join("ObjectsDump.txt"), objects)?;
        }
        pipeline_stage.progress(artifact_total);
        tracing::debug!("C++ SDK artifact emission completed");
        Ok(())
    })();
    match result {
        Ok(()) => {
            pipeline_stage.complete();
            Ok(())
        }
        Err(error) => {
            pipeline_stage.fail(&error);
            Err(error)
        }
    }
}

fn write_model(output_dir: &Path, model: &SdkModel) -> anyhow::Result<()> {
    std::fs::create_dir_all(output_dir)?;
    for (index, (package_name, package)) in model.packages.iter().enumerate() {
        let file_stem = sanitize_file_name(package_name);
        if !package.enums.is_empty() || !package.structs.is_empty() {
            let file_name = format!("{file_stem}_struct.h");
            std::fs::write(
                output_dir.join(&file_name),
                render_struct_header(package_name, package, model),
            )?;
            tracing::debug!(
                package = package_name,
                completed = index + 1,
                total = model.packages.len(),
                file = file_name,
                "SDK struct artifact written"
            );
        }
    }
    for (index, (package_name, package)) in model.packages.iter().enumerate() {
        if package.classes.is_empty() {
            continue;
        }
        let file_stem = sanitize_file_name(package_name);
        let file_name = format!("{file_stem}_classes.h");
        std::fs::write(
            output_dir.join(&file_name),
            render_class_header(package_name, package, model),
        )?;
        tracing::debug!(
            package = package_name,
            completed = index + 1,
            total = model.packages.len(),
            file = file_name,
            "SDK class artifact written"
        );
    }
    Ok(())
}

fn render_struct_header(_package_name: &str, package: &SdkPackage, _model: &SdkModel) -> String {
    let mut output = String::new();
    for sdk_enum in &package.enums {
        render_enum(&mut output, sdk_enum);
    }
    for sdk_struct in &package.structs {
        render_aggregate(&mut output, sdk_struct);
    }
    output
}

fn render_class_header(_package_name: &str, package: &SdkPackage, _model: &SdkModel) -> String {
    let mut output = String::new();
    for class in &package.classes {
        render_aggregate(&mut output, class);
    }
    output
}

fn order_aggregates(aggregates: &mut Vec<SdkAggregate>, include_property_types: bool) {
    let local_names: BTreeSet<String> = aggregates
        .iter()
        .map(|aggregate| aggregate.cpp_name.clone())
        .collect();
    let mut pending = std::mem::take(aggregates);

    while !pending.is_empty() {
        pending.sort_by(|a, b| a.cpp_name.cmp(&b.cpp_name));
        let pending_names: BTreeSet<String> = pending
            .iter()
            .map(|aggregate| aggregate.cpp_name.clone())
            .collect();
        let mut ready = Vec::new();
        let mut blocked = Vec::new();
        for aggregate in pending {
            let mut dependencies = BTreeSet::new();
            if let Some(super_name) = aggregate.super_cpp_name.as_deref() {
                dependencies.insert(super_name);
            }
            if include_property_types {
                for property in &aggregate.properties {
                    dependencies.extend(
                        cpp_identifiers(&property.cpp_type)
                            .filter(|name| local_names.contains(*name)),
                    );
                }
            }
            dependencies.remove(aggregate.cpp_name.as_str());
            if dependencies
                .iter()
                .all(|dependency| !pending_names.contains(*dependency))
            {
                ready.push(aggregate);
            } else {
                blocked.push(aggregate);
            }
        }
        if ready.is_empty() {
            // Malformed reflection data can contain dependency cycles. Preserve
            // deterministic output and let the generated-header compile check
            // surface the cycle instead of looping forever.
            blocked.sort_by(|a, b| a.cpp_name.cmp(&b.cpp_name));
            aggregates.extend(blocked);
            break;
        }
        aggregates.extend(ready);
        pending = blocked;
    }
}

fn cpp_identifiers(value: &str) -> impl Iterator<Item = &str> {
    value
        .split(|character: char| !(character.is_ascii_alphanumeric() || character == '_'))
        .filter(|part| !part.is_empty())
}

fn render_enum(output: &mut String, sdk_enum: &SdkEnum) {
    writeln!(output, "// Enum {}.{}", sdk_enum.package, sdk_enum.name).unwrap();
    writeln!(output, "enum class {} : uint8_t {{", sdk_enum.cpp_name).unwrap();
    let mut used = HashSet::new();
    for (index, (name, value)) in sdk_enum.variants.iter().enumerate() {
        let mut unique = name.clone();
        if !used.insert(unique.clone()) {
            unique = format!("{unique}_{index}");
            used.insert(unique.clone());
        }
        writeln!(output, "\t{unique} = {value},").unwrap();
    }
    output.push_str("};\n\n");
}

fn render_aggregate(output: &mut String, aggregate: &SdkAggregate) {
    writeln!(
        output,
        "// {} {}.{}",
        if aggregate.kind == AggregateKind::Class {
            "Class"
        } else {
            "ScriptStruct"
        },
        aggregate.package,
        aggregate.name
    )
    .unwrap();
    writeln!(
        output,
        "// Size: 0x{:04X} (Inherited: 0x{:04X})",
        aggregate.size, aggregate.super_size
    )
    .unwrap();
    write!(output, "struct {}", aggregate.cpp_name).unwrap();
    if let Some(super_name) = &aggregate.super_cpp_name {
        write!(output, " : {super_name}").unwrap();
    }
    output.push_str(" {");
    render_properties(
        output,
        &aggregate.properties,
        aggregate.super_size,
        aggregate.size,
    );
    if !aggregate.functions.is_empty() {
        output.push('\n');
        for function in &aggregate.functions {
            render_function(output, function);
        }
    }
    output.push_str("\n};\n\n");
}

fn render_properties(output: &mut String, properties: &[SdkProperty], start: u32, total_size: u32) {
    let mut cursor = start.min(total_size);
    let mut bit_cursor = 0u32;
    let mut padding_index = 0usize;
    let mut used_names = HashSet::new();

    for property in properties {
        if property.offset > cursor {
            if bit_cursor > 0 {
                cursor = cursor.saturating_add(1);
                bit_cursor = 0;
            }
            if property.offset > cursor {
                write_padding(output, cursor, property.offset - cursor, padding_index);
                padding_index += 1;
                cursor = property.offset;
            }
        }

        let mut name = property.name.clone();
        if !used_names.insert(name.clone()) {
            name = format!("{}_0x{:X}", name, property.offset);
            used_names.insert(name.clone());
        }

        if let Some(mask) = property.bool_mask {
            let bit = mask.trailing_zeros().min(7);
            if property.offset < cursor.saturating_sub((bit_cursor > 0) as u32) {
                write!(
                    output,
                    "\n\t// uint8_t {name} : 1; // 0x{:04X}(0x01) overlapping bool",
                    property.offset
                )
                .unwrap();
                continue;
            }
            if bit > bit_cursor {
                write!(
                    output,
                    "\n\tchar pad_{:X}_{} : {}; // 0x{:04X}(0x01)",
                    property.offset,
                    bit_cursor,
                    bit - bit_cursor,
                    property.offset
                )
                .unwrap();
            }
            let width = mask.count_ones().max(1);
            write!(
                output,
                "\n\t{} {name} : {width}; // 0x{:04X}(0x01) mask 0x{mask:02X}",
                property.cpp_type, property.offset
            )
            .unwrap();
            bit_cursor = bit + width;
            if bit_cursor >= 8 {
                cursor = property.offset.saturating_add(1);
                bit_cursor = 0;
            } else {
                cursor = property.offset;
            }
            continue;
        }

        if bit_cursor > 0 {
            cursor = cursor.saturating_add(1);
            bit_cursor = 0;
        }
        let array = if property.array_dim > 1 {
            format!("[{}]", property.array_dim)
        } else {
            String::new()
        };
        write!(
            output,
            "\n\t{} {}{}; // 0x{:04X}(0x{:04X})",
            property.cpp_type, name, array, property.offset, property.size
        )
        .unwrap();
        cursor = cursor.max(property.offset.saturating_add(property.size.max(1)));
    }
    if bit_cursor > 0 {
        cursor = cursor.saturating_add(1);
    }
    if total_size > cursor {
        write_padding(output, cursor, total_size - cursor, padding_index);
    }
}

fn write_padding(output: &mut String, offset: u32, size: u32, _index: usize) {
    if size == 0 {
        return;
    }
    write!(
        output,
        "\n\tchar pad_{offset:X}[0x{size:X}]; // 0x{offset:04X}(0x{size:04X})"
    )
    .unwrap();
}

fn render_function(output: &mut String, function: &SdkFunction) {
    let return_property = function
        .params
        .iter()
        .find(|param| param.property.flags & CPF_RETURN_PARM != 0);
    let return_type = return_property
        .map(|param| param.property.cpp_type.as_str())
        .unwrap_or("void");
    let static_prefix = if function.flags & FUNC_STATIC != 0 {
        "static "
    } else {
        ""
    };
    write!(
        output,
        "\n\t{static_prefix}{return_type} {}(",
        function.name
    )
    .unwrap();
    let mut first = true;
    for param in &function.params {
        let property = &param.property;
        if property.flags & CPF_RETURN_PARM != 0 {
            continue;
        }
        if !first {
            output.push_str(", ");
        }
        first = false;
        if property.flags & CPF_CONST_PARM != 0 {
            output.push_str("const ");
        }
        output.push_str(&property.cpp_type);
        if property.flags & (CPF_OUT_PARM | CPF_REFERENCE_PARM) != 0
            && !property.cpp_type.ends_with('*')
        {
            output.push('&');
        }
        write!(output, " {}", property.name).unwrap();
    }
    output.push(')');
    if function.flags & FUNC_CONST != 0 {
        output.push_str(" const");
    }
    write!(
        output,
        "; // Function {} // flags 0x{:08X}",
        function.name, function.flags
    )
    .unwrap();
}

fn cpp_type_name(name: &str, kind: AggregateKind) -> String {
    let name = sanitize_identifier(name);
    match kind {
        AggregateKind::Struct if name.starts_with('F') && name.len() > 1 => name,
        AggregateKind::Struct => format!("F{name}"),
        AggregateKind::Class if starts_with_ue_prefix(&name) => name,
        AggregateKind::Class if is_actor_like(&name) => format!("A{name}"),
        AggregateKind::Class => format!("U{name}"),
    }
}

fn cpp_enum_name(name: &str) -> String {
    let name = sanitize_identifier(name);
    if name.starts_with('E') && name.len() > 1 {
        name
    } else {
        format!("E{name}")
    }
}

fn starts_with_ue_prefix(name: &str) -> bool {
    matches!(name.as_bytes(), [b'U' | b'A', next, ..] if next.is_ascii_uppercase())
}

fn is_actor_like(name: &str) -> bool {
    name.ends_with("Actor")
        || name.ends_with("Pawn")
        || name.contains("Character")
        || name.ends_with("Controller")
        || name.ends_with("Volume")
        || name.ends_with("_C")
}

fn enum_leaf_name(name: &str) -> &str {
    name.rsplit("::").next().unwrap_or(name)
}

fn sanitize_identifier(value: &str) -> String {
    let mut output = String::with_capacity(value.len().max(1));
    for (index, character) in value.chars().enumerate() {
        let valid = character == '_' || character.is_ascii_alphanumeric();
        if !valid {
            output.push('_');
        } else if index == 0 && character.is_ascii_digit() {
            output.push('_');
            output.push(character);
        } else {
            output.push(character);
        }
    }
    if output.is_empty() {
        output.push_str("Unknown");
    }
    if is_cpp_keyword(&output) {
        output.push('_');
    }
    output
}

fn sanitize_file_name(value: &str) -> String {
    sanitize_identifier(value).trim_matches('_').to_string()
}

fn is_cpp_keyword(value: &str) -> bool {
    matches!(
        value,
        "alignas"
            | "alignof"
            | "and"
            | "asm"
            | "auto"
            | "bool"
            | "break"
            | "case"
            | "catch"
            | "char"
            | "class"
            | "const"
            | "constexpr"
            | "continue"
            | "default"
            | "delete"
            | "do"
            | "double"
            | "else"
            | "enum"
            | "explicit"
            | "export"
            | "extern"
            | "false"
            | "float"
            | "for"
            | "friend"
            | "goto"
            | "if"
            | "inline"
            | "int"
            | "long"
            | "mutable"
            | "namespace"
            | "new"
            | "operator"
            | "private"
            | "protected"
            | "public"
            | "register"
            | "reinterpret_cast"
            | "return"
            | "short"
            | "signed"
            | "sizeof"
            | "static"
            | "struct"
            | "switch"
            | "template"
            | "this"
            | "throw"
            | "true"
            | "try"
            | "typedef"
            | "typename"
            | "union"
            | "unsigned"
            | "using"
            | "virtual"
            | "void"
            | "volatile"
            | "while"
    )
}

fn read_u32(raw: &[u8], offset: usize) -> Option<u32> {
    Some(u32::from_le_bytes(
        raw.get(offset..offset + 4)?.try_into().ok()?,
    ))
}

fn read_u64(raw: &[u8], offset: usize) -> Option<u64> {
    Some(u64::from_le_bytes(
        raw.get(offset..offset + 8)?.try_into().ok()?,
    ))
}

fn read_i64(raw: &[u8], offset: usize) -> Option<i64> {
    Some(i64::from_le_bytes(
        raw.get(offset..offset + 8)?.try_into().ok()?,
    ))
}

#[cfg(test)]
fn property_offset(
    property_address: u64,
    class_name: &str,
    raw: &[u8],
    layout: &Ue4Layout,
) -> anyhow::Result<u32> {
    property_offset_with_program(property_address, class_name, raw, layout, None)
}

fn property_offset_with_program(
    property_address: u64,
    class_name: &str,
    raw: &[u8],
    layout: &Ue4Layout,
    program: Option<&crate::reflection_layout::DecodedPropertyOffsetProgram>,
) -> anyhow::Result<u32> {
    let base = match layout.uproperty_offset_encoding {
        PropertyOffsetEncoding::Plain => read_u32(raw, layout.uproperty_offset as usize)
            .context("read plain FProperty offset")?,
        PropertyOffsetEncoding::AddressSelectedMixV1 => {
            decode_address_selected_property_offset(property_address, raw, layout.uproperty_offset)
                .context("decode address-selected FProperty offset")?
        }
        PropertyOffsetEncoding::AddressSelectedCodeV1 => program
            .context("current-invocation SetupOffset program was not supplied")?
            .decode(property_address, raw)
            .context("execute bounded current-invocation SetupOffset program")?,
    };
    if class_name == "BoolProperty" {
        base.checked_add(
            *raw.get(layout.bool_byte_offset as usize)
                .context("read bool byte offset")? as u32,
        )
        .context("bool property offset overflow")
    } else {
        Ok(base)
    }
}

fn validate_property_boundary(
    property: &SdkProperty,
    super_size: u32,
    aggregate_size: u32,
) -> anyhow::Result<()> {
    if property.offset < super_size {
        anyhow::bail!(
            "offset 0x{:X} is below inherited boundary 0x{super_size:X}",
            property.offset
        );
    }
    let end = property
        .offset
        .checked_add(property.size)
        .context("property end offset overflow")?;
    if end > aggregate_size {
        anyhow::bail!(
            "range 0x{:X}..0x{end:X} exceeds aggregate size 0x{aggregate_size:X}",
            property.offset
        );
    }
    Ok(())
}

fn decode_address_selected_property_offset(
    property_address: u64,
    raw: &[u8],
    storage_offset: u64,
) -> Option<u32> {
    fn byte_mix(value: u32, shift: u32, mask: u32) -> u32 {
        ((value >> shift) & 0xFF) | ((value & 0xFF) << shift) | (value & mask)
    }

    fn fold_high(value: u32, xor_key: u32) -> u32 {
        let high = (value ^ xor_key) >> 16;
        ((value as u16 as u32) ^ high) | (high << 16)
    }

    let storage = usize::try_from(storage_offset).ok()?;
    let cipher = ((*raw.get(storage + 2)? as u32) << 24)
        | ((*raw.get(storage + 4)? as u32) << 16)
        | ((*raw.get(0x50)? as u32) << 8)
        | *raw.get(storage + 3)? as u32;
    let storage_address = property_address.checked_add(storage_offset)?;
    let address_mix = storage_address ^ (storage_address >> 16);
    let selector = ((address_mix ^ (address_mix >> 8)) % 50) as u32;

    let value = match selector {
        0 => (byte_mix(cipher, 23, 0x807F_FF00) ^ 0x0000_FFFF).wrapping_sub(0x4F9C_C0CB),
        1 => (!cipher.wrapping_add(0x5A0F_8CA8)).rotate_right(11),
        2 => (!cipher).rotate_right(16) ^ u32::MAX,
        3 => cipher.wrapping_add(0x56F0_30D6) ^ 0xFFFF_0000,
        4 => (!cipher).rotate_right(12) ^ 0xB063_3F39,
        5 => {
            let mixed = byte_mix(cipher.wrapping_add(0x53D0_D504), 9, 0xFFFE_0100);
            fold_high(mixed, 0x3F3A_0000)
        }
        6 => byte_mix((!cipher).rotate_right(1), 19, 0xF807_FF00),
        7 => fold_high(cipher, 0x86CE_FFFF)
            .wrapping_sub(0x2CDB_9D25)
            .rotate_right(16),
        8 => fold_high(!cipher, 0xE208_FFFF).wrapping_mul(0x38F3_E789),
        9 => fold_high(cipher, 0xE2A0_FFFF).wrapping_add(0xBBEC_21F7),
        10 => (!cipher).wrapping_sub(0x0881_A123),
        11 => (fold_high(cipher, 0x3E72_0000) ^ 0x057A_5F8F).rotate_right(21),
        12 => cipher.wrapping_add(0x520F_DEBC),
        13 => fold_high(cipher, 0x9A44_FFFF).wrapping_mul(0xCC2B_FE9D) ^ 0x0000_FFFF,
        14 => cipher.wrapping_mul(0xBDF9_EC49) ^ 0xB063_C0BC,
        15 => fold_high(
            fold_high(cipher, 0xF616_FFFF).wrapping_mul(0xCC2B_FE9D),
            0x3F44_0000,
        ),
        16 => byte_mix(
            cipher.wrapping_mul(0x4364_AED9).rotate_left(16),
            13,
            0xFFE0_1F00,
        ),
        17 => (!fold_high(cipher, 0x51E8_0000)).rotate_right(16),
        18 => cipher
            .wrapping_mul(0x32C4_46BD)
            .rotate_right(16)
            .wrapping_mul(0xBDF9_EC49),
        19 => byte_mix(cipher.rotate_left(13), 15, 0xFF80_7F00).wrapping_add(0x4F9C_C0B8),
        20 => cipher
            .wrapping_mul(0xCC2B_FE9D)
            .rotate_right(30)
            .wrapping_add(0xB063_3F49),
        21 => byte_mix(cipher.rotate_left(2), 9, 0xFFFE_0100).rotate_right(31),
        22 => !fold_high(cipher.wrapping_mul(0x4364_AED9), 0xD67E_FFFF),
        23 => cipher.rotate_right(10).wrapping_add(0x9C7C_55AB) ^ 0x0000_FFFF,
        24 => (cipher ^ 0xC9D9_1347).wrapping_add(0x16EE_2B28) ^ 0xB063_3F4D,
        25 => fold_high(cipher.rotate_right(21) ^ 0x35A7_5405, 0x3F4E_0000),
        26 => byte_mix(
            (cipher ^ 0xCCF8_6F19).wrapping_add(0x7DC3_2CCE),
            23,
            0x807F_FF00,
        ),
        27 => cipher
            .rotate_right(1)
            .wrapping_mul(0x4364_AED9)
            .rotate_right(16),
        28 => (cipher ^ 0xD017_3514).wrapping_mul(0xF4ED_9DE5),
        29 => 0x4F9C_C0AEu32.wrapping_sub(cipher.rotate_left(16).wrapping_mul(0x0B12_621B)),
        30 => (cipher ^ 0xD337_26BD)
            .rotate_right(16)
            .wrapping_add(0xB063_3F53),
        31 => (!cipher.rotate_left(16)).rotate_right(10),
        32 => !(cipher ^ 0xD656_828F).rotate_right(16),
        33 => byte_mix(cipher.rotate_left(16), 21, 0xE01F_FF00) ^ 0x0000_FFFF,
        34 => (cipher ^ 0xD975_DE61).rotate_right(28) ^ 0xB063_3F57,
        35 => fold_high(
            byte_mix(cipher.rotate_left(16), 15, 0xFF80_7F00),
            0x3F58_0000,
        ),
        36 => byte_mix(
            fold_high(cipher.wrapping_sub(0x236A_C5CD), 0xCAF4_FFFF),
            17,
            0xFE01_FF00,
        ),
        37 => cipher
            .rotate_left(16)
            .wrapping_sub(0x3356_B5DF)
            .rotate_right(16),
        38 => fold_high(cipher.wrapping_sub(0x204B_69FB), 0xC94E_FFFF).wrapping_mul(0x32C4_46BD),
        39 => (cipher.rotate_left(16) ^ 0x65D4_487B).wrapping_add(0x4F9C_C0A4),
        40 => cipher.wrapping_add(0xE0CD_698C),
        41 => (cipher ^ 0xFEFF_B92A).rotate_right(20),
        42 => !(cipher.wrapping_add(0xE5F3_4DA9) ^ 0x0000_FFFF),
        43 => (cipher ^ 0x0000_FFFF).wrapping_mul(0x38F3_E789) ^ 0x0000_FFFF,
        44 => cipher.wrapping_add(0xE912_A97B) ^ 0xB063_C09E,
        45 => fold_high(!(cipher ^ 0x0000_FFFF), 0x3F62_0000),
        46 => byte_mix(
            byte_mix(cipher, 21, 0xE01F_FF00).rotate_left(16),
            11,
            0xFFF8_0700,
        ),
        47 => (!(cipher ^ 0x0000_FFFF)).rotate_right(16),
        48 => byte_mix(cipher, 23, 0x807F_FF00)
            .rotate_right(26)
            .wrapping_mul(0xBDF9_EC49),
        49 => byte_mix(cipher ^ 0x0000_FFFF, 21, 0xE01F_FF00).wrapping_add(0x4F9C_C09A),
        _ => unreachable!(),
    };
    Some(value)
}

fn is_valid_pointer(address: u64) -> bool {
    (0x10000..=0x7FFF_FFFF_FFFF).contains(&address)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::FakeMemory;
    use std::sync::atomic::{AtomicU64, Ordering};

    fn property(name: &str, cpp_type: &str, offset: u32, size: u32) -> SdkProperty {
        SdkProperty {
            name: name.into(),
            cpp_type: cpp_type.into(),
            offset,
            element_size: size,
            size,
            array_dim: 1,
            flags: 0,
            bool_mask: None,
            normalized_type: Default::default(),
        }
    }

    #[test]
    fn renders_byte_padding_and_bool_bit_padding() {
        let mut properties = vec![
            property("Value", "int32_t", 0x4, 4),
            SdkProperty {
                bool_mask: Some(0x01),
                ..property("Visible", "bool", 0x8, 1)
            },
            SdkProperty {
                bool_mask: Some(0x04),
                ..property("Enabled", "bool", 0x8, 1)
            },
            property("Tail", "uint32_t", 0xC, 4),
        ];
        properties.sort_by_key(|value| (value.offset, value.bool_mask.unwrap_or(0)));
        let mut output = String::new();

        render_properties(&mut output, &properties, 0, 0x10);

        assert!(output.contains("char pad_0[0x4]; // 0x0000(0x0004)"));
        assert!(output.contains("bool Visible : 1; // 0x0008(0x01)"));
        assert!(output.contains("char pad_8_1 : 1;"));
        assert!(output.contains("bool Enabled : 1; // 0x0008(0x01)"));
        assert!(output.contains("char pad_9[0x3]; // 0x0009(0x0003)"));
    }

    #[test]
    fn bool_property_offset_includes_configured_byte_offset() {
        let layout = Ue4Layout::default();
        let mut raw = vec![0u8; layout.bool_byte_offset as usize + 1];
        raw[layout.uproperty_offset as usize..layout.uproperty_offset as usize + 4]
            .copy_from_slice(&0x20u32.to_le_bytes());
        raw[layout.bool_byte_offset as usize] = 3;

        assert_eq!(
            property_offset(0, "BoolProperty", &raw, &layout).unwrap(),
            0x23
        );
        assert_eq!(
            property_offset(0, "IntProperty", &raw, &layout).unwrap(),
            0x20
        );
    }

    #[test]
    fn encrypted_property_offsets_follow_embedded_decoder() {
        let layout = Ue4Layout {
            uproperty_offset: 0x60,
            uproperty_offset_encoding: PropertyOffsetEncoding::AddressSelectedMixV1,
            ..Default::default()
        };
        let mut root_component = vec![0u8; 0x90];
        root_component[0x50] = 0xF9;
        root_component[0x60..0x68].copy_from_slice(&0x0000_00FF_FFF3_0000u64.to_le_bytes());
        let mut current_level = vec![0u8; 0x90];
        current_level[0x50] = 0xFE;
        current_level[0x60..0x68].copy_from_slice(&0x0000_007B_086E_0000u64.to_le_bytes());

        assert_eq!(
            property_offset(
                0x0000_0253_9681_7100,
                "EncryptedObjectProperty",
                &root_component,
                &layout,
            )
            .unwrap(),
            0x3C0
        );
        assert_eq!(
            property_offset(
                0x0000_0253_9747_3870,
                "EncryptedObjectProperty",
                &current_level,
                &layout,
            )
            .unwrap(),
            0x820
        );
    }

    #[test]
    fn local_properties_must_fit_after_the_inherited_boundary() {
        let inherited = property("TailReuse", "int32_t", 0xF8, 4);
        let local = property("Local", "int32_t", 0x100, 4);
        let overflowing = property("Overflowing", "int32_t", 0x110, 8);

        assert!(validate_property_boundary(&inherited, 0x100, 0x118).is_err());
        assert!(validate_property_boundary(&local, 0x100, 0x118).is_ok());
        assert!(validate_property_boundary(&overflowing, 0x100, 0x114).is_err());
    }

    #[test]
    fn noncanonical_reflection_pointer_must_pass_through_xedecrypt() {
        struct RecordingDecrypt {
            calls: AtomicU64,
            decoded: u64,
        }
        impl PointerDecrypt for RecordingDecrypt {
            fn decrypt_ptr(&self, _value: u64) -> u64 {
                self.calls.fetch_add(1, Ordering::Relaxed);
                self.decoded
            }
        }

        let decrypt = RecordingDecrypt {
            calls: AtomicU64::new(0),
            decoded: 0x0000_0249_92B0_7100,
        };

        assert_eq!(
            decode_optional_pointer_with(&decrypt, 0xF000_0000_0000_0001, "test pointer").unwrap(),
            decrypt.decoded
        );
        assert_eq!(decrypt.calls.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn encrypted_object_members_preserve_their_reflected_storage_width() {
        assert_eq!(
            encrypted_object_cpp_type("USceneComponent", 16).unwrap(),
            "TEncryptedObjectPtr<USceneComponent>"
        );
        assert_eq!(encrypted_object_cpp_type("AActor", 8).unwrap(), "AActor*");
        assert!(encrypted_object_cpp_type("UObject", 12).is_err());
    }

    #[test]
    fn aggregate_order_places_local_dependencies_before_consumers() {
        let aggregate = |kind, name: &str, super_name: Option<&str>, properties| SdkAggregate {
            kind,
            package: "Test".into(),
            name: name.into(),
            cpp_name: name.into(),
            super_cpp_name: super_name.map(str::to_owned),
            super_size: 0,
            size: 8,
            alignment: 8,
            properties,
            functions: vec![],
        };
        let mut classes = vec![
            aggregate(AggregateKind::Class, "AChild", Some("ZBase"), vec![]),
            aggregate(AggregateKind::Class, "ZBase", None, vec![]),
        ];
        let mut structs = vec![
            aggregate(
                AggregateKind::Struct,
                "FContainer",
                None,
                vec![property("Value", "FValue", 0, 8)],
            ),
            aggregate(AggregateKind::Struct, "FValue", None, vec![]),
        ];

        order_aggregates(&mut classes, false);
        order_aggregates(&mut structs, true);

        assert_eq!(
            classes
                .iter()
                .map(|aggregate| aggregate.cpp_name.as_str())
                .collect::<Vec<_>>(),
            ["ZBase", "AChild"]
        );
        assert_eq!(
            structs
                .iter()
                .map(|aggregate| aggregate.cpp_name.as_str())
                .collect::<Vec<_>>(),
            ["FValue", "FContainer"]
        );
    }

    #[test]
    fn renders_function_signature_from_parameter_flags() {
        let function = SdkFunction {
            name: "GetThing".into(),
            flags: FUNC_STATIC | FUNC_CONST,
            params: vec![
                SdkParam {
                    property: SdkProperty {
                        flags: CPF_PARM | CPF_CONST_PARM | CPF_REFERENCE_PARM,
                        ..property("Input", "FThing", 0, 8)
                    },
                },
                SdkParam {
                    property: SdkProperty {
                        flags: CPF_PARM | CPF_RETURN_PARM,
                        ..property("ReturnValue", "bool", 8, 1)
                    },
                },
            ],
        };
        let mut output = String::new();

        render_function(&mut output, &function);

        assert!(output.contains("static bool GetThing(const FThing& Input) const;"));
    }

    #[test]
    fn reference_golden_covers_declarations_inheritance_padding_bits_and_functions() {
        let vector = SdkAggregate {
            kind: AggregateKind::Struct,
            package: "Test".into(),
            name: "Vector".into(),
            cpp_name: "FVector".into(),
            super_cpp_name: None,
            super_size: 0,
            size: 0xC,
            alignment: 4,
            properties: vec![
                property("X", "float", 0, 4),
                property("Y", "float", 4, 4),
                property("Z", "float", 8, 4),
            ],
            functions: vec![],
        };
        let base = SdkAggregate {
            kind: AggregateKind::Class,
            package: "Test".into(),
            name: "Base".into(),
            cpp_name: "UBase".into(),
            super_cpp_name: None,
            super_size: 0,
            size: 4,
            alignment: 4,
            properties: vec![property("Id", "int32_t", 0, 4)],
            functions: vec![],
        };
        let mut properties = vec![
            property("Position", "FVector", 4, 0xC),
            SdkProperty {
                bool_mask: Some(0x01),
                ..property("Visible", "bool", 0x10, 1)
            },
            SdkProperty {
                bool_mask: Some(0x04),
                ..property("Enabled", "bool", 0x10, 1)
            },
            property("Tail", "uint32_t", 0x14, 4),
        ];
        properties.sort_by_key(|value| (value.offset, value.bool_mask.unwrap_or(0)));
        let child = SdkAggregate {
            kind: AggregateKind::Class,
            package: "Test".into(),
            name: "Child".into(),
            cpp_name: "UChild".into(),
            super_cpp_name: Some("UBase".into()),
            super_size: 4,
            size: 0x18,
            alignment: 4,
            properties,
            functions: vec![SdkFunction {
                name: "IsReady".into(),
                flags: FUNC_STATIC | FUNC_CONST,
                params: vec![SdkParam {
                    property: SdkProperty {
                        flags: CPF_PARM | CPF_RETURN_PARM,
                        ..property("ReturnValue", "bool", 0, 1)
                    },
                }],
            }],
        };
        let package = SdkPackage {
            classes: vec![base, child],
            structs: vec![vector],
            enums: vec![SdkEnum {
                package: "Test".into(),
                name: "Mode".into(),
                cpp_name: "EMode".into(),
                variants: vec![("Off".into(), 0), ("On".into(), 1)],
            }],
        };

        assert_eq!(
            render_struct_header("Test", &package, &SdkModel::default()),
            "// Enum Test.Mode\nenum class EMode : uint8_t {\n\tOff = 0,\n\tOn = 1,\n};\n\n// ScriptStruct Test.Vector\n// Size: 0x000C (Inherited: 0x0000)\nstruct FVector {\n\tfloat X; // 0x0000(0x0004)\n\tfloat Y; // 0x0004(0x0004)\n\tfloat Z; // 0x0008(0x0004)\n};\n\n"
        );
        assert_eq!(
            render_class_header("Test", &package, &SdkModel::default()),
            "// Class Test.Base\n// Size: 0x0004 (Inherited: 0x0000)\nstruct UBase {\n\tint32_t Id; // 0x0000(0x0004)\n};\n\n// Class Test.Child\n// Size: 0x0018 (Inherited: 0x0004)\nstruct UChild : UBase {\n\tFVector Position; // 0x0004(0x000C)\n\tbool Visible : 1; // 0x0010(0x01) mask 0x01\n\tchar pad_10_1 : 1; // 0x0010(0x01)\n\tbool Enabled : 1; // 0x0010(0x01) mask 0x04\n\tchar pad_11[0x3]; // 0x0011(0x0003)\n\tuint32_t Tail; // 0x0014(0x0004)\n\n\tstatic bool IsReady() const; // Function IsReady // flags 0x10002000\n};\n\n"
        );
    }

    #[test]
    fn model_writer_emits_reference_named_artifacts() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let output_dir = std::env::temp_dir().join(format!("dumper_sdk_model_{nanos}"));
        let mut model = SdkModel::default();
        model.packages.insert(
            "CoreUObject".into(),
            SdkPackage {
                classes: vec![SdkAggregate {
                    kind: AggregateKind::Class,
                    package: "CoreUObject".into(),
                    name: "Object".into(),
                    cpp_name: "UObject".into(),
                    super_cpp_name: None,
                    super_size: 0,
                    size: 0x28,
                    alignment: 8,
                    properties: vec![],
                    functions: vec![],
                }],
                ..SdkPackage::default()
            },
        );
        model.packages.insert(
            "Engine".into(),
            SdkPackage {
                classes: vec![SdkAggregate {
                    kind: AggregateKind::Class,
                    package: "Engine".into(),
                    name: "Actor".into(),
                    cpp_name: "AActor".into(),
                    super_cpp_name: Some("UObject".into()),
                    super_size: 0x28,
                    size: 0x30,
                    alignment: 8,
                    properties: vec![],
                    functions: vec![],
                }],
                structs: vec![SdkAggregate {
                    kind: AggregateKind::Struct,
                    package: "Engine".into(),
                    name: "Vector".into(),
                    cpp_name: "FVector".into(),
                    super_cpp_name: None,
                    super_size: 0,
                    size: 0xC,
                    alignment: 4,
                    properties: vec![property("X", "float", 0, 4)],
                    functions: vec![],
                }],
                enums: vec![SdkEnum {
                    package: "Engine".into(),
                    name: "Mode".into(),
                    cpp_name: "EMode".into(),
                    variants: vec![("One".into(), 1)],
                }],
            },
        );
        model.packages.insert(
            "TslGame".into(),
            SdkPackage {
                classes: vec![SdkAggregate {
                    kind: AggregateKind::Class,
                    package: "TslGame".into(),
                    name: "TslCharacter".into(),
                    cpp_name: "ATslCharacter".into(),
                    super_cpp_name: Some("AActor".into()),
                    super_size: 0x30,
                    size: 0x3C,
                    alignment: 8,
                    properties: vec![property("Location", "FVector", 0x30, 0xC)],
                    functions: vec![],
                }],
                ..SdkPackage::default()
            },
        );

        write_model(&output_dir, &model).expect("write SDK model");

        assert!(output_dir.join("Engine_classes.h").exists());
        assert!(output_dir.join("Engine_struct.h").exists());
        assert!(!output_dir.join("SDK_Basic.h").exists());
        assert!(!output_dir.join("SDK.hpp").exists());
        let class_header = std::fs::read_to_string(output_dir.join("Engine_classes.h")).unwrap();
        assert!(class_header.contains("// Class Engine.Actor"));
        assert!(class_header.contains("struct AActor : UObject"));
        let struct_header = std::fs::read_to_string(output_dir.join("Engine_struct.h")).unwrap();
        assert!(struct_header.contains("enum class EMode : uint8_t"));
        assert!(struct_header.contains("struct FVector"));
        let tsl_header = std::fs::read_to_string(output_dir.join("TslGame_classes.h")).unwrap();
        assert!(!tsl_header.contains("#include"));

        let _ = std::fs::remove_dir_all(output_dir);
    }

    #[test]
    fn property_type_names_follow_ue_prefixes() {
        assert_eq!(cpp_type_name("Actor", AggregateKind::Class), "AActor");
        assert_eq!(cpp_type_name("Object", AggregateKind::Class), "UObject");
        assert_eq!(cpp_type_name("Vector", AggregateKind::Struct), "FVector");
        assert_eq!(cpp_enum_name("CollisionMode"), "ECollisionMode");
    }

    #[test]
    fn generator_walks_fake_gobjects_into_package_header_and_text_dumps() {
        struct IdentityDecrypt;
        impl PointerDecrypt for IdentityDecrypt {
            fn decrypt_ptr(&self, value: u64) -> u64 {
                value
            }
        }

        fn object(addr: u64, index: i32, class_ptr: u64, name: &str, outer_ptr: u64) -> ObjectInfo {
            ObjectInfo {
                addr,
                index,
                class_ptr,
                name: name.into(),
                outer_ptr,
                field_next: 0,
            }
        }

        let layout = Ue4Layout::default();
        let decrypt = IdentityDecrypt;
        let mut memory = FakeMemory::new();
        let module_base = 0x1000_0000;
        let gnames_rva = 0x1000;
        let gnames_global = 0x0055_0000;
        let chunks = 0x0056_0000;
        memory.write_u64(module_base + gnames_rva, gnames_global);
        memory.write_u64(gnames_global + layout.gnames_chunks, chunks);
        let names = crate::names::GNames::initialize_with_layout(
            &memory,
            &decrypt,
            module_base,
            gnames_rva as u32,
            0x4000,
            &[],
            &layout,
        )
        .unwrap();

        let meta_class = 0x0051_0000;
        let int_property_class = 0x0051_1000;
        let function_class = 0x0051_1800;
        let package_class = 0x0051_2000;
        let package = 0x0052_0000;
        let actor = 0x0053_0000;
        let function = 0x0053_1000;
        let foreign_function = 0x0053_2000;
        let health_property = 0x0054_0000;
        let health_param = 0x0054_1000;
        let foreign_param = 0x0054_1800;
        let foreign_property = 0x0054_2000;
        let snapshot = ObjectSnapshot::from_objects(vec![
            object(meta_class, 0, meta_class, "Class", 0),
            object(int_property_class, 1, meta_class, "IntProperty", 0),
            object(function_class, 2, meta_class, "Function", 0),
            object(package_class, 3, meta_class, "Package", 0),
            object(package, 4, package_class, "Game", 0),
            object(actor, 5, meta_class, "TestActor", package),
            ObjectInfo {
                field_next: foreign_function,
                ..object(function, 6, function_class, "SetHealth", actor)
            },
            ObjectInfo {
                field_next: foreign_property,
                ..object(health_property, 7, int_property_class, "Health", actor)
            },
            ObjectInfo {
                field_next: foreign_param,
                ..object(health_param, 8, int_property_class, "NewHealth", function)
            },
            object(
                foreign_param,
                11,
                int_property_class,
                "ForeignParam",
                package,
            ),
            object(
                foreign_function,
                9,
                function_class,
                "ForeignFunction",
                package,
            ),
            object(
                foreign_property,
                10,
                int_property_class,
                "ForeignHealth",
                package,
            ),
        ]);

        let mut actor_raw = vec![0u8; 0x80];
        actor_raw[layout.ustruct_child_properties as usize
            ..layout.ustruct_child_properties as usize + 8]
            .copy_from_slice(&health_property.to_le_bytes());
        actor_raw[layout.ustruct_children as usize..layout.ustruct_children as usize + 8]
            .copy_from_slice(&function.to_le_bytes());
        actor_raw
            [layout.ustruct_properties_size as usize..layout.ustruct_properties_size as usize + 4]
            .copy_from_slice(&0x10u32.to_le_bytes());
        actor_raw[layout.ustruct_min_alignment as usize..layout.ustruct_min_alignment as usize + 4]
            .copy_from_slice(&4u32.to_le_bytes());
        memory.write(actor, &actor_raw);

        let mut property_raw = vec![0u8; 0x80];
        property_raw[layout.uproperty_array_dim as usize..layout.uproperty_array_dim as usize + 4]
            .copy_from_slice(&1u32.to_le_bytes());
        property_raw
            [layout.uproperty_element_size as usize..layout.uproperty_element_size as usize + 4]
            .copy_from_slice(&4u32.to_le_bytes());
        property_raw[layout.uproperty_offset as usize..layout.uproperty_offset as usize + 4]
            .copy_from_slice(&4u32.to_le_bytes());
        memory.write(health_property, &property_raw);
        memory.write(foreign_property, &property_raw);

        let mut function_raw = vec![0u8; 0xC0];
        function_raw[layout.ustruct_child_properties as usize
            ..layout.ustruct_child_properties as usize + 8]
            .copy_from_slice(&health_param.to_le_bytes());
        function_raw
            [layout.ustruct_properties_size as usize..layout.ustruct_properties_size as usize + 4]
            .copy_from_slice(&4u32.to_le_bytes());
        function_raw
            [layout.ustruct_min_alignment as usize..layout.ustruct_min_alignment as usize + 4]
            .copy_from_slice(&4u32.to_le_bytes());
        function_raw[layout.ufunction_flags as usize..layout.ufunction_flags as usize + 4]
            .copy_from_slice(&FUNC_STATIC.to_le_bytes());
        memory.write(function, &function_raw);

        let mut param_raw = property_raw.clone();
        param_raw[layout.uproperty_flags as usize..layout.uproperty_flags as usize + 8]
            .copy_from_slice(&CPF_PARM.to_le_bytes());
        param_raw[layout.uproperty_offset as usize..layout.uproperty_offset as usize + 4]
            .copy_from_slice(&0u32.to_le_bytes());
        memory.write(health_param, &param_raw);
        memory.write(foreign_param, &param_raw);

        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let output_root = std::env::temp_dir().join(format!("dumper_sdk_walk_{nanos}"));
        let one_output = output_root.join("one-worker");
        let four_output = output_root.join("four-workers");
        let one_worker = rayon::ThreadPoolBuilder::new()
            .num_threads(1)
            .build()
            .unwrap();
        let four_workers = rayon::ThreadPoolBuilder::new()
            .num_threads(4)
            .build()
            .unwrap();
        one_worker
            .install(|| {
                SdkGenerator::new(&memory, &decrypt, &names, &snapshot, &layout).write(&one_output)
            })
            .unwrap();
        four_workers
            .install(|| {
                SdkGenerator::new(&memory, &decrypt, &names, &snapshot, &layout).write(&four_output)
            })
            .unwrap();

        for relative in ["NamesDump.txt", "ObjectsDump.txt", "DUMP/Game_classes.h"] {
            assert_eq!(
                std::fs::read(one_output.join(relative)).unwrap(),
                std::fs::read(four_output.join(relative)).unwrap(),
                "artifact differs: {relative}"
            );
        }

        let header =
            std::fs::read_to_string(one_output.join("DUMP").join("Game_classes.h")).unwrap();
        assert!(header.contains("struct ATestActor"));
        assert!(header.contains("int32_t Health; // 0x0004(0x0004)"));
        assert!(header.contains("static void SetHealth(int32_t NewHealth)"));
        assert!(!header.contains("ForeignHealth"));
        assert!(!header.contains("ForeignFunction"));
        assert!(!header.contains("ForeignParam"));
        assert!(header.contains("char pad_0[0x4]; // 0x0000(0x0004)"));
        assert!(!one_output.join("DUMP").join("SDK_Basic.h").exists());
        assert!(!one_output.join("DUMP").join("SDK.hpp").exists());
        let objects_dump = std::fs::read_to_string(one_output.join("ObjectsDump.txt")).unwrap();
        assert!(objects_dump.contains("Game.TestActor"));
        assert!(one_output.join("NamesDump.txt").exists());

        let cyclic_snapshot = ObjectSnapshot::from_objects(vec![
            object(meta_class, 0, meta_class, "Class", 0),
            object(actor, 5, meta_class, "TestActor", package),
            ObjectInfo {
                field_next: health_property,
                ..object(health_property, 7, int_property_class, "Health", actor)
            },
        ]);
        let cyclic_capture =
            SdkGenerator::new(&memory, &decrypt, &names, &cyclic_snapshot, &layout)
                .capture(SdkProvenance::default())
                .unwrap();
        assert!(
            cyclic_capture
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.contains("ChildProperties contains a cycle"))
        );

        let _ = std::fs::remove_dir_all(output_root);
    }
}
