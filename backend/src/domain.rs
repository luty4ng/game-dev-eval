//! Domain models, wire contracts, and strict workspace/task validation rules.
//!
//! Ported from `shared/model.ts`, `shared/preferences.ts`, `shared/contracts.ts`,
//! and `shared/domain.ts` with identical JSON wire representation and validation semantics.

use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::{AppError, AppResult};

/// Maximum allowed serialized workspace JSON byte size (10 MiB).
pub const MAX_WORKSPACE_BYTES: usize = 10 * 1024 * 1024;
/// Maximum character length for free-form text fields in a task or review.
pub const MAX_TEXT_CHARS: usize = 16_000;
/// Maximum character length for entity IDs.
pub const MAX_ID_CHARS: usize = 100;
/// Maximum projects per workspace.
pub const MAX_PROJECTS: usize = 100;
/// Maximum requirements per task.
pub const MAX_REQUIREMENTS: usize = 200;
/// Maximum rules per task.
pub const MAX_RULES: usize = 300;
/// Maximum frozen versions per project.
pub const MAX_VERSIONS: usize = 100;
/// Maximum evaluation runs per project.
pub const MAX_RUNS: usize = 50;
/// Maximum trajectory steps per run.
pub const MAX_TRAJECTORY_STEPS: usize = 500;
/// Maximum failure tags per run.
pub const MAX_FAILURE_TAGS: usize = 100;
/// Maximum artifacts per run.
pub const MAX_ARTIFACTS: usize = 24;
/// Maximum characters for small metadata strings.
pub const MAX_SMALL_CHARS: usize = 500;
/// Maximum characters for artifact URL / compact thumbnail data URI.
pub const MAX_ARTIFACT_URL_CHARS: usize = 60_000;

/// Six supported game-development evaluation domains.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Domain {
    #[serde(rename = "玩法逻辑")]
    Gameplay,
    #[serde(rename = "图形与地形")]
    GraphicsAndTerrain,
    #[serde(rename = "战斗与 AI")]
    CombatAndAi,
    #[serde(rename = "游戏 UI")]
    GameUi,
    #[serde(rename = "性能优化")]
    Performance,
    #[serde(rename = "完整小游戏")]
    CompleteMiniGame,
}

/// Evaluation observation methods.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Method {
    #[serde(rename = "静态检查")]
    StaticCheck,
    #[serde(rename = "自动化运行")]
    AutomatedRun,
    #[serde(rename = "性能采样")]
    PerformanceSampling,
    #[serde(rename = "视觉检查")]
    VisualInspection,
    #[serde(rename = "专家试玩")]
    ExpertPlaytest,
}

/// Evaluation scoring dimensions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Dimension {
    #[serde(rename = "可运行性")]
    Runnability,
    #[serde(rename = "功能正确性")]
    FunctionalCorrectness,
    #[serde(rename = "视觉表现")]
    VisualQuality,
    #[serde(rename = "交互体验")]
    InteractionExperience,
    #[serde(rename = "稳定性")]
    Stability,
    #[serde(rename = "性能")]
    Performance,
    #[serde(rename = "工程质量")]
    EngineeringQuality,
}

/// Requirement priority levels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Priority {
    P0,
    P1,
    P2,
}

/// Task difficulty tiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Difficulty {
    #[serde(rename = "基础")]
    Basic,
    #[serde(rename = "进阶")]
    Intermediate,
    #[serde(rename = "专家")]
    Expert,
}

/// Rule export visibility.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Visibility {
    Private,
    Public,
}

/// Single task requirement entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Requirement {
    pub id: String,
    pub title: String,
    pub domain: Domain,
    pub priority: Priority,
    pub description: String,
    pub steps: String,
    pub acceptance: String,
}

/// Single rubric rule entry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Rule {
    pub id: String,
    pub title: String,
    pub requirement_ids: Vec<String>,
    pub dimension: Dimension,
    pub method: Method,
    pub weight: f64,
    pub gate: bool,
    pub visibility: Visibility,
    pub evidence: String,
    pub anchors: [String; 5],
}

/// Evaluation task definition.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Task {
    pub id: String,
    pub title: String,
    pub brief: String,
    pub domain: Domain,
    pub difficulty: Difficulty,
    pub engine: String,
    pub engine_version: String,
    pub platform: String,
    pub baseline: String,
    pub scene: String,
    pub seed: String,
    pub time_budget: f64,
    pub hardware: String,
    pub protocol: String,
    pub constraints: String,
    pub deliverables: String,
    pub pass_threshold: f64,
    pub requirements: Vec<Requirement>,
    pub rules: Vec<Rule>,
}

/// Score and evidence recorded for one rule during a trial review.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mark {
    pub score: Option<i64>,
    pub evidence: String,
}

/// Trial review state for a project draft.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Review {
    pub reviewer: String,
    pub submission: String,
    pub notes: String,
    pub marks: BTreeMap<String, Mark>,
}

/// Source of an evaluation run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RunSource {
    #[default]
    Human,
    Auto,
    Hybrid,
}

/// Verifier channel producing an automated pre-score.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VerifierKind {
    UnityExec,
    VlmJudge,
    LlmJudge,
    Rule,
}

/// Structured failure mode taxonomy matching `shared/model.ts`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FailureModeId {
    #[serde(rename = "plan-requirement-omission")]
    PlanRequirementOmission,
    #[serde(rename = "plan-architecture-mismatch")]
    PlanArchitectureMismatch,
    #[serde(rename = "plan-verification-gap")]
    PlanVerificationGap,
    #[serde(rename = "tool-api-hallucination")]
    ToolApiHallucination,
    #[serde(rename = "tool-compile-loop")]
    ToolCompileLoop,
    #[serde(rename = "tool-invalid-args")]
    ToolInvalidArgs,
    #[serde(rename = "engine-shader-visual")]
    EngineShaderVisual,
    #[serde(rename = "engine-lod-geometry")]
    EngineLodGeometry,
    #[serde(rename = "engine-ui-layout")]
    EngineUiLayout,
    #[serde(rename = "engine-perf-gc")]
    EnginePerfGc,
    #[serde(rename = "engine-spatial-semantic")]
    EngineSpatialSemantic,
    #[serde(rename = "engine-lifecycle-leak")]
    EngineLifecycleLeak,
}

/// Trajectory execution phase.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TrajectoryPhase {
    Plan,
    Tool,
    Observe,
    Verify,
    Final,
}

/// One step in a multi-turn Agent trajectory.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TrajectoryStep {
    pub step_index: i64,
    pub phase: TrajectoryPhase,
    pub thought: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_args: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_output: Option<String>,
    #[serde(default)]
    pub is_error: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error_signature: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tokens: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifact_ref: Option<String>,
}

/// Automated verifier score and rationale for a single rule.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AutoMark {
    pub score: i64,
    pub confidence: f64,
    pub reasoning: String,
    pub evidence: String,
    pub verifier: VerifierKind,
    #[serde(default)]
    pub defects: Vec<String>,
}

/// Failure mode tag optionally anchored to a trajectory step or rule.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FailureTag {
    pub mode_id: FailureModeId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step_index: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// Evidence artifact linked to a run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RunArtifact {
    pub id: String,
    pub label: String,
    pub url: String,
    pub kind: ArtifactKind,
}

/// Artifact media classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ArtifactKind {
    Screenshot,
    Log,
    Metrics,
    Diff,
}

fn default_harness_version() -> String {
    "game-eval-runner/2.0".to_owned()
}

/// Multi-model evaluation run record supporting AI pre-scores, failure attribution, and trajectory replay.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EvalRun {
    pub id: String,
    pub label: String,
    pub model_id: String,
    #[serde(default)]
    pub checkpoint: String,
    #[serde(default = "default_harness_version")]
    pub harness_version: String,
    #[serde(default)]
    pub source: RunSource,
    #[serde(default)]
    pub reviewer: String,
    pub evaluated_at: String,
    #[serde(default)]
    pub cost_usd: f64,
    #[serde(default)]
    pub duration_sec: f64,
    #[serde(default)]
    pub marks: BTreeMap<String, Mark>,
    #[serde(default)]
    pub auto_marks: BTreeMap<String, AutoMark>,
    #[serde(default)]
    pub failure_tags: Vec<FailureTag>,
    #[serde(default)]
    pub trajectory: Vec<TrajectoryStep>,
    #[serde(default)]
    pub artifacts: Vec<RunArtifact>,
    #[serde(default)]
    pub notes: String,
}

/// Immutable frozen snapshot of a validated task.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Version {
    pub id: String,
    pub number: i64,
    pub created_at: String,
    pub reviewer: String,
    pub note: String,
    pub task: Task,
}

/// Top-level evaluation project containing draft task, trial review, frozen versions, and multi-model runs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Project {
    pub id: String,
    pub created_at: String,
    pub updated_at: String,
    pub task: Task,
    pub review: Review,
    pub versions: Vec<Version>,
    #[serde(default)]
    pub runs: Vec<EvalRun>,
}

/// Per-user workspace payload (schema version 1).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Workspace {
    pub schema_version: u32,
    pub projects: Vec<Project>,
}

impl Default for Workspace {
    fn default() -> Self {
        Self {
            schema_version: 1,
            projects: Vec::new(),
        }
    }
}

/// Personal evaluation default settings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Preferences {
    pub engine: String,
    pub engine_version: String,
    pub platform: String,
    pub difficulty: Difficulty,
    pub time_budget: i64,
    pub pass_threshold: f64,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            engine: "Unity".to_owned(),
            engine_version: "6000.5.5f1".to_owned(),
            platform: "Windows".to_owned(),
            difficulty: Difficulty::Intermediate,
            time_budget: 120,
            pass_threshold: 75.0,
        }
    }
}

/// Authenticated user representation exposed over the API.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct User {
    pub id: String,
    pub name: String,
    pub email: String,
    pub role: String,
    pub disabled: bool,
}

/// User entry returned in the administrator user list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UserListItem {
    pub id: String,
    pub name: String,
    pub email: String,
    pub role: String,
    pub disabled: bool,
    pub created_at: String,
}

/// Profile payload for `GET /api/me`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Profile {
    pub user: User,
    pub preferences: Preferences,
}

/// Versioned workspace snapshot stored in PostgreSQL and exchanged via `/api/workspace`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorkspaceSnapshot {
    pub revision: i32,
    pub data: Workspace,
}

/// Invitation metadata record (never includes plaintext token).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Invite {
    pub id: String,
    pub email: String,
    pub created_at: String,
    pub expires_at: String,
    pub redeemed_at: Option<String>,
    pub revoked_at: Option<String>,
}

/// Payload for `POST /api/register`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegisterInput {
    pub token: String,
    pub email: String,
    pub name: String,
    pub password: String,
}

/// Payload for `PUT /api/preferences`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProfileUpdateInput {
    pub name: String,
    pub preferences: Preferences,
}

/// Payload for `PUT /api/workspace`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorkspaceUpdateInput {
    pub revision: i64,
    pub data: Value,
}

/// Payload for `POST /api/admin/invites`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InvitationCreateInput {
    pub email: String,
}

/// Payload for `PUT /api/admin/users/:id`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UserStatusInput {
    pub disabled: bool,
}

/// Payload for `POST /api/auth/sign-in/email`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SignInInput {
    pub email: String,
    pub password: String,
}

/// Payload for `POST /api/auth/change-password`.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChangePasswordInput {
    pub current_password: String,
    pub new_password: String,
    #[serde(default)]
    pub revoke_other_sessions: bool,
}

/// Quality issue detected on a task definition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Issue {
    pub key: String,
    pub message: String,
}

/// Normalize and validate an email address (trimmed, lowercased, <= 254 chars).
pub fn normalize_email(raw: &str) -> AppResult<String> {
    let trimmed = raw.trim().to_lowercase();
    if trimmed.is_empty() || trimmed.chars().count() > 254 || trimmed.contains(char::is_whitespace)
    {
        return Err(AppError::invalid_input("输入格式或范围不正确"));
    }
    let Some((local, domain)) = trimmed.split_once('@') else {
        return Err(AppError::invalid_input("输入格式或范围不正确"));
    };
    if local.is_empty()
        || domain.is_empty()
        || domain.contains('@')
        || !domain.contains('.')
        || domain.starts_with('.')
        || domain.ends_with('.')
        || domain.contains("..")
    {
        return Err(AppError::invalid_input("输入格式或范围不正确"));
    }
    Ok(trimmed)
}

/// Validate a 64-character lowercase hexadecimal invitation token.
pub fn validate_invite_token(token: &str) -> AppResult<()> {
    if token.len() == 64
        && token
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
    {
        Ok(())
    } else {
        Err(AppError::invalid_input("输入格式或范围不正确"))
    }
}

/// Trim and validate a display name (1..=100 characters).
pub fn normalize_name(raw: &str) -> AppResult<String> {
    let trimmed = raw.trim();
    let len = trimmed.chars().count();
    if len == 0 || len > 100 {
        return Err(AppError::invalid_input("输入格式或范围不正确"));
    }
    Ok(trimmed.to_owned())
}

/// Validate password length policy for new credentials (15..=128 characters).
pub fn validate_new_password(password: &str) -> AppResult<()> {
    let len = password.chars().count();
    if (15..=128).contains(&len) {
        Ok(())
    } else {
        Err(AppError::invalid_input("输入格式或范围不正确"))
    }
}

/// Normalize and validate user evaluation preferences.
pub fn normalize_preferences(prefs: &Preferences) -> AppResult<Preferences> {
    let engine = normalize_name(&prefs.engine)?;
    let engine_version = normalize_name(&prefs.engine_version)?;
    let platform = normalize_name(&prefs.platform)?;
    if !(1..=10_080).contains(&prefs.time_budget) {
        return Err(AppError::invalid_input("输入格式或范围不正确"));
    }
    if !prefs.pass_threshold.is_finite() || !(0.0..=100.0).contains(&prefs.pass_threshold) {
        return Err(AppError::invalid_input("输入格式或范围不正确"));
    }
    Ok(Preferences {
        engine,
        engine_version,
        platform,
        difficulty: prefs.difficulty,
        time_budget: prefs.time_budget,
        pass_threshold: prefs.pass_threshold,
    })
}

fn is_valid_id(id: &str) -> bool {
    let len = id.chars().count();
    (1..=MAX_ID_CHARS).contains(&len)
}

fn is_valid_text(s: &str) -> bool {
    s.chars().count() <= MAX_TEXT_CHARS
}

fn is_nonempty(s: &str) -> bool {
    !s.trim().is_empty()
}

fn contains_placeholder(s: &str) -> bool {
    s.contains("示例") || s.contains("请替换") || s.contains("待填写")
}

fn is_integer_f64(value: f64) -> bool {
    value.is_finite() && value.fract() == 0.0
}

fn validate_task_schema(task: &Task) -> Result<(), &'static str> {
    if !is_valid_id(&task.id) {
        return Err("task.id");
    }
    for s in [
        &task.title,
        &task.brief,
        &task.engine,
        &task.engine_version,
        &task.platform,
        &task.baseline,
        &task.scene,
        &task.seed,
        &task.hardware,
        &task.protocol,
        &task.constraints,
        &task.deliverables,
    ] {
        if !is_valid_text(s) {
            return Err("task.text");
        }
    }
    if !task.time_budget.is_finite() || !task.pass_threshold.is_finite() {
        return Err("task.number");
    }
    if task.requirements.len() > MAX_REQUIREMENTS || task.rules.len() > MAX_RULES {
        return Err("task.collection_limit");
    }
    for req in &task.requirements {
        if !is_valid_id(&req.id) {
            return Err("requirement.id");
        }
        for s in [&req.title, &req.description, &req.steps, &req.acceptance] {
            if !is_valid_text(s) {
                return Err("requirement.text");
            }
        }
    }
    for rule in &task.rules {
        if !is_valid_id(&rule.id) || !is_valid_text(&rule.title) || !is_valid_text(&rule.evidence) {
            return Err("rule.field");
        }
        if rule.requirement_ids.len() > MAX_REQUIREMENTS
            || rule.requirement_ids.iter().any(|id| !is_valid_id(id))
        {
            return Err("rule.requirementIds");
        }
        if !rule.weight.is_finite() {
            return Err("rule.weight");
        }
        if rule.anchors.iter().any(|a| !is_valid_text(a)) {
            return Err("rule.anchors");
        }
    }
    Ok(())
}

/// Validate a task against all freeze-gate quality checks (mirrors `shared/domain.ts:validateTask`).
pub fn validate_task(t: &Task) -> Vec<Issue> {
    let mut issues = Vec::new();
    let mut add = |key: String, message: String| issues.push(Issue { key, message });

    let fields: [(&str, &str, &str, bool); 12] = [
        ("title", "任务名称", &t.title, false),
        ("brief", "任务简述", &t.brief, false),
        ("engine", "引擎", &t.engine, false),
        ("engineVersion", "引擎版本", &t.engine_version, false),
        ("platform", "目标平台", &t.platform, false),
        ("baseline", "仓库基线", &t.baseline, true),
        ("scene", "运行入口/场景", &t.scene, true),
        ("seed", "随机种子", &t.seed, false),
        ("hardware", "评测设备", &t.hardware, true),
        ("protocol", "运行协议", &t.protocol, false),
        ("constraints", "工具与资产约束", &t.constraints, false),
        ("deliverables", "交付物", &t.deliverables, false),
    ];

    for (key, label, value, check_placeholder) in fields {
        if !is_nonempty(value) {
            add(key.to_owned(), format!("补全{label}"));
        } else if check_placeholder && contains_placeholder(value) {
            add(key.to_owned(), format!("替换{label}中的示例信息"));
        }
    }

    if !is_integer_f64(t.time_budget) || t.time_budget < 1.0 || t.time_budget > 10_080.0 {
        add(
            "timeBudget".to_owned(),
            "时间预算须为 1–10080 分钟的整数".to_owned(),
        );
    }
    if !t.pass_threshold.is_finite() || t.pass_threshold < 0.0 || t.pass_threshold > 100.0 {
        add("passThreshold".to_owned(), "通过阈值须为 0–100".to_owned());
    }
    if t.requirements.is_empty() {
        add("no-req".to_owned(), "至少添加一条需求".to_owned());
    }
    if t.rules.is_empty() {
        add("no-rule".to_owned(), "至少添加一条评测规则".to_owned());
    }

    let mut req_ids = HashSet::with_capacity(t.requirements.len());
    for req in &t.requirements {
        if !req_ids.insert(req.id.as_str()) {
            add(
                format!("dup-{}", req.id),
                format!("{} 需求 ID 重复", req.id),
            );
        }
        for (field_key, label, value) in [
            ("title", "名称", &req.title),
            ("description", "描述", &req.description),
            ("steps", "观察步骤", &req.steps),
            ("acceptance", "验收条件", &req.acceptance),
        ] {
            if !is_nonempty(value) {
                add(
                    format!("{}-{field_key}", req.id),
                    format!("{} 缺少{label}", req.id),
                );
            }
        }
        if !t
            .rules
            .iter()
            .any(|rule| rule.requirement_ids.iter().any(|id| id == &req.id))
        {
            add(
                format!("uncovered-{}", req.id),
                format!("{} 尚未被规则覆盖", req.id),
            );
        }
    }

    let mut rule_ids = HashSet::with_capacity(t.rules.len());
    for rule in &t.rules {
        if !rule_ids.insert(rule.id.as_str()) {
            add(
                format!("dup-rule-{}", rule.id),
                format!("{} 规则 ID 重复", rule.id),
            );
        }
        if !is_nonempty(&rule.title) {
            add(
                format!("{}-title", rule.id),
                format!("{} 缺少规则名称", rule.id),
            );
        }
        if rule.requirement_ids.is_empty() {
            add(
                format!("{}-ref", rule.id),
                format!("{} 尚未关联需求", rule.id),
            );
        }
        let mut seen_refs = HashSet::with_capacity(rule.requirement_ids.len());
        for id in &rule.requirement_ids {
            if !req_ids.contains(id.as_str()) {
                add(
                    format!("{}-{id}", rule.id),
                    format!("{} 引用了已不存在的 {id}", rule.id),
                );
            }
            seen_refs.insert(id.as_str());
        }
        if seen_refs.len() != rule.requirement_ids.len() {
            add(
                format!("{}-duplicate-ref", rule.id),
                format!("{} 有重复需求关联", rule.id),
            );
        }
        if !rule.weight.is_finite() || rule.weight <= 0.0 || rule.weight > 100.0 {
            add(
                format!("{}-weight", rule.id),
                format!("{} 权重须大于 0 且不超过 100", rule.id),
            );
        }
        if !is_nonempty(&rule.evidence) {
            add(
                format!("{}-evidence", rule.id),
                format!("{} 缺少证据要求", rule.id),
            );
        }
        if rule.anchors.iter().any(|a| !is_nonempty(a)) {
            add(
                format!("{}-anchor", rule.id),
                format!("{} 需补全 0–4 分锚点", rule.id),
            );
        }
    }

    let total: f64 = t.rules.iter().map(|r| r.weight).sum();
    if (total - 100.0).abs() > 0.001 {
        let rounded = (total * 100.0).round() / 100.0;
        add(
            "weights".to_owned(),
            format!("规则权重合计 {rounded}，应为 100"),
        );
    }
    if !t
        .rules
        .iter()
        .any(|r| r.gate && r.dimension == Dimension::Runnability)
    {
        add("gate".to_owned(), "至少设置一条可运行性硬门槛".to_owned());
    }

    issues
}

/// Strictly parse and validate a workspace JSON value (mirrors `shared/domain.ts:parseWorkspace`).
pub fn parse_workspace_value(value: Value) -> AppResult<Workspace> {
    let serialized = serde_json::to_vec(&value)
        .map_err(|_| AppError::invalid_input("题库结构无效，请检查备份格式"))?;
    if serialized.len() > MAX_WORKSPACE_BYTES {
        return Err(AppError::invalid_input("题库结构无效，请检查备份格式"));
    }
    let workspace: Workspace = serde_json::from_value(value)
        .map_err(|_| AppError::invalid_input("题库结构无效，请检查备份格式"))?;
    validate_workspace(&workspace)?;
    Ok(workspace)
}

/// Validate structural and semantic invariants of a deserialized [`Workspace`].
pub fn validate_workspace(workspace: &Workspace) -> AppResult<()> {
    let invalid = || AppError::invalid_input("题库结构无效，请检查备份格式");
    if workspace.schema_version != 1 || workspace.projects.len() > MAX_PROJECTS {
        return Err(invalid());
    }

    let mut project_ids = HashSet::with_capacity(workspace.projects.len());
    for project in &workspace.projects {
        if !is_valid_id(&project.id)
            || !is_valid_text(&project.created_at)
            || !is_valid_text(&project.updated_at)
            || project.versions.len() > MAX_VERSIONS
        {
            return Err(invalid());
        }
        if !project_ids.insert(project.id.as_str()) || project.id != project.task.id {
            return Err(invalid());
        }
        if validate_task_schema(&project.task).is_err() {
            return Err(invalid());
        }

        // Validate review schema and references.
        if !is_valid_text(&project.review.reviewer)
            || !is_valid_text(&project.review.submission)
            || !is_valid_text(&project.review.notes)
        {
            return Err(invalid());
        }
        for (rule_id, mark) in &project.review.marks {
            if !is_valid_id(rule_id) || !is_valid_text(&mark.evidence) {
                return Err(invalid());
            }
            if let Some(score) = mark.score
                && !(0..=4).contains(&score)
            {
                return Err(invalid());
            }
            if !project.task.rules.iter().any(|r| &r.id == rule_id) {
                return Err(invalid());
            }
        }

        // Check unique requirement/rule IDs in draft task.
        if has_duplicate_task_ids(&project.task) {
            return Err(invalid());
        }

        // Validate multi-model runs.
        if project.runs.len() > MAX_RUNS {
            return Err(invalid());
        }
        let mut run_ids = HashSet::with_capacity(project.runs.len());
        for run in &project.runs {
            if !is_valid_id(&run.id)
                || !run_ids.insert(run.id.as_str())
                || run.label.chars().count() > MAX_SMALL_CHARS
                || run.model_id.chars().count() > MAX_SMALL_CHARS
                || run.checkpoint.chars().count() > MAX_SMALL_CHARS
                || run.harness_version.chars().count() > MAX_SMALL_CHARS
                || !is_valid_text(&run.reviewer)
                || !is_valid_text(&run.evaluated_at)
                || !is_valid_text(&run.notes)
                || !run.cost_usd.is_finite()
                || run.cost_usd < 0.0
                || !run.duration_sec.is_finite()
                || run.duration_sec < 0.0
                || run.failure_tags.len() > MAX_FAILURE_TAGS
                || run.trajectory.len() > MAX_TRAJECTORY_STEPS
                || run.artifacts.len() > MAX_ARTIFACTS
            {
                return Err(invalid());
            }
            for (rule_id, mark) in &run.marks {
                if !is_valid_id(rule_id)
                    || !is_valid_text(&mark.evidence)
                    || mark.score.is_some_and(|s| !(0..=4).contains(&s))
                    || !project.task.rules.iter().any(|r| &r.id == rule_id)
                {
                    return Err(invalid());
                }
            }
            for (rule_id, auto_mark) in &run.auto_marks {
                if !is_valid_id(rule_id)
                    || !(0..=4).contains(&auto_mark.score)
                    || !auto_mark.confidence.is_finite()
                    || !(0.0..=1.0).contains(&auto_mark.confidence)
                    || !is_valid_text(&auto_mark.reasoning)
                    || !is_valid_text(&auto_mark.evidence)
                    || auto_mark.defects.len() > 30
                    || auto_mark
                        .defects
                        .iter()
                        .any(|d| d.chars().count() > MAX_SMALL_CHARS)
                    || !project.task.rules.iter().any(|r| &r.id == rule_id)
                {
                    return Err(invalid());
                }
            }
            for tag in &run.failure_tags {
                if tag.step_index.is_some_and(|idx| idx < 0)
                    || tag.rule_id.as_deref().is_some_and(|rid| !is_valid_id(rid))
                    || tag
                        .note
                        .as_deref()
                        .is_some_and(|n| n.chars().count() > MAX_SMALL_CHARS)
                {
                    return Err(invalid());
                }
            }
            for step in &run.trajectory {
                if step.step_index < 0
                    || !is_valid_text(&step.thought)
                    || step
                        .tool_name
                        .as_deref()
                        .is_some_and(|s| s.chars().count() > MAX_SMALL_CHARS)
                    || step.tool_args.as_deref().is_some_and(|s| !is_valid_text(s))
                    || step
                        .tool_output
                        .as_deref()
                        .is_some_and(|s| !is_valid_text(s))
                    || step
                        .error_signature
                        .as_deref()
                        .is_some_and(|s| s.chars().count() > MAX_SMALL_CHARS)
                    || step.tokens.is_some_and(|t| t < 0)
                    || step.duration_ms.is_some_and(|d| !d.is_finite() || d < 0.0)
                    || step
                        .artifact_ref
                        .as_deref()
                        .is_some_and(|s| s.chars().count() > MAX_SMALL_CHARS)
                {
                    return Err(invalid());
                }
            }
            for art in &run.artifacts {
                if !is_valid_id(&art.id)
                    || art.label.chars().count() > MAX_SMALL_CHARS
                    || art.url.chars().count() > MAX_ARTIFACT_URL_CHARS
                {
                    return Err(invalid());
                }
            }
        }

        // Validate versions.
        let mut version_ids = HashSet::with_capacity(project.versions.len());
        let mut version_numbers = HashSet::with_capacity(project.versions.len());
        for version in &project.versions {
            if !is_valid_id(&version.id)
                || version.number < 1
                || !is_valid_text(&version.created_at)
                || version.reviewer.is_empty()
                || !is_valid_text(&version.reviewer)
                || version.note.is_empty()
                || !is_valid_text(&version.note)
            {
                return Err(invalid());
            }
            if !version_ids.insert(version.id.as_str()) || !version_numbers.insert(version.number) {
                return Err(invalid());
            }
            if version.task.id != project.id || validate_task_schema(&version.task).is_err() {
                return Err(invalid());
            }
            if has_duplicate_task_ids(&version.task) || !validate_task(&version.task).is_empty() {
                return Err(invalid());
            }
        }
    }

    Ok(())
}

fn has_duplicate_task_ids(task: &Task) -> bool {
    let mut req_ids = HashSet::with_capacity(task.requirements.len());
    if task
        .requirements
        .iter()
        .any(|r| !req_ids.insert(r.id.as_str()))
    {
        return true;
    }
    let mut rule_ids = HashSet::with_capacity(task.rules.len());
    task.rules.iter().any(|r| !rule_ids.insert(r.id.as_str()))
}
