//! Examines models the way the page "Beyin" does. cargo test --features live-eval --test brains -- --ignored --nocapture the_usual_claude
//! Name the one that is wanted: the last asks 84 questions.

use std::time::Instant;

use freefall::brain::{self, Brain, BrainError};
use freefall::brains::examine;
use freefall::core::provider::{Choice, Effort, Provider, SONNET, Secret};

#[tokio::test]
#[ignore = "asks a real Claude"]
async fn the_usual_claude_passes() {
    freefall::log::start();
    let trial = examine(Choice::default(), None).await.expect("an examination");
    println!("{trial:?}");
    assert_eq!((trial.right, trial.choice.provider, trial.choice.model.as_str()), (trial.of, Provider::ClaudePlan, SONNET));
}

/// Costs nothing, because there is no such key.
#[tokio::test]
#[ignore = "asks the real Claude"]
async fn a_wrong_key_is_refused_with_the_reason() {
    let start = Instant::now();
    let refused = Brain::check_key(&Secret::new("sk-ant-api03-nobody-has-this-key")).await;
    println!("{:.1} s: {refused:?}", start.elapsed().as_secs_f64());
    assert!(matches!(refused, Err(BrainError::Status { status: 401, .. })));
}

/// Costs nothing, because no model is asked.
#[tokio::test]
#[ignore = "asks the real Claude Code"]
async fn claude_code_says_which_claudes_there_are() {
    let start = Instant::now();
    let models = brain::claudes(None).await.expect("a list");
    println!("{} models after {} ms", models.len(), start.elapsed().as_millis());
    for model in &models {
        println!("{}: {}", model.id, model.efforts.iter().map(|effort| effort.name()).collect::<Vec<_>>().join(", "));
    }
    assert!(models.iter().any(|model| model.id == SONNET && model.efforts.contains(&Effort::Low)));
}

/// Which of them are worth choosing, and how much they are to think: 84 short questions on his plan, one after the other.
#[tokio::test]
#[ignore = "asks four real Claudes 84 questions"]
async fn how_well_and_how_fast_each_claude_thinks() {
    println!("| model | effort | right | first line, median | all seven |\n|---|---|---|---|---|");
    for model in [SONNET, "claude-opus-5-6", "claude-haiku-5-5", "claude-fable-5-2"] {
        for effort in [Effort::Low, Effort::Medium, Effort::High] {
            let start = Instant::now();
            let trial = examine(Choice { model: model.into(), effort, ..Choice::default() }, None).await;
            let (effort, whole) = (effort.name(), start.elapsed().as_secs_f64());
            match trial {
                Ok(trial) => println!("| {model} | {effort} | {} of {} | {:.2} s | {whole:.1} s |", trial.right, trial.of, trial.ms as f64 / 1000.0),
                Err(error) => println!("| {model} | {effort} | {error} | | {whole:.1} s |"),
            }
        }
    }
}
