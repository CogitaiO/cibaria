use lab_core::{
    default_registry, evaluation_order, work2, Condition, FieldSource, Registry, RegistryError,
};

#[test]
fn work2_registry_is_valid() {
    assert_eq!(default_registry().validate(), Ok(()));
    assert!(default_registry().work("w2").is_some());
    assert_eq!(default_registry().work("w2").unwrap().blocks.len(), 4);
}

#[test]
fn work2_block_order_is_declaration_order() {
    let work = work2();
    let order = evaluation_order(&work).unwrap();
    let ids: Vec<_> = order
        .iter()
        .map(|index| work.blocks[*index].id.as_str())
        .collect();
    assert_eq!(ids, ["w2.1", "w2.2", "w2.3", "w2.4"]);
}

#[test]
fn duplicate_work_id_is_rejected() {
    let work = work2();
    let registry = Registry::new(vec![work.clone(), work]);
    assert!(matches!(
        registry.validate(),
        Err(RegistryError::DuplicateWork(_))
    ));
}

#[test]
fn duplicate_block_field_is_rejected() {
    let mut work = work2();
    let field = work.blocks[0].fields[0].clone();
    work.blocks[0].fields.push(field);
    let registry = Registry::new(vec![work]);
    assert!(matches!(
        registry.validate(),
        Err(RegistryError::DuplicateField { .. })
    ));
}

#[test]
fn duplicate_common_and_block_field_is_rejected() {
    let mut work = work2();
    let field = work.common[0].clone();
    work.blocks[0].fields.push(field);
    let registry = Registry::new(vec![work]);
    assert!(matches!(
        registry.validate(),
        Err(RegistryError::DuplicateField { .. })
    ));
}

#[test]
fn self_cycle_is_rejected() {
    let mut work = work2();
    work.blocks[0].fields[0].source = FieldSource::BlockOutput {
        block: "w2.1".into(),
        output: "W_mean".into(),
    };
    let registry = Registry::new(vec![work]);
    assert!(matches!(registry.validate(), Err(RegistryError::Cycle(_))));
}

#[test]
fn source_not_earlier_is_rejected() {
    let mut work = work2();
    // Убираем обратную зависимость 2.2 от 2.1, чтобы остался ациклический
    // граф с источником «вперёд».
    for field in &mut work.blocks[1].fields {
        if field.id == "W" {
            field.source = FieldSource::Manual;
        }
    }
    work.blocks[0].fields[0].source = FieldSource::BlockOutput {
        block: "w2.2".into(),
        output: "M_sv".into(),
    };
    let registry = Registry::new(vec![work]);
    assert!(matches!(
        registry.validate(),
        Err(RegistryError::SourceNotEarlier { .. })
    ));
}

#[test]
fn unknown_source_output_is_rejected() {
    let mut work = work2();
    for field in &mut work.blocks[1].fields {
        if field.id == "W" {
            field.source = FieldSource::BlockOutput {
                block: "w2.1".into(),
                output: "nope".into(),
            };
        }
    }
    let registry = Registry::new(vec![work]);
    assert!(matches!(
        registry.validate(),
        Err(RegistryError::UnknownSourceOutput { .. })
    ));
}

#[test]
fn unknown_norm_output_is_rejected() {
    let mut work = work2();
    work.blocks[0].norms[0].output = "nope".into();
    let registry = Registry::new(vec![work]);
    assert!(matches!(
        registry.validate(),
        Err(RegistryError::UnknownNormOutput { .. })
    ));
}

#[test]
fn unknown_condition_field_is_rejected() {
    let mut work = work2();
    work.blocks[0].norms[0].when = vec![Condition::choice("nope", &["x"])];
    let registry = Registry::new(vec![work]);
    assert!(matches!(
        registry.validate(),
        Err(RegistryError::UnknownConditionField { .. })
    ));
}

#[test]
fn unknown_common_input_is_rejected() {
    let mut work = work2();
    work.blocks[1].common_inputs.push("nope".into());
    let registry = Registry::new(vec![work]);
    assert!(matches!(
        registry.validate(),
        Err(RegistryError::UnknownCommonInput { .. })
    ));
}
