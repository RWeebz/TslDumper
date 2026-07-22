use std::time::Instant;

/// Emits consistent start/completion diagnostics for a pipeline stage.
///
/// If a stage returns early through `?` or unwinds, `Drop` records that it
/// exited without reaching its completion marker. This makes the last active
/// stage visible even when the caller does not add error-specific logging.
pub struct PipelineStage {
    pipeline: String,
    stage: String,
    unit: String,
    total: Option<u64>,
    completed: u64,
    started: Instant,
    finished: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ProgressReport {
    pub completed: u64,
    pub total: u64,
    pub percent_tenths: u16,
    pub elapsed_seconds: f64,
    pub throughput: f64,
}

impl ProgressReport {
    pub fn percent(self) -> f64 {
        self.percent_tenths as f64 / 10.0
    }
}

impl PipelineStage {
    pub fn start(pipeline: impl Into<String>, stage: impl Into<String>) -> Self {
        Self::start_inner(pipeline.into(), stage.into(), "units".into(), None)
    }

    pub fn measured(
        pipeline: impl Into<String>,
        stage: impl Into<String>,
        unit: impl Into<String>,
        total: u64,
    ) -> Self {
        Self::start_inner(pipeline.into(), stage.into(), unit.into(), Some(total))
    }

    fn start_inner(pipeline: String, stage: String, unit: String, total: Option<u64>) -> Self {
        tracing::debug!(
            pipeline = %pipeline,
            stage = %stage,
            status = "running",
            completed = 0,
            total,
            unit,
            "Pipeline stage started"
        );
        Self {
            pipeline,
            stage,
            unit,
            total,
            completed: 0,
            started: Instant::now(),
            finished: false,
        }
    }

    pub fn progress(&mut self, completed: u64) -> Option<ProgressReport> {
        let total = self.total?;
        self.completed = completed.min(total);
        let report = progress_report(self.completed, total, self.started.elapsed());
        tracing::debug!(
            pipeline = %self.pipeline,
            stage = %self.stage,
            status = "running",
            completed = report.completed,
            total = report.total,
            unit = %self.unit,
            percent = report.percent(),
            elapsed_seconds = report.elapsed_seconds,
            throughput = report.throughput,
            "Pipeline stage progress"
        );
        Some(report)
    }

    pub fn outcome(mut self, outcome: &'static str) {
        if let Some(total) = self.total {
            let report = progress_report(self.completed, total, self.started.elapsed());
            tracing::debug!(
                pipeline = %self.pipeline,
                stage = %self.stage,
                status = "finished",
                outcome,
                completed = report.completed,
                total = report.total,
                unit = %self.unit,
                percent = report.percent(),
                elapsed_seconds = report.elapsed_seconds,
                throughput = report.throughput,
                "Pipeline stage outcome"
            );
        } else {
            tracing::debug!(
                pipeline = %self.pipeline,
                stage = %self.stage,
                status = "finished",
                outcome,
                elapsed_ms = self.started.elapsed().as_millis(),
                "Pipeline stage outcome"
            );
        }
        self.finished = true;
    }

    pub fn complete(self) {
        self.outcome("completed");
    }

    pub fn fail(mut self, error: &dyn std::fmt::Display) {
        if let Some(total) = self.total {
            let report = progress_report(self.completed, total, self.started.elapsed());
            tracing::debug!(
                pipeline = %self.pipeline,
                stage = %self.stage,
                status = "finished",
                outcome = "failed",
                completed = report.completed,
                total = report.total,
                unit = %self.unit,
                percent = report.percent(),
                elapsed_seconds = report.elapsed_seconds,
                throughput = report.throughput,
                %error,
                "Pipeline stage outcome"
            );
        } else {
            tracing::debug!(
                pipeline = %self.pipeline,
                stage = %self.stage,
                status = "finished",
                outcome = "failed",
                elapsed_ms = self.started.elapsed().as_millis(),
                %error,
                "Pipeline stage outcome"
            );
        }
        self.finished = true;
    }
}

fn progress_report(completed: u64, total: u64, elapsed: std::time::Duration) -> ProgressReport {
    let completed = completed.min(total);
    let percent_tenths = if total == 0 || completed == total {
        1_000
    } else {
        ((completed as u128 * 1_000 / total as u128).min(999)) as u16
    };
    let elapsed_seconds = elapsed.as_secs_f64();
    ProgressReport {
        completed,
        total,
        percent_tenths,
        elapsed_seconds,
        throughput: if elapsed_seconds > 0.0 {
            completed as f64 / elapsed_seconds
        } else {
            0.0
        },
    }
}

impl Drop for PipelineStage {
    fn drop(&mut self) {
        if !self.finished {
            tracing::debug!(
                pipeline = %self.pipeline,
                stage = %self.stage,
                status = "abandoned",
                completed = self.completed,
                total = self.total,
                unit = %self.unit,
                elapsed_ms = self.started.elapsed().as_millis(),
                "Pipeline stage exited without completion"
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn incomplete_progress_never_rounds_to_one_hundred_percent() {
        let report = progress_report(999_999, 1_000_000, std::time::Duration::from_secs(1));
        assert_eq!(report.percent_tenths, 999);
        assert_eq!(report.percent(), 99.9);
    }

    #[test]
    fn completed_counter_is_one_hundred_but_has_no_implicit_outcome() {
        let report = progress_report(10, 10, std::time::Duration::from_secs(2));
        assert_eq!(report.percent_tenths, 1_000);
        assert_eq!(report.completed, report.total);
        assert_eq!(report.throughput, 5.0);
    }
}
