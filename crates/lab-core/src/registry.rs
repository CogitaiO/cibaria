//! Реестр работ и проверка описаний.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fmt;

use crate::model::{Block, Work};

/// Ошибка описания работы.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RegistryError {
    DuplicateWork(String),
    DuplicateBlock {
        work: String,
        block: String,
    },
    DuplicateField {
        work: String,
        field: String,
    },
    DuplicateOutput {
        work: String,
        block: String,
        output: String,
    },
    DuplicateNorm {
        work: String,
        block: String,
        norm: String,
    },
    CommonFieldNotManual {
        work: String,
        field: String,
    },
    UnknownCommonInput {
        work: String,
        block: String,
        field: String,
    },
    SourceNotEarlier {
        work: String,
        block: String,
        field: String,
        source: String,
    },
    UnknownSourceBlock {
        work: String,
        block: String,
        field: String,
        source: String,
    },
    UnknownSourceOutput {
        work: String,
        block: String,
        field: String,
        source_block: String,
        source_output: String,
    },
    UnknownNormOutput {
        work: String,
        block: String,
        norm: String,
        output: String,
    },
    UnknownConditionField {
        work: String,
        block: String,
        condition: String,
    },
    UnknownKeyBlock {
        work: String,
        block: String,
    },
    UnknownKeyOutput {
        work: String,
        block: String,
        output: String,
    },
    Cycle(String),
}

impl fmt::Display for RegistryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateWork(id) => write!(f, "работа «{id}» объявлена повторно"),
            Self::DuplicateBlock { work, block } => {
                write!(f, "в работе «{work}» блок «{block}» объявлен повторно")
            }
            Self::DuplicateField { work, field } => {
                write!(f, "в работе «{work}» поле «{field}» объявлено повторно")
            }
            Self::DuplicateOutput { work, block, output } => write!(
                f,
                "в работе «{work}», блоке «{block}» выход «{output}» объявлен повторно"
            ),
            Self::DuplicateNorm { work, block, norm } => write!(
                f,
                "в работе «{work}», блоке «{block}» норма «{norm}» объявлена повторно"
            ),
            Self::CommonFieldNotManual { work, field } => write!(
                f,
                "в работе «{work}» общее поле «{field}» должно быть ручным вводом"
            ),
            Self::UnknownCommonInput { work, block, field } => write!(
                f,
                "в работе «{work}», блоке «{block}» неизвестное общее поле «{field}»"
            ),
            Self::SourceNotEarlier {
                work,
                block,
                field,
                source,
            } => write!(
                f,
                "в работе «{work}» поле «{field}» блока «{block}» ссылается на не более ранний блок «{source}»"
            ),
            Self::UnknownSourceBlock {
                work,
                block,
                field,
                source,
            } => write!(
                f,
                "в работе «{work}» поле «{field}» блока «{block}» ссылается на неизвестный блок «{source}»"
            ),
            Self::UnknownSourceOutput {
                work,
                block,
                field,
                source_block,
                source_output,
            } => write!(
                f,
                "в работе «{work}» поле «{field}» блока «{block}» ссылается на неизвестный выход «{source_block}.{source_output}»"
            ),
            Self::UnknownNormOutput {
                work,
                block,
                norm,
                output,
            } => write!(
                f,
                "в работе «{work}», блоке «{block}» норма «{norm}» ссылается на неизвестный выход «{output}»"
            ),
            Self::UnknownConditionField {
                work,
                block,
                condition,
            } => write!(
                f,
                "в работе «{work}», блоке «{block}» условие ссылается на неизвестное поле «{condition}»"
            ),
            Self::UnknownKeyBlock { work, block } => {
                write!(f, "в работе «{work}» главный выход ссылается на неизвестный блок «{block}»")
            }
            Self::UnknownKeyOutput {
                work,
                block,
                output,
            } => write!(
                f,
                "в работе «{work}» главный выход ссылается на неизвестный выход «{block}.{output}»"
            ),
            Self::Cycle(work) => write!(f, "в работе «{work}» есть цикл зависимостей блоков"),
        }
    }
}

impl std::error::Error for RegistryError {}

/// Набор работ.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Registry {
    works: Vec<Work>,
}

impl Registry {
    pub fn new(works: Vec<Work>) -> Self {
        Self { works }
    }

    pub fn works(&self) -> &[Work] {
        &self.works
    }

    pub fn work(&self, id: &str) -> Option<&Work> {
        self.works.iter().find(|work| work.id == id)
    }

    pub fn validate(&self) -> Result<(), RegistryError> {
        let mut work_ids = HashSet::new();
        for work in &self.works {
            if !work_ids.insert(work.id.clone()) {
                return Err(RegistryError::DuplicateWork(work.id.clone()));
            }
            validate_work(work)?;
        }
        Ok(())
    }
}

fn validate_work(work: &Work) -> Result<(), RegistryError> {
    // Сначала циклы: иначе самоссылка выглядела бы как «источник не раньше».
    evaluation_order(work)?;

    let mut block_ids = HashSet::new();
    let mut common_ids = HashSet::new();
    let mut block_index = BTreeMap::new();

    for field in &work.common {
        if !common_ids.insert(field.id.clone()) {
            return Err(RegistryError::DuplicateField {
                work: work.id.clone(),
                field: field.id.clone(),
            });
        }
        if !field.source.is_manual() {
            return Err(RegistryError::CommonFieldNotManual {
                work: work.id.clone(),
                field: field.id.clone(),
            });
        }
    }

    for (index, block) in work.blocks.iter().enumerate() {
        if !block_ids.insert(block.id.clone()) {
            return Err(RegistryError::DuplicateBlock {
                work: work.id.clone(),
                block: block.id.clone(),
            });
        }
        block_index.insert(block.id.clone(), index);

        let mut output_ids = HashSet::new();
        for output in &block.outputs {
            if !output_ids.insert(output.id.clone()) {
                return Err(RegistryError::DuplicateOutput {
                    work: work.id.clone(),
                    block: block.id.clone(),
                    output: output.id.clone(),
                });
            }
        }

        let mut norm_ids = HashSet::new();
        for norm in &block.norms {
            if !norm_ids.insert(norm.id.clone()) {
                return Err(RegistryError::DuplicateNorm {
                    work: work.id.clone(),
                    block: block.id.clone(),
                    norm: norm.id.clone(),
                });
            }
            if !output_ids.contains(&norm.output) {
                return Err(RegistryError::UnknownNormOutput {
                    work: work.id.clone(),
                    block: block.id.clone(),
                    norm: norm.id.clone(),
                    output: norm.output.clone(),
                });
            }
        }

        let mut block_fields = HashSet::new();
        for field in &block.fields {
            if common_ids.contains(&field.id) || !block_fields.insert(field.id.clone()) {
                return Err(RegistryError::DuplicateField {
                    work: work.id.clone(),
                    field: field.id.clone(),
                });
            }
        }

        for field_id in &block.common_inputs {
            if work.common_field(field_id).is_none() {
                return Err(RegistryError::UnknownCommonInput {
                    work: work.id.clone(),
                    block: block.id.clone(),
                    field: field_id.clone(),
                });
            }
        }
    }

    // Источники и условия проверяются после сбора всех id.
    for (index, block) in work.blocks.iter().enumerate() {
        for field in &block.fields {
            if let crate::model::FieldSource::BlockOutput {
                block: source_block,
                output: source_output,
            } = &field.source
            {
                let Some(source_index) = block_index.get(source_block).copied() else {
                    return Err(RegistryError::UnknownSourceBlock {
                        work: work.id.clone(),
                        block: block.id.clone(),
                        field: field.id.clone(),
                        source: source_block.clone(),
                    });
                };
                if source_index >= index {
                    return Err(RegistryError::SourceNotEarlier {
                        work: work.id.clone(),
                        block: block.id.clone(),
                        field: field.id.clone(),
                        source: source_block.clone(),
                    });
                }
                let Some(source) = work.blocks.get(source_index) else {
                    return Err(RegistryError::UnknownSourceBlock {
                        work: work.id.clone(),
                        block: block.id.clone(),
                        field: field.id.clone(),
                        source: source_block.clone(),
                    });
                };
                if source.output(source_output).is_none() {
                    return Err(RegistryError::UnknownSourceOutput {
                        work: work.id.clone(),
                        block: block.id.clone(),
                        field: field.id.clone(),
                        source_block: source_block.clone(),
                        source_output: source_output.clone(),
                    });
                }
            }
        }
        for norm in &block.norms {
            for condition in &norm.when {
                if work.common_field(condition.field()).is_none()
                    && block.field(condition.field()).is_none()
                {
                    return Err(RegistryError::UnknownConditionField {
                        work: work.id.clone(),
                        block: block.id.clone(),
                        condition: condition.field().to_string(),
                    });
                }
            }
        }
    }

    let Some(key_block) = work.block(&work.key.block) else {
        return Err(RegistryError::UnknownKeyBlock {
            work: work.id.clone(),
            block: work.key.block.clone(),
        });
    };
    if key_block.output(&work.key.output).is_none() {
        return Err(RegistryError::UnknownKeyOutput {
            work: work.id.clone(),
            block: work.key.block.clone(),
            output: work.key.output.clone(),
        });
    }
    if let Some((block, output)) = &work.key.fallback {
        let Some(fallback_block) = work.block(block) else {
            return Err(RegistryError::UnknownKeyBlock {
                work: work.id.clone(),
                block: block.clone(),
            });
        };
        if fallback_block.output(output).is_none() {
            return Err(RegistryError::UnknownKeyOutput {
                work: work.id.clone(),
                block: block.clone(),
                output: output.clone(),
            });
        }
    }

    Ok(())
}

/// Топологический порядок блоков; при равенстве — порядок объявления.
pub fn evaluation_order(work: &Work) -> Result<Vec<usize>, RegistryError> {
    let count = work.blocks.len();
    let mut indegree = vec![0usize; count];
    let mut dependents: Vec<BTreeSet<usize>> = vec![BTreeSet::new(); count];

    for (index, block) in work.blocks.iter().enumerate() {
        let mut sources = BTreeSet::new();
        for field in &block.fields {
            if let crate::model::FieldSource::BlockOutput {
                block: source_block,
                ..
            } = &field.source
            {
                let Some(source_index) = work.block_index(source_block) else {
                    return Err(RegistryError::UnknownSourceBlock {
                        work: work.id.clone(),
                        block: block.id.clone(),
                        field: field.id.clone(),
                        source: source_block.clone(),
                    });
                };
                sources.insert(source_index);
            }
        }
        for source in sources {
            if source == index {
                return Err(RegistryError::Cycle(work.id.clone()));
            }
            if dependents[source].insert(index) {
                indegree[index] += 1;
            }
        }
    }

    let mut ready: BTreeSet<usize> = indegree
        .iter()
        .enumerate()
        .filter_map(|(index, degree)| (*degree == 0).then_some(index))
        .collect();
    let mut order = Vec::with_capacity(count);
    while let Some(index) = ready.iter().next().copied() {
        ready.remove(&index);
        order.push(index);
        for dependent in dependents[index].iter().copied() {
            indegree[dependent] -= 1;
            if indegree[dependent] == 0 {
                ready.insert(dependent);
            }
        }
    }
    if order.len() != count {
        return Err(RegistryError::Cycle(work.id.clone()));
    }
    Ok(order)
}

impl Work {
    pub fn block_by_code(&self, code: &str) -> Option<&Block> {
        self.blocks.iter().find(|block| block.code == code)
    }
}
