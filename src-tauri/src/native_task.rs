use std::time::Duration;

pub(crate) const MIDI_DISCOVERY_TIMEOUT: Duration = Duration::from_secs(3);
pub(crate) const MIDI_OPERATION_TIMEOUT: Duration = Duration::from_secs(5);

pub(crate) async fn bounded_native_call<T, E, F>(
    label: &'static str,
    timeout: Duration,
    operation: F,
) -> Result<T, String>
where
    T: Send + 'static,
    E: std::fmt::Display + Send + 'static,
    F: FnOnce() -> Result<T, E> + Send + 'static,
{
    let task = tauri::async_runtime::spawn_blocking(operation);
    match tokio::time::timeout(timeout, task).await {
        Ok(Ok(result)) => result.map_err(|error| error.to_string()),
        Ok(Err(error)) => Err(format!("{label} worker failed: {error}")),
        Err(_) => Err(format!(
            "{label} timed out after {} seconds; LIMINAL is still responsive",
            timeout.as_secs_f32()
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocking_native_driver_cannot_hold_a_command_open_indefinitely() {
        let result = tauri::async_runtime::block_on(bounded_native_call(
            "test native operation",
            Duration::from_millis(10),
            || {
                std::thread::sleep(Duration::from_millis(100));
                Ok::<_, std::convert::Infallible>(())
            },
        ));
        assert!(result.unwrap_err().contains("timed out"));
    }
}
