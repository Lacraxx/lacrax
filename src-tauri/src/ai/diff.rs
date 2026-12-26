//! An edit as the person reads it, line by line.

/// Lines of an edit, with what did not change as context.
pub(crate) fn diff_lines(before: &str, after: &str) -> String {
    let (a, b): (Vec<&str>, Vec<&str>) = (before.lines().collect(), after.lines().collect());
    // shared[i, j]: how many lines the rest of both have in common, in order.
    let width = b.len() + 1;
    // Computed on every round while it waits: a huge edit is shown as all out and all in.
    let comparable = a.len() * b.len() <= 1_000_000;
    let mut shared = vec![0u32; if comparable { (a.len() + 1) * width } else { 0 }];
    for i in (0..a.len()).rev().filter(|_| comparable) {
        for j in (0..b.len()).rev() {
            shared[i * width + j] = if a[i] == b[j] {
                shared[(i + 1) * width + j + 1] + 1
            } else {
                shared[(i + 1) * width + j].max(shared[i * width + j + 1])
            };
        }
    }
    let (mut i, mut j, mut lines) = (0, 0, Vec::with_capacity(a.len() + b.len()));
    while i < a.len() || j < b.len() {
        if comparable && i < a.len() && j < b.len() && a[i] == b[j] {
            lines.push(format!("  {}", a[i]));
            (i, j) = (i + 1, j + 1);
        } else if i < a.len()
            && (j == b.len()
                || !comparable
                || shared[(i + 1) * width + j] >= shared[i * width + j + 1])
        {
            lines.push(format!("- {}", a[i]));
            i += 1;
        } else {
            lines.push(format!("+ {}", b[j]));
            j += 1;
        }
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_only_what_changed() {
        assert_eq!(diff_lines("a\nb\nc", "a\nX\nY\nc"), "  a\n- b\n+ X\n+ Y\n  c");
        assert_eq!(diff_lines("a\na", "a"), "  a\n- a");
        assert_eq!(diff_lines("", "a"), "+ a");
        // Two changes apart: what sits between them did not change.
        assert_eq!(
            diff_lines("a\nsum\nb\n}\nc\nfix\nd", "a\nSUM\nb\n}\nc\nFIX\nd"),
            "  a\n- sum\n+ SUM\n  b\n  }\n  c\n- fix\n+ FIX\n  d"
        );
        // Too big to compare: whole, never cut.
        let huge = diff_lines(&"x\n".repeat(1001), &"x\n".repeat(1000));
        assert_eq!((huge.lines().count(), huge.matches("- x").count()), (2001, 1001));
    }
}
