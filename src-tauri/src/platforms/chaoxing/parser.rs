use crate::platforms::{AnswerConfidence, ParseReport, RemoteQuestion, RemoteSnapshot};

/// Parser version — bump when the parsing logic changes.
const PARSER_VERSION: &str = "0.2.0";

/// Supported question types.
const SUPPORTED_TYPES: &[&str] = &[
    "single_choice",
    "multiple_choice",
    "true_false",
    "fill_blank",
];

/// Parse a self-test HTML snapshot into a ParseReport.
pub fn parse_self_test_snapshot(snapshot: &RemoteSnapshot) -> ParseReport {
    let body = String::from_utf8_lossy(&snapshot.raw_bytes).to_string();
    let document = scraper::Html::parse_document(&body);

    // Extract question blocks
    let question_blocks = extract_question_blocks(&document);
    let source_question_count = question_blocks.len() as i64;

    let mut complete: Vec<RemoteQuestion> = Vec::new();
    let mut partial: Vec<RemoteQuestion> = Vec::new();
    let mut unsupported: Vec<RemoteQuestion> = Vec::new();
    let mut diagnostics: Vec<String> = Vec::new();

    for (idx, block) in question_blocks.into_iter().enumerate() {
        let ordinal = (idx + 1) as i64;
        let question_type = detect_question_type(&block);

        if !SUPPORTED_TYPES.contains(&question_type.as_str()) {
            unsupported.push(RemoteQuestion {
                remote_id: format!("q-unsupported-{}", ordinal),
                source_id: snapshot.source_id.clone(),
                ordinal,
                question_type,
                supported: false,
                stem: String::new(),
                options: vec![],
                answer: None,
                answer_confidence: AnswerConfidence::Missing,
                analysis: None,
                diagnostics: vec!["不支持的题型".into()],
                raw_location: format!("ordinal:{}", ordinal),
            });
            continue;
        }

        let stem = extract_stem(&block);
        let options = extract_options(&block);
        let (answer, confidence) = extract_answer(&block, &question_type);

        let mut question_diags: Vec<String> = Vec::new();

        if stem.is_empty() {
            question_diags.push("题干为空".into());
        }
        if options.is_empty() && question_type != "fill_blank" {
            question_diags.push("选项为空".into());
        }

        let question = RemoteQuestion {
            remote_id: format!("q-{}", ordinal),
            source_id: snapshot.source_id.clone(),
            ordinal,
            question_type: question_type.clone(),
            supported: true,
            stem,
            options,
            answer,
            answer_confidence: confidence,
            analysis: extract_analysis(&block),
            diagnostics: question_diags.clone(),
            raw_location: format!("ordinal:{}", ordinal),
        };

        if question_diags.is_empty() {
            complete.push(question);
        } else {
            partial.push(question);
        }
    }

    if source_question_count == 0 {
        diagnostics.push("页面未发现任何题目".into());
    }

    ParseReport {
        parser_version: PARSER_VERSION.into(),
        snapshot_sha256: snapshot.sha256.clone(),
        source_question_count,
        complete_questions: complete,
        partial_questions: partial,
        unsupported_questions: unsupported,
        diagnostics,
    }
}

/// Parse a completed assignment HTML snapshot into a ParseReport.
///
/// Assignment pages differ from self-test pages:
/// - May contain both student answers AND official answers
/// - Official answers only appear when the teacher has published them
/// - Student answers are never treated as official
/// - Teacher annotations/feedback may be present
pub fn parse_completed_assignment_snapshot(snapshot: &RemoteSnapshot) -> ParseReport {
    let body = String::from_utf8_lossy(&snapshot.raw_bytes).to_string();
    let document = scraper::Html::parse_document(&body);

    let question_blocks = extract_question_blocks(&document);
    let source_question_count = question_blocks.len() as i64;

    let mut complete: Vec<RemoteQuestion> = Vec::new();
    let mut partial: Vec<RemoteQuestion> = Vec::new();
    let mut unsupported: Vec<RemoteQuestion> = Vec::new();
    let mut diagnostics: Vec<String> = Vec::new();

    for (idx, block) in question_blocks.into_iter().enumerate() {
        let ordinal = (idx + 1) as i64;
        let question_type = detect_question_type(&block);

        if !SUPPORTED_TYPES.contains(&question_type.as_str()) {
            unsupported.push(RemoteQuestion {
                remote_id: format!("q-unsupported-{}", ordinal),
                source_id: snapshot.source_id.clone(),
                ordinal,
                question_type,
                supported: false,
                stem: String::new(),
                options: vec![],
                answer: None,
                answer_confidence: AnswerConfidence::Missing,
                analysis: None,
                diagnostics: vec!["不支持的题型".into()],
                raw_location: format!("ordinal:{}", ordinal),
            });
            continue;
        }

        let stem = extract_stem(&block);
        let options = extract_options(&block);

        // For assignments: check for official answer first, then student answer
        let (answer, confidence, _student_answer) =
            extract_assignment_answers(&block, &question_type);

        let mut question_diags: Vec<String> = Vec::new();

        if stem.is_empty() {
            question_diags.push("题干为空".into());
        }
        if options.is_empty() && question_type != "fill_blank" {
            question_diags.push("选项为空".into());
        }

        let all_diags = question_diags.clone();

        let question = RemoteQuestion {
            remote_id: format!("q-{}", ordinal),
            source_id: snapshot.source_id.clone(),
            ordinal,
            question_type: question_type.clone(),
            supported: true,
            stem,
            options,
            answer,
            answer_confidence: confidence,
            analysis: extract_assignment_analysis(&block),
            diagnostics: all_diags.clone(),
            raw_location: format!("ordinal:{}", ordinal),
        };

        if question_diags.is_empty() {
            complete.push(question);
        } else {
            partial.push(question);
        }
    }

    if source_question_count == 0 {
        diagnostics.push("页面未发现任何题目".into());
    }

    ParseReport {
        parser_version: PARSER_VERSION.into(),
        snapshot_sha256: snapshot.sha256.clone(),
        source_question_count,
        complete_questions: complete,
        partial_questions: partial,
        unsupported_questions: unsupported,
        diagnostics,
    }
}

/// Extract answers from an assignment block, distinguishing official from student answers.
fn extract_assignment_answers(
    block: &QuestionBlock,
    question_type: &str,
) -> (Option<String>, AnswerConfidence, Option<String>) {
    // Try official/standard answer selectors first
    let official_selectors = [
        ".mark_answer",
        ".correct-answer",
        ".right_answer",
        ".standard-answer",
        ".answer-key",
    ];

    let mut official_answer: Option<String> = None;
    for selector_str in &official_selectors {
        if let Ok(selector) = scraper::Selector::parse(selector_str) {
            let fragment = scraper::Html::parse_fragment(&block.html);
            if let Some(el) = fragment.select(&selector).next() {
                let text = el.text().collect::<Vec<_>>().join(" ").trim().to_owned();
                if !text.is_empty() {
                    official_answer = Some(normalize_answer(&text, question_type));
                    break;
                }
            }
        }
    }

    // Try student answer selectors
    let student_selectors = [
        ".mark_key",
        ".student-answer",
        ".user-answer",
        ".my-answer",
        ".submit-answer",
    ];

    let mut student_answer: Option<String> = None;
    for selector_str in &student_selectors {
        if let Ok(selector) = scraper::Selector::parse(selector_str) {
            let fragment = scraper::Html::parse_fragment(&block.html);
            if let Some(el) = fragment.select(&selector).next() {
                let text = el.text().collect::<Vec<_>>().join(" ").trim().to_owned();
                if !text.is_empty() {
                    student_answer = Some(normalize_answer(&text, question_type));
                    break;
                }
            }
        }
    }

    if let Some(answer) = official_answer {
        (Some(answer), AnswerConfidence::Official, student_answer)
    } else if let Some(answer) = student_answer {
        (
            Some(answer),
            AnswerConfidence::StudentMarkedUnverified,
            None,
        )
    } else {
        (None, AnswerConfidence::Missing, None)
    }
}

/// Extract analysis from an assignment block, including teacher feedback.
fn extract_assignment_analysis(block: &QuestionBlock) -> Option<String> {
    let analysis_selectors = [
        ".analysis",
        ".explanation",
        ".answer-analysis",
        ".mark_analysis",
        ".analysis_content",
        ".teacher-feedback",
        ".teacher-comment",
        ".correction",
    ];

    for selector_str in &analysis_selectors {
        if let Ok(selector) = scraper::Selector::parse(selector_str) {
            let fragment = scraper::Html::parse_fragment(&block.html);
            if let Some(el) = fragment.select(&selector).next() {
                let text = el.text().collect::<Vec<_>>().join(" ").trim().to_owned();
                if !text.is_empty() {
                    return Some(text);
                }
            }
        }
    }

    None
}

/// A parsed question block containing HTML fragments.
struct QuestionBlock {
    html: String,
}

/// Extract question blocks from the HTML document.
fn extract_question_blocks(document: &scraper::Html) -> Vec<QuestionBlock> {
    let selectors = [
        ".questionBox",
        ".questionLi",
        ".question-item",
        "[class*='question']",
    ];

    for selector_str in &selectors {
        if let Ok(selector) = scraper::Selector::parse(selector_str) {
            let elements: Vec<_> = document.select(&selector).collect();
            if !elements.is_empty() {
                return elements
                    .into_iter()
                    .map(|el| QuestionBlock {
                        html: el.inner_html(),
                    })
                    .collect();
            }
        }
    }

    // Fallback: try divs with answer-related classes
    if let Ok(fallback) = scraper::Selector::parse("div.answerBg, div.mark_answer, div.test_main") {
        let elements: Vec<_> = document.select(&fallback).collect();
        if !elements.is_empty() {
            return elements
                .into_iter()
                .map(|el| QuestionBlock {
                    html: el.inner_html(),
                })
                .collect();
        }
    }

    vec![]
}

/// Detect the question type from the block HTML.
fn detect_question_type(block: &QuestionBlock) -> String {
    let lower = block.html.to_lowercase();

    if lower.contains("checkbox") || lower.contains("multiselect") || lower.contains("多选") {
        return "multiple_choice".into();
    }
    if lower.contains("判断") || lower.contains("对错") {
        return "true_false".into();
    }
    if lower.contains("填空") || lower.contains("blank") || lower.contains("<input") {
        return "fill_blank".into();
    }
    if lower.contains("radio") || lower.contains("单选") {
        return "single_choice".into();
    }

    // Default to single_choice as the most common type
    "single_choice".into()
}

/// Extract the question stem from the block.
fn extract_stem(block: &QuestionBlock) -> String {
    let stem_selectors = [
        ".mark_content",
        ".question-stem",
        ".stem",
        ".q-body",
        ".question_content",
        ".tiMu",
    ];

    for selector_str in &stem_selectors {
        if let Ok(selector) = scraper::Selector::parse(selector_str) {
            let fragment = scraper::Html::parse_fragment(&block.html);
            if let Some(el) = fragment.select(&selector).next() {
                let text = el.text().collect::<Vec<_>>().join(" ").trim().to_owned();
                if !text.is_empty() && text.len() > 2 {
                    return text;
                }
            }
        }
    }

    // Fallback: strip all HTML tags
    strip_html_tags(&block.html).trim().to_owned()
}

/// Extract options from the block.
fn extract_options(block: &QuestionBlock) -> Vec<String> {
    let option_selectors = [".mark_letter", ".option", ".answer-option", ".choice", "li"];

    for selector_str in &option_selectors {
        if let Ok(selector) = scraper::Selector::parse(selector_str) {
            let fragment = scraper::Html::parse_fragment(&block.html);
            let items: Vec<_> = fragment.select(&selector).collect();
            if items.len() >= 2 {
                let options: Vec<String> = items
                    .into_iter()
                    .map(|item| item.text().collect::<Vec<_>>().join(" ").trim().to_owned())
                    .filter(|s| !s.is_empty())
                    .collect();
                if options.len() >= 2 {
                    return options;
                }
            }
        }
    }

    // Fallback: extract option-like patterns from text
    let mut options = Vec::new();
    for line in block.html.lines() {
        let trimmed = line.trim();
        if trimmed.len() > 2 {
            let chars: Vec<char> = trimmed.chars().collect();
            if chars.len() >= 2
                && chars[0].is_ascii_uppercase()
                && (chars[1] == '.' || chars[1] == '、')
            {
                options.push(trimmed[2..].trim().to_owned());
            }
        }
    }

    options
}

/// Extract answer and confidence from the block.
fn extract_answer(
    block: &QuestionBlock,
    question_type: &str,
) -> (Option<String>, AnswerConfidence) {
    // Try official answer selectors first
    let answer_selectors = [
        ".mark_answer",
        ".correct-answer",
        ".answer",
        ".right_answer",
        ".right",
    ];

    for selector_str in &answer_selectors {
        if let Ok(selector) = scraper::Selector::parse(selector_str) {
            let fragment = scraper::Html::parse_fragment(&block.html);
            if let Some(el) = fragment.select(&selector).next() {
                let text = el.text().collect::<Vec<_>>().join(" ").trim().to_owned();
                if !text.is_empty() {
                    let answer = normalize_answer(&text, question_type);
                    return (Some(answer), AnswerConfidence::Official);
                }
            }
        }
    }

    // Try student answer selectors
    let student_selectors = [".mark_key", ".student-answer", ".user-answer", ".my-answer"];

    for selector_str in &student_selectors {
        if let Ok(selector) = scraper::Selector::parse(selector_str) {
            let fragment = scraper::Html::parse_fragment(&block.html);
            if let Some(el) = fragment.select(&selector).next() {
                let text = el.text().collect::<Vec<_>>().join(" ").trim().to_owned();
                if !text.is_empty() {
                    let answer = normalize_answer(&text, question_type);
                    return (Some(answer), AnswerConfidence::StudentMarkedUnverified);
                }
            }
        }
    }

    (None, AnswerConfidence::Missing)
}

/// Normalize an answer string based on question type.
fn normalize_answer(raw: &str, question_type: &str) -> String {
    let cleaned = raw.trim().to_uppercase();

    match question_type {
        "true_false" => {
            if cleaned.contains('对') || cleaned.contains('T') || cleaned.contains("正确") {
                "T".into()
            } else if cleaned.contains('错') || cleaned.contains('F') || cleaned.contains("错误")
            {
                "F".into()
            } else {
                cleaned
            }
        }
        "fill_blank" => cleaned
            .split(|c: char| c == '|' || c == ';' || c == '；' || c == '、' || c == ',')
            .map(|s| s.trim().to_owned())
            .collect::<Vec<_>>()
            .join("|"),
        "multiple_choice" => {
            let mut letters: Vec<char> =
                cleaned.chars().filter(|c| c.is_ascii_uppercase()).collect();
            letters.sort_unstable();
            letters.dedup();
            letters.into_iter().collect()
        }
        _ => {
            // single_choice: just the first letter
            cleaned
                .chars()
                .next()
                .map(|c| c.to_string())
                .unwrap_or_default()
        }
    }
}

/// Extract analysis/explanation from the block.
fn extract_analysis(block: &QuestionBlock) -> Option<String> {
    let analysis_selectors = [
        ".analysis",
        ".explanation",
        ".answer-analysis",
        ".mark_analysis",
        ".analysis_content",
    ];

    for selector_str in &analysis_selectors {
        if let Ok(selector) = scraper::Selector::parse(selector_str) {
            let fragment = scraper::Html::parse_fragment(&block.html);
            if let Some(el) = fragment.select(&selector).next() {
                let text = el.text().collect::<Vec<_>>().join(" ").trim().to_owned();
                if !text.is_empty() {
                    return Some(text);
                }
            }
        }
    }

    None
}

/// Strip HTML tags from a string.
fn strip_html_tags(html: &str) -> String {
    let fragment = scraper::Html::parse_fragment(html);
    fragment.root_element().text().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::Digest;

    fn make_snapshot(html: &str) -> RemoteSnapshot {
        let bytes = html.as_bytes().to_vec();
        let sha = format!("{:x}", sha2::Sha256::digest(&bytes));
        RemoteSnapshot {
            source_id: "test-source".into(),
            raw_content_type: "text/html".into(),
            raw_bytes: bytes,
            sha256: sha,
            fetched_at: "2026-07-25T00:00:00Z".into(),
        }
    }

    #[test]
    fn parses_single_choice_question() {
        let html = r#"<div class="questionLi">
            <div class="mark_content">中国的首都是哪里？</div>
            <ul>
                <li class="mark_letter">A. 北京</li>
                <li class="mark_letter">B. 上海</li>
                <li class="mark_letter">C. 广州</li>
                <li class="mark_letter">D. 深圳</li>
            </ul>
            <div class="mark_answer"><span class="right">A</span></div>
        </div>"#;
        let snapshot = make_snapshot(html);
        let report = parse_self_test_snapshot(&snapshot);

        assert_eq!(report.source_question_count, 1);
        assert_eq!(report.complete_questions.len(), 1);
        let q = &report.complete_questions[0];
        assert_eq!(q.question_type, "single_choice");
        assert!(q.stem.contains("中国"));
        assert_eq!(q.options.len(), 4);
        assert_eq!(q.answer.as_deref(), Some("A"));
        assert_eq!(q.answer_confidence, AnswerConfidence::Official);
    }

    #[test]
    fn parses_multiple_choice_question() {
        let html = r#"<div class="questionLi">
            <div class="mark_content">以下哪些是哺乳动物？<input type="checkbox" /></div>
            <ul>
                <li class="mark_letter">A. 狗</li>
                <li class="mark_letter">B. 猫</li>
                <li class="mark_letter">C. 蛇</li>
                <li class="mark_letter">D. 鲸鱼</li>
            </ul>
            <div class="mark_answer">ABD</div>
        </div>"#;
        let snapshot = make_snapshot(html);
        let report = parse_self_test_snapshot(&snapshot);

        assert_eq!(report.complete_questions.len(), 1);
        let q = &report.complete_questions[0];
        assert_eq!(q.question_type, "multiple_choice");
        assert_eq!(q.options.len(), 4);
        assert_eq!(q.answer.as_deref(), Some("ABD"));
        assert_eq!(q.answer_confidence, AnswerConfidence::Official);
    }

    #[test]
    fn parses_true_false_question() {
        let html = r#"<div class="questionLi">
            <div class="mark_content">太阳从西边升起。判断对错</div>
            <ul>
                <li class="mark_letter">A. 对</li>
                <li class="mark_letter">B. 错</li>
            </ul>
            <div class="mark_answer">B</div>
        </div>"#;
        let snapshot = make_snapshot(html);
        let report = parse_self_test_snapshot(&snapshot);

        let q = &report.complete_questions[0];
        assert_eq!(q.question_type, "true_false");
        // The answer is the raw letter; frontend maps A/B to T/F based on option text
        assert_eq!(q.answer.as_deref(), Some("B"));
    }

    #[test]
    fn parses_fill_blank_question() {
        let html = r#"<div class="questionLi">
            <div class="mark_content">水的化学式是<input type="text" />，由<input type="text" />元素组成。</div>
            <div class="mark_answer">H2O|氢和氧</div>
        </div>"#;
        let snapshot = make_snapshot(html);
        let report = parse_self_test_snapshot(&snapshot);

        let q = &report.complete_questions[0];
        assert_eq!(q.question_type, "fill_blank");
        assert_eq!(q.answer.as_deref(), Some("H2O|氢和氧"));
    }

    #[test]
    fn missing_answer_is_marked_missing() {
        let html = r#"<div class="questionLi">
            <div class="mark_content">没有答案的题目</div>
            <ul>
                <li class="mark_letter">A. 选项1</li>
                <li class="mark_letter">B. 选项2</li>
            </ul>
        </div>"#;
        let snapshot = make_snapshot(html);
        let report = parse_self_test_snapshot(&snapshot);

        let q = &report.complete_questions[0];
        assert_eq!(q.answer, None);
        assert_eq!(q.answer_confidence, AnswerConfidence::Missing);
    }

    #[test]
    fn empty_page_produces_zero_questions() {
        let html = "<html><body><div>没有题目</div></body></html>";
        let snapshot = make_snapshot(html);
        let report = parse_self_test_snapshot(&snapshot);

        assert_eq!(report.source_question_count, 0);
        assert!(report
            .diagnostics
            .iter()
            .any(|d| d.contains("未发现任何题目")));
    }

    #[test]
    fn quantity_conservation_holds() {
        let html = r#"<div class="questionLi">
            <div class="mark_content">题目1</div>
            <ul><li class="mark_letter">A. 选项</li></ul>
            <div class="mark_answer">A</div>
        </div>
        <div class="questionLi">
            <div class="mark_content">题目2</div>
            <ul><li class="mark_letter">A. 选项</li></ul>
            <div class="mark_answer">A</div>
        </div>"#;
        let snapshot = make_snapshot(html);
        let report = parse_self_test_snapshot(&snapshot);
        assert!(report.validate_quantity_conservation().is_ok());
    }

    #[test]
    fn duplicate_parse_produces_same_fingerprint() {
        let html = r#"<div class="questionLi">
            <div class="mark_content">题目</div>
            <ul><li class="mark_letter">A. 选项</li></ul>
            <div class="mark_answer">A</div>
        </div>"#;
        let snapshot1 = make_snapshot(html);
        let snapshot2 = make_snapshot(html);
        assert_eq!(snapshot1.sha256, snapshot2.sha256);
        let report1 = parse_self_test_snapshot(&snapshot1);
        let report2 = parse_self_test_snapshot(&snapshot2);
        assert_eq!(
            report1.complete_questions.len(),
            report2.complete_questions.len()
        );
        assert_eq!(report1.source_question_count, report2.source_question_count);
    }

    #[test]
    fn student_answer_marked_unverified() {
        let html = r#"<div class="questionLi">
            <div class="mark_content">题目</div>
            <ul>
                <li class="mark_letter">A. 正确</li>
                <li class="mark_letter">B. 错误</li>
            </ul>
            <div class="mark_key">A</div>
        </div>"#;
        let snapshot = make_snapshot(html);
        let report = parse_self_test_snapshot(&snapshot);

        let q = &report.complete_questions[0];
        assert_eq!(q.answer.as_deref(), Some("A"));
        assert_eq!(
            q.answer_confidence,
            AnswerConfidence::StudentMarkedUnverified
        );
    }

    // ── Assignment parser tests ──

    #[test]
    fn assignment_parses_official_answer_when_present() {
        let html = r#"<div class="questionLi">
            <div class="mark_content">中国的首都是哪里？</div>
            <ul>
                <li class="mark_letter">A. 北京</li>
                <li class="mark_letter">B. 上海</li>
            </ul>
            <div class="mark_answer">A</div>
            <div class="mark_key">B</div>
        </div>"#;
        let snapshot = make_snapshot(html);
        let report = parse_completed_assignment_snapshot(&snapshot);

        let q = &report.complete_questions[0];
        // Official answer takes priority over student answer
        assert_eq!(q.answer.as_deref(), Some("A"));
        assert_eq!(q.answer_confidence, AnswerConfidence::Official);
    }

    #[test]
    fn assignment_student_answer_only_marked_unverified() {
        let html = r#"<div class="questionLi">
            <div class="mark_content">题目</div>
            <ul>
                <li class="mark_letter">A. 正确</li>
                <li class="mark_letter">B. 错误</li>
            </ul>
            <div class="student-answer">B</div>
        </div>"#;
        let snapshot = make_snapshot(html);
        let report = parse_completed_assignment_snapshot(&snapshot);

        let q = &report.complete_questions[0];
        assert_eq!(q.answer.as_deref(), Some("B"));
        assert_eq!(
            q.answer_confidence,
            AnswerConfidence::StudentMarkedUnverified
        );
    }

    #[test]
    fn assignment_with_teacher_feedback() {
        let html = r#"<div class="questionLi">
            <div class="mark_content">题目</div>
            <ul>
                <li class="mark_letter">A. 正确</li>
                <li class="mark_letter">B. 错误</li>
            </ul>
            <div class="mark_answer">A</div>
            <div class="teacher-feedback">注意审题，区分概念</div>
        </div>"#;
        let snapshot = make_snapshot(html);
        let report = parse_completed_assignment_snapshot(&snapshot);

        let q = &report.complete_questions[0];
        assert_eq!(q.answer_confidence, AnswerConfidence::Official);
        assert!(q.analysis.is_some());
        assert!(q.analysis.as_ref().unwrap().contains("注意审题"));
    }

    #[test]
    fn assignment_quantity_conservation_holds() {
        let html = r#"<div class="questionLi">
            <div class="mark_content">题目1</div>
            <ul><li class="mark_letter">A. 选项</li></ul>
            <div class="mark_answer">A</div>
        </div>
        <div class="questionLi">
            <div class="mark_content">题目2</div>
            <ul><li class="mark_letter">A. 选项</li></ul>
            <div class="student-answer">A</div>
        </div>"#;
        let snapshot = make_snapshot(html);
        let report = parse_completed_assignment_snapshot(&snapshot);
        assert!(report.validate_quantity_conservation().is_ok());
    }
}
