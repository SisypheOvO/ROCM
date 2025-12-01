/// truncate a string to a maximum length, adding "..." if truncated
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