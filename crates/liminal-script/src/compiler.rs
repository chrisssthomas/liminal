use std::collections::BTreeSet;

use liminal_core::{
    IntegerParameterPattern, PatternTransformKind, TransformCondition, TransformInput,
    TransformNode, TransformNodeId,
};
use liminal_time::MusicalTime;

use crate::{
    lexer::{PulseScriptError, Span},
    parser::{Condition, Invocation, Pipeline, Program, Value, parse},
};

const MAX_COMPILED_NODES: usize = 64;
const MAX_EXPANSION_DEPTH: usize = 8;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompiledPulseScript {
    pub nodes: Vec<TransformNode>,
    pub definition_count: usize,
    pub instruction_count: usize,
}

pub fn compile(source: &str, first_node_id: u64) -> Result<CompiledPulseScript, PulseScriptError> {
    let program = parse(source)?;
    Compiler::new(program, first_node_id).compile()
}

struct Compiler {
    program: Program,
    next_node_id: u64,
    nodes: Vec<TransformNode>,
    instruction_count: usize,
}

impl Compiler {
    fn new(program: Program, first_node_id: u64) -> Self {
        Self {
            program,
            next_node_id: first_node_id,
            nodes: Vec::new(),
            instruction_count: 0,
        }
    }

    fn compile(mut self) -> Result<CompiledPulseScript, PulseScriptError> {
        let main = self.program.main.clone();
        self.expand_pipeline(&main, 0, &mut BTreeSet::new())?;
        if self.nodes.is_empty() {
            return Err(PulseScriptError::at(
                Span { line: 1, column: 1 },
                "main pipeline does not emit any transforms",
            ));
        }
        Ok(CompiledPulseScript {
            nodes: self.nodes,
            definition_count: self.program.definitions.len(),
            instruction_count: self.instruction_count,
        })
    }

    fn expand_pipeline(
        &mut self,
        pipeline: &Pipeline,
        depth: usize,
        active: &mut BTreeSet<String>,
    ) -> Result<(), PulseScriptError> {
        if depth > MAX_EXPANSION_DEPTH {
            return Err(PulseScriptError::at(
                pipeline
                    .first()
                    .map_or(Span { line: 1, column: 1 }, |item| item.span),
                format!("definition expansion exceeds depth {MAX_EXPANSION_DEPTH}"),
            ));
        }
        for invocation in pipeline {
            self.instruction_count = self.instruction_count.saturating_add(1);
            if invocation.name == "use" {
                let name = identifier_argument(invocation, "name")?;
                if !active.insert(name.clone()) {
                    return Err(PulseScriptError::at(
                        invocation.span,
                        format!("recursive definition `{name}` is not allowed"),
                    ));
                }
                let definition = self
                    .program
                    .definitions
                    .get(&name)
                    .cloned()
                    .ok_or_else(|| {
                        PulseScriptError::at(
                            invocation.span,
                            format!("definition `{name}` does not exist"),
                        )
                    })?;
                self.expand_pipeline(&definition, depth + 1, active)?;
                active.remove(&name);
                continue;
            }
            if self.nodes.len() >= MAX_COMPILED_NODES {
                return Err(PulseScriptError::at(
                    invocation.span,
                    format!("compiled graph exceeds {MAX_COMPILED_NODES} nodes"),
                ));
            }
            let node = compile_invocation(invocation, self.next_node_id)?;
            self.next_node_id = self.next_node_id.checked_add(1).ok_or_else(|| {
                PulseScriptError::at(invocation.span, "transform node ID space is exhausted")
            })?;
            self.nodes.push(node);
        }
        Ok(())
    }
}

fn compile_invocation(
    invocation: &Invocation,
    node_id: u64,
) -> Result<TransformNode, PulseScriptError> {
    let mut used = BTreeSet::new();
    let (kind, parameter, secondary_parameter) = match invocation.name.as_str() {
        "transpose" => {
            let semitones = parameter(invocation, "semitones", &mut used, -128, 127)?;
            (
                PatternTransformKind::Transpose {
                    semitones: convert(semitones.default, invocation.span, "semitones")?,
                },
                semitones.pattern,
                None,
            )
        }
        "reverse" => (PatternTransformKind::Reverse, None, None),
        "rotate" => {
            let numerator = integer_argument(invocation, "numerator", &mut used)?;
            let denominator = integer_argument(invocation, "denominator", &mut used)?;
            let denominator = u32::try_from(denominator).map_err(|_| {
                PulseScriptError::at(invocation.span, "rotate denominator must be positive")
            })?;
            (
                PatternTransformKind::Rotate {
                    offset: MusicalTime::new(numerator, denominator).map_err(|error| {
                        PulseScriptError::at(invocation.span, error.to_string())
                    })?,
                },
                None,
                None,
            )
        }
        "repeat" => {
            let times = parameter(invocation, "times", &mut used, 1, 32)?;
            (
                PatternTransformKind::Repeat {
                    times: convert(times.default, invocation.span, "times")?,
                },
                times.pattern,
                None,
            )
        }
        "fragment" => {
            let parts = parameter(invocation, "parts", &mut used, 1, 64)?;
            let index = parameter(invocation, "index", &mut used, 0, 63)?;
            if index.bounds().1 >= parts.bounds().0 {
                return Err(PulseScriptError::at(
                    invocation.span,
                    "fragment index must stay below every possible parts value",
                ));
            }
            (
                PatternTransformKind::Fragment {
                    parts: convert(parts.default, invocation.span, "parts")?,
                    index: convert(index.default, invocation.span, "index")?,
                },
                parts.pattern,
                index.pattern,
            )
        }
        "ratchet" => {
            let count = parameter(invocation, "count", &mut used, 1, 32)?;
            let gate = parameter(invocation, "gate", &mut used, 1, 1_000)?;
            (
                PatternTransformKind::Ratchet {
                    count: convert(count.default, invocation.span, "count")?,
                    gate_milli: convert(gate.default, invocation.span, "gate")?,
                },
                count.pattern,
                gate.pattern,
            )
        }
        "swing" => {
            let steps = parameter(invocation, "steps", &mut used, 2, 64)?;
            let amount = parameter(invocation, "amount", &mut used, 0, 1_000)?;
            (
                PatternTransformKind::Swing {
                    steps: convert(steps.default, invocation.span, "steps")?,
                    amount_milli: convert(amount.default, invocation.span, "amount")?,
                },
                steps.pattern,
                amount.pattern,
            )
        }
        "velocity_scale" => {
            let amount = parameter(invocation, "amount", &mut used, 0, 4_000)?;
            (
                PatternTransformKind::VelocityScale {
                    amount_milli: convert(amount.default, invocation.span, "amount")?,
                },
                amount.pattern,
                None,
            )
        }
        "duration_gate" => {
            let amount = parameter(invocation, "amount", &mut used, 1, 4_000)?;
            (
                PatternTransformKind::DurationGate {
                    amount_milli: convert(amount.default, invocation.span, "amount")?,
                },
                amount.pattern,
                None,
            )
        }
        "timing_nudge" => {
            let micros = parameter(
                invocation,
                "micros",
                &mut used,
                i64::from(i32::MIN),
                i64::from(i32::MAX),
            )?;
            (
                PatternTransformKind::TimingNudge {
                    offset_micros: convert(micros.default, invocation.span, "micros")?,
                },
                micros.pattern,
                None,
            )
        }
        "scale_quantize" => {
            let root = parameter(invocation, "root", &mut used, 0, 11)?;
            let mask = parameter(invocation, "mask", &mut used, 1, 0x0fff)?;
            (
                PatternTransformKind::ScaleQuantize {
                    root: convert(root.default, invocation.span, "root")?,
                    pitch_class_mask: convert(mask.default, invocation.span, "mask")?,
                },
                root.pattern,
                mask.pattern,
            )
        }
        "limit_leap" => {
            let maximum = parameter(invocation, "max", &mut used, 1, 127)?;
            (
                PatternTransformKind::LimitLeap {
                    maximum_semitones: convert(maximum.default, invocation.span, "max")?,
                },
                maximum.pattern,
                None,
            )
        }
        "register_fold" => {
            let low = parameter(invocation, "low", &mut used, 0, 127)?;
            let high = parameter(invocation, "high", &mut used, 0, 127)?;
            if low.bounds().1 > high.bounds().0 {
                return Err(PulseScriptError::at(
                    invocation.span,
                    "register low must not exceed register high",
                ));
            }
            (
                PatternTransformKind::RegisterFold {
                    low: convert(low.default, invocation.span, "low")?,
                    high: convert(high.default, invocation.span, "high")?,
                },
                low.pattern,
                high.pattern,
            )
        }
        "seeded_thin" => {
            let probability = parameter(invocation, "probability", &mut used, 0, 1_000)?;
            let seed = non_negative_argument(invocation, "seed", &mut used)?;
            (
                PatternTransformKind::SeededThin {
                    probability_milli: convert(
                        probability.default,
                        invocation.span,
                        "probability",
                    )?,
                    seed_offset: seed,
                },
                probability.pattern,
                None,
            )
        }
        "ghost_derive" => {
            let probability = parameter(invocation, "probability", &mut used, 0, 1_000)?;
            let velocity = parameter(invocation, "velocity", &mut used, 1, 1_000)?;
            let seed = non_negative_argument(invocation, "seed", &mut used)?;
            (
                PatternTransformKind::GhostDerive {
                    probability_milli: convert(
                        probability.default,
                        invocation.span,
                        "probability",
                    )?,
                    velocity_milli: convert(velocity.default, invocation.span, "velocity")?,
                    seed_offset: seed,
                },
                probability.pattern,
                velocity.pattern,
            )
        }
        _ => {
            return Err(PulseScriptError::at(
                invocation.span,
                format!("unknown transform `{}`", invocation.name),
            ));
        }
    };
    reject_unused_arguments(invocation, &used)?;
    Ok(TransformNode {
        id: TransformNodeId(node_id),
        enabled: true,
        input: TransformInput::Previous,
        condition: compile_condition(&invocation.condition),
        parameter,
        secondary_parameter,
        kind,
    })
}

struct Parameter {
    default: i64,
    pattern: Option<IntegerParameterPattern>,
}

impl Parameter {
    fn bounds(&self) -> (i64, i64) {
        self.pattern
            .as_ref()
            .and_then(IntegerParameterPattern::bounds)
            .unwrap_or((self.default, self.default))
    }
}

fn parameter(
    invocation: &Invocation,
    name: &str,
    used: &mut BTreeSet<String>,
    minimum: i64,
    maximum: i64,
) -> Result<Parameter, PulseScriptError> {
    used.insert(name.to_owned());
    let parameter = match invocation.arguments.get(name) {
        Some(Value::Integer(value)) => Parameter {
            default: *value,
            pattern: None,
        },
        Some(Value::Choice {
            values,
            weights,
            seed_offset,
        }) => Parameter {
            default: values[0],
            pattern: Some(IntegerParameterPattern::WeightedChoice {
                values: values.clone(),
                weights: weights.clone(),
                seed_offset: *seed_offset,
            }),
        },
        Some(_) => {
            return Err(PulseScriptError::at(
                invocation.span,
                format!("argument `{name}` must be an integer or weighted choice"),
            ));
        }
        None => {
            return Err(PulseScriptError::at(
                invocation.span,
                format!("missing required argument `{name}`"),
            ));
        }
    };
    let (actual_minimum, actual_maximum) = parameter.bounds();
    if actual_minimum < minimum || actual_maximum > maximum {
        return Err(PulseScriptError::at(
            invocation.span,
            format!("argument `{name}` must stay between {minimum} and {maximum}"),
        ));
    }
    Ok(parameter)
}

fn integer_argument(
    invocation: &Invocation,
    name: &str,
    used: &mut BTreeSet<String>,
) -> Result<i64, PulseScriptError> {
    used.insert(name.to_owned());
    match invocation.arguments.get(name) {
        Some(Value::Integer(value)) => Ok(*value),
        Some(_) => Err(PulseScriptError::at(
            invocation.span,
            format!("argument `{name}` must be an integer"),
        )),
        None => Err(PulseScriptError::at(
            invocation.span,
            format!("missing required argument `{name}`"),
        )),
    }
}

fn non_negative_argument(
    invocation: &Invocation,
    name: &str,
    used: &mut BTreeSet<String>,
) -> Result<u64, PulseScriptError> {
    u64::try_from(integer_argument(invocation, name, used)?).map_err(|_| {
        PulseScriptError::at(
            invocation.span,
            format!("argument `{name}` must be non-negative"),
        )
    })
}

fn identifier_argument(invocation: &Invocation, name: &str) -> Result<String, PulseScriptError> {
    match invocation.arguments.get(name) {
        Some(Value::Identifier(value)) => Ok(value.clone()),
        Some(_) => Err(PulseScriptError::at(
            invocation.span,
            format!("argument `{name}` must be an identifier"),
        )),
        None => Err(PulseScriptError::at(
            invocation.span,
            format!("missing required argument `{name}`"),
        )),
    }
}

fn reject_unused_arguments(
    invocation: &Invocation,
    used: &BTreeSet<String>,
) -> Result<(), PulseScriptError> {
    if let Some(name) = invocation
        .arguments
        .keys()
        .find(|name| !used.contains(*name))
    {
        return Err(PulseScriptError::at(
            invocation.span,
            format!("unknown argument `{name}` for `{}`", invocation.name),
        ));
    }
    Ok(())
}

fn compile_condition(condition: &Condition) -> TransformCondition {
    match condition {
        Condition::Always => TransformCondition::Always,
        Condition::Every { period, offset } => TransformCondition::Every {
            period: *period,
            offset: *offset,
        },
        Condition::Probability {
            probability_milli,
            seed_offset,
        } => TransformCondition::SeededProbability {
            probability_milli: *probability_milli,
            seed_offset: *seed_offset,
        },
    }
}

fn convert<T>(value: i64, span: Span, name: &str) -> Result<T, PulseScriptError>
where
    T: TryFrom<i64>,
{
    T::try_from(value).map_err(|_| {
        PulseScriptError::at(
            span,
            format!("argument `{name}` is outside its numeric range"),
        )
    })
}
