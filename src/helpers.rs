use crate::api;

/// Truncate a string to a maximum length, adding "..." if truncated
pub fn truncate(s: &str, max_len: usize) -> String {
    if s.len() <= max_len {
        s.to_string()
    } else {
        format!("{}...", &s[..max_len - 3])
    }
}

/// Parse a range string like "1-5", "3,7,9", "1-5,10-15" into a vector of indices
pub fn parse_range(range: &str) -> anyhow::Result<Vec<usize>> {
    let mut indices = Vec::new();

    for part in range.split(',') {
        let part = part.trim();
        if part.contains('-') {
            let parts: Vec<&str> = part.split('-').collect();
            if parts.len() != 2 {
                anyhow::bail!("Invalid range format: {}", part);
            }
            let start: usize = parts[0].parse()?;
            let end: usize = parts[1].parse()?;
            if start > end {
                anyhow::bail!("Invalid range: start {} is greater than end {}", start, end);
            }
            indices.extend(start..=end);
        } else {
            indices.push(part.parse()?);
        }
    }

    Ok(indices)
}

/// Fetch beatmap details with progress bar
pub async fn fetch_beatmap_details_with_progress(
    api_client: &api::OsuApiClient,
    missing: &std::collections::HashSet<String>,
    message: &str,
) -> std::collections::HashMap<String, Option<api::BeatmapDetail>> {
    use futures::stream::{self, StreamExt};
    use indicatif::{ProgressBar, ProgressStyle};
    use std::collections::HashMap;

    let mut missing_vec: Vec<_> = missing.iter().cloned().collect();
    missing_vec.sort();
    let total = missing_vec.len();

    // Create progress bar
    let pb = ProgressBar::new(total as u64);
    pb.set_style(
        ProgressStyle::default_bar()
            .template("\n{msg} [{bar:40}] {pos}/{len}")
            .unwrap(),
    );
    pb.set_message(message.to_string());

    let mut results_map: HashMap<String, Option<api::BeatmapDetail>> = HashMap::new();

    let mut stream = stream::iter(missing_vec.iter())
        .map(|hash| {
            let api_client = api_client;
            let hash = hash.clone();
            async move {
                let detail = api_client.get_beatmap_detail(&hash).await.ok().flatten();
                (hash, detail)
            }
        })
        .buffer_unordered(10);

    while let Some((hash, detail)) = stream.next().await {
        results_map.insert(hash, detail);
        pb.inc(1);
    }

    pb.finish_with_message("Completed");
    results_map
}