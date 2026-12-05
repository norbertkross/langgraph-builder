use gpui::{HighlightStyle, SharedString};
use gpui_component::{
    highlighter::{HighlightTheme, LanguageConfig, LanguageRegistry, SyntaxHighlighter},
    input::Rope,
};
use langgraph_builder::{model::Workflow, runtime};
use std::ops::Range;

pub const MONOSPACE: &str = if cfg!(target_os = "macos") {
    "Menlo"
} else if cfg!(target_os = "windows") {
    "Consolas"
} else {
    "DejaVu Sans Mono"
};

pub fn register_languages() {
    let registry = LanguageRegistry::singleton();
    registry.register(
        "python",
        &LanguageConfig::new(
            "Python",
            tree_sitter_python::LANGUAGE.into(),
            Vec::new(),
            tree_sitter_python::HIGHLIGHTS_QUERY,
            "",
            "",
        ),
    );
    registry.register(
        "toml",
        &LanguageConfig::new(
            "TOML",
            tree_sitter_toml_ng::LANGUAGE.into(),
            Vec::new(),
            tree_sitter_toml_ng::HIGHLIGHTS_QUERY,
            "",
            "",
        ),
    );
}

pub struct CodeLine {
    pub text: SharedString,
    pub highlights: Vec<(Range<usize>, HighlightStyle)>,
}

pub struct CodePreview {
    pub lines: Vec<CodeLine>,
    pub widest: usize,
    pub plain: bool,
}

impl CodePreview {
    pub fn load(file: &'static str, workflow: Option<Workflow>) -> Self {
        match file {
            "graph.py" => Self::new(runtime::GRAPH_PY, "python"),
            "run.py" => Self::new(runtime::RUN_PY, "python"),
            "pyproject.toml" => Self::new(runtime::PYPROJECT, "toml"),
            "uv.lock" => Self::new(runtime::LOCKFILE, "toml"),
            _ => {
                let source = workflow
                    .and_then(|flow| runtime::portable_spec(&flow).ok())
                    .and_then(|spec| serde_json::to_string_pretty(&spec).ok())
                    .unwrap_or_default();
                Self::new(&source, "json")
            }
        }
    }

    fn new(source: &str, language: &str) -> Self {
        let plain = source.len() > 512 * 1024;
        let highlighter = (!plain).then(|| {
            let mut highlighter = SyntaxHighlighter::new(language);
            highlighter.update(None, &Rope::from_str(source));
            highlighter
        });
        let theme = HighlightTheme::default_light();
        let mut offset = 0;
        let mut max_width = 0;
        let mut widest = 0;
        let lines = source
            .split_inclusive('\n')
            .enumerate()
            .map(|(index, line)| {
                let start = offset;
                offset += line.len();
                let line = line.trim_end_matches(['\r', '\n']);
                let end = line.floor_char_boundary(line.len().min(4096));
                let display = &line[..end];
                let width = display.chars().count();
                if width > max_width {
                    max_width = width;
                    widest = index;
                }
                let highlights = highlighter
                    .as_ref()
                    .map(|highlighter| {
                        highlighter
                            .styles(&(start..start + end), &theme)
                            .into_iter()
                            .filter(|(range, _)| !range.is_empty())
                            .map(|(range, style)| (range.start - start..range.end - start, style))
                            .collect()
                    })
                    .unwrap_or_default();
                let text = if end < line.len() {
                    format!("{display}…").into()
                } else {
                    display.to_owned().into()
                };
                CodeLine { text, highlights }
            })
            .collect();
        Self {
            lines,
            widest,
            plain,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_python_json_and_toml_and_bounds_large_lines() {
        register_languages();
        for (lang, source) in [
            (
                "python",
                "def run(state):\n    return { 'answer': 'café' }\n",
            ),
            ("json", "{\n  \"answer\": \"café\"\n}\n"),
            ("toml", "[project]\nname = \"café\"\n"),
        ] {
            let code = CodePreview::new(source, lang);
            assert!(
                code.lines.iter().any(|line| line
                    .highlights
                    .iter()
                    .any(|(_, style)| style.color.is_some())),
                "{lang}"
            );
            for line in code.lines {
                assert!(
                    line.highlights
                        .iter()
                        .all(|(span, _)| line.text.is_char_boundary(span.start)
                            && line.text.is_char_boundary(span.end))
                );
            }
        }
        let large = CodePreview::new(&"é".repeat(300_000), "python");
        assert!(large.plain);
        assert!(large.lines[0].text.ends_with('…'));
        assert!(large.lines[0].highlights.is_empty());
    }
}
